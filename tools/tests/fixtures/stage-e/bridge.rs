//! Native test host. Only this adapter may dispatch this fixture's pure callback
//! to workers. No borrowed context or foreign allocation crosses threads.
#[allow(dead_code)]
#[path = "../../../../crates/nova-runtime/src/lib.rs"]
mod platform;
#[allow(dead_code)]
#[path = "../../../../crates/nova-cli/runtime/stage_a.rs"]
mod runtime;

use platform::atomic::{AtomicU8, Order};
use platform::{Locked, Worker};
use std::sync::Arc;

extern "C" {
    fn nova_stage_a_entry();
}

fn main() {
    runtime::initialize_float_environment();
    unsafe { nova_stage_a_entry() }
}

#[no_mangle]
pub extern "C" fn host_parallel(callback: extern "C" fn(i32) -> i32) -> i32 {
    let total = Arc::new(Locked::new(0));
    let done = Arc::new(std::array::from_fn::<_, 8, _>(|_| AtomicU8::new(0)));
    let mut workers = Vec::new();
    for index in 0..done.len() {
        let total = total.clone();
        let done = done.clone();
        let worker = Worker::spawn(move || {
            runtime::initialize_float_environment();
            let value = callback(index as i32 + 1);
            total.with_lock(|sum| *sum += value).unwrap();
            done[index].store(1, Order::Release).unwrap();
        });
        match worker {
            Ok(worker) => workers.push(worker),
            Err(_) => break,
        }
    }
    let mut ok = workers.len() == done.len();
    for worker in workers {
        ok &= worker.join().is_ok();
    }
    if !ok || done.iter().any(|slot| slot.load(Order::Acquire) != Ok(1)) {
        return -1;
    }
    total.try_with_lock(|sum| *sum).unwrap().unwrap_or(-2)
}
