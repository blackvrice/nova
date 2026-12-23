//! Isolated release benchmark. See STRING_BENCHMARK.md for the invocation.
use super::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Stats {
    alloc: usize,
    realloc: usize,
    requested: usize,
    live: usize,
    peak: usize,
}
thread_local! {static ACTIVE: Cell<Option<Stats>> = const {Cell::new(None)};}
fn record(old: usize, new: usize) {
    let _ = ACTIVE.try_with(|slot| {
        if let Some(mut s) = slot.get() {
            s.alloc += usize::from(old == 0);
            s.realloc += usize::from(old != 0 && new != 0);
            s.requested += new;
            s.live = s.live - old + new;
            s.peak = s.peak.max(s.live);
            slot.set(Some(s));
        }
    });
}
struct Meter;
#[global_allocator]
static ALLOC: Meter = Meter;
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(l) };
        if !ptr.is_null() {
            record(0, l.size());
        }
        ptr
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        record(l.size(), 0);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let ptr = unsafe { System.realloc(p, l, n) };
        if !ptr.is_null() {
            record(l.size(), n);
        }
        ptr
    }
}

fn literal(text: &str) -> NovaString {
    NovaString {
        ptr: text.as_ptr(),
        len: text.len() as u64,
        owner: std::ptr::null_mut(),
    }
}

fn run(
    mode: &str,
    part: &str,
    n: usize,
    expected: &str,
    measure: bool,
) -> (u128, Stats, usize, usize) {
    let mut value = literal("");
    let mut builder = NovaArguments {
        handle: std::ptr::null_mut(),
        length: 0,
        capacity: 0,
    };
    let mut copied = 0;
    let capacity;
    let count = part.chars().count() * n;
    if measure {
        ACTIVE.set(Some(Stats::default()));
    }
    let start = Instant::now();
    // All input literals live through verification. Each operation consumes
    // the previous result or updates the only live builder slot.
    unsafe {
        match mode {
            "concat" => {
                for _ in 0..n {
                    let parts = [value, literal(part)];
                    nova_concat(&mut value, parts.as_ptr(), 2, 0, 0, 0);
                    copied += value.len as usize;
                }
                capacity = (*value.owner).bytes.capacity();
            }
            "builder" | "builder_reserved" | "builder_text" | "builder_reserved_text" => {
                if mode.contains("reserved") {
                    nova_builder_write(&mut builder, 3, std::ptr::null(), count as u64, 0, 0, 0);
                }
                for _ in 0..n {
                    let old = builder.handle;
                    let len = builder.length;
                    nova_builder_write(&mut builder, 0, part.as_ptr(), part.len() as u64, 0, 0, 0);
                    if old != builder.handle {
                        copied += len as usize * 4;
                    }
                }
                capacity = builder.capacity as usize * 4;
                if mode.ends_with("text") {
                    nova_builder_text(&mut value, builder.handle, builder.length, 0, 0, 0);
                }
            }
            _ => unreachable!(),
        }
        let elapsed = start.elapsed().as_nanos();
        let stats = ACTIVE.take().unwrap_or_default();
        if !value.owner.is_null() {
            assert_eq!(bytes(value, 0, 0, 0), expected.as_bytes());
            nova_string_release(value.owner.cast());
        } else {
            let data = std::slice::from_raw_parts(
                nova_array_data(builder.handle).cast::<u32>(),
                builder.length as usize,
            );
            assert!(data.iter().copied().eq(expected.chars().map(u32::from)));
        }
        nova_array_release(builder.handle);
        assert_eq!(LIVE_STRINGS.with(Cell::get), 0);
        (elapsed, stats, copied, capacity)
    }
}

#[test]
#[ignore = "run alone with optimizations and NOVA_STRING_CSV"]
fn string_runtime_benchmark() {
    let mut csv=String::from("mode,input,n,utf8_bytes,median_ns,mad_ns,bytes_per_second,alloc,realloc,requested_bytes,peak_bytes,explicit_copy_bytes,capacity_bytes,cow_detach\n");
    let long = "abcdefgh".repeat(16);
    for (name, part) in [
        ("ascii", "hello"),
        ("ko", "한글"),
        ("emoji", "🙂"),
        ("mixed", "a한🙂"),
        ("short", "x"),
        ("long", long.as_str()),
    ] {
        for n in [10usize, 100, 1000, 10000, 100000, 1000000] {
            if n * part.len() > 16 * 1024 * 1024 {
                continue;
            }
            let expected = part.repeat(n);
            for mode in [
                "concat",
                "builder",
                "builder_reserved",
                "builder_text",
                "builder_reserved_text",
            ] {
                if mode == "concat"
                    && (n as u64) * (n as u64 + 1) * part.len() as u64 / 2 > 64 * 1024 * 1024
                {
                    continue;
                }
                let (_, stats, copied, capacity) = run(mode, part, n, &expected, true);
                let mut samples = [0u128; 5];
                for sample in &mut samples {
                    *sample = run(mode, part, n, &expected, false).0;
                }
                samples.sort_unstable();
                let median = samples[2];
                let mut dev = samples.map(|v| v.abs_diff(median));
                dev.sort_unstable();
                use std::fmt::Write;
                writeln!(
                    csv,
                    "{mode},{name},{n},{},{median},{},{},{},{},{},{},{copied},{capacity},0",
                    expected.len(),
                    dev[2],
                    expected.len() as u128 * 1_000_000_000 / median.max(1),
                    stats.alloc,
                    stats.realloc,
                    stats.requested,
                    stats.peak
                )
                .unwrap();
            }
        }
    }
    std::fs::write(std::env::var_os("NOVA_STRING_CSV").unwrap(), csv).unwrap();
}
