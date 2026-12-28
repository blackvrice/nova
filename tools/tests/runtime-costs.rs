//! Host-side instrumentation for generated Nova objects only.
//! Build and check output with tools/tests/runtime-costs.mjs.
#[allow(dead_code)]
#[path = "../../crates/nova-cli/runtime/stage_a.rs"]
mod runtime;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counter;
#[global_allocator]
static ALLOCATOR: Counter = Counter;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: All pointers, layouts and sizes are forwarded unchanged to System.
// The counters themselves do not allocate or unwind.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        REALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

extern "C" {
    fn nova_stage_a_entry();
}

fn counts() -> (usize, usize) {
    (ALLOCS.load(Relaxed), REALLOCS.load(Relaxed))
}

fn main() {
    let before = counts();
    let start = Instant::now();
    runtime::initialize_float_environment();
    let init_ns = start.elapsed().as_nanos();
    let initialized = counts();
    let entry = counts();
    // SAFETY: The paired Nova object defines the zero-argument entry bridge.
    unsafe { nova_stage_a_entry() };
    let done = counts();
    eprintln!(
        "{init_ns} {} {} {} {}",
        initialized.0 - before.0,
        initialized.1 - before.1,
        done.0 - entry.0,
        done.1 - entry.1
    );
}
