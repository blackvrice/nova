use super::atomic::{Exchange::*, Order::*, *};
use super::{Locked, Worker};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

#[test]
fn orders_are_checked_before_mutation_for_every_integer_width() {
    let orders = [Relaxed, Acquire, Release, AcqRel, SeqCst];
    // The row selects success order and the column selects failure order.
    let valid = [
        [true, false, false, false, false],
        [true, true, false, false, false],
        [true, false, false, false, false],
        [true, true, false, false, false],
        [true, true, false, false, true],
    ];
    macro_rules! check {
        ($atomic:ty, $number:ty) => {{
            let min = <$number>::MIN;
            let max = <$number>::MAX;
            for (i, &order) in orders.iter().enumerate() {
                let cell = <$atomic>::new(max);
                assert_eq!(cell.load(order).is_ok(), matches!(i, 0 | 1 | 4));
                let stored = matches!(i, 0 | 2 | 4);
                assert_eq!(cell.store(min, order).is_ok(), stored);
                assert_eq!(cell.load(Relaxed).unwrap(), if stored { min } else { max });
                for (j, &failure) in orders.iter().enumerate() {
                    let cell = <$atomic>::new(min);
                    let result = cell.compare_exchange(min, max, order, failure);
                    if valid[i][j] {
                        assert_eq!(result, Ok(Exchanged(min)));
                        assert_eq!(
                            cell.compare_exchange(min, min, order, failure),
                            Ok(Mismatch(max))
                        );
                        assert_eq!(cell.load(Relaxed), Ok(max));
                    } else {
                        assert_eq!(
                            result,
                            Err(InvalidOrder::CompareExchange {
                                success: order,
                                failure
                            })
                        );
                        assert_eq!(cell.load(Relaxed), Ok(min));
                    }
                }
            }
        }};
    }
    check!(AtomicI8, i8);
    check!(AtomicU8, u8);
    check!(AtomicI16, i16);
    check!(AtomicU16, u16);
    check!(AtomicI32, i32);
    check!(AtomicU32, u32);
    check!(AtomicI64, i64);
    check!(AtomicU64, u64);
}

#[test]
fn early_error_releases_the_guard_and_contended_try_does_not_run() {
    fn update(value: &mut u32) -> Result<(), u32> {
        *value = 21;
        if *value > 20 {
            return Err(*value);
        }
        Ok(())
    }
    let state = Arc::new(Locked::new(0));
    let other = state.clone();
    let (ready, locked) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let timeout = Duration::from_secs(5);
    let worker = Worker::spawn(move || {
        let result = other.with_lock(|value| {
            ready.send(()).unwrap();
            wait.recv_timeout(timeout).unwrap();
            update(value)
        });
        assert_eq!(result, Ok(Err(21)));
    })
    .unwrap();
    locked.recv_timeout(timeout).unwrap();
    assert_eq!(
        state.try_with_lock(|_| panic!("lock was held")),
        Ok(None::<()>)
    );
    release.send(()).unwrap();
    worker.join().unwrap();
    assert_eq!(state.try_with_lock(|value| *value * 2), Ok(Some(42)));
}

#[test]
fn a_moved_owner_is_dropped_by_the_worker_before_join_returns() {
    struct Owner(mpsc::Sender<std::thread::ThreadId>);
    impl Drop for Owner {
        fn drop(&mut self) {
            self.0.send(std::thread::current().id()).unwrap();
        }
    }
    let (sender, receiver) = mpsc::channel();
    let owner = Owner(sender);
    let caller = std::thread::current().id();
    let worker = Worker::spawn(move || drop(owner)).unwrap();
    worker.join().unwrap();
    assert_ne!(receiver.try_recv().unwrap(), caller);
    assert_eq!(receiver.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn release_acquire_publishes_before_join_and_transfers_a_single_owner() {
    let values = Arc::new((AtomicU64::new(0), AtomicU8::new(0)));
    let writer = values.clone();
    let owner = Box::new(42);
    let weak = Arc::downgrade(&values);
    let worker = Worker::spawn(move || {
        writer.0.store(*owner, Relaxed).unwrap();
        writer.1.store(1, Release).unwrap();
    })
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while values.1.load(Acquire).unwrap() == 0 {
        assert!(Instant::now() < deadline, "publication timed out");
        std::thread::yield_now();
    }
    assert_eq!(values.0.load(Relaxed), Ok(42));
    worker.join().unwrap();
    drop(values);
    assert!(weak.upgrade().is_none());
}

#[test]
fn relaxed_compare_exchange_handles_concurrent_updates() {
    let counter = Arc::new(AtomicU32::new(0));
    let mut workers = Vec::new();
    for _ in 0..8 {
        let counter = counter.clone();
        workers.push(
            Worker::spawn(move || {
                for _ in 0..2048 {
                    let mut current = counter.load(Relaxed).unwrap();
                    loop {
                        match counter
                            .compare_exchange(current, current + 1, Relaxed, Relaxed)
                            .unwrap()
                        {
                            Exchanged(_) => break,
                            Mismatch(actual) => current = actual,
                        }
                    }
                }
            })
            .unwrap(),
        );
    }
    for worker in workers {
        worker.join().unwrap();
    }
    assert_eq!(counter.load(Relaxed), Ok(16384));
}
