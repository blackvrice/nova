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
            "concat" | "plus" => {
                for _ in 0..n {
                    let parts = [value, literal(part)];
                    nova_concat(&mut value, parts.as_ptr(), 2, 0, 0, 0);
                    copied += value.len as usize;
                }
                capacity = (*value.owner).bytes.capacity();
            }
            "append" | "plus_assign" | "reserved_append" | "growth_15" | "growth_20" | "clone"
            | "detach" | "insert" | "remove" | "reuse" => {
                let null = std::ptr::null();
                let edit = |slot: &mut NovaString, op: u32, x: u64| {
                    let status = nova_string_edit(
                        slot,
                        op,
                        part.as_ptr(),
                        x,
                        part.as_ptr(),
                        part.len() as u64,
                        0,
                        0,
                        0,
                    );
                    assert_eq!(status, 0);
                };
                if mode == "reserved_append" {
                    edit(&mut value, 6, expected.len() as u64);
                }
                if matches!(mode, "clone" | "detach" | "remove") {
                    let seed = if mode == "remove" { expected } else { part };
                    nova_string_edit(
                        &mut value,
                        0,
                        seed.as_ptr(),
                        seed.len() as u64,
                        null,
                        0,
                        0,
                        0,
                        0,
                    );
                    copied += seed.len();
                }
                let scalars = part.chars().count();
                for i in 0..n {
                    match mode {
                        "clone" | "detach" => {
                            let mut copy = std::hint::black_box(value);
                            nova_string_retain(copy.owner.cast());
                            if mode == "detach" {
                                edit(&mut copy, 0, part.len() as u64);
                                assert_ne!(copy.owner, value.owner);
                                assert_eq!(copy.len, 2 * value.len);
                                copied += part.len() * 2;
                            }
                            nova_string_release(std::hint::black_box(copy.owner.cast()));
                        }
                        "reuse" => {
                            edit(&mut value, 4, 0);
                            edit(&mut value, 0, part.len() as u64);
                            copied += part.len();
                        }
                        "insert" => {
                            edit(&mut value, 2, ((i / 2) * scalars) as u64);
                            copied += (i - i / 2 + 1) * part.len();
                        }
                        "remove" => {
                            let at = (n - i) / 2;
                            let status = nova_string_edit(
                                &mut value,
                                3,
                                null,
                                (at * scalars) as u64,
                                null,
                                scalars as u64,
                                0,
                                0,
                                0,
                            );
                            assert_eq!(status, 0);
                            copied += (n - i - at - 1) * part.len();
                        }
                        _ => {
                            if matches!(mode, "growth_15" | "growth_20") {
                                let cap = nova_string_capacity(value.owner.cast(), value.len);
                                let need = value.len + part.len() as u64;
                                if cap < need {
                                    let next = need.max(8).max(if mode == "growth_15" {
                                        cap + cap / 2
                                    } else {
                                        cap * 2
                                    });
                                    let extra = next - value.len;
                                    edit(&mut value, 6, extra);
                                }
                            }
                            edit(&mut value, 0, part.len() as u64);
                            copied += part.len();
                        }
                    }
                }
                capacity = nova_string_capacity(value.owner.cast(), value.len) as usize;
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
            let wanted = match mode {
                "clone" | "detach" | "reuse" => part,
                "remove" => "",
                _ => expected,
            };
            assert_eq!(bytes(value, 0, 0, 0), wanted.as_bytes());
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
                "plus",
                "append",
                "plus_assign",
                "reserved_append",
                "growth_15",
                "growth_20",
                "clone",
                "detach",
                "insert",
                "remove",
                "reuse",
                "builder",
                "builder_reserved",
                "builder_text",
                "builder_reserved_text",
            ] {
                if matches!(mode, "concat" | "plus" | "insert" | "remove")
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
                    "{mode},{name},{n},{},{median},{},{},{},{},{},{},{copied},{capacity},{}",
                    expected.len(),
                    dev[2],
                    expected.len() as u128 * 1_000_000_000 / median.max(1),
                    stats.alloc,
                    stats.realloc,
                    stats.requested,
                    stats.peak,
                    if mode == "detach" { n } else { 0 }
                )
                .unwrap();
            }
        }
    }
    std::fs::write(std::env::var_os("NOVA_STRING_CSV").unwrap(), csv).unwrap();
}

#[test]
fn string_edit_cow_lifetimes() {
    let null = std::ptr::null();
    let mut s = literal("한🙂");
    unsafe {
        let original = s;
        assert_eq!(nova_string_edit(&mut s, 6, null, 64, null, 0, 0, 0, 0), 0);
        assert_ne!(s.ptr, original.ptr);
        let ptr = s.ptr;
        let len = s.len;
        assert_eq!(nova_string_edit(&mut s, 0, ptr, len, null, 0, 0, 0, 0), 0);
        assert_eq!(s.ptr, ptr);
        assert_eq!(bytes(s, 0, 0, 0), "한🙂한🙂".as_bytes());
        let shared = s;
        nova_string_retain(shared.owner.cast());
        assert_eq!(
            nova_string_edit(&mut s, 2, null, 1, shared.ptr, shared.len, 0, 0, 0),
            0
        );
        assert_ne!(s.owner, shared.owner);
        assert_eq!(bytes(shared, 0, 0, 0), "한🙂한🙂".as_bytes());
        assert_eq!(bytes(s, 0, 0, 0), "한한🙂한🙂🙂한🙂".as_bytes());
        nova_string_release(s.owner.cast());
        s = shared;
        let before = s.ptr;
        assert_eq!(nova_string_edit(&mut s, 4, null, 0, null, 0, 0, 0, 0), 0);
        assert_eq!(s.ptr, before);
        assert_eq!(s.len, 0);
        assert_eq!(
            nova_string_edit(&mut s, 1, null, '🙂' as u64, null, 0, 0, 0, 0),
            0
        );
        assert_eq!(s.ptr, before);
        assert_eq!(bytes(s, 0, 0, 0), "🙂".as_bytes());
        assert_eq!(nova_string_edit(&mut s, 7, null, 0, null, 0, 0, 0, 0), 0);
        assert_eq!(nova_string_capacity(s.owner.cast(), s.len), 4);
        nova_string_release(s.owner.cast());
    }
    assert_eq!(LIVE_STRINGS.with(Cell::get), 0);
}
#[test]
fn string_edit_scalar_boundaries_and_failures() {
    let null = std::ptr::null();
    for input in ["", "x", "가日中🙂e\u{301}\0"] {
        let chars: Vec<char> = input.chars().collect();
        for start in 0..=chars.len() + 1 {
            for count in 0..=chars.len() + 1 {
                let mut s = literal(input);
                let valid = start + count <= chars.len();
                let mut expected = chars.clone();
                if valid {
                    expected.drain(start..start + count);
                }
                unsafe {
                    assert_eq!(
                        nova_string_edit(
                            &mut s,
                            3,
                            null,
                            start as u64,
                            null,
                            count as u64,
                            0,
                            0,
                            0
                        ) == 0,
                        valid
                    );
                    assert_eq!(
                        bytes(s, 0, 0, 0),
                        expected.iter().collect::<String>().as_bytes()
                    );
                    nova_string_release(s.owner.cast());
                }
            }
        }
    }
    let mut s = literal("abc");
    unsafe {
        for (op, x, y) in [
            (1, 0xd800, 0),
            (2, u64::MAX, 0),
            (3, 1, u64::MAX),
            (5, u64::MAX, 0),
            (6, u64::MAX, 0),
        ] {
            assert_eq!(nova_string_edit(&mut s, op, null, x, null, y, 0, 0, 0), 1);
            assert_eq!(bytes(s, 0, 0, 0), b"abc");
        }
    }
    assert_eq!(LIVE_STRINGS.with(Cell::get), 0);
}
