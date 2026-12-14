use super::map::*;
use std::cell::RefCell;
use std::mem::{size_of, MaybeUninit};
use std::ptr;

#[test]
fn string_keys_compare_contents_across_owners() {
    unsafe {
        let map = nova_map_new(
            size_of::<super::NovaString>() as u64,
            8,
            nova_map_hash_string,
            nova_map_equal_string,
            Some(super::nova_string_element_release),
            None,
            0,
            0,
            0,
        );
        let mut old = 0u64;
        let out = ptr::addr_of_mut!(old).cast();
        for (key, value, replaced) in [("별", 1u64, 0), ("별\0", 2, 0), ("별", 3, 1), ("", 4, 0)]
        {
            let owned = super::own_string(key.as_bytes().to_vec(), 0, 0, 0);
            assert_eq!(
                nova_map_insert(
                    map,
                    ptr::addr_of!(owned).cast(),
                    ptr::addr_of!(value).cast(),
                    out
                ),
                replaced
            );
        }
        assert_eq!(old, 1);
        assert_eq!(nova_map_length(map), 3);
        for (key, expected) in [("별", 3u64), ("별\0", 2), ("", 4)] {
            let query = super::own_string(key.as_bytes().to_vec(), 0, 0, 0);
            assert_eq!(nova_map_remove(map, ptr::addr_of!(query).cast(), out), 1);
            assert_eq!(old, expected);
            super::nova_string_release(query.owner.cast());
        }
        nova_map_release(map);
    }
}

#[test]
fn scalar_keys_use_exact_storage_width() {
    unsafe {
        let bytes = [0xff, 1, 0xfe, 0, 0xff, 0xff, 0xff, 0xff];
        let p = bytes.as_ptr();
        assert_eq!(nova_map_equal_bool(p, p.add(1)), 1);
        assert_eq!(nova_map_equal_bool(p, p.add(2)), 0);
        assert_eq!(nova_map_equal_i8(p, p.add(1)), 0);
        assert_eq!(
            nova_map_hash_i16(p.add(1)),
            u16::from_ne_bytes([1, 0xfe]) as u64
        );
        assert_eq!(nova_map_hash_i32(p.add(4)), u32::MAX as u64);
        assert_eq!(nova_map_hash_i64(p), u64::from_ne_bytes(bytes));
    }
}

thread_local! {
    static RELEASES: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

#[repr(C)]
struct Token {
    id: u64,
    owner: u64,
}

unsafe extern "C" fn collide(_: *const u8) -> u64 {
    1
}

unsafe extern "C" fn same_id(left: *const u8, right: *const u8) -> u32 {
    unsafe { u32::from((*left.cast::<Token>()).id == (*right.cast::<Token>()).id) }
}

unsafe extern "C" fn release(slot: *mut u8) {
    RELEASES.with(|log| {
        log.borrow_mut()
            .push(unsafe { (*slot.cast::<Token>()).owner })
    });
}

fn token(id: u64, owner: u64) -> Token {
    Token { id, owner }
}

#[test]
fn collision_replacement_and_removal_transfer_each_owner_once() {
    RELEASES.with(|log| log.borrow_mut().clear());
    let size = size_of::<Token>() as u64;
    unsafe {
        let map = nova_map_new(
            size,
            size,
            collide,
            same_id,
            Some(release),
            Some(release),
            1,
            2,
            3,
        );
        let mut result = token(0, 999);
        let out = ptr::addr_of_mut!(result).cast();
        let insert = |id, owner| {
            let key = token(id, owner);
            let value = token(0, owner + 100);
            nova_map_insert(
                map,
                ptr::addr_of!(key).cast(),
                ptr::addr_of!(value).cast(),
                out,
            )
        };
        for id in 1..=4 {
            assert_eq!(insert(id, id), 0);
        }
        assert_eq!(result.owner, 999);
        assert_eq!(insert(2, 22), 1);
        assert_eq!(result.owner, 102);
        RELEASES.with(|log| assert_eq!(*log.borrow(), [2]));
        release(out);
        assert_eq!(nova_map_length(map), 4);
        // Remove the middle, tail and head of the same chain.
        for (id, expected) in [(2, 122), (1, 101), (4, 104)] {
            let query = token(id, 999);
            let key = ptr::addr_of!(query).cast();
            assert_eq!(nova_map_remove(map, key, out), 1);
            assert_eq!(result.owner, expected);
            release(out);
            assert!(nova_map_get(map, key).is_null());
            assert_eq!(nova_map_remove(map, key, out), 0);
            assert_eq!(result.owner, expected);
        }
        let query = token(3, 999);
        let remaining = nova_map_get(map, ptr::addr_of!(query).cast());
        assert_eq!((*remaining.cast::<Token>()).owner, 103);
        assert_eq!(nova_map_length(map), 1);
        let mut snapshot = map;
        nova_map_element_retain(ptr::addr_of_mut!(snapshot));
        nova_map_element_release(ptr::addr_of_mut!(snapshot));
        RELEASES.with(|log| assert_eq!(*log.borrow(), [2, 102, 22, 122, 1, 101, 4, 104]));
        nova_map_release(map);
        RELEASES.with(|log| assert_eq!(*log.borrow(), [2, 102, 22, 122, 1, 101, 4, 104, 103, 3]));
        nova_map_release(ptr::null_mut());
    }
}

unsafe extern "C" fn hash(key: *const u8) -> u64 {
    unsafe { key.cast::<u64>().read() }
}
unsafe extern "C" fn equal(a: *const u8, b: *const u8) -> u32 {
    unsafe { u32::from(hash(a) == hash(b)) }
}

#[test]
fn growth_preserves_value_storage_and_reuses_vacant_slots() {
    unsafe {
        let map = nova_map_new(8, 8, hash, equal, None, None, 0, 0, 0);
        let count = if cfg!(miri) { 64u64 } else { 4096 };
        let mut old = MaybeUninit::<*const u64>::uninit();
        let out = old.as_mut_ptr().cast();
        let values = (0..count).collect::<Vec<_>>();
        for round in 0..2 {
            for (i, value) in values.iter().enumerate() {
                if round == 1 && i % 2 == 1 {
                    continue;
                }
                let payload = ptr::from_ref(value);
                assert_eq!(
                    nova_map_insert(map, payload.cast(), ptr::addr_of!(payload).cast(), out),
                    0
                );
            }
            assert_eq!(nova_map_length(map), count);
            for value in &values {
                let key = ptr::from_ref(value).cast();
                let slot = nova_map_get(map, key);
                assert_eq!(slot.align_offset(8), 0);
                assert_eq!(**slot.cast::<*const u64>(), *value);
                if *value % 2 == 0 {
                    assert_eq!(nova_map_remove(map, key, out), 1);
                    assert_eq!(*old.assume_init(), *value);
                }
            }
            assert_eq!(nova_map_length(map), count / 2);
        }
        nova_map_release(map);
    }
}

#[test]
fn mixed_collision_operations_match_an_ordered_reference() {
    let mut expected = std::collections::BTreeMap::new();
    let mut seed = 0xdeadbeef_u64;
    unsafe {
        let map = nova_map_new(8, 8, collide, equal, None, None, 1, 2, 3);
        for step in 0..4096u64 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let id = (seed >> 32) % 127;
            let key = ptr::addr_of!(id).cast();
            let mut out = u64::MAX;
            let result = ptr::addr_of_mut!(out).cast();
            let (found, old) = if seed >> 62 == 0 {
                (nova_map_remove(map, key, result), expected.remove(&id))
            } else {
                (
                    nova_map_insert(map, key, ptr::addr_of!(step).cast(), result),
                    expected.insert(id, step),
                )
            };
            assert_eq!(found, u32::from(old.is_some()));
            assert_eq!(out, old.unwrap_or(u64::MAX));
            assert_eq!(nova_map_length(map), expected.len() as u64);
        }
        // Walk the collision chain's live entries in unspecified slot order.
        // Two interleaved cursors must not interfere or revisit an entry.
        let mut cursors = [0u64; 2];
        let mut seen = [
            std::collections::BTreeMap::new(),
            std::collections::BTreeMap::new(),
        ];
        let (mut key, mut value) = (ptr::null(), ptr::null());
        for _ in 0..expected.len() {
            for (cursor, entries) in cursors.iter_mut().zip(&mut seen) {
                assert_eq!(nova_map_next(map, cursor, &mut key, &mut value), 1);
                assert!(entries
                    .insert(*key.cast::<u64>(), *value.cast::<u64>())
                    .is_none());
            }
        }
        for (cursor, entries) in cursors.iter_mut().zip(&seen) {
            assert_eq!(entries, &expected);
            for _ in 0..2 {
                assert_eq!(nova_map_next(map, cursor, &mut key, &mut value), 0);
            }
        }
        for id in 0..127u64 {
            let slot = nova_map_get(map, ptr::addr_of!(id).cast());
            assert_eq!(slot.cast::<u64>().as_ref(), expected.get(&id));
        }
        nova_map_release(map);
    }
}

#[test]
fn zero_sized_entries_keep_distinct_aligned_slots() {
    unsafe extern "C" fn always_equal(_: *const u8, _: *const u8) -> u32 {
        1
    }
    unsafe {
        let map = nova_map_new(0, 0, collide, always_equal, None, None, 0, 0, 0);
        let unit = ptr::NonNull::<u64>::dangling().as_ptr().cast::<u8>();
        assert_eq!(nova_map_insert(map, unit, unit, unit), 0);
        assert_eq!(nova_map_insert(map, unit, unit, unit), 1);
        let slot = nova_map_get(map, unit);
        assert!(!slot.is_null());
        assert_eq!(slot.align_offset(8), 0);
        assert_eq!(nova_map_remove(map, unit, unit), 1);
        assert_eq!(nova_map_length(map), 0);
        nova_map_release(map);
    }
}
