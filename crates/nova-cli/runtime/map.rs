//! Owning hash table for monomorphized Nova keys and values.
//! Hash and equality are supplied by the same key specialization.
use super::{fatal, ElementOperation};
use std::alloc::{alloc, dealloc, Layout};
use std::cell::Cell;
use std::collections::HashMap;
use std::ptr::{copy_nonoverlapping, NonNull};

type HashKey = unsafe extern "C" fn(*const u8) -> u64;
type EqualKeys = unsafe extern "C" fn(*const u8, *const u8) -> u32;

// Signed and unsigned keys of the same width have identical bitwise equality.
// LLVM i1 occupies a byte in memory but only its low bit is significant.
macro_rules! scalar_key {
    ($hash:ident, $equal:ident, $ty:ty, $mask:expr) => {
        /// Safety: key points to an initialized scalar of the indicated width.
        #[no_mangle]
        pub unsafe extern "C" fn $hash(key: *const u8) -> u64 {
            u64::from(unsafe { key.cast::<$ty>().read_unaligned() } & $mask)
        }

        /// Safety: both keys meet the corresponding hash callback's requirements.
        #[no_mangle]
        pub unsafe extern "C" fn $equal(left: *const u8, right: *const u8) -> u32 {
            unsafe { u32::from($hash(left) == $hash(right)) }
        }
    };
}

scalar_key!(nova_map_hash_bool, nova_map_equal_bool, u8, 1);
scalar_key!(nova_map_hash_i8, nova_map_equal_i8, u8, u8::MAX);
scalar_key!(nova_map_hash_i16, nova_map_equal_i16, u16, u16::MAX);
scalar_key!(nova_map_hash_i32, nova_map_equal_i32, u32, u32::MAX);
scalar_key!(nova_map_hash_i64, nova_map_equal_i64, u64, u64::MAX);

/// Safety: key points to a live NovaString.
#[no_mangle]
pub unsafe extern "C" fn nova_map_hash_string(key: *const u8) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut state = DefaultHasher::new();
    state.write(unsafe { super::bytes(*key.cast::<super::NovaString>(), 0, 0, 0) });
    state.finish()
}

/// Safety: both keys point to live NovaStrings.
#[no_mangle]
pub unsafe extern "C" fn nova_map_equal_string(left: *const u8, right: *const u8) -> u32 {
    unsafe {
        u32::from(
            super::bytes(*left.cast::<super::NovaString>(), 0, 0, 0)
                == super::bytes(*right.cast::<super::NovaString>(), 0, 0, 0),
        )
    }
}

struct Entry {
    storage: NonNull<u8>,
    next: Option<usize>,
}

enum Slot {
    Occupied(Entry),
    Vacant(Option<usize>),
}

pub struct NovaMap {
    references: Cell<usize>,
    layout: Layout,
    key_size: usize,
    value_size: usize,
    value_offset: usize,
    hash: HashKey,
    equal: EqualKeys,
    drop_key: Option<ElementOperation>,
    drop_value: Option<ElementOperation>,
    source: (u32, u32, u32),
    // Only slot indices move on rehash. The order of the randomized index
    // never controls the order of user destructors.
    heads: HashMap<u64, usize>,
    slots: Vec<Slot>,
    free: Option<usize>,
    length: usize,
}

impl NovaMap {
    fn occupied(&self, index: usize) -> &Entry {
        match &self.slots[index] {
            Slot::Occupied(entry) => entry,
            Slot::Vacant(_) => std::process::abort(),
        }
    }

    fn allocation_failed(&self) -> ! {
        let (file, start, end) = self.source;
        fatal("Map allocation failed", file, start, end)
    }

    // Return both the matching slot and its predecessor in this hash chain.
    unsafe fn find(&self, hash: u64, key: *const u8) -> Option<(usize, Option<usize>)> {
        let mut cursor = self.heads.get(&hash).copied();
        let mut previous = None;
        while let Some(index) = cursor {
            let entry = self.occupied(index);
            if unsafe { (self.equal)(entry.storage.as_ptr(), key) } != 0 {
                return Some((index, previous));
            }
            previous = cursor;
            cursor = entry.next;
        }
        None
    }

    unsafe fn take_value(&self, slot: *mut u8, out: *mut u8) {
        unsafe {
            copy_nonoverlapping(slot.add(self.value_offset), out, self.value_size);
            if let Some(release) = self.drop_key {
                release(slot);
            }
        }
    }
}

impl Drop for NovaMap {
    fn drop(&mut self) {
        for slot in self.slots.iter().rev() {
            let Slot::Occupied(entry) = slot else {
                continue;
            };
            let ptr = entry.storage.as_ptr();
            // Every occupied slot contains both owners. Removed slots have
            // already transferred the value and released the key.
            unsafe {
                if let Some(release) = self.drop_value {
                    release(ptr.add(self.value_offset));
                }
                if let Some(release) = self.drop_key {
                    release(ptr);
                }
                dealloc(ptr, self.layout);
            }
        }
    }
}

// Nova values on both x64 targets have alignment at most 8. Give even
// zero-sized fields a distinct, aligned address for their Drop callbacks.
fn entry_layout(key: usize, value: usize) -> Option<(Layout, usize)> {
    let field = |size: usize| Layout::from_size_align(size.max(1), 8).ok();
    field(key)?.extend(field(value)?).ok()
}

/// # Safety
/// Sizes must match the specialized payloads. Callbacks must honor their
/// argument types and may not reenter the map. Equal keys must hash alike.
#[no_mangle]
pub unsafe extern "C" fn nova_map_new(
    key_size: u64,
    value_size: u64,
    hash: HashKey,
    equal: EqualKeys,
    drop_key: Option<ElementOperation>,
    drop_value: Option<ElementOperation>,
    file: u32,
    start: u32,
    end: u32,
) -> *mut NovaMap {
    let (key_size, value_size) = (key_size as usize, value_size as usize);
    let (layout, value_offset) = entry_layout(key_size, value_size)
        .unwrap_or_else(|| fatal("Map entry size overflow", file, start, end));
    let ptr = unsafe { alloc(Layout::new::<NovaMap>()) }.cast::<NovaMap>();
    if ptr.is_null() {
        fatal("Map allocation failed", file, start, end);
    }
    unsafe {
        ptr.write(NovaMap {
            references: Cell::new(1),
            layout,
            key_size,
            value_size,
            value_offset,
            hash,
            equal,
            drop_key,
            drop_value,
            source: (file, start, end),
            heads: HashMap::new(),
            slots: Vec::new(),
            free: None,
            length: 0,
        });
    }
    ptr
}

/// # Safety
/// The handle is live. A retained snapshot is read-only, not a new owner.
#[no_mangle]
pub unsafe extern "C" fn nova_map_retain(handle: *mut NovaMap) {
    if let Some(map) = unsafe { handle.as_ref() } {
        map.references.set(
            map.references
                .get()
                .checked_add(1)
                .unwrap_or_else(|| std::process::abort()),
        );
    }
}

/// # Safety
/// Relinquish one live reference or pass null for a moved handle.
#[no_mangle]
pub unsafe extern "C" fn nova_map_release(handle: *mut NovaMap) {
    if let Some(map) = unsafe { handle.as_ref() } {
        if map.references.get() == 1 {
            unsafe { drop(Box::from_raw(handle)) };
        } else {
            map.references.set(map.references.get() - 1);
        }
    }
}

/// # Safety
/// The slot holds an initialized handle or a moved null handle.
#[no_mangle]
pub unsafe extern "C" fn nova_map_element_retain(slot: *mut *mut NovaMap) {
    unsafe { nova_map_retain(slot.read()) };
}

/// # Safety
/// The slot relinquishes one reference or holds a moved null handle.
#[no_mangle]
pub unsafe extern "C" fn nova_map_element_release(slot: *mut *mut NovaMap) {
    unsafe { nova_map_release(slot.read()) };
}

/// # Safety
/// The handle is live for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn nova_map_length(handle: *const NovaMap) -> u64 {
    unsafe { (*handle).length as u64 }
}

/// Advance a zero-based slot cursor, skipping removed entries. The cursor
/// lives in the caller, so nested visits have independent positions.
///
/// # Safety
/// The map must stay live and structurally unchanged throughout iteration.
/// The cursor starts at zero. All three output slots are disjoint, writable
/// and aligned. Returned pointers are read-only borrows of the entry.
#[no_mangle]
pub unsafe extern "C" fn nova_map_next(
    handle: *const NovaMap,
    cursor: *mut u64,
    key: *mut *const u8,
    value: *mut *const u8,
) -> u32 {
    let map = unsafe { &*handle };
    let Ok(start) = usize::try_from(unsafe { cursor.read() }) else {
        return 0;
    };
    for (index, slot) in map.slots.iter().enumerate().skip(start) {
        if let Slot::Occupied(entry) = slot {
            let storage = entry.storage.as_ptr();
            unsafe {
                cursor.write((index + 1) as u64);
                key.write(storage);
                value.write(storage.add(map.value_offset));
            }
            return 1;
        }
    }
    unsafe { cursor.write(map.slots.len() as u64) };
    0
}

/// # Safety
/// The key is borrowed. A non-null result is borrowed until the next
/// structural mutation or release of the owner.
#[no_mangle]
pub unsafe extern "C" fn nova_map_get(handle: *const NovaMap, key: *const u8) -> *const u8 {
    let map = unsafe { &*handle };
    let Some((index, _)) = (unsafe { map.find((map.hash)(key), key) }) else {
        return std::ptr::null();
    };
    unsafe { map.occupied(index).storage.as_ptr().add(map.value_offset) }
}

/// # Safety
/// Exclusive access. Transfer both inputs. The disjoint output receives
/// the previous value only when the result is 1.
#[no_mangle]
pub unsafe extern "C" fn nova_map_insert(
    handle: *mut NovaMap,
    key: *const u8,
    value: *const u8,
    out: *mut u8,
) -> u32 {
    let map = unsafe { &mut *handle };
    let hash = unsafe { (map.hash)(key) };
    let found = unsafe { map.find(hash, key) };
    let storage = if let Some((index, _)) = found {
        let storage = map.occupied(index).storage;
        unsafe { map.take_value(storage.as_ptr(), out) };
        storage
    } else {
        let next = map.heads.get(&hash).copied();
        if (next.is_none() && map.heads.try_reserve(1).is_err())
            || (map.free.is_none() && map.slots.try_reserve(1).is_err())
        {
            map.allocation_failed();
        }
        let storage =
            NonNull::new(unsafe { alloc(map.layout) }).unwrap_or_else(|| map.allocation_failed());
        let slot = Slot::Occupied(Entry { storage, next });
        let index = if let Some(index) = map.free {
            let Slot::Vacant(free) = map.slots[index] else {
                std::process::abort()
            };
            map.free = free;
            map.slots[index] = slot;
            index
        } else {
            map.slots.push(slot);
            map.slots.len() - 1
        };
        map.heads.insert(hash, index);
        map.length += 1;
        storage
    };
    unsafe {
        copy_nonoverlapping(key, storage.as_ptr(), map.key_size);
        copy_nonoverlapping(
            value,
            storage.as_ptr().add(map.value_offset),
            map.value_size,
        );
    }
    u32::from(found.is_some())
}

/// # Safety
/// Exclusive access. The search key stays borrowed. Only a successful
/// removal initializes the disjoint output with the old value.
#[no_mangle]
pub unsafe extern "C" fn nova_map_remove(
    handle: *mut NovaMap,
    key: *const u8,
    out: *mut u8,
) -> u32 {
    let map = unsafe { &mut *handle };
    let hash = unsafe { (map.hash)(key) };
    let Some((index, previous)) = (unsafe { map.find(hash, key) }) else {
        return 0;
    };
    let Slot::Occupied(entry) = std::mem::replace(&mut map.slots[index], Slot::Vacant(map.free))
    else {
        std::process::abort()
    };
    if let Some(previous) = previous {
        let Slot::Occupied(parent) = &mut map.slots[previous] else {
            std::process::abort()
        };
        parent.next = entry.next;
    } else if let Some(next) = entry.next {
        map.heads.insert(hash, next);
    } else {
        map.heads.remove(&hash);
    }
    map.free = Some(index);
    map.length -= 1;
    unsafe {
        map.take_value(entry.storage.as_ptr(), out);
        dealloc(entry.storage.as_ptr(), map.layout);
    }
    1
}
