//! Standalone child process. The production runtime never installs this allocator.
#[allow(dead_code)]
#[path = "../../runtime/stage_a.rs"]
mod runtime;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

#[no_mangle]
pub extern "C" fn nova_stage_a_entry() {}

struct FailOnce;
#[global_allocator]
static ALLOCATOR: FailOnce = FailOnce;
static COUNTDOWN: AtomicUsize = AtomicUsize::new(0);

fn should_fail() -> bool {
    let mut remaining = COUNTDOWN.load(Ordering::Relaxed);
    while remaining > 0 {
        match COUNTDOWN.compare_exchange_weak(
            remaining,
            remaining - 1,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(previous) => return previous == 1,
            Err(current) => remaining = current,
        }
    }
    false
}

// No allocation, locking, logging or unwinding inside the allocator.
unsafe impl GlobalAlloc for FailOnce {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if should_fail() {
            std::ptr::null_mut()
        } else {
            unsafe { System.alloc(layout) }
        }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if should_fail() {
            std::ptr::null_mut()
        } else {
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

struct Sentinel;
impl Drop for Sentinel {
    fn drop(&mut self) {
        eprintln!("unexpected cleanup");
    }
}

unsafe extern "C" fn unexpected_callback(_: *mut u8) {
    eprintln!("unexpected element callback");
    std::process::exit(85);
}

struct RecursiveFailure;
impl std::fmt::Display for RecursiveFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("recursive report")?;
        runtime::nova_panic(2, 99, 100, 101)
    }
}

// Measure only formatting and concatenation. The allocator is private to this
// single-threaded child, and no output or assertions run while it is armed.
fn interpolation_allocations(padded: bool) -> usize {
    use runtime::*;
    let mut scratch = [[0u8; 64]; 2];
    let mut parts = [std::mem::MaybeUninit::<NovaString>::uninit(); 2];
    let mut result = std::mem::MaybeUninit::<NovaString>::uninit();
    COUNTDOWN.store(usize::MAX, Ordering::Relaxed);
    for (i, value) in [-123, 456].into_iter().enumerate() {
        unsafe {
            if padded {
                nova_format_padded(
                    parts[i].as_mut_ptr(),
                    scratch[i].as_mut_ptr(),
                    value as u64,
                    1,
                    1,
                );
            } else {
                nova_format_int(parts[i].as_mut_ptr(), value, 0, 0, 0);
            }
        }
    }
    // Each formatter initialized its slot. Scratch stays live until concat returns.
    unsafe { nova_concat(result.as_mut_ptr(), parts.as_ptr().cast(), 2, 0, 0, 0) };
    let count = usize::MAX - COUNTDOWN.swap(0, Ordering::Relaxed);
    unsafe { nova_string_element_release(result.as_mut_ptr().cast()) };
    count
}

fn main() {
    use runtime::*;
    let case = std::env::args_os().nth(1).unwrap().into_string().unwrap();
    if case == "interpolation-allocations" {
        let plain = interpolation_allocations(false);
        let padded = interpolation_allocations(true);
        println!("{plain} {padded}");
        return;
    }
    let _sentinel = Sentinel;
    let mut out = std::mem::MaybeUninit::<NovaString>::uninit();
    let fail_next = || COUNTDOWN.store(1, Ordering::Relaxed);
    unsafe {
        match case.as_str() {
            "array" => {
                fail_next();
                std::hint::black_box(nova_array_new(3, 8, 7, 11, 19));
            }
            "grow" | "detach" => {
                let original =
                    nova_array_new_owned(1, 8, unexpected_callback, unexpected_callback, 0, 0, 0);
                nova_array_data(original).cast::<u64>().write(42);
                nova_array_set_initialized(original, 1);
                let capacity = if case == "detach" {
                    nova_array_retain(original);
                    1
                } else {
                    2
                };
                fail_next();
                std::hint::black_box(nova_array_prepare_write(
                    original, 1, 1, capacity, 8, None, None, 7, 11, 19,
                ));
            }
            "concat-oom" => {
                let mut part = std::mem::MaybeUninit::<NovaString>::uninit();
                nova_format_int(part.as_mut_ptr(), 42, 7, 11, 19);
                fail_next();
                nova_concat(out.as_mut_ptr(), part.as_ptr(), 1, 7, 11, 19);
            }
            "join-overflow" => {
                // Check arithmetic without fabricating a huge array or dereferencing it.
                std::hint::black_box(string_output_size(isize::MAX as usize, 1, 1, 7, 11, 19));
            }
            "format-oom" => {
                fail_next();
                nova_string_format(
                    out.as_mut_ptr(),
                    b"{{}}".as_ptr(),
                    4,
                    std::ptr::null_mut(),
                    0,
                    7,
                    11,
                    19,
                );
            }
            "join-oom" => {
                let handle = nova_array_new(2, std::mem::size_of::<NovaString>() as u64, 7, 11, 19);
                // Two empty strings combine to the non-empty separator.
                nova_array_data(handle)
                    .cast::<NovaString>()
                    .write_bytes(0, 2);
                fail_next();
                nova_string_join(out.as_mut_ptr(), b",".as_ptr(), 1, handle, 2, 7, 11, 19);
            }
            "builder-overflow" => {
                let mut builder: NovaArguments = std::mem::zeroed();
                nova_builder_write(&mut builder, 3, std::ptr::null(), u64::MAX, 7, 11, 19);
            }
            "pad-overflow" | "pad-oom" => {
                let width = if case == "pad-oom" {
                    fail_next();
                    7
                } else {
                    u64::MAX
                };
                nova_string_pad(
                    out.as_mut_ptr(),
                    b"x".as_ptr(),
                    1,
                    width,
                    0x1f642,
                    1,
                    7,
                    11,
                    19,
                );
            }
            "repeat-overflow" | "repeat-limit" | "repeat-oom" => {
                let count = match case.as_str() {
                    "repeat-overflow" => u64::MAX,
                    "repeat-limit" => 1 << 62,
                    _ => {
                        fail_next();
                        3
                    }
                };
                nova_string_repeat(out.as_mut_ptr(), b"ab".as_ptr(), 2, count, 7, 11, 19);
            }
            "replace-oom" => {
                fail_next();
                nova_string_replace(
                    out.as_mut_ptr(),
                    b"ab".as_ptr(),
                    2,
                    b"a".as_ptr(),
                    1,
                    b"x".as_ptr(),
                    1,
                    0,
                    7,
                    11,
                    19,
                );
            }
            "overflow" => {
                std::hint::black_box(nova_array_new(1 << 61, 16, 7, 11, 19));
            }
            "class" => {
                fail_next();
                std::hint::black_box(nova_class_new(8, 8, unexpected_callback, 7, 11, 19));
            }
            "class-non-power-alignment" | "class-over-alignment" => {
                let alignment = if case == "class-over-alignment" {
                    16
                } else {
                    3
                };
                fail_next();
                std::hint::black_box(nova_class_new(8, alignment, unexpected_callback, 7, 11, 19));
            }
            "shared" => {
                let value = 42u64;
                fail_next();
                std::hint::black_box(nova_shared_new(
                    (&value as *const u64).cast(),
                    8,
                    8,
                    Some(unexpected_callback),
                    7,
                    11,
                    19,
                ));
            }
            "shared-zero-alignment" | "shared-non-power-alignment" => {
                let alignment = if case == "shared-zero-alignment" {
                    0
                } else {
                    3
                };
                let value = 42u64;
                fail_next();
                std::hint::black_box(nova_shared_new(
                    (&value as *const u64).cast(),
                    8,
                    alignment,
                    Some(unexpected_callback),
                    7,
                    11,
                    19,
                ));
            }
            "mutex-layout" | "mutex-payload" | "mutex-control" => {
                let alignment = if case == "mutex-layout" { 3 } else { 8 };
                let value = 42u64;
                COUNTDOWN.store(
                    if case == "mutex-control" { 2 } else { 1 },
                    Ordering::Relaxed,
                );
                std::hint::black_box(nova_mutex_new(
                    std::ptr::from_ref(&value).cast(),
                    8,
                    alignment,
                    Some(unexpected_callback),
                    7,
                    11,
                    19,
                ));
            }
            "string" | "owner" => {
                COUNTDOWN.store(if case == "owner" { 2 } else { 1 }, Ordering::Relaxed);
                nova_format_int(out.as_mut_ptr(), -123, 7, 11, 19);
                std::hint::black_box(out.assume_init());
            }
            "float" => {
                fail_next();
                nova_format_f64(out.as_mut_ptr(), 1.25f64.to_bits(), 7, 11, 19);
                std::hint::black_box(out.assume_init());
            }
            "invalid-argument" => {
                let mut result = std::mem::MaybeUninit::<NovaArguments>::uninit();
                nova_process_args(result.as_mut_ptr(), 7, 11, 19);
            }
            "recursive" => fatal(RecursiveFailure, 7, 11, 19),
            "bounds" => nova_panic(5, 7, 11, 19),
            _ => std::process::exit(86),
        }
    }
    eprintln!("continued after fault");
}
