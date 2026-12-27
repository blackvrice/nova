//! Repeated tuple and FixedArray analysis. CSV columns are input, trial,
//! elapsed microseconds, allocation/reallocation calls and requested bytes.
//! Run with cargo run --release -p nova-typecheck --example shape_cost.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};
struct Counter;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static GLOBAL: Counter = Counter;
// SAFETY: all requests are forwarded unchanged to System. Counters never allocate.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) }
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size, Relaxed);
        unsafe { System.realloc(p, layout, size) }
    }
}
fn main() {
    for kind in ["fixed", "tuple"] {
        let ty = if kind == "fixed" {
            "FixedArray<int,512>".to_owned()
        } else {
            format!("({})", ["int"; 16].join(","))
        };
        let get = if kind == "fixed" { "a[0]" } else { "a.0" };
        let mut source = String::from("// nova: 0.2\n");
        for i in 0..3000 {
            source.push_str(&format!("func f{i}(a:{ty})->int{{return {get}}}\n"));
        }
        let mut sources = nova_source::SourceDatabase::default();
        let file = sources.add("probe.nova", source).unwrap();
        let lexed = nova_lexer::lex_v02(&sources, file).unwrap();
        let parsed =
            nova_parser::parse_v02(&sources, file, &nova_lexer::normalize_ends(&lexed.tokens))
                .unwrap();
        assert!(!lexed.has_errors() && !parsed.has_errors());
        let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
        for trial in 0..6 {
            let input = hir.clone();
            CALLS.store(0, Relaxed);
            BYTES.store(0, Relaxed);
            let start = Instant::now();
            let analysis = nova_typecheck::analyze(input).unwrap();
            let us = start.elapsed().as_micros();
            let calls = CALLS.load(Relaxed);
            let bytes = BYTES.load(Relaxed);
            assert!(!analysis.view().checked.has_errors());
            assert_eq!(analysis.view().checked.tuple_ids.len(), 1);
            if trial > 0 {
                println!("{kind},{trial},{us},{calls},{bytes}");
            }
        }
    }
}
