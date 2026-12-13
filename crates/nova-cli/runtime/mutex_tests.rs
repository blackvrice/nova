use super::*;
use std::sync::atomic::AtomicPtr;
use std::sync::{Arc, Barrier};

#[repr(align(64))]
struct Payload {
    value: u64,
    drops: Arc<AtomicUsize>,
}

impl Drop for Payload {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::Relaxed);
    }
}

unsafe extern "C" fn drop_payload(data: *mut u8) {
    unsafe { data.cast::<Payload>().drop_in_place() };
}

#[test]
fn guard_pins_its_mutex_and_releases_the_payload_on_final_drop() {
    let drops = Arc::new(AtomicUsize::new(0));
    let payload = std::mem::ManuallyDrop::new(Payload {
        value: 42,
        drops: drops.clone(),
    });
    unsafe {
        let handle = nova_mutex_new(
            std::ptr::from_ref(&*payload).cast(),
            std::mem::size_of::<Payload>() as u64,
            std::mem::align_of::<Payload>() as u64,
            Some(drop_payload),
            0,
            0,
            0,
        );
        let guard = nova_mutex_lock(handle, 0, 0, 0);
        assert!(!guard.is_null());
        nova_shared_release(handle);
        assert_eq!(drops.load(Ordering::Relaxed), 0);
        let data = nova_mutex_guard_data(guard).cast::<Payload>();
        assert_eq!(data.align_offset(64), 0);
        assert_eq!((*data).value, 42);
        nova_shared_release(guard);
    }
    assert_eq!(drops.load(Ordering::Relaxed), 1);
}

#[test]
fn recursive_lock_returns_an_error_and_guard_drop_allows_relocking() {
    unsafe {
        let handle = nova_mutex_new(std::ptr::null(), 0, 1, None, 0, 0, 0);
        let first = nova_mutex_lock(handle, 0, 0, 0);
        assert!(!first.is_null());
        assert!(nova_mutex_lock(handle, 0, 0, 0).is_null());
        nova_shared_release(first);
        let second = nova_mutex_lock(handle, 0, 0, 0);
        assert!(!second.is_null());
        assert!(!nova_mutex_guard_data(second).is_null());
        nova_shared_release(second);
        nova_shared_release(handle);
    }
}

#[test]
fn waiting_workers_observe_exclusive_updates() {
    const WORKERS: usize = 4;
    const UPDATES: usize = 256;
    let value = 0usize;
    let mutex = AtomicPtr::new(unsafe {
        nova_mutex_new(
            std::ptr::from_ref(&value).cast(),
            std::mem::size_of::<usize>() as u64,
            std::mem::align_of::<usize>() as u64,
            None,
            0,
            0,
            0,
        )
    });
    let rendezvous = Barrier::new(WORKERS + 1);
    let original = mutex.load(Ordering::Relaxed);
    let initial = unsafe { nova_mutex_lock(original, 0, 0, 0) };
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                let handle = mutex.load(Ordering::Relaxed);
                rendezvous.wait();
                for _ in 0..UPDATES {
                    unsafe {
                        let guard = nova_mutex_lock(handle, 0, 0, 0);
                        assert!(!guard.is_null());
                        *nova_mutex_guard_data(guard).cast::<usize>() += 1;
                        nova_shared_release(guard);
                    }
                }
            });
        }
        rendezvous.wait();
        unsafe { nova_shared_release(initial) };
    });
    unsafe {
        let guard = nova_mutex_lock(original, 0, 0, 0);
        assert_eq!(
            *nova_mutex_guard_data(guard).cast::<usize>(),
            WORKERS * UPDATES
        );
        nova_shared_release(guard);
        nova_shared_release(original);
    }
}
