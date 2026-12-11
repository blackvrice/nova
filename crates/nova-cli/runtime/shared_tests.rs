use super::*;
use std::mem::{align_of, size_of};
use std::sync::{atomic::AtomicPtr, Barrier};

#[repr(C, align(64))]
struct Payload<'a> {
    drops: &'a AtomicUsize,
    value: usize,
}

unsafe extern "C" fn drop_payload(data: *mut u8) {
    let payload = unsafe { &*data.cast::<Payload<'_>>() };
    payload.drops.fetch_add(1, Ordering::SeqCst);
}

// Each test keeps its counters alive until every strong reference is released.
fn new_payload(drops: &AtomicUsize, value: usize) -> *mut u8 {
    let payload = Payload { drops, value };
    unsafe {
        nova_shared_new(
            std::ptr::addr_of!(payload).cast(),
            size_of::<Payload>() as u64,
            align_of::<Payload>() as u64,
            Some(drop_payload),
            2,
            3,
            7,
        )
    }
}

#[test]
fn strong_zero_drops_once_and_last_weak_frees_storage() {
    let drops = AtomicUsize::new(0);
    let freed = FREED_CONTROLS.get();
    unsafe {
        let first = new_payload(&drops, 42);
        let data = nova_shared_data(first);
        assert_eq!(data.align_offset(64), 0);
        let second = nova_shared_clone(first);
        let weak = nova_shared_downgrade(first);
        let other = nova_weak_clone(weak);
        nova_shared_release(first);
        let upgraded = nova_weak_upgrade(weak);
        assert_eq!(upgraded, second);
        nova_shared_release(second);
        assert_eq!(drops.load(Ordering::SeqCst), 0);
        assert_eq!((*nova_shared_data(upgraded).cast::<Payload>()).value, 42);
        nova_shared_release(upgraded);
        assert_eq!(drops.load(Ordering::SeqCst), 1);
        assert!(nova_weak_upgrade(weak).is_null());
        let expired = nova_weak_clone(other);
        nova_weak_release(other);
        nova_weak_release(weak);
        assert!(nova_weak_upgrade(expired).is_null());
        assert_eq!(FREED_CONTROLS.get(), freed);
        nova_weak_release(expired);
    }
    assert_eq!(FREED_CONTROLS.get(), freed + 1);
}

#[test]
fn implicit_weak_pins_the_block_during_reentrant_drop() {
    unsafe extern "C" fn drop_self(data: *mut u8) {
        let slot = unsafe { &*data.cast::<AtomicPtr<u8>>() };
        let weak = slot.load(Ordering::Relaxed);
        let upgrade = unsafe { nova_weak_upgrade(weak) };
        if !upgrade.is_null() {
            std::process::abort();
        }
        unsafe { nova_weak_release(weak) };
        // A destructor may release the final external weak and still use its storage.
        slot.store(std::ptr::null_mut(), Ordering::Relaxed);
    }

    let freed = FREED_CONTROLS.get();
    let initial = AtomicPtr::<u8>::new(std::ptr::null_mut());
    unsafe {
        let handle = nova_shared_new(
            std::ptr::addr_of!(initial).cast(),
            size_of::<AtomicPtr<u8>>() as u64,
            align_of::<AtomicPtr<u8>>() as u64,
            Some(drop_self),
            0,
            0,
            0,
        );
        let slot = &*nova_shared_data(handle).cast::<AtomicPtr<u8>>();
        slot.store(nova_shared_downgrade(handle), Ordering::Relaxed);
        nova_shared_release(handle);
    }
    assert_eq!(FREED_CONTROLS.get(), freed + 1);
}

#[test]
fn weak_upgrade_races_the_last_strong_without_resurrection() {
    const COUNT: usize = 512;
    let drops = AtomicUsize::new(0);
    let freed = FREED_CONTROLS.get();
    // Each slot holds one strong for the worker and one weak for the main thread.
    let slots = (0..COUNT)
        .map(|value| {
            let strong = new_payload(&drops, value);
            AtomicPtr::new(unsafe { nova_shared_downgrade(strong) })
        })
        .collect::<Vec<_>>();
    let rendezvous = Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for slot in &slots {
                rendezvous.wait();
                unsafe { nova_shared_release(slot.load(Ordering::Relaxed)) };
            }
        });
        for (value, slot) in slots.iter().enumerate() {
            rendezvous.wait();
            unsafe {
                let strong = nova_weak_upgrade(slot.load(Ordering::Relaxed));
                if !strong.is_null() {
                    assert_eq!((*nova_shared_data(strong).cast::<Payload>()).value, value);
                    nova_shared_release(strong);
                }
            }
        }
    });
    assert_eq!(drops.load(Ordering::SeqCst), COUNT);
    assert_eq!(FREED_CONTROLS.get(), freed);
    for slot in slots {
        let weak = slot.into_inner();
        unsafe {
            assert!(nova_weak_upgrade(weak).is_null());
            nova_weak_release(weak);
        }
    }
    assert_eq!(FREED_CONTROLS.get(), freed + COUNT);
}

#[test]
fn concurrent_strong_and_weak_releases_drop_and_free_once() {
    let drops = AtomicUsize::new(0);
    let handle = AtomicPtr::new(new_payload(&drops, 1));
    const WORKERS: usize = 8;
    let rendezvous = Barrier::new(WORKERS + 1);
    let freed = FREED_CONTROLS.get();
    let worker_frees = std::thread::scope(|scope| {
        let rendezvous = &rendezvous;
        let handle = &handle;
        let workers = (0..WORKERS)
            .map(|index| {
                scope.spawn(move || {
                    let before = FREED_CONTROLS.get();
                    unsafe {
                        let strong = nova_shared_clone(handle.load(Ordering::Relaxed));
                        let weak = nova_shared_downgrade(strong);
                        rendezvous.wait();
                        if index % 2 == 0 {
                            nova_shared_release(strong);
                            nova_weak_release(weak);
                        } else {
                            nova_weak_release(weak);
                            nova_shared_release(strong);
                        }
                    }
                    FREED_CONTROLS.get() - before
                })
            })
            .collect::<Vec<_>>();
        rendezvous.wait();
        unsafe { nova_shared_release(handle.load(Ordering::Relaxed)) };
        workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .sum::<usize>()
    });
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    assert_eq!(worker_frees + FREED_CONTROLS.get() - freed, 1);
}

#[test]
fn zero_size_and_moved_handles_are_safe_to_release() {
    let freed = FREED_CONTROLS.get();
    unsafe {
        let handle = nova_shared_new(std::ptr::null(), 0, 32, None, 0, 0, 0);
        assert_eq!(nova_shared_data(handle).align_offset(32), 0);
        nova_shared_release(handle);
        nova_shared_release(std::ptr::null_mut());
        nova_weak_release(std::ptr::null_mut());
    }
    assert_eq!(FREED_CONTROLS.get(), freed + 1);
}

#[test]
fn overflow_aborts_before_increment_with_source_location() {
    const CASE: &str = "NOVA_RUNTIME_TEST_SHARED_OVERFLOW";
    if let Ok(operation) = std::env::var(CASE) {
        let drops = AtomicUsize::new(0);
        unsafe {
            let strong = new_payload(&drops, 0);
            let weak = nova_shared_downgrade(strong);
            let block = &*strong.cast::<SharedControl>();
            block.strong.store(isize::MAX as usize, Ordering::Relaxed);
            block.weak.store(isize::MAX as usize, Ordering::Relaxed);
            match operation.as_str() {
                "clone" => nova_shared_clone(strong),
                "downgrade" => nova_shared_downgrade(strong),
                "upgrade" => nova_weak_upgrade(weak),
                "weak-clone" => nova_weak_clone(weak),
                _ => unreachable!(),
            };
        }
        panic!("overflow was not detected");
    }
    for operation in ["clone", "downgrade", "upgrade", "weak-clone"] {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env(CASE, operation)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{operation}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("Shared reference count overflow at file#2:3..7"),
            "{operation}: {stderr}"
        );
    }
}
