//! P03 private runtime, compiled with panic=abort and linked to the emitted object.
//! C symbols are internal compiler/runtime boundaries, not the public Nova FFI ABI.
use std::io::{self, Write};
use std::sync::atomic::{fence, AtomicUsize, Ordering};

// FloatMath in nova-types defines the operation numbers. Pass raw bits
// across the private integer ABI and calculate at the original precision.
#[no_mangle]
pub extern "C" fn nova_float_math(op: u32, width: u32, left: u64, right: u64) -> u64 {
    macro_rules! evaluate {
        ($float:ty,$bits:ty) => {{
            let x = <$float>::from_bits(left as $bits);
            let y = <$float>::from_bits(right as $bits);
            let result = match op {
                0 => x.sqrt(),
                1 => x.cbrt(),
                2 => x.powf(y),
                3 => x.exp(),
                4 => x.exp2(),
                5 => x.ln(),
                6 => x.log2(),
                7 => x.log10(),
                8 => x % y,
                9 => x.hypot(y),
                10 => x.sin(),
                11 => x.cos(),
                12 => x.tan(),
                13 => x.asin(),
                14 => x.acos(),
                15 => x.atan(),
                16 => x.atan2(y),
                17 => x.sinh(),
                18 => x.cosh(),
                19 => x.tanh(),
                20 => x.to_radians(),
                21 => x.to_degrees(),
                _ => return 0,
            };
            result.to_bits() as u64
        }};
    }
    match width {
        32 => evaluate!(f32, u32),
        64 => evaluate!(f64, u64),
        _ => 0,
    }
}

// The ABI tags are emitted by collection_order_tag in nova-codegen-llvm.
// A null needle requests in-place sorting. Search only borrows the input.
unsafe fn order_slice<T>(
    data: *mut u8,
    len: usize,
    needle: *const u8,
    compare: fn(&T, &T) -> std::cmp::Ordering,
) -> u64 {
    if needle.is_null() {
        let values = unsafe { std::slice::from_raw_parts_mut(data.cast::<T>(), len) };
        values.sort_unstable_by(compare);
        return u64::MAX;
    }
    let key = unsafe { &*needle.cast::<T>() };
    let values = unsafe { std::slice::from_raw_parts(data.cast::<T>(), len) };
    let first = values.partition_point(|v| compare(v, key).is_lt());
    if values.get(first).is_some_and(|v| compare(v, key).is_eq()) {
        first as u64
    } else {
        u64::MAX
    }
}

fn ordered_float<T: PartialOrd>(a: &T, b: &T) -> std::cmp::Ordering {
    // All NaNs sort after numbers. Signed zeros compare equal.
    a.partial_cmp(b)
        .unwrap_or_else(|| a.partial_cmp(a).is_none().cmp(&b.partial_cmp(b).is_none()))
}

/// # Safety
/// For nonempty inputs data contains len aligned, initialized elements of
/// the indicated kind. Sorting requires exclusive access. A non-null needle
/// points to one live value of the same type. String buffers remain live.
#[no_mangle]
pub unsafe extern "C" fn nova_collection_order(
    data: *mut u8,
    len: u64,
    kind: u32,
    needle: *const u8,
) -> u64 {
    if len == 0 {
        return u64::MAX;
    }
    let len = len as usize;
    unsafe {
        match kind {
            0 => order_slice::<u8>(data, len, needle, |a, b| (a & 1).cmp(&(b & 1))),
            1 => order_slice::<i8>(data, len, needle, Ord::cmp),
            2 => order_slice::<i16>(data, len, needle, Ord::cmp),
            3 => order_slice::<i32>(data, len, needle, Ord::cmp),
            4 => order_slice::<i64>(data, len, needle, Ord::cmp),
            5 => order_slice::<u8>(data, len, needle, Ord::cmp),
            6 => order_slice::<u16>(data, len, needle, Ord::cmp),
            7 => order_slice::<u32>(data, len, needle, Ord::cmp),
            8 => order_slice::<u64>(data, len, needle, Ord::cmp),
            9 if needle.is_null() || !(*needle.cast::<f32>()).is_nan() => {
                order_slice::<f32>(data, len, needle, ordered_float)
            }
            10 if needle.is_null() || !(*needle.cast::<f64>()).is_nan() => {
                order_slice::<f64>(data, len, needle, ordered_float)
            }
            11 => order_slice::<NovaString>(data, len, needle, |a, b| {
                bytes(*a, 0, 0, 0).cmp(bytes(*b, 0, 0, 0))
            }),
            _ => u64::MAX,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NovaString {
    ptr: *const u8,
    len: u64,
    owner: *mut StringAllocation,
}

struct StringAllocation {
    references: std::cell::Cell<usize>,
    bytes: Vec<u8>,
}

#[cfg(test)]
thread_local! {
    static LIVE_STRINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
// A second fault must not reenter formatting, allocate, or wait for stderr.
static REPORTING_FATAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cold]
pub(crate) fn fatal(reason: impl std::fmt::Display, file: u32, start: u32, end: u32) -> ! {
    if REPORTING_FATAL.swap(true, Ordering::Relaxed) {
        std::process::abort();
    }
    let _ = writeln!(
        io::stderr().lock(),
        "Nova panic: {reason} at file#{file}:{start}..{end}"
    );
    std::process::abort()
}

thread_local! {
    static USER_DROP_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[no_mangle]
pub extern "C" fn nova_drop_enter(file: u32, start: u32, end: u32) {
    USER_DROP_DEPTH.with(|depth| {
        if depth.get() >= 64 {
            fatal("user drop recursion limit exceeded", file, start, end);
        }
        depth.set(depth.get() + 1);
    });
}

#[no_mangle]
pub extern "C" fn nova_drop_exit() {
    USER_DROP_DEPTH.with(|depth| depth.set(depth.get() - 1));
}

#[no_mangle]
pub extern "C" fn nova_panic(reason: i32, file: u32, start: u32, end: u32) -> ! {
    fatal(
        match reason {
            1 => "Int32 overflow",
            2 => "division or remainder by zero",
            3 => "integer overflow",
            4 => "numeric cast out of range",
            5 => "Array index out of bounds",
            6 => "Array capacity overflow",
            7 => "Span slice out of bounds",
            8 => "Span split out of bounds",
            9 => "shift count outside integer width",
            10 => "invalid exponent",
            11 => "expected Some, found None",
            12 => "expected Success, found Error",
            13 => "expected Error, found Success",
            14 => "assertion failed",
            _ => "runtime invariant failure",
        },
        file,
        start,
        end,
    )
}

struct ArrayAllocation {
    references: std::cell::Cell<usize>,
    layout: std::alloc::Layout,
    data_offset: usize,
    source: (u32, u32, u32),
    owned: Option<OwnedElements>,
}

type ElementOperation = unsafe extern "C" fn(*mut u8);

// A class has one language-level owner. Compiler-generated read snapshots can
// keep its address valid until the end of evaluation, on the same thread.
// The object follows the header, so the handle points directly at field storage.
#[repr(C, align(8))]
struct ClassHeader {
    references: std::cell::Cell<usize>,
    layout: std::alloc::Layout,
    finalize: ElementOperation,
    source: (u32, u32, u32),
}

#[cfg(test)]
thread_local! {
    static LIVE_CLASSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// # Safety
/// The caller must initialize the returned storage before any read or release.
/// The finalizer destroys the fields in place and may not unwind or escape self.
#[no_mangle]
pub unsafe extern "C" fn nova_class_new(
    size: u64,
    alignment: u64,
    finalize: ElementOperation,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    use std::alloc::Layout;
    let header = Layout::new::<ClassHeader>();
    let layout = usize::try_from(size)
        .ok()
        .zip(usize::try_from(alignment).ok())
        .filter(|&(_, align)| align <= header.align())
        .and_then(|(size, align)| Layout::from_size_align(size.max(1), align).ok())
        .and_then(|object| header.extend(object).ok());
    let Some((layout, offset)) = layout else {
        fatal("invalid class allocation layout", file, start, end)
    };
    debug_assert_eq!(offset, header.size());
    let base = unsafe { std::alloc::alloc(layout) };
    if base.is_null() {
        fatal("class allocation failed", file, start, end);
    }
    unsafe {
        base.cast::<ClassHeader>().write(ClassHeader {
            references: std::cell::Cell::new(1),
            layout,
            finalize,
            source: (file, start, end),
        });
    }
    #[cfg(test)]
    LIVE_CLASSES.set(LIVE_CLASSES.get() + 1);
    unsafe { base.add(offset) }
}

/// # Safety
/// The handle is null or references a live class object on this thread.
#[no_mangle]
pub unsafe extern "C" fn nova_class_retain(handle: *mut u8) {
    if handle.is_null() {
        return;
    }
    let header = unsafe { &*handle.cast::<ClassHeader>().sub(1) };
    let Some(next) = header.references.get().checked_add(1) else {
        let (file, start, end) = header.source;
        fatal("class snapshot count overflow", file, start, end);
    };
    header.references.set(next);
}

/// # Safety
/// A non-null handle transfers one live owner or temporary read reference.
#[no_mangle]
pub unsafe extern "C" fn nova_class_release(handle: *mut u8) {
    if handle.is_null() {
        return;
    }
    let base = unsafe { handle.cast::<ClassHeader>().sub(1) };
    let header = unsafe { &*base };
    let count = header.references.get();
    if count > 1 {
        header.references.set(count - 1);
        return;
    }
    // Keep the final reference across reads of self during the destructor.
    let (file, start, end) = header.source;
    nova_drop_enter(file, start, end);
    unsafe { (header.finalize)(handle) };
    nova_drop_exit();
    if header.references.get() != 1 {
        fatal("class reference escaped finalization", file, start, end);
    }
    let layout = header.layout;
    unsafe { std::alloc::dealloc(base.cast(), layout) };
    #[cfg(test)]
    LIVE_CLASSES.set(LIVE_CLASSES.get() - 1);
}

#[cfg(test)]
#[path = "class_tests.rs"]
mod class_tests;

// One implicit weak reference keeps the control block allocated until the
// final strong release has finished running user code. Strong zero is terminal.
// Publication of handles and synchronization of payload data are the caller's
// responsibility. The counters synchronize lifetime only.
struct SharedControl {
    strong: AtomicUsize,
    weak: AtomicUsize,
    layout: std::alloc::Layout,
    offset: usize,
    drop_payload: Option<ElementOperation>,
    source: (u32, u32, u32),
}

#[cfg(test)]
thread_local! {
    static FREED_CONTROLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// # Safety
/// The source contains one initialized, movable payload of the specified layout.
/// On success ownership passes to the returned handle. The caller must not drop
/// the old bytes. The callback must destroy that type in place without unwinding.
#[no_mangle]
pub unsafe extern "C" fn nova_shared_new(
    payload: *const u8,
    size: u64,
    alignment: u64,
    drop_payload: Option<ElementOperation>,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    use std::alloc::Layout;
    let layout = usize::try_from(size)
        .ok()
        .zip(usize::try_from(alignment).ok())
        .and_then(|(size, align)| Layout::from_size_align(size, align).ok())
        .and_then(|data| Layout::new::<SharedControl>().extend(data).ok());
    let Some((layout, offset)) = layout else {
        fatal("invalid Shared allocation layout", file, start, end);
    };
    let pointer = unsafe { std::alloc::alloc(layout) };
    if pointer.is_null() {
        fatal("Shared allocation failed", file, start, end);
    }
    unsafe {
        pointer.cast::<SharedControl>().write(SharedControl {
            strong: AtomicUsize::new(1),
            weak: AtomicUsize::new(1),
            layout,
            offset,
            drop_payload,
            source: (file, start, end),
        });
        if size != 0 {
            std::ptr::copy_nonoverlapping(payload, pointer.add(offset), size as usize);
        }
    }
    pointer
}

/// # Safety
/// The caller must hold a strong reference for the entire duration of the read.
#[no_mangle]
pub unsafe extern "C" fn nova_shared_data(handle: *mut u8) -> *const u8 {
    let block = unsafe { &*handle.cast::<SharedControl>() };
    unsafe { handle.add(block.offset) }
}

fn atomic_order(tag: u32) -> Option<Ordering> {
    match tag {
        0 => Some(Ordering::Relaxed),
        1 => Some(Ordering::Acquire),
        2 => Some(Ordering::Release),
        3 => Some(Ordering::AcqRel),
        4 => Some(Ordering::SeqCst),
        _ => None,
    }
}

// The compiler's opaque Atomic value owns a Shared allocation whose aligned
// u64 payload is initialized before publication and accessed only atomically.
unsafe fn atomic_payload<'a>(handle: *mut u8) -> &'a std::sync::atomic::AtomicU64 {
    let pointer = unsafe { nova_shared_data(handle) }.cast_mut().cast::<u64>();
    unsafe { std::sync::atomic::AtomicU64::from_ptr(pointer) }
}

/// # Safety
/// `handle` is a live Atomic storage allocation and `out` is writable.
#[no_mangle]
pub unsafe extern "C" fn nova_atomic_load(handle: *mut u8, order: u32, out: *mut u64) -> u32 {
    let Some(order @ (Ordering::Relaxed | Ordering::Acquire | Ordering::SeqCst)) =
        atomic_order(order)
    else {
        return 1;
    };
    let value = unsafe { atomic_payload(handle) }.load(order);
    unsafe { out.write(value) };
    0
}

/// # Safety
/// `handle` is a live Atomic storage allocation.
#[no_mangle]
pub unsafe extern "C" fn nova_atomic_store(handle: *mut u8, value: u64, order: u32) -> u32 {
    let Some(order @ (Ordering::Relaxed | Ordering::Release | Ordering::SeqCst)) =
        atomic_order(order)
    else {
        return 1;
    };
    unsafe { atomic_payload(handle) }.store(value, order);
    0
}

/// # Safety
/// `handle` is a live Atomic storage allocation and `out` is writable. The
/// caller reads `out` only on exchange or mismatch (status 0 or 1).
#[no_mangle]
pub unsafe extern "C" fn nova_atomic_exchange(
    handle: *mut u8,
    expected: u64,
    desired: u64,
    success: u32,
    failure: u32,
    out: *mut u64,
) -> u32 {
    use Ordering::*;
    let (Some(success), Some(failure)) = (atomic_order(success), atomic_order(failure)) else {
        return 2;
    };
    if !matches!(
        (success, failure),
        (Relaxed | Release, Relaxed)
            | (Acquire | AcqRel, Relaxed | Acquire)
            | (SeqCst, Relaxed | Acquire | SeqCst)
    ) {
        return 2;
    }
    let (old, status) = match unsafe { atomic_payload(handle) }
        .compare_exchange(expected, desired, success, failure)
    {
        Ok(old) => (old, 0),
        Err(actual) => (actual, 1),
    };
    unsafe { out.write(old) };
    status
}

fn increment_live(block: &SharedControl, counter: &AtomicUsize, order: Ordering) -> bool {
    let mut current = counter.load(Ordering::Relaxed);
    loop {
        if current == 0 {
            return false;
        }
        if current >= isize::MAX as usize {
            let (file, start, end) = block.source;
            fatal("Shared reference count overflow", file, start, end);
        }
        match counter.compare_exchange_weak(current, current + 1, order, Ordering::Relaxed) {
            Ok(_) => return true,
            Err(observed) => current = observed,
        }
    }
}

/// # Safety
/// The caller holds a live strong reference. The result owns a separate reference.
#[no_mangle]
pub unsafe extern "C" fn nova_shared_clone(handle: *mut u8) -> *mut u8 {
    let block = unsafe { &*handle.cast::<SharedControl>() };
    if !increment_live(block, &block.strong, Ordering::Relaxed) {
        std::process::abort();
    }
    handle
}

/// # Safety
/// The caller holds a live strong reference. The result owns a weak reference.
#[no_mangle]
pub unsafe extern "C" fn nova_shared_downgrade(handle: *mut u8) -> *mut u8 {
    // The strong handle pins the implicit weak reference.
    unsafe { nova_weak_clone(handle) }
}

/// # Safety
/// The caller pins the allocation through a live strong or weak reference.
#[no_mangle]
pub unsafe extern "C" fn nova_weak_clone(handle: *mut u8) -> *mut u8 {
    let block = unsafe { &*handle.cast::<SharedControl>() };
    if !increment_live(block, &block.weak, Ordering::Relaxed) {
        std::process::abort();
    }
    handle
}

/// # Safety
/// The caller holds a weak reference until this returns. Null means the payload
/// has expired. A successful CAS gives the caller a new owning strong reference.
#[no_mangle]
pub unsafe extern "C" fn nova_weak_upgrade(handle: *mut u8) -> *mut u8 {
    let block = unsafe { &*handle.cast::<SharedControl>() };
    if increment_live(block, &block.strong, Ordering::Acquire) {
        handle
    } else {
        std::ptr::null_mut()
    }
}

/// # Safety
/// A non-null handle transfers exactly one live strong reference.
#[no_mangle]
pub unsafe extern "C" fn nova_shared_release(handle: *mut u8) {
    if handle.is_null() {
        return;
    }
    let block = unsafe { &*handle.cast::<SharedControl>() };
    if block.strong.fetch_sub(1, Ordering::Release) == 1 {
        fence(Ordering::Acquire);
        if let Some(drop_payload) = block.drop_payload {
            unsafe { drop_payload(handle.add(block.offset)) }
        }
        unsafe { nova_weak_release(handle) }
    }
}

/// # Safety
/// A non-null handle transfers exactly one live weak reference.
#[no_mangle]
pub unsafe extern "C" fn nova_weak_release(handle: *mut u8) {
    if handle.is_null() {
        return;
    }
    let block = unsafe { &*handle.cast::<SharedControl>() };
    if block.weak.fetch_sub(1, Ordering::Release) == 1 {
        fence(Ordering::Acquire);
        let layout = block.layout;
        unsafe { std::alloc::dealloc(handle, layout) }
        #[cfg(test)]
        FREED_CONTROLS.with(|count| count.set(count.get() + 1));
    }
}

// Aggregate and array callbacks receive the address of a slot. A moved slot
// contains null, including when only part of a variant payload was moved.
/// # Safety
/// The slot contains a live shared handle or null.
#[no_mangle]
pub unsafe extern "C" fn nova_shared_element_retain(slot: *mut u8) {
    let handle = unsafe { *slot.cast::<*mut u8>() };
    if !handle.is_null() {
        unsafe { nova_shared_clone(handle) };
    }
}

/// # Safety
/// A non-null slot value transfers one shared reference.
#[no_mangle]
pub unsafe extern "C" fn nova_shared_element_release(slot: *mut u8) {
    unsafe { nova_shared_release(*slot.cast::<*mut u8>()) };
}

/// # Safety
/// The slot contains a live weak handle or null.
#[no_mangle]
pub unsafe extern "C" fn nova_weak_element_retain(slot: *mut u8) {
    let handle = unsafe { *slot.cast::<*mut u8>() };
    if !handle.is_null() {
        unsafe { nova_weak_clone(handle) };
    }
}

/// # Safety
/// A non-null slot value transfers one weak reference.
#[no_mangle]
pub unsafe extern "C" fn nova_weak_element_release(slot: *mut u8) {
    unsafe { nova_weak_release(*slot.cast::<*mut u8>()) };
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod shared_tests;

struct WorkerTask {
    entry: ElementOperation,
    environment: *mut u8,
}

// The generated caller owns this allocation exclusively and certifies that all
// captures and their cleanup can move between threads. The task never borrows it.
unsafe impl Send for WorkerTask {}

impl WorkerTask {
    fn run(self) {
        let data = if self.environment.is_null() {
            std::ptr::null_mut()
        } else {
            unsafe { nova_shared_data(self.environment).cast_mut() }
        };
        unsafe { (self.entry)(data) };
    }
}

impl Drop for WorkerTask {
    fn drop(&mut self) {
        unsafe { nova_shared_release(self.environment) };
    }
}

type JoinSlot = Option<std::thread::JoinHandle<()>>;

unsafe extern "C" fn drop_join_slot(data: *mut u8) {
    unsafe { data.cast::<JoinSlot>().drop_in_place() };
}

fn start_worker(
    task: WorkerTask,
    spawn: impl FnOnce(WorkerTask) -> std::io::Result<std::thread::JoinHandle<()>>,
    file: u32,
    start: u32,
    end: u32,
) -> Result<*mut u8, i32> {
    let handle = spawn(task).map_err(|error| error.raw_os_error().unwrap_or(0))?;
    let slot = std::mem::ManuallyDrop::new(Some(handle));
    Ok(unsafe {
        nova_shared_new(
            std::ptr::from_ref(&*slot).cast(),
            std::mem::size_of::<JoinSlot>() as u64,
            std::mem::align_of::<JoinSlot>() as u64,
            Some(drop_join_slot),
            file,
            start,
            end,
        )
    })
}

/// # Safety
/// The caller transfers one exclusively owned environment, or null for an
/// empty environment. The entry may mutate or consume its sendable captures.
/// On failure only, error must accept an aligned i32 write.
#[no_mangle]
pub unsafe extern "C" fn nova_thread_spawn(
    entry: ElementOperation,
    environment: *mut u8,
    error: *mut i32,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    let task = WorkerTask { entry, environment };
    match start_worker(
        task,
        |task| std::thread::Builder::new().spawn(move || task.run()),
        file,
        start,
        end,
    ) {
        Ok(handle) => handle,
        Err(code) => {
            unsafe { error.write(code) };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// The caller transfers the unique live handle returned by nova_thread_spawn.
#[no_mangle]
pub unsafe extern "C" fn nova_thread_join(handle: *mut u8) -> u32 {
    let slot = unsafe { &mut *nova_shared_data(handle).cast_mut().cast::<JoinSlot>() };
    let worker = slot.take().expect("live thread handle");
    unsafe { nova_shared_release(handle) };
    if worker.thread().id() == std::thread::current().id() {
        return 1;
    }
    u32::from(worker.join().is_err())
}

#[cfg(test)]
#[path = "thread_tests.rs"]
mod thread_tests;

struct MutexStorage {
    owner: std::sync::Mutex<Option<std::thread::ThreadId>>,
    available: std::sync::Condvar,
    payload: *mut u8,
    layout: std::alloc::Layout,
    drop_payload: Option<ElementOperation>,
}

unsafe extern "C" fn drop_mutex_storage(data: *mut u8) {
    let state = unsafe { &*data.cast::<MutexStorage>() };
    if let Some(drop_payload) = state.drop_payload {
        unsafe { drop_payload(state.payload) };
    }
    unsafe {
        std::alloc::dealloc(state.payload, state.layout);
        data.cast::<MutexStorage>().drop_in_place();
    }
}

struct LockedMutex {
    handle: *mut u8,
    source: (u32, u32, u32),
}

unsafe extern "C" fn drop_locked_mutex(data: *mut u8) {
    let guard = unsafe { &*data.cast::<LockedMutex>() };
    let state = unsafe { &*nova_shared_data(guard.handle).cast::<MutexStorage>() };
    {
        let mut owner = state
            .owner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *owner != Some(std::thread::current().id()) {
            let (file, start, end) = guard.source;
            fatal("Mutex guard released by the wrong thread", file, start, end);
        }
        *owner = None;
    }
    state.available.notify_one();
    unsafe { nova_shared_release(guard.handle) };
}

/// # Safety
/// The caller transfers the initialized value's ownership. Its layout and
/// cleanup agree with the supplied size, alignment, and callback.
#[no_mangle]
pub unsafe extern "C" fn nova_mutex_new(
    data: *const u8,
    size: u64,
    alignment: u64,
    drop_payload: Option<ElementOperation>,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    let layout = usize::try_from(size)
        .ok()
        .zip(usize::try_from(alignment).ok())
        .and_then(|(size, alignment)| {
            std::alloc::Layout::from_size_align(size.max(1), alignment).ok()
        });
    let Some(layout) = layout else {
        fatal("invalid Mutex allocation layout", file, start, end);
    };
    let payload = unsafe { std::alloc::alloc(layout) };
    if payload.is_null() {
        fatal("Mutex allocation failed", file, start, end);
    }
    if size != 0 {
        unsafe { std::ptr::copy_nonoverlapping(data, payload, size as usize) };
    }
    let state = std::mem::ManuallyDrop::new(MutexStorage {
        owner: std::sync::Mutex::new(None),
        available: std::sync::Condvar::new(),
        payload,
        layout,
        drop_payload,
    });
    unsafe {
        nova_shared_new(
            std::ptr::from_ref(&*state).cast(),
            std::mem::size_of::<MutexStorage>() as u64,
            std::mem::align_of::<MutexStorage>() as u64,
            Some(drop_mutex_storage),
            file,
            start,
            end,
        )
    }
}

/// # Safety
/// The caller holds a live Mutex handle for this call. A non-null result
/// transfers a guard that must be used and dropped on this thread.
#[no_mangle]
pub unsafe extern "C" fn nova_mutex_lock(
    handle: *mut u8,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    let state = unsafe { &*nova_shared_data(handle).cast::<MutexStorage>() };
    let current = std::thread::current().id();
    {
        let owner = state
            .owner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *owner == Some(current) {
            return std::ptr::null_mut();
        }
        let mut owner = state
            .available
            .wait_while(owner, |slot| slot.is_some())
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *owner = Some(current);
    }
    let guard = LockedMutex {
        handle: unsafe { nova_shared_clone(handle) },
        source: (file, start, end),
    };
    unsafe {
        nova_shared_new(
            std::ptr::from_ref(&guard).cast(),
            std::mem::size_of::<LockedMutex>() as u64,
            std::mem::align_of::<LockedMutex>() as u64,
            Some(drop_locked_mutex),
            file,
            start,
            end,
        )
    }
}

/// # Safety
/// guard is live and belongs to this thread. Read and change access must
/// obey the payload's lifetime and borrowing rules until guard is dropped.
#[no_mangle]
pub unsafe extern "C" fn nova_mutex_guard_data(guard: *mut u8) -> *mut u8 {
    let guard = unsafe { &*nova_shared_data(guard).cast::<LockedMutex>() };
    let state = unsafe { &*nova_shared_data(guard.handle).cast::<MutexStorage>() };
    state.payload
}

#[cfg(test)]
#[path = "mutex_tests.rs"]
mod mutex_tests;

struct OwnedElements {
    initialized: usize,
    stride: usize,
    retain: ElementOperation,
    release: ElementOperation,
}

#[no_mangle]
pub extern "C" fn nova_array_new(
    count: u64,
    stride: u64,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    allocate_array(count, stride, None, file, start, end)
}

/// Safety: initialized slots have aligned owning Array handles at offset zero.
/// The caller publishes the initialized prefix before transferring the allocation.
#[no_mangle]
pub unsafe extern "C" fn nova_array_new_nested(
    count: u64,
    stride: u64,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    allocate_array(
        count,
        stride,
        Some((nova_array_element_retain, nova_array_element_release)),
        file,
        start,
        end,
    )
}

/// Safety: both callbacks operate on initialized elements with the given stride.
#[no_mangle]
pub unsafe extern "C" fn nova_array_new_owned(
    count: u64,
    stride: u64,
    retain: ElementOperation,
    release: ElementOperation,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    allocate_array(count, stride, Some((retain, release)), file, start, end)
}

#[repr(C)]
pub struct NovaArguments {
    handle: *mut u8,
    length: u64,
    capacity: u64,
}

// The caller owns a valid mutable builder and has checked the new scalar count.
unsafe fn builder_prepare(
    builder: &mut NovaArguments,
    required: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    let capacity = if required <= builder.capacity {
        builder.capacity
    } else {
        required.max(
            builder
                .capacity
                .saturating_mul(2)
                .clamp(8, isize::MAX as u64 / 4),
        )
    };
    builder.handle = unsafe {
        nova_array_prepare_write(
            builder.handle,
            builder.length,
            builder.capacity,
            capacity,
            4,
            None,
            None,
            file,
            start,
            end,
        )
    };
    builder.capacity = capacity;
}

/// Return zero for an invalid range without changing the builder.
///
/// # Safety
/// The slot holds a live builder and insertion text is readable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_builder_edit(
    slot: *mut NovaArguments,
    insert: u32,
    index: u64,
    ptr: *const u8,
    size: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let builder = unsafe { &mut *slot };
    if index > builder.length {
        return 0;
    }
    let tail = builder.length - index;
    let (text, added, removed) = if insert != 0 {
        let text = unsafe { string_input(ptr, size, file, start, end) };
        (text, text.chars().count() as u64, 0)
    } else if size <= tail {
        ("", 0, size)
    } else {
        return 0;
    };
    if added == 0 && removed == 0 {
        return 1;
    }
    let required = (builder.length - removed)
        .checked_add(added)
        .filter(|&n| n <= isize::MAX as u64 / 4)
        .unwrap_or_else(|| fatal("StringBuilder capacity overflow", file, start, end));
    // Removing a suffix only changes this owner's length, even for shared buffers.
    if tail != removed || added != 0 {
        unsafe {
            builder_prepare(builder, required, file, start, end);
            let at = nova_array_data(builder.handle)
                .cast::<u32>()
                .add(index as usize);
            std::ptr::copy(
                at.add(removed as usize),
                at.add(added as usize),
                (tail - removed) as usize,
            );
            for (i, ch) in text.chars().enumerate() {
                at.add(i).write(ch as u32);
            }
        }
    }
    builder.length = required;
    1
}

/// Grow or detach a scalar buffer. The caller passes a mutable builder slot.
///
/// # Safety
/// The slot must contain a live builder and text input must be readable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_builder_write(
    slot: *mut NovaArguments,
    op: u32,
    ptr: *const u8,
    size: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    let builder = unsafe { &mut *slot };
    let text = if op <= 1 {
        unsafe { string_input(ptr, size, file, start, end) }
    } else {
        ""
    };
    let extra = match op {
        0 | 1 => text.chars().count() as u64 + u64::from(op == 1),
        2 => 1,
        3 => size,
        _ => fatal("Invalid builder operation", file, start, end),
    };
    let required = builder
        .length
        .checked_add(extra)
        .filter(|&n| n <= isize::MAX as u64 / 4)
        .unwrap_or_else(|| fatal("StringBuilder capacity overflow", file, start, end));
    if extra == 0 || (op == 3 && required <= builder.capacity) {
        return;
    }
    unsafe { builder_prepare(builder, required, file, start, end) };
    if op == 3 {
        return;
    }
    let data = unsafe {
        nova_array_data(builder.handle)
            .cast::<u32>()
            .add(builder.length as usize)
    };
    for (i, ch) in text.chars().enumerate() {
        unsafe { data.add(i).write(ch as u32) };
    }
    if op == 1 {
        unsafe { data.add(extra as usize - 1).write(10) };
    } else if op == 2 {
        unsafe { data.write(size as u32) };
    }
    builder.length = required;
}

/// # Safety
/// The handle must contain length initialized scalars and out must be writable.
#[no_mangle]
pub unsafe extern "C" fn nova_builder_text(
    out: *mut NovaString,
    handle: *mut u8,
    length: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    let data = unsafe { nova_array_data(handle).cast::<u32>() };
    let chars = (0..length as usize).map(|i| {
        char::from_u32(unsafe { data.add(i).read() })
            .unwrap_or_else(|| fatal("invalid char scalar", file, start, end))
    });
    let size = chars.clone().map(char::len_utf8).sum();
    let mut result = allocate(size, file, start, end);
    for ch in chars {
        result.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
    }
    unsafe { out.write(own_string(result, file, start, end)) };
}

fn arguments(
    args: impl ExactSizeIterator<Item = std::ffi::OsString>,
    file: u32,
    start: u32,
    end: u32,
) -> NovaArguments {
    let count = args.len() as u64;
    let strings = args.map(|arg| {
        let value = arg
            .into_string()
            .unwrap_or_else(|_| fatal("Program argument is not valid Unicode", file, start, end));
        own_string(value.into_bytes(), file, start, end)
    });
    string_array(strings, count, file, start, end)
}

fn string_array(
    strings: impl Iterator<Item = NovaString>,
    count: u64,
    file: u32,
    start: u32,
    end: u32,
) -> NovaArguments {
    let handle = allocate_array(
        count,
        std::mem::size_of::<NovaString>() as u64,
        Some((nova_string_element_retain, nova_string_element_release)),
        file,
        start,
        end,
    );
    // The length is checked independently of the iterator's size hint.
    let data = unsafe { nova_array_data(handle).cast::<NovaString>() };
    let mut length = 0;
    for string in strings {
        if length >= count {
            fatal("Invalid argument count", file, start, end);
        }
        unsafe { data.add(length as usize).write(string) };
        length += 1;
    }
    if length != 0 {
        unsafe { nova_array_set_initialized(handle, length) };
    }
    NovaArguments {
        handle,
        length,
        capacity: count,
    }
}

/// Safety: out is an aligned, uninitialized Nova Array<string> destination.
#[no_mangle]
pub unsafe extern "C" fn nova_process_args(
    out: *mut NovaArguments,
    file: u32,
    start: u32,
    end: u32,
) {
    let array = arguments(std::env::args_os().skip(1), file, start, end);
    unsafe { out.write(array) };
}

fn array_layout(
    count: u64,
    stride: u64,
    file: u32,
    start: u32,
    end: u32,
) -> (std::alloc::Layout, usize) {
    if count > isize::MAX as u64 {
        fatal("Array allocation size overflow", file, start, end);
    }
    let layout = count
        .checked_mul(stride)
        .and_then(|size| usize::try_from(size.max(1)).ok())
        .and_then(|size| std::alloc::Layout::from_size_align(size, 8).ok())
        .and_then(|data| {
            std::alloc::Layout::new::<ArrayAllocation>()
                .extend(data)
                .ok()
        });
    let Some((layout, data_offset)) = layout else {
        fatal("Array allocation size overflow", file, start, end);
    };
    (layout, data_offset)
}

fn allocate_array(
    count: u64,
    stride: u64,
    operations: Option<(ElementOperation, ElementOperation)>,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    if count == 0 {
        return std::ptr::null_mut();
    }
    let (layout, data_offset) = array_layout(count, stride, file, start, end);
    // Nova 0.1 element layouts on both LLVM targets have alignment at most 8.
    let pointer = unsafe { std::alloc::alloc(layout) };
    if pointer.is_null() {
        fatal("Array allocation failed", file, start, end);
    }
    unsafe {
        pointer.cast::<ArrayAllocation>().write(ArrayAllocation {
            references: std::cell::Cell::new(1),
            layout,
            data_offset,
            source: (file, start, end),
            owned: operations.map(|(retain, release)| OwnedElements {
                initialized: 0,
                stride: stride as usize,
                retain,
                release,
            }),
        });
    }
    pointer
}

/// Safety: a non-null handle has a live array owner.
#[no_mangle]
pub unsafe extern "C" fn nova_array_data(handle: *mut u8) -> *mut u8 {
    if handle.is_null() {
        return handle;
    }
    let allocation = unsafe { &*handle.cast::<ArrayAllocation>() };
    unsafe { handle.add(allocation.data_offset) }
}

/// Safety: a non-null handle has at least one live owner.
#[no_mangle]
pub unsafe extern "C" fn nova_array_retain(handle: *mut u8) {
    if !handle.is_null() {
        let allocation = unsafe { &*handle.cast::<ArrayAllocation>() };
        let Some(references) = allocation.references.get().checked_add(1) else {
            std::process::abort();
        };
        allocation.references.set(references);
    }
}

/// Safety: a non-null handle represents a live reference that the caller gives up.
#[no_mangle]
pub unsafe extern "C" fn nova_array_release(handle: *mut u8) {
    if !handle.is_null() {
        let allocation = unsafe { &*handle.cast::<ArrayAllocation>() };
        let references = allocation.references.get();
        if references == 1 {
            let layout = allocation.layout;
            if let Some(owned) = &allocation.owned {
                let data = unsafe { nova_array_data(handle) };
                for index in (0..owned.initialized).rev() {
                    unsafe { (owned.release)(data.add(index * owned.stride)) };
                }
            }
            unsafe { std::alloc::dealloc(handle, layout) };
        } else {
            allocation.references.set(references - 1);
        }
    }
}

/// Safety: the slot holds an initialized Array with an owning handle at offset zero.
#[no_mangle]
pub unsafe extern "C" fn nova_array_element_retain(slot: *mut u8) {
    unsafe { nova_array_retain(slot.cast::<*mut u8>().read()) };
}

/// Safety: the slot holds an initialized Array and relinquishes its handle.
#[no_mangle]
pub unsafe extern "C" fn nova_array_element_release(slot: *mut u8) {
    unsafe { nova_array_release(slot.cast::<*mut u8>().read()) };
}

/// Safety: the caller relinquishes the unique logical owner of the initialized prefix.
/// `finalize` runs and clears logical Drop without freeing the slot's retained storage.
#[no_mangle]
pub unsafe extern "C" fn nova_array_finalize(handle: *mut u8, finalize: ElementOperation) {
    if handle.is_null() {
        return;
    }
    let allocation = unsafe { &*handle.cast::<ArrayAllocation>() };
    let owned = allocation
        .owned
        .as_ref()
        .unwrap_or_else(|| std::process::abort());
    if owned.initialized == 0 {
        return;
    }
    let (file, start, end) = allocation.source;
    nova_drop_enter(file, start, end);
    let data = unsafe { nova_array_data(handle) };
    for index in (0..owned.initialized).rev() {
        unsafe { finalize(data.add(index * owned.stride)) };
    }
    nova_drop_exit();
}

struct ArrayWrite {
    handle: *mut u8,
    length: u64,
    capacity: u64,
    new_capacity: u64,
    stride: u64,
    operations: Option<(ElementOperation, ElementOperation)>,
    borrow_old: Option<ElementOperation>,
}

/// Safety: the handle and counts describe a live array. The caller transfers
/// one reference and gets back the sole reference to storage of the new capacity.
#[no_mangle]
pub unsafe extern "C" fn nova_array_prepare_write(
    handle: *mut u8,
    length: u64,
    capacity: u64,
    new_capacity: u64,
    stride: u64,
    retain: Option<ElementOperation>,
    release: Option<ElementOperation>,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    unsafe {
        prepare_array_write(
            ArrayWrite {
                handle,
                length,
                capacity,
                new_capacity,
                stride,
                operations: retain.zip(release),
                borrow_old: None,
            },
            file,
            start,
            end,
        )
    }
}

/// Safety: the caller also owns the initialized elements logically. After a
/// detach, `borrow_old` clears the logical ownership in each old slot.
#[no_mangle]
pub unsafe extern "C" fn nova_array_prepare_write_move(
    handle: *mut u8,
    length: u64,
    capacity: u64,
    new_capacity: u64,
    stride: u64,
    retain: ElementOperation,
    release: ElementOperation,
    borrow_old: ElementOperation,
    reserve_only: i32,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    if reserve_only != 0 && capacity == new_capacity {
        return handle;
    }
    unsafe {
        prepare_array_write(
            ArrayWrite {
                handle,
                length,
                capacity,
                new_capacity,
                stride,
                operations: Some((retain, release)),
                borrow_old: Some(borrow_old),
            },
            file,
            start,
            end,
        )
    }
}

unsafe fn prepare_array_write(write: ArrayWrite, file: u32, start: u32, end: u32) -> *mut u8 {
    let ArrayWrite {
        handle,
        length,
        capacity,
        new_capacity,
        stride,
        operations,
        borrow_old,
    } = write;
    if new_capacity < length {
        fatal("Array allocation size overflow", file, start, end);
    }
    if !handle.is_null() {
        let allocation = unsafe { &*handle.cast::<ArrayAllocation>() };
        if allocation.references.get() == 1 {
            if capacity == new_capacity {
                return handle;
            }
            if new_capacity == 0 {
                unsafe { nova_array_release(handle) };
                return std::ptr::null_mut();
            }
            // Exclusive storage transfers its initialized prefix intact. Only a
            // shared detach needs per-element retain and borrow_old callbacks.
            let (layout, offset) = array_layout(new_capacity, stride, file, start, end);
            let old = allocation.layout;
            debug_assert_eq!(layout.align(), old.align());
            debug_assert_eq!(offset, allocation.data_offset);
            let resized = unsafe { std::alloc::realloc(handle, old, layout.size()) };
            if resized.is_null() {
                fatal("Array allocation failed", file, start, end);
            }
            unsafe {
                let header = &mut *resized.cast::<ArrayAllocation>();
                header.layout = layout;
                header.source = (file, start, end);
            }
            return resized;
        }
    }
    let operations = if handle.is_null() {
        operations
    } else {
        unsafe { &*handle.cast::<ArrayAllocation>() }
            .owned
            .as_ref()
            .map(|owned| (owned.retain, owned.release))
    };
    let copy = allocate_array(new_capacity, stride, operations, file, start, end);
    let initialized = length
        .checked_mul(stride)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or_else(|| fatal("Array allocation size overflow", file, start, end));
    unsafe {
        if initialized != 0 {
            std::ptr::copy_nonoverlapping(
                nova_array_data(handle),
                nova_array_data(copy),
                initialized,
            );
        }
        if let Some((retain, _)) = operations.filter(|_| !copy.is_null()) {
            let data = nova_array_data(copy);
            for index in 0..length as usize {
                retain(data.add(index * stride as usize));
            }
            if let Some(borrow_old) = borrow_old.filter(|_| length != 0) {
                let old_data = nova_array_data(handle);
                for index in 0..length as usize {
                    borrow_old(old_data.add(index * stride as usize));
                }
            }
            nova_array_set_initialized(copy, length);
        }
        nova_array_release(handle);
    }
    copy
}

/// Safety: the handle is unique and the first length slots have been initialized
/// with owning values whose callbacks were registered at allocation.
#[no_mangle]
pub unsafe extern "C" fn nova_array_set_initialized(handle: *mut u8, length: u64) {
    let owned = unsafe { &mut *handle.cast::<ArrayAllocation>() }
        .owned
        .as_mut()
        .unwrap_or_else(|| std::process::abort());
    owned.initialized = length as usize;
}

/// Safety: the same ownership and capacity contract as nova_array_prepare_write.
#[no_mangle]
pub unsafe extern "C" fn nova_array_reserve(
    handle: *mut u8,
    length: u64,
    capacity: u64,
    new_capacity: u64,
    stride: u64,
    retain: Option<ElementOperation>,
    release: Option<ElementOperation>,
    file: u32,
    start: u32,
    end: u32,
) -> *mut u8 {
    if new_capacity == capacity {
        return handle;
    }
    unsafe {
        nova_array_prepare_write(
            handle,
            length,
            capacity,
            new_capacity,
            stride,
            retain,
            release,
            file,
            start,
            end,
        )
    }
}
/// Safety: only generated code passes valid, live immutable byte buffers.
unsafe fn bytes<'a>(value: NovaString, file: u32, start: u32, end: u32) -> &'a [u8] {
    if value.len > isize::MAX as u64 {
        fatal("String length overflow", file, start, end)
    }
    if value.len == 0 {
        return &[];
    }
    if value.ptr.is_null() {
        fatal("invalid String pointer", file, start, end)
    }
    unsafe { std::slice::from_raw_parts(value.ptr, value.len as usize) }
}
fn allocate(length: usize, file: u32, start: u32, end: u32) -> Vec<u8> {
    let mut value = Vec::new();
    if value.try_reserve_exact(length).is_err() {
        fatal("String allocation failed", file, start, end)
    }
    value
}
fn own_string(value: Vec<u8>, file: u32, start: u32, end: u32) -> NovaString {
    if value.is_empty() {
        return NovaString {
            ptr: std::ptr::null(),
            len: 0,
            owner: std::ptr::null_mut(),
        };
    }
    own_buffer(value, file, start, end)
}
fn own_buffer(value: Vec<u8>, file: u32, start: u32, end: u32) -> NovaString {
    let layout = std::alloc::Layout::new::<StringAllocation>();
    let owner = unsafe { std::alloc::alloc(layout) }.cast::<StringAllocation>();
    if owner.is_null() {
        fatal("String allocation failed", file, start, end);
    }
    #[cfg(test)]
    LIVE_STRINGS.with(|live| live.set(live.get() + 1));
    unsafe {
        owner.write(StringAllocation {
            references: std::cell::Cell::new(1),
            bytes: value,
        });
        let bytes = &(*owner).bytes;
        NovaString {
            ptr: bytes.as_ptr(),
            len: bytes.len() as u64,
            owner,
        }
    }
}

/// # Safety
/// The owner is null for literals or a live Nova string allocation.
#[no_mangle]
pub unsafe extern "C" fn nova_string_capacity(owner: *mut u8, len: u64) -> u64 {
    unsafe { owner.cast::<StringAllocation>().as_ref() }.map_or(len, |o| o.bytes.capacity() as u64)
}

// Resolve scalar boundaries before mutating anything. No byte index is accepted.
fn scalar_boundary(text: &str, n: u64) -> Option<usize> {
    if n > text.len() as u64 {
        return None;
    }
    text.char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .nth(n as usize)
}

/// # Safety
/// slot owns one reference or holds a literal. String operands are borrowed
/// UTF-8 inputs and may refer to the original contents of slot. No other
/// borrow of the writable slot may survive the call.
#[no_mangle]
pub unsafe extern "C" fn nova_string_edit(
    slot: *mut NovaString,
    op: u32,
    a: *const u8,
    x: u64,
    b: *const u8,
    y: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let old = unsafe { slot.read() };
    let len = old.len as usize;
    let unique = unsafe { old.owner.as_ref() }.is_some_and(|owner| owner.references.get() == 1);
    let mut remove = 0..0;
    let mut insert = len;
    let mut encoded = [0u8; 4];
    let mut addition: &[u8] = &[];
    let mut reserve = 0;
    let mut trim = None;
    let mut replacement = None;
    // Discriminants follow nova_types::StringEdit.
    match op {
        0 => addition = unsafe { string_input(a, x, file, start, end) }.as_bytes(),
        1 => {
            let Some(ch) = u32::try_from(x).ok().and_then(char::from_u32) else {
                return 1;
            };
            addition = ch.encode_utf8(&mut encoded).as_bytes();
        }
        2 | 3 | 5 => {
            let text = unsafe { string_input(old.ptr, old.len, file, start, end) };
            let Some(at) = scalar_boundary(text, x) else {
                return 1;
            };
            if op == 2 {
                insert = at;
                addition = unsafe { string_input(b, y, file, start, end) }.as_bytes();
            } else if op == 3 {
                let Some(size) = scalar_boundary(&text[at..], y) else {
                    return 1;
                };
                remove = at..at + size;
            } else {
                remove = at..len;
            }
        }
        4 => remove = 0..len,
        6 => {
            if x > isize::MAX as u64 - old.len {
                return 1;
            }
            reserve = x as usize;
        }
        7 => {
            if old.owner.is_null() || unsafe { (*old.owner).bytes.capacity() } == len {
                return 0;
            }
            if len == 0 {
                unsafe {
                    slot.write(own_string(Vec::new(), file, start, end));
                    nova_string_release(old.owner.cast());
                }
                return 0;
            }
        }
        8 => {
            let text = unsafe { string_input(old.ptr, old.len, file, start, end) };
            let needle = unsafe { string_input(a, x, file, start, end) };
            let sub = unsafe { string_input(b, y, file, start, end) };
            if needle == sub || !text.contains(needle) {
                return 0;
            }
            let count = text.matches(needle).count();
            let size = string_output_size(
                len - count * needle.len(),
                sub.len(),
                count as u64,
                file,
                start,
                end,
            );
            let mut result = allocate(size, file, start, end);
            let mut cursor = 0;
            for (i, m) in text.match_indices(needle) {
                result.extend_from_slice(&text.as_bytes()[cursor..i]);
                result.extend_from_slice(sub.as_bytes());
                cursor = i + m.len();
            }
            result.extend_from_slice(&text.as_bytes()[cursor..]);
            replacement = Some(result);
        }
        9..=11 => {
            let text = unsafe { string_input(old.ptr, old.len, file, start, end) };
            let kept = match op {
                9 => text.trim(),
                10 => text.trim_start(),
                _ => text.trim_end(),
            };
            if kept.len() == len {
                return 0;
            }
            let at = kept.as_ptr() as usize - text.as_ptr() as usize;
            trim = Some(at..at + kept.len());
        }
        _ => return 1,
    }
    if let Some(result) = replacement {
        unsafe {
            slot.write(own_string(result, file, start, end));
            nova_string_release(old.owner.cast());
        }
        return 0;
    }
    if op != 7 && reserve == 0 && addition.is_empty() && remove.is_empty() && trim.is_none() {
        return 0;
    }
    let Some(required) = len
        .checked_add(addition.len().max(reserve))
        .filter(|n| *n <= isize::MAX as usize)
    else {
        return 1;
    };
    // Snapshot a self-reference before growing or shifting a unique buffer.
    let alias = unique
        && !addition.is_empty()
        && (addition.as_ptr() as usize).wrapping_sub(old.ptr as usize) < len;
    let snapshot;
    if alias {
        snapshot = addition.to_vec();
        addition = &snapshot;
    }
    let mut detached = Vec::new();
    let data = if unique {
        unsafe { &mut (*old.owner).bytes }
    } else {
        &mut detached
    };
    if data.capacity() < required {
        let target = if op == 7 || op == 6 {
            required
        } else {
            required.max(data.capacity().saturating_mul(2).max(8))
        };
        if data.try_reserve_exact(target - data.len()).is_err() {
            if op == 6 {
                return 1;
            }
            fatal("String allocation failed", file, start, end);
        }
    }
    if !unique && op != 4 {
        data.extend_from_slice(unsafe { bytes(old, file, start, end) });
    }
    if op == 7 {
        data.shrink_to_fit();
    } else if op == 4 {
        data.clear();
    } else if let Some(range) = trim {
        let size = range.len();
        data.copy_within(range, 0);
        data.truncate(size);
    } else if !remove.is_empty() {
        data.drain(remove);
    } else if !addition.is_empty() {
        if insert == len {
            data.extend_from_slice(addition);
        } else {
            data.resize(required, 0);
            data.copy_within(insert..len, insert + addition.len());
            data[insert..insert + addition.len()].copy_from_slice(addition);
        }
    }
    if unique {
        let next = NovaString {
            ptr: data.as_ptr(),
            len: data.len() as u64,
            owner: old.owner,
        };
        unsafe {
            slot.write(next);
        }
    } else {
        let next = own_buffer(detached, file, start, end);
        unsafe {
            slot.write(next);
            nova_string_release(old.owner.cast());
        }
    }
    0
}

/// Safety: a non-null owner points to a live string allocation.
#[no_mangle]
pub unsafe extern "C" fn nova_string_retain(owner: *mut u8) {
    if let Some(owner) = unsafe { owner.cast::<StringAllocation>().as_ref() } {
        let references = owner
            .references
            .get()
            .checked_add(1)
            .unwrap_or_else(|| std::process::abort());
        owner.references.set(references);
    }
}

/// Safety: a non-null owner represents a live reference the caller relinquishes.
#[no_mangle]
pub unsafe extern "C" fn nova_string_release(owner: *mut u8) {
    let owner = owner.cast::<StringAllocation>();
    if let Some(allocation) = unsafe { owner.as_ref() } {
        let references = allocation.references.get();
        if references == 1 {
            unsafe {
                std::ptr::drop_in_place(owner);
                std::alloc::dealloc(owner.cast(), std::alloc::Layout::new::<StringAllocation>());
            }
            #[cfg(test)]
            LIVE_STRINGS.with(|live| live.set(live.get() - 1));
        } else {
            allocation.references.set(references - 1);
        }
    }
}

/// Safety: slot points to an initialized NovaString with a live owner or a null owner.
#[no_mangle]
pub unsafe extern "C" fn nova_string_element_retain(slot: *mut u8) {
    unsafe { nova_string_retain((*slot.cast::<NovaString>()).owner.cast()) };
}

/// Safety: slot contains a NovaString whose reference the caller relinquishes.
#[no_mangle]
pub unsafe extern "C" fn nova_string_element_release(slot: *mut u8) {
    unsafe { nova_string_release((*slot.cast::<NovaString>()).owner.cast()) };
}
// nova:begin grapheme
mod grapheme;
// nova:end
// nova:begin map
mod map;
// nova:end
#[cfg(test)]
mod map_tests;

// nova:begin grapheme
/// # Safety
/// The caller keeps the immutable string buffer live for this call.
#[no_mangle]
pub unsafe extern "C" fn nova_string_count(
    ptr: *const u8,
    len: u64,
    clusters: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    let data = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    let text = std::str::from_utf8(data)
        .unwrap_or_else(|_| fatal("invalid UTF-8 string", file, start, end));
    if clusters == 0 {
        text.chars().count() as u64
    } else {
        grapheme::starts(text).count() as u64
    }
}
// nova:end

/// Materialize one Nova char per Unicode scalar in a fresh array.
///
/// # Safety
/// The input stays live for this call. The output points to writable array storage.
#[no_mangle]
pub unsafe extern "C" fn nova_string_chars(
    out: *mut NovaArguments,
    ptr: *const u8,
    len: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    let data = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    let text = std::str::from_utf8(data)
        .unwrap_or_else(|_| fatal("invalid UTF-8 string", file, start, end));
    let length = text.chars().count() as u64;
    let handle = nova_array_new(length, 4, file, start, end);
    if length != 0 {
        let scalars = unsafe { nova_array_data(handle).cast::<u32>() };
        for (i, scalar) in text.chars().enumerate() {
            unsafe { scalars.add(i).write(scalar as u32) };
        }
    }
    unsafe {
        out.write(NovaArguments {
            handle,
            length,
            capacity: length,
        })
    };
}

// The input must remain readable for the lifetime of the returned slice.
unsafe fn string_input<'a>(ptr: *const u8, len: u64, file: u32, start: u32, end: u32) -> &'a str {
    let value = NovaString {
        ptr,
        len,
        owner: std::ptr::null_mut(),
    };
    let data = unsafe { bytes(value, file, start, end) };
    std::str::from_utf8(data).unwrap_or_else(|_| fatal("invalid UTF-8 string", file, start, end))
}

// nova:begin grapheme
/// # Safety
/// The input remains readable throughout the call and out is writable.
#[no_mangle]
pub unsafe extern "C" fn nova_string_transform(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    operation: u32,
    file: u32,
    start: u32,
    end: u32,
) {
    let text = unsafe { string_input(ptr, len, file, start, end) };
    // Discriminants follow nova_types::StringTransform.
    let result = match operation {
        0 => text.to_uppercase().into_bytes(),
        1 => text.to_lowercase().into_bytes(),
        2 => text.trim().as_bytes().to_vec(),
        3 => text.trim_start().as_bytes().to_vec(),
        4 => text.trim_end().as_bytes().to_vec(),
        5 => {
            // Fill backwards, preserving the UTF-8 bytes within each cluster.
            let n = text.len();
            let mut reversed = vec![0; n];
            let mut first = 0;
            for last in grapheme::starts(text).skip(1).chain(std::iter::once(n)) {
                reversed[n - last..n - first].copy_from_slice(&text.as_bytes()[first..last]);
                first = last;
            }
            reversed
        }
        _ => fatal("invalid string transformation", file, start, end),
    };
    unsafe { out.write(own_string(result, file, start, end)) };
}
// nova:end

// The caller has checked the total size and reserved the whole output.
fn append_repeated(result: &mut Vec<u8>, unit: &[u8], size: usize) {
    if size == 0 {
        return;
    }
    debug_assert!(!unit.is_empty() && size % unit.len() == 0);
    let begin = result.len();
    result.extend_from_slice(unit);
    while result.len() - begin < size {
        let written = result.len() - begin;
        let copy = written.min(size - written);
        result.extend_from_within(begin..begin + copy);
    }
}

/// Pad to a minimum Unicode scalar count without truncating the input.
///
/// # Safety
/// The input remains readable throughout the call and out is writable.
#[no_mangle]
pub unsafe extern "C" fn nova_string_pad(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    width: u64,
    fill: u32,
    left: u32,
    file: u32,
    start: u32,
    end: u32,
) {
    let text = unsafe { string_input(ptr, len, file, start, end) };
    let scalar =
        char::from_u32(fill).unwrap_or_else(|| fatal("invalid char scalar", file, start, end));
    let mut buffer = [0; 4];
    let encoded = scalar.encode_utf8(&mut buffer).as_bytes();
    let count = width.saturating_sub(text.chars().count() as u64);
    let size = string_output_size(text.len(), encoded.len(), count, file, start, end);
    let mut result = allocate(size, file, start, end);
    if left == 0 {
        result.extend_from_slice(text.as_bytes());
    }
    append_repeated(&mut result, encoded, size - text.len());
    if left != 0 {
        result.extend_from_slice(text.as_bytes());
    }
    unsafe { out.write(own_string(result, file, start, end)) };
}

pub(crate) fn string_output_size(
    base: usize,
    unit: usize,
    count: u64,
    file: u32,
    start: u32,
    end: u32,
) -> usize {
    (unit as u64)
        .checked_mul(count)
        .and_then(|n| n.checked_add(base as u64))
        .filter(|&n| n <= isize::MAX as u64)
        .unwrap_or_else(|| fatal("String length overflow", file, start, end)) as usize
}

/// # Safety
/// The input remains readable throughout the call and out is writable.
#[no_mangle]
pub unsafe extern "C" fn nova_string_repeat(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    count: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    let text = unsafe { string_input(ptr, len, file, start, end) };
    let size = string_output_size(0, text.len(), count, file, start, end);
    let mut result = allocate(size, file, start, end);
    append_repeated(&mut result, text.as_bytes(), size);
    unsafe { out.write(own_string(result, file, start, end)) };
}

/// # Safety
/// The three inputs remain readable throughout the call and out is writable.
#[no_mangle]
pub unsafe extern "C" fn nova_string_replace(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    pattern: *const u8,
    size: u64,
    replacement: *const u8,
    replacement_len: u64,
    first: u32,
    file: u32,
    start: u32,
    end: u32,
) {
    let (text, needle) = unsafe { search_inputs(ptr, len, pattern, size, file, start, end) };
    let sub = unsafe { string_input(replacement, replacement_len, file, start, end) };
    let limit = if first == 0 { usize::MAX } else { 1 };
    let matches = text.match_indices(needle).take(limit);
    let count = matches.clone().count();
    // Non-overlapping matches cannot consume more than the original byte length.
    let kept = text.len() - count * needle.len();
    let output = string_output_size(kept, sub.len(), count as u64, file, start, end);
    let mut result = allocate(output, file, start, end);
    let mut cursor = 0;
    for (index, matched) in matches {
        result.extend_from_slice(&text.as_bytes()[cursor..index]);
        result.extend_from_slice(sub.as_bytes());
        cursor = index + matched.len();
    }
    result.extend_from_slice(&text.as_bytes()[cursor..]);
    unsafe { out.write(own_string(result, file, start, end)) };
}

/// # Safety
/// The separator and the first count initialized string slots remain readable
/// during the call. The caller supplies a separate writable output slot.
#[no_mangle]
pub unsafe extern "C" fn nova_string_join(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    handle: *mut u8,
    count: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    let sep = unsafe { string_input(ptr, len, file, start, end) };
    let mut size = string_output_size(0, sep.len(), count.saturating_sub(1), file, start, end);
    let fields = unsafe { string_slots(handle, count, file, start, end) };
    for field in fields {
        size = string_output_size(size, 1, field.len, file, start, end);
    }
    let mut result = allocate(size, file, start, end);
    for (index, &field) in fields.iter().enumerate() {
        if index != 0 {
            result.extend_from_slice(sep.as_bytes());
        }
        result.extend_from_slice(unsafe { bytes(field, file, start, end) });
    }
    unsafe { out.write(own_string(result, file, start, end)) };
}

// The initialized string slots must remain live and immutable for the borrow.
unsafe fn string_slots<'a>(
    handle: *mut u8,
    count: u64,
    file: u32,
    start: u32,
    end: u32,
) -> &'a [NovaString] {
    if count == 0 {
        &[][..]
    } else {
        let data = unsafe { nova_array_data(handle).cast::<NovaString>() };
        if data.is_null()
            || count > (isize::MAX as usize / std::mem::size_of::<NovaString>()) as u64
        {
            fatal("Invalid string array", file, start, end);
        }
        unsafe { std::slice::from_raw_parts(data, count as usize) }
    }
}

// ASCII braces cannot bisect a UTF-8 scalar. Only scan the template, never
// substituted values. Report the byte offset of the first invalid token.
fn format_parts<'a>(
    template: &[u8],
    mut next: impl Iterator<Item = &'a [u8]>,
    mut emit: impl FnMut(&[u8]),
) -> Result<(), usize> {
    let mut literal = 0;
    let mut i = 0;
    while i < template.len() {
        let ch = template[i];
        if !matches!(ch, b'{' | b'}') {
            i += 1;
            continue;
        }
        emit(&template[literal..i]);
        match template.get(i + 1) {
            Some(b'}') if ch == b'{' => {
                emit(next.next().ok_or(i)?);
            }
            Some(&other) if ch == other => emit(&template[i..i + 1]),
            _ => return Err(i),
        }
        i += 2;
        literal = i;
    }
    if next.next().is_some() {
        return Err(template.len());
    }
    emit(&template[literal..]);
    Ok(())
}

/// Return u64::MAX on success or a template byte offset on failure.
///
/// # Safety
/// The template and count initialized string slots remain live and immutable.
/// The caller provides a separate writable output slot.
#[no_mangle]
pub unsafe extern "C" fn nova_string_format(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    handle: *mut u8,
    count: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    let template = unsafe { string_input(ptr, len, file, start, end) }.as_bytes();
    let fields = unsafe { string_slots(handle, count, file, start, end) };
    let values = fields
        .iter()
        .map(|&field| unsafe { bytes(field, file, start, end) });
    let mut size = 0;
    if let Err(offset) = format_parts(template, values.clone(), |part| {
        size = string_output_size(size, part.len(), 1, file, start, end);
    }) {
        return offset as u64;
    }
    let mut result = allocate(size, file, start, end);
    if let Err(offset) = format_parts(template, values, |part| {
        result.extend_from_slice(part);
    }) {
        return offset as u64;
    }
    unsafe { out.write(own_string(result, file, start, end)) };
    u64::MAX
}

fn own_field(field: &str, file: u32, start: u32, end: u32) -> NovaString {
    let mut buffer = allocate(field.len(), file, start, end);
    buffer.extend_from_slice(field.as_bytes());
    own_string(buffer, file, start, end)
}

/// Return 0 without touching either output when there is no match.
///
/// # Safety
/// Inputs remain readable and both distinct output slots are writable.
#[no_mangle]
pub unsafe extern "C" fn nova_string_split_once(
    left: *mut NovaString,
    right: *mut NovaString,
    ptr: *const u8,
    len: u64,
    separator: *const u8,
    size: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let (text, sep) = unsafe { search_inputs(ptr, len, separator, size, file, start, end) };
    let Some((before, after)) = text.split_once(sep) else {
        return 0;
    };
    unsafe {
        left.write(own_field(before, file, start, end));
        right.write(own_field(after, file, start, end));
    }
    1
}

fn string_fields<'a>(
    fields: impl Iterator<Item = &'a str> + Clone,
    file: u32,
    start: u32,
    end: u32,
) -> NovaArguments {
    let count = fields.clone().count() as u64;
    let strings = fields.map(|field| own_field(field, file, start, end));
    string_array(strings, count, file, start, end)
}

/// # Safety
/// The input buffers remain readable during the call and out is writable.
#[no_mangle]
pub unsafe extern "C" fn nova_string_split(
    out: *mut NovaArguments,
    ptr: *const u8,
    len: u64,
    separator: *const u8,
    size: u64,
    lines: u32,
    file: u32,
    start: u32,
    end: u32,
) {
    let text = unsafe { string_input(ptr, len, file, start, end) };
    // A null, zero-length buffer is also a valid empty separator.
    let array = if lines != 0 {
        string_fields(text.lines(), file, start, end)
    } else {
        let sep = unsafe { string_input(separator, size, file, start, end) };
        string_fields(text.split(sep), file, start, end)
    };
    unsafe { out.write(array) };
}

// Both buffers must remain readable for the lifetime of the returned slices.
unsafe fn search_inputs<'a>(
    ptr: *const u8,
    len: u64,
    pattern: *const u8,
    size: u64,
    file: u32,
    start: u32,
    end: u32,
) -> (&'a str, &'a str) {
    let text = unsafe { string_input(ptr, len, file, start, end) };
    let needle = unsafe { string_input(pattern, size, file, start, end) };
    (text, needle)
}

/// Returns a scalar index or u64::MAX on a miss, or a non-overlapping count.
///
/// # Safety
/// Both input buffers must remain readable for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn nova_string_match(
    ptr: *const u8,
    len: u64,
    pattern: *const u8,
    size: u64,
    operation: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    let (text, needle) = unsafe { search_inputs(ptr, len, pattern, size, file, start, end) };
    let offset = match operation {
        0 => text.find(needle),
        1 => text.rfind(needle),
        2 => return text.matches(needle).count() as u64,
        _ => fatal("invalid string match operation", file, start, end),
    };
    offset.map_or(u64::MAX, |i| text[..i].chars().count() as u64)
}

/// Exact substring, prefix or suffix comparison without normalization.
///
/// # Safety
/// Both input buffers must remain readable for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn nova_string_search(
    ptr: *const u8,
    len: u64,
    pattern: *const u8,
    size: u64,
    operation: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let (text, needle) = unsafe { search_inputs(ptr, len, pattern, size, file, start, end) };
    // Discriminants are defined by nova_types::StringSearch.
    u32::from(match operation {
        0 => text.contains(needle),
        1 => text.starts_with(needle),
        2 => text.ends_with(needle),
        _ => fatal("invalid string search operation", file, start, end),
    })
}

/// True for the empty string and sequences of Unicode White_Space scalars.
///
/// # Safety
/// The caller keeps the immutable string buffer live for this call.
#[no_mangle]
pub unsafe extern "C" fn nova_string_is_blank(
    ptr: *const u8,
    len: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let data = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    let text = std::str::from_utf8(data)
        .unwrap_or_else(|_| fatal("invalid UTF-8 string", file, start, end));
    u32::from(text.chars().all(char::is_whitespace))
}

/// Return a Unicode scalar, or u32::MAX for an out-of-range index.
///
/// # Safety
/// The caller keeps the immutable string buffer live for this call.
#[no_mangle]
pub unsafe extern "C" fn nova_string_scalar_at(
    ptr: *const u8,
    len: u64,
    index: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    if index >= len {
        return u32::MAX;
    }
    let data = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    let text = std::str::from_utf8(data)
        .unwrap_or_else(|_| fatal("invalid UTF-8 string", file, start, end));
    text.chars().nth(index as usize).map_or(u32::MAX, u32::from)
}

/// A scalar range can fail with InvalidRange but never NotCharBoundary.
///
/// # Safety
/// The input must be a live UTF-8 buffer. The output must be writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_string_slice_scalars(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    first: u64,
    second: u64,
    by_count: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let last = if by_count == 0 {
        second
    } else if let Some(last) = first.checked_add(second) {
        last
    } else {
        return 1;
    };
    if first > last || last > len {
        return 1;
    }
    let text = unsafe { string_input(ptr, len, file, start, end) };
    // Include the terminal boundary so [length, length) is a valid empty slice.
    let mut boundaries = text
        .char_indices()
        .map(|(at, _)| at)
        .chain(std::iter::once(text.len()));
    let Some(begin) = boundaries.nth(first as usize) else {
        return 1;
    };
    let finish = if first == last {
        begin
    } else if let Some(at) = boundaries.nth((last - first - 1) as usize) {
        at
    } else {
        return 1;
    };
    unsafe { out.write(own_field(&text[begin..finish], file, start, end)) };
    0
}

/// Zero means success. One and two map to the BoundaryError variants.
///
/// # Safety
/// The input must be a live UTF-8 buffer. The output must be writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_string_slice_bytes(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    first: u64,
    last: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    if first > last || last > len {
        return 1;
    }
    let data = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    let (first, last) = (first as usize, last as usize);
    let boundary = |at| data.get(at).map_or(true, |byte: &u8| byte & 0xc0 != 0x80);
    if !boundary(first) || !boundary(last) {
        return 2;
    }
    let mut value = allocate(last - first, file, start, end);
    value.extend_from_slice(&data[first..last]);
    unsafe { out.write(own_string(value, file, start, end)) };
    0
}

/// # Safety
/// The input must be a live string and out a writable, disjoint array slot.
#[no_mangle]
pub unsafe extern "C" fn nova_string_to_utf8(
    out: *mut NovaArguments,
    ptr: *const u8,
    len: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    let text = unsafe { string_input(ptr, len, file, start, end) };
    let handle = nova_array_new(len, 1, file, start, end);
    if !text.is_empty() {
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), nova_array_data(handle), text.len())
        };
    }
    unsafe {
        out.write(NovaArguments {
            handle,
            length: len,
            capacity: len,
        })
    };
}

// The caller keeps the initialized prefix live and immutable for the borrow.
unsafe fn utf8_input<'a>(array: *mut u8, len: u64, file: u32, start: u32, end: u32) -> &'a [u8] {
    unsafe {
        bytes(
            NovaString {
                ptr: nova_array_data(array),
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    }
}

/// # Safety
/// The array must have len initialized byte elements and remain live for this call.
#[no_mangle]
pub unsafe extern "C" fn nova_string_is_valid_utf8(
    array: *mut u8,
    len: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let data = unsafe { utf8_input(array, len, file, start, end) };
    u32::from(std::str::from_utf8(data).is_ok())
}

/// Return the first invalid byte sequence's offset, or `u64::MAX` on success.
///
/// # Safety
/// The array must have `len` initialized byte elements and remain live for this call.
/// The output must be writable and disjoint from the array.
#[no_mangle]
pub unsafe extern "C" fn nova_string_from_utf8(
    out: *mut NovaString,
    array: *mut u8,
    len: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    let data = unsafe { utf8_input(array, len, file, start, end) };
    if let Err(error) = std::str::from_utf8(data) {
        return error.valid_up_to() as u64;
    }
    let mut value = allocate(data.len(), file, start, end);
    value.extend_from_slice(data);
    unsafe { out.write(own_string(value, file, start, end)) };
    u64::MAX
}

/// # Safety
/// out must be writable for a NovaString. Invalid bases leave out unchanged.
#[no_mangle]
pub unsafe extern "C" fn nova_integer_format_radix(
    out: *mut NovaString,
    bits: u64,
    signed: u32,
    radix: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    if !(2..=36).contains(&radix) {
        return 1;
    }
    let negative = signed != 0 && (bits as i64) < 0;
    let mut magnitude = if negative { bits.wrapping_neg() } else { bits };
    let mut buffer = [0u8; 65];
    let mut cursor = buffer.len();
    loop {
        cursor -= 1;
        buffer[cursor] = b"0123456789abcdefghijklmnopqrstuvwxyz"[(magnitude % radix) as usize];
        magnitude /= radix;
        if magnitude == 0 {
            break;
        }
    }
    if negative {
        cursor -= 1;
        buffer[cursor] = b'-';
    }
    let mut value = allocate(buffer.len() - cursor, file, start, end);
    value.extend_from_slice(&buffer[cursor..]);
    unsafe { out.write(own_string(value, file, start, end)) };
    0
}

// Parse directly at the requested precision to avoid double rounding.
pub(crate) fn parse_float_bits(text: &str, width: u32) -> Result<u64, u32> {
    if text == "NaN" {
        return match width {
            32 => Ok(0x7fc00000),
            64 => Ok(0x7ff8000000000000),
            _ => Err(1),
        };
    }
    let special = matches!(text, "inf" | "+inf" | "-inf");
    if !special
        && !text
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E'))
    {
        return Err(1);
    }
    let (bits, infinite, zero) = match width {
        32 => {
            let value = text.parse::<f32>().map_err(|_| 1u32)?;
            (
                u64::from(value.to_bits()),
                value.is_infinite(),
                value == 0.0,
            )
        }
        64 => {
            let value = text.parse::<f64>().map_err(|_| 1u32)?;
            (value.to_bits(), value.is_infinite(), value == 0.0)
        }
        _ => return Err(1),
    };
    if !special
        && (infinite
            || (zero
                && text
                    .bytes()
                    .take_while(|b| !matches!(b, b'e' | b'E'))
                    .any(|b| matches!(b, b'1'..=b'9'))))
    {
        return Err(2);
    }
    Ok(bits)
}

/// # Safety
/// Input is a live UTF-8 buffer. Output is writable and disjoint from it.
#[no_mangle]
pub unsafe extern "C" fn nova_float_parse(
    out: *mut u64,
    ptr: *const u8,
    len: u64,
    width: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let text = unsafe { string_input(ptr, len, file, start, end) };
    match parse_float_bits(text, width) {
        Ok(bits) => {
            unsafe { out.write(bits) };
            0
        }
        Err(error) => error,
    }
}

/// Parse a full decimal value. One is invalid input and two is out of range.
///
/// # Safety
/// The input must be a live UTF-8 buffer. The output must be writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_integer_parse(
    out: *mut u64,
    ptr: *const u8,
    len: u64,
    positive_max: u64,
    negative_max: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    unsafe {
        nova_integer_parse_radix(
            out,
            ptr,
            len,
            positive_max,
            negative_max,
            10,
            file,
            start,
            end,
        )
    }
}

/// # Safety
/// The input must be readable for len bytes and out writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_integer_parse_radix(
    out: *mut u64,
    ptr: *const u8,
    len: u64,
    positive_max: u64,
    negative_max: u64,
    radix: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    if !(2..=36).contains(&radix) {
        return 1;
    }
    let data = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    let (negative, digits) = match data {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, data),
    };
    if digits.is_empty() {
        return 1;
    }
    let mut magnitude = Some(0_u64);
    for &digit in digits {
        let Some(digit) = char::from(digit).to_digit(radix as u32) else {
            return 1;
        };
        magnitude =
            magnitude.and_then(|value| value.checked_mul(radix)?.checked_add(u64::from(digit)));
    }
    let limit = if negative { negative_max } else { positive_max };
    let Some(magnitude) = magnitude.filter(|&value| value <= limit) else {
        return 2;
    };
    let bits = if negative {
        magnitude.wrapping_neg()
    } else {
        magnitude
    };
    unsafe { out.write(bits) };
    0
}

/// Return 0 for a value, 1 for missing, 2 for an invalid name and 3 for non-Unicode data.
///
/// # Safety
/// The name must be a live UTF-8 buffer. The output must be writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_environment_get(
    out: *mut NovaString,
    ptr: *const u8,
    len: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u32 {
    let data = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    if data.is_empty() || data.iter().any(|&byte| byte == 0 || byte == b'=') {
        return 2;
    }
    let name = std::str::from_utf8(data)
        .unwrap_or_else(|_| fatal("invalid UTF-8 string", file, start, end));
    let Some(value) = std::env::var_os(name) else {
        return 1;
    };
    let Ok(value) = value.into_string() else {
        return 3;
    };
    unsafe { out.write(own_string(value.into_bytes(), file, start, end)) };
    0
}

#[no_mangle]
pub extern "C" fn nova_clock_monotonic_now() -> u64 {
    use std::sync::{atomic::AtomicU64, OnceLock};
    use std::time::Instant;

    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(0);
    let origin = *ORIGIN.get_or_init(Instant::now);
    let nanos = Instant::now().saturating_duration_since(origin).as_nanos();
    let ticks = u64::try_from(nanos).unwrap_or(u64::MAX);
    ticks.max(LAST.fetch_max(ticks, Ordering::Relaxed))
}

#[no_mangle]
pub extern "C" fn nova_clock_elapsed(start: u64) -> u64 {
    nova_clock_monotonic_now().saturating_sub(start)
}

fn unix_milliseconds(time: std::time::SystemTime) -> i64 {
    let millis = match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(delta) => delta.as_millis() as i128,
        Err(delta) => -(delta.duration().as_nanos().div_ceil(1_000_000) as i128),
    };
    millis.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

// Resolve the offset at the supplied instant, including daylight saving rules.
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn local_offset_seconds(millis: i64) -> Option<i64> {
    #[repr(C)]
    struct BrokenDown {
        fields: [std::ffi::c_int; 9],
        gmtoff: std::ffi::c_long,
        zone: *const std::ffi::c_char,
    }
    extern "C" {
        fn localtime_r(time: *const i64, result: *mut BrokenDown) -> *mut BrokenDown;
    }
    let seconds = millis.div_euclid(1000);
    let mut result = std::mem::MaybeUninit::<BrokenDown>::uninit();
    // Linux x64 time_t is signed 64-bit and struct tm ends in gmtoff and zone.
    unsafe {
        if localtime_r(&seconds, result.as_mut_ptr()).is_null() {
            return None;
        }
        Some(result.assume_init().gmtoff)
    }
}

#[cfg(windows)]
fn local_offset_seconds(millis: i64) -> Option<i64> {
    // FILETIME uses 100ns intervals since 1601. SYSTEMTIME has eight WORDs.
    #[link(name = "kernel32")]
    extern "system" {
        fn FileTimeToSystemTime(time: *const u64, utc: *mut [u16; 8]) -> i32;
        fn SystemTimeToTzSpecificLocalTimeEx(
            zone: *const std::ffi::c_void,
            utc: *const [u16; 8],
            local: *mut [u16; 8],
        ) -> i32;
        fn SystemTimeToFileTime(local: *const [u16; 8], time: *mut u64) -> i32;
    }
    let ticks = u64::try_from(millis.checked_add(11644473600000)?)
        .ok()?
        .checked_mul(10000)?;
    let mut utc = [0; 8];
    let mut local = [0; 8];
    let mut adjusted = 0;
    // A null zone selects the operating system's current dynamic time zone.
    unsafe {
        if FileTimeToSystemTime(&ticks, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &utc, &mut local) == 0
            || SystemTimeToFileTime(&local, &mut adjusted) == 0
        {
            return None;
        }
    }
    Some((adjusted / 10000000) as i64 - (ticks / 10000000) as i64)
}

#[cfg(not(any(windows, all(target_os = "linux", target_pointer_width = "64"))))]
fn local_offset_seconds(_: i64) -> Option<i64> {
    None
}

#[no_mangle]
pub extern "C" fn nova_clock_local_offset(millis: i64) -> i64 {
    match local_offset_seconds(millis) {
        Some(seconds) if seconds % 60 == 0 && (-86399..=86399).contains(&seconds) => seconds / 60,
        _ => i64::MIN,
    }
}

#[no_mangle]
pub extern "C" fn nova_clock_wall_now() -> i64 {
    unix_milliseconds(std::time::SystemTime::now())
}

#[cfg(target_os = "linux")]
fn system_random(mut bytes: &mut [u8]) -> i32 {
    extern "C" {
        fn getrandom(buffer: *mut u8, length: usize, flags: u32) -> isize;
    }
    while !bytes.is_empty() {
        let count = unsafe { getrandom(bytes.as_mut_ptr(), bytes.len(), 0) };
        match count {
            1.. => bytes = &mut bytes[count as usize..],
            0 => return -1,
            _ => {
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::Interrupted {
                    return error.raw_os_error().unwrap_or(-1);
                }
            }
        }
    }
    0
}

#[cfg(windows)]
fn system_random(bytes: &mut [u8]) -> i32 {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(algorithm: *mut u8, buffer: *mut u8, length: u32, flags: u32) -> i32;
    }
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
    for chunk in bytes.chunks_mut(u32::MAX as usize) {
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                chunk.as_mut_ptr(),
                chunk.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status < 0 {
            return status;
        }
    }
    0
}

#[cfg(not(any(windows, target_os = "linux")))]
fn system_random(_: &mut [u8]) -> i32 {
    -1
}

fn fill_random_using(
    destination: &mut [u8],
    source: (u32, u32, u32),
    fill: impl FnOnce(&mut [u8]) -> i32,
) -> i32 {
    if destination.is_empty() {
        return 0;
    }
    let mut pending = allocate(destination.len(), source.0, source.1, source.2);
    pending.resize(destination.len(), 0);
    let status = fill(&mut pending);
    if status == 0 {
        destination.copy_from_slice(&pending);
    }
    status
}

/// Return zero on success, or the OS error code with the destination intact.
///
/// # Safety
/// The buffer must be exclusively borrowed and contain `length` initialized bytes.
#[no_mangle]
pub unsafe extern "C" fn nova_random_fill_secure(
    buffer: *mut u8,
    length: u64,
    file: u32,
    start: u32,
    end: u32,
) -> i32 {
    if length == 0 {
        return 0;
    }
    if buffer.is_null() || length > isize::MAX as u64 {
        fatal("invalid random byte buffer", file, start, end);
    }
    let destination = unsafe { std::slice::from_raw_parts_mut(buffer, length as usize) };
    fill_random_using(destination, (file, start, end), system_random)
}

pub struct NovaFile {
    references: std::cell::Cell<usize>,
    file: std::cell::RefCell<Option<std::fs::File>>,
}

fn packed_io_error(error: io::Error) -> u64 {
    let kind = match error.kind() {
        io::ErrorKind::InvalidInput => 1,
        io::ErrorKind::NotFound => 2,
        io::ErrorKind::PermissionDenied => 3,
        io::ErrorKind::AlreadyExists => 4,
        io::ErrorKind::Interrupted => 5,
        io::ErrorKind::BrokenPipe => 7,
        _ => 6,
    };
    let native = error.raw_os_error().unwrap_or(0) as u32;
    (u64::from(native) << 32) | kind
}

/// # Safety
/// A non-null pointer must name a live file owner.
#[no_mangle]
pub unsafe extern "C" fn nova_file_retain(owner: *mut NovaFile) {
    if let Some(owner) = unsafe { owner.as_ref() } {
        let references = owner
            .references
            .get()
            .checked_add(1)
            .unwrap_or_else(|| std::process::abort());
        owner.references.set(references);
    }
}

unsafe fn release_file(owner: *mut NovaFile) {
    if let Some(allocation) = unsafe { owner.as_ref() } {
        let references = allocation.references.get();
        if references == 1 {
            unsafe {
                std::ptr::drop_in_place(owner);
                std::alloc::dealloc(owner.cast(), std::alloc::Layout::new::<NovaFile>());
            }
        } else {
            allocation.references.set(references - 1);
        }
    }
}

/// # Safety
/// The slot must hold a live reference to a file or null.
#[no_mangle]
pub unsafe extern "C" fn nova_file_element_retain(slot: *mut *mut NovaFile) {
    unsafe { nova_file_retain(slot.read()) };
}

/// # Safety
/// The slot must hold a file reference the caller relinquishes or null.
#[no_mangle]
pub unsafe extern "C" fn nova_file_element_release(slot: *mut *mut NovaFile) {
    unsafe { release_file(slot.read()) };
}

/// # Safety
/// The path must be a live UTF-8 buffer. The output must be writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_file_open(
    out: *mut *mut NovaFile,
    path: *const u8,
    length: u64,
    mode: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    let path = unsafe {
        bytes(
            NovaString {
                ptr: path,
                len: length,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    if path.is_empty() || path.contains(&0) {
        return packed_io_error(io::ErrorKind::InvalidInput.into());
    }
    let path =
        std::str::from_utf8(path).unwrap_or_else(|_| fatal("invalid UTF-8 path", file, start, end));
    let mut options = std::fs::OpenOptions::new();
    match mode {
        0 => options.read(true),
        1 => options.write(true).create(true).truncate(true),
        2 => options.append(true).create(true),
        _ => return packed_io_error(io::ErrorKind::InvalidInput.into()),
    };
    let value = match options.open(path) {
        Ok(value) => value,
        Err(error) => return packed_io_error(error),
    };
    let owner =
        unsafe { std::alloc::alloc(std::alloc::Layout::new::<NovaFile>()) }.cast::<NovaFile>();
    if owner.is_null() {
        fatal("File allocation failed", file, start, end);
    }
    unsafe {
        owner.write(NovaFile {
            references: std::cell::Cell::new(1),
            file: std::cell::RefCell::new(Some(value)),
        });
        out.write(owner);
    }
    0
}

#[cfg(target_os = "linux")]
fn close_file(file: std::fs::File) -> io::Result<()> {
    use std::os::fd::IntoRawFd;
    extern "C" {
        fn close(fd: i32) -> i32;
    }
    // Linux releases the fd even when close reports an I/O error.
    if unsafe { close(file.into_raw_fd()) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn close_file(file: std::fs::File) -> io::Result<()> {
    use std::os::windows::io::IntoRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    }
    if unsafe { CloseHandle(file.into_raw_handle()) } != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn close_file(file: std::fs::File) -> io::Result<()> {
    drop(file);
    Err(io::ErrorKind::Unsupported.into())
}

/// # Safety
/// The caller relinquishes a live reference to the file.
#[no_mangle]
pub unsafe extern "C" fn nova_file_close(owner: *mut NovaFile) -> u64 {
    let file = unsafe { owner.as_ref() }.and_then(|owner| owner.file.borrow_mut().take());
    let result = file
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))
        .and_then(close_file);
    unsafe { release_file(owner) };
    result.err().map_or(0, packed_io_error)
}

unsafe fn with_file<T>(
    owner: *mut NovaFile,
    operation: impl FnOnce(&mut std::fs::File) -> io::Result<T>,
) -> io::Result<T> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    let owner = unsafe { owner.as_ref() }.ok_or_else(invalid)?;
    let mut file = owner.file.borrow_mut();
    operation(file.as_mut().ok_or_else(invalid)?)
}

fn io_buffer_length(buffer: *const u8, length: u64, source: (u32, u32, u32)) -> usize {
    if length > isize::MAX as u64 || (length != 0 && buffer.is_null()) {
        fatal("invalid I/O byte buffer", source.0, source.1, source.2);
    }
    length as usize
}

unsafe fn io_count(out: *mut u64, result: io::Result<usize>) -> u64 {
    match result {
        Ok(count) => {
            unsafe { out.write(count as u64) };
            0
        }
        Err(error) => packed_io_error(error),
    }
}

unsafe fn read_into(
    out: *mut u64,
    buffer: *mut u8,
    length: u64,
    source: (u32, u32, u32),
    read: impl FnOnce(&mut [u8]) -> io::Result<usize>,
) -> u64 {
    let length = io_buffer_length(buffer, length, source);
    let data = if length == 0 {
        &mut []
    } else {
        unsafe { std::slice::from_raw_parts_mut(buffer, length) }
    };
    unsafe { io_count(out, read(data)) }
}

unsafe fn write_from(
    out: *mut u64,
    buffer: *const u8,
    length: u64,
    source: (u32, u32, u32),
    write: impl FnOnce(&[u8]) -> io::Result<usize>,
) -> u64 {
    let length = io_buffer_length(buffer, length, source);
    let data = if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(buffer, length) }
    };
    unsafe { io_count(out, write(data)) }
}

/// # Safety
/// The file must be live, the destination must be exclusively borrowed, and the
/// count output must be writable and disjoint from the destination.
#[no_mangle]
pub unsafe extern "C" fn nova_file_read(
    out: *mut u64,
    owner: *mut NovaFile,
    buffer: *mut u8,
    length: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    use std::io::Read;
    unsafe {
        read_into(out, buffer, length, (file, start, end), |data| {
            with_file(owner, |file| file.read(data))
        })
    }
}

/// # Safety
/// The file and source bytes must be live. The count output must be writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_file_write(
    out: *mut u64,
    owner: *mut NovaFile,
    buffer: *const u8,
    length: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    unsafe {
        write_from(out, buffer, length, (file, start, end), |data| {
            with_file(owner, |file| file.write(data))
        })
    }
}

/// # Safety
/// The file must be live.
#[no_mangle]
pub unsafe extern "C" fn nova_file_flush(owner: *mut NovaFile) -> u64 {
    unsafe { with_file(owner, |file| file.sync_all()) }
        .err()
        .map_or(0, packed_io_error)
}

/// # Safety
/// The destination must be an exclusive byte buffer. The count output must be disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_stream_read(
    out: *mut u64,
    buffer: *mut u8,
    length: u64,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    use std::io::Read;
    unsafe {
        read_into(out, buffer, length, (file, start, end), |data| {
            io::stdin().lock().read(data)
        })
    }
}

/// # Safety
/// The source bytes must remain live. The count output must be writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn nova_stream_write(
    out: *mut u64,
    buffer: *const u8,
    length: u64,
    stderr: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    unsafe {
        write_from(out, buffer, length, (file, start, end), |data| {
            if stderr != 0 {
                io::stderr().lock().write(data)
            } else {
                io::stdout().lock().write(data)
            }
        })
    }
}

#[no_mangle]
pub extern "C" fn nova_stream_flush(stderr: u32) -> u64 {
    let result = if stderr != 0 {
        io::stderr().lock().flush()
    } else {
        io::stdout().lock().flush()
    };
    result.err().map_or(0, packed_io_error)
}

#[no_mangle]
pub unsafe extern "C" fn nova_print(ptr: *const u8, len: u64, file: u32, start: u32, end: u32) {
    // Preserve the stdout-only path for legacy callers. Forwarding to
    // nova_output would pull in stderr and dynamic writer dispatch at O0.
    let value = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    let mut output = io::stdout().lock();
    if output.write_all(value).is_err()
        || output.write_all(b"\n").is_err()
        || output.flush().is_err()
    {
        fatal("stdout write failed", file, start, end)
    }
}

// Bit 0 appends LF. Bit 1 selects stderr. Keep a single lock per call.
#[no_mangle]
pub unsafe extern "C" fn nova_output(
    ptr: *const u8,
    len: u64,
    mode: u32,
    file: u32,
    start: u32,
    end: u32,
) {
    if mode == 4 {
        let stdout = io::stdout().lock().flush();
        let stderr = io::stderr().lock().flush();
        if stdout.is_err() {
            fatal("stdout flush failed", file, start, end)
        }
        if stderr.is_err() {
            fatal("stderr flush failed", file, start, end)
        }
        return;
    }
    let value = unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    if mode == 5 {
        fatal(String::from_utf8_lossy(value), file, start, end)
    }
    let write = |output: &mut dyn Write| -> io::Result<()> {
        output.write_all(value)?;
        if mode & 1 != 0 {
            output.write_all(b"\n")?;
        }
        output.flush()
    };
    if mode & 2 == 0 {
        if write(&mut io::stdout().lock()).is_err() {
            fatal("stdout write failed", file, start, end)
        }
    } else if write(&mut io::stderr().lock()).is_err() {
        fatal("stderr write failed", file, start, end)
    }
}
#[no_mangle]
pub unsafe extern "C" fn nova_format_time(
    out: *mut NovaString,
    bits: u64,
    timestamp: u32,
    file: u32,
    start: u32,
    end: u32,
) {
    let text = if timestamp == 0 {
        format!("{bits}ns")
    } else {
        format!("{}ms", bits as i64)
    };
    unsafe { out.write(own_string(text.into_bytes(), file, start, end)) };
}

#[no_mangle]
pub unsafe extern "C" fn nova_format_int(
    out: *mut NovaString,
    value: i32,
    file: u32,
    start: u32,
    end: u32,
) {
    let mut buffer = [0u8; 12];
    let mut position = buffer.len();
    let mut magnitude = (value as i64).unsigned_abs();
    loop {
        position -= 1;
        buffer[position] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 {
            break;
        }
    }
    if value < 0 {
        position -= 1;
        buffer[position] = b'-';
    }
    let mut text = allocate(buffer.len() - position, file, start, end);
    text.extend_from_slice(&buffer[position..]);
    let result = own_string(text, file, start, end);
    unsafe { out.write(result) }
}
fn decimal_digits(buffer: &mut [u8], mut magnitude: u64, negative: bool, width: usize) -> &[u8] {
    let mut position = buffer.len();
    loop {
        position -= 1;
        buffer[position] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 {
            break;
        }
    }
    while buffer.len() - position + usize::from(negative) < width {
        position -= 1;
        buffer[position] = b'0';
    }
    if negative {
        position -= 1;
        buffer[position] = b'-';
    }
    &buffer[position..]
}

fn format_wide(magnitude: u64, negative: bool, file: u32, start: u32, end: u32) -> NovaString {
    let mut buffer = [0u8; 21];
    let digits = decimal_digits(&mut buffer, magnitude, negative, 0);
    let mut text = allocate(digits.len(), file, start, end);
    text.extend_from_slice(digits);
    own_string(text, file, start, end)
}

/// # Safety
/// The caller supplies separate writable output and 64-byte scratch storage.
/// Scratch remains live through nova_concat, which copies this borrowed part.
#[no_mangle]
pub unsafe extern "C" fn nova_format_padded(
    out: *mut NovaString,
    scratch: *mut u8,
    bits: u64,
    signed: u32,
    width: u32,
) {
    let negative = signed != 0 && (bits as i64) < 0;
    let magnitude = if negative {
        (bits as i64).unsigned_abs()
    } else {
        bits
    };
    let mut buffer = [0u8; 64];
    let digits = decimal_digits(&mut buffer, magnitude, negative, width.min(64) as usize);
    unsafe {
        std::ptr::copy_nonoverlapping(digits.as_ptr(), scratch, digits.len());
        out.write(NovaString {
            ptr: scratch,
            len: digits.len() as u64,
            owner: std::ptr::null_mut(),
        });
    }
}
/// Safety: out points to writable NovaString storage owned by generated code.
#[no_mangle]
pub unsafe extern "C" fn nova_format_char(
    out: *mut NovaString,
    value: u32,
    file: u32,
    start: u32,
    end: u32,
) {
    let scalar =
        char::from_u32(value).unwrap_or_else(|| fatal("invalid char scalar", file, start, end));
    let mut buffer = [0u8; 4];
    let encoded = scalar.encode_utf8(&mut buffer).as_bytes();
    let mut text = allocate(encoded.len(), file, start, end);
    text.extend_from_slice(encoded);
    unsafe { out.write(own_string(text, file, start, end)) }
}
#[no_mangle]
pub unsafe extern "C" fn nova_format_i64(
    out: *mut NovaString,
    value: i64,
    file: u32,
    start: u32,
    end: u32,
) {
    unsafe {
        out.write(format_wide(
            value.unsigned_abs(),
            value < 0,
            file,
            start,
            end,
        ))
    }
}
#[no_mangle]
pub unsafe extern "C" fn nova_format_u64(
    out: *mut NovaString,
    value: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    unsafe { out.write(format_wide(value, false, file, start, end)) }
}
#[no_mangle]
pub unsafe extern "C" fn nova_format_bool(out: *mut NovaString, value: i32) {
    let text: &'static [u8] = if value == 0 { b"false" } else { b"true" };
    unsafe {
        out.write(NovaString {
            ptr: text.as_ptr(),
            len: text.len() as u64,
            owner: std::ptr::null_mut(),
        })
    }
}
// Fallible formatting preserves the runtime's source-located allocation policy.
struct FloatText(Vec<u8>);
impl std::fmt::Write for FloatText {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0
            .try_reserve(text.len())
            .map_err(|_| std::fmt::Error)?;
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}
fn float_text(
    arguments: std::fmt::Arguments<'_>,
    bits: u64,
    width: u32,
    file: u32,
    start: u32,
    end: u32,
) -> NovaString {
    let mut text = FloatText(Vec::new());
    if std::fmt::write(&mut text, arguments).is_err() {
        fatal("String allocation failed", file, start, end);
    }
    decimal_even_tie(&mut text.0, bits, width, file, start, end);
    own_string(text.0, file, start, end)
}
// Rust's shortest Display candidate rounds decimal ties upward. P09 requires
// the even decimal coefficient. Detect exact midpoint equality with integers:
// M*2^(E+1) == (2*C +/- 1)*10^K. Powers of 2 and 5 are cancelled separately,
// avoiding host arithmetic, approximate comparisons and large integers.
fn decimal_midpoint(
    mut mantissa: u64,
    exponent: i32,
    mut twice_coefficient: u64,
    place: i32,
) -> bool {
    let left_twos = mantissa.trailing_zeros() as i32;
    let right_twos = twice_coefficient.trailing_zeros() as i32;
    mantissa >>= left_twos;
    twice_coefficient >>= right_twos;
    if exponent + 1 + left_twos != place + right_twos {
        return false;
    }
    if place >= 0 {
        for _ in 0..place {
            if mantissa % 5 != 0 {
                return false;
            }
            mantissa /= 5;
        }
    } else {
        for _ in place..0 {
            if twice_coefficient % 5 != 0 {
                return false;
            }
            twice_coefficient /= 5;
        }
    }
    mantissa == twice_coefficient
}
fn decimal_even_tie(text: &mut Vec<u8>, bits: u64, width: u32, file: u32, start: u32, end: u32) {
    let negative = text.first() == Some(&b'-');
    let start_digit = usize::from(negative);
    if !text.get(start_digit).is_some_and(u8::is_ascii_digit) {
        return;
    }
    let point = text.iter().position(|&b| b == b'.').unwrap_or(text.len());
    let last = text.iter().rposition(|&b| b.is_ascii_digit() && b != b'0');
    let Some(last) = last else {
        return;
    };
    let mut coefficient = 0u64;
    for &byte in &text[start_digit..=last] {
        if byte == b'.' {
            continue;
        }
        coefficient = coefficient * 10 + u64::from(byte - b'0');
    }
    if coefficient % 2 == 0 {
        return;
    }
    let place = point as i32 - last as i32 - if last < point { 1 } else { 0 };
    let (p, bias, fraction_mask, exponent_mask) = if width == 32 {
        (23, 127, 0x7fffff, 0xff)
    } else {
        (52, 1023, 0xfffffffffffff, 0x7ff)
    };
    let encoded_exponent = ((bits >> p) & exponent_mask) as i32;
    let mantissa = (bits & fraction_mask) | if encoded_exponent == 0 { 0 } else { 1 << p };
    if mantissa == 0 || encoded_exponent == exponent_mask as i32 {
        return;
    }
    let exponent = encoded_exponent.max(1) - bias - p;
    let adjusted = if decimal_midpoint(mantissa, exponent, coefficient * 2 - 1, place) {
        coefficient - 1
    } else if decimal_midpoint(mantissa, exponent, coefficient * 2 + 1, place) {
        coefficient + 1
    } else {
        return;
    };
    // Fixed decimal has at most 326 characters for binary64. Reserve before
    // modifying so every subsequent write is allocation-free.
    if text.try_reserve(768).is_err() {
        fatal("String allocation failed", file, start, end);
    }
    text.clear();
    if negative {
        text.push(b'-');
    }
    let mut digits = [0u8; 20];
    let mut at = digits.len();
    let mut value = adjusted;
    while value != 0 {
        at -= 1;
        digits[at] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    let digits = &digits[at..];
    let decimal_point = digits.len() as i32 + place;
    if decimal_point <= 0 {
        text.extend_from_slice(b"0.");
        for _ in decimal_point..0 {
            text.push(b'0');
        }
        text.extend_from_slice(digits);
    } else {
        for (i, &byte) in digits.iter().enumerate() {
            if i as i32 == decimal_point {
                text.push(b'.');
            }
            text.push(byte);
        }
        for _ in digits.len() as i32..decimal_point {
            text.push(b'0');
        }
    }
    if text.contains(&b'.') {
        while text.last() == Some(&b'0') {
            text.pop();
        }
        if text.last() == Some(&b'.') {
            text.pop();
        }
    }
}
/// Safety: out points to writable NovaString storage owned by generated code.
#[no_mangle]
pub unsafe extern "C" fn nova_format_f32(
    out: *mut NovaString,
    bits: u32,
    file: u32,
    start: u32,
    end: u32,
) {
    let value = f32::from_bits(bits);
    unsafe {
        out.write(float_text(
            format_args!("{value}"),
            u64::from(bits),
            32,
            file,
            start,
            end,
        ));
    }
}
/// Safety: out points to writable NovaString storage owned by generated code.
#[no_mangle]
pub unsafe extern "C" fn nova_format_f64(
    out: *mut NovaString,
    bits: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    let value = f64::from_bits(bits);
    unsafe {
        out.write(float_text(
            format_args!("{value}"),
            bits,
            64,
            file,
            start,
            end,
        ));
    }
}

pub fn initialize_float_environment() {
    #[cfg(target_arch = "x86_64")]
    {
        let current = 0x1f80u32; // RN, gradual underflow, all exceptions masked.
        unsafe {
            std::arch::asm!("ldmxcsr [{pointer}]", pointer = in(reg) &current, options(nostack));
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    fatal("unsupported float host", 0, 0, 0);
}
/// Safety: each part transfers one reference to a live string to this call. The
/// writable output slot is disjoint from the parts.
#[no_mangle]
pub unsafe extern "C" fn nova_concat(
    out: *mut NovaString,
    parts: *const NovaString,
    count: u64,
    file: u32,
    start: u32,
    end: u32,
) {
    if count > isize::MAX as u64 / std::mem::size_of::<NovaString>() as u64 {
        fatal("String component count overflow", file, start, end)
    }
    let parts = if count == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(parts, count as usize) }
    };
    let mut length = 0usize;
    for &part in parts {
        let value = unsafe { bytes(part, file, start, end) };
        // Keep length within the allocation limit before adding each part.
        if value.len() > isize::MAX as usize - length {
            fatal("String length overflow", file, start, end);
        }
        length += value.len();
    }
    let mut text = allocate(length, file, start, end);
    for &part in parts {
        text.extend_from_slice(unsafe { bytes(part, file, start, end) });
    }
    let result = own_string(text, file, start, end);
    for part in parts.iter().rev() {
        unsafe { nova_string_release(part.owner.cast()) };
    }
    unsafe { out.write(result) }
}
extern "C" {
    fn nova_stage_a_entry();
}

// A relocation from the executable entry point checks the ABI at link time.
#[no_mangle]
pub extern "C" fn nova_runtime_abi_v2() {}
fn main() {
    initialize_float_environment();
    // Link-time bridge is generated only after checking main() -> Unit.
    unsafe { nova_stage_a_entry() };
}

#[cfg(test)]
#[path = "string_bench.rs"]
mod string_bench;

/// # Safety
/// Owner must be a live file and out must be a separate writable u64.
#[no_mangle]
pub unsafe extern "C" fn nova_file_cursor(
    out: *mut u64,
    owner: *mut NovaFile,
    offset: u64,
    mode: u32,
) -> u64 {
    use std::io::{Seek, SeekFrom};
    let result = unsafe {
        with_file(owner, |f| match mode {
            0 => f.seek(SeekFrom::Start(offset)),
            1 => f.stream_position(),
            2 => f.metadata().map(|m| m.len()),
            _ => Err(io::ErrorKind::InvalidInput.into()),
        })
    };
    match result {
        Ok(value) => {
            unsafe { out.write(value) };
            0
        }
        Err(e) => packed_io_error(e),
    }
}

fn normalize_path(path: &std::path::Path) -> std::path::PathBuf {
    use std::path::{Component, PathBuf};
    let mut result = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(result.components().next_back(), Some(Component::Normal(_))) =>
            {
                result.pop();
            }
            Component::ParentDir if result.has_root() => {}
            _ => result.push(c.as_os_str()),
        }
    }
    if result.as_os_str().is_empty() {
        result.push(".");
    }
    result
}
fn relative_path(
    base: &std::path::Path,
    target: &std::path::Path,
) -> io::Result<std::path::PathBuf> {
    use std::path::{Component, PathBuf};
    let base = normalize_path(&std::path::absolute(base)?);
    let target = normalize_path(&std::path::absolute(target)?);
    let mut from = base.components().peekable();
    let mut to = target.components().peekable();
    while from.peek().is_some() && from.peek() == to.peek() {
        from.next();
        to.next();
    }
    let mut result = PathBuf::new();
    for part in from {
        if !matches!(part, Component::Normal(_)) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        result.push("..");
    }
    for part in to {
        if !matches!(part, Component::Normal(_)) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        result.push(part.as_os_str());
    }
    if result.as_os_str().is_empty() {
        result.push(".");
    }
    Ok(result)
}

/// # Safety
/// Path operations require writable NovaString storage, or one byte for predicates.
/// Create and exists require a file pointer slot and byte slot respectively.
/// Path and text inputs are borrowed for the call. Mode 4 takes a live byte
/// array handle. Reads require an aligned string or array output slot.
#[no_mangle]
pub unsafe extern "C" fn nova_file_path(
    out: *mut u8,
    path: *const u8,
    len: u64,
    input: *mut u8,
    size: u64,
    mode: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    if mode == 6 {
        return unsafe { nova_file_open(out.cast(), path, len, 1, file, start, end) };
    }
    let raw = |ptr, len| unsafe {
        bytes(
            NovaString {
                ptr,
                len,
                owner: std::ptr::null_mut(),
            },
            file,
            start,
            end,
        )
    };
    let run = || -> io::Result<()> {
        if matches!(mode, 19 | 20) {
            let dir = if mode == 19 {
                std::env::current_dir()?
            } else {
                std::env::temp_dir()
            };
            let text = dir
                .into_os_string()
                .into_string()
                .map_err(|_| io::ErrorKind::InvalidData)?;
            unsafe {
                out.cast::<NovaString>()
                    .write(own_string(text.into_bytes(), file, start, end))
            };
            return Ok(());
        }
        let path = raw(path, len);
        if path.is_empty() || path.contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let path = std::str::from_utf8(path).map_err(|_| io::ErrorKind::InvalidInput)?;
        let own = |v| own_string(v, file, start, end);
        match mode {
            0 => {
                let text = std::fs::read_to_string(path)?;
                unsafe { out.cast::<NovaString>().write(own(text.into_bytes())) };
            }
            1 => {
                let data = std::fs::read(path)?;
                let length = data.len() as u64;
                let handle = nova_array_new(length, 1, file, start, end);
                if length != 0 {
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            data.as_ptr(),
                            nova_array_data(handle),
                            data.len(),
                        );
                    }
                }
                unsafe {
                    out.cast::<NovaArguments>().write(NovaArguments {
                        handle,
                        length,
                        capacity: length,
                    })
                };
            }
            2 => {
                let text = std::fs::read_to_string(path)?;
                let lines = string_array(
                    text.lines().map(|s| own(s.as_bytes().to_vec())),
                    text.lines().count() as u64,
                    file,
                    start,
                    end,
                );
                unsafe { out.cast::<NovaArguments>().write(lines) };
            }
            3 => std::fs::write(path, raw(input, size))?,
            4 => std::fs::write(path, unsafe { utf8_input(input, size, file, start, end) })?,
            5 => std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?
                .write_all(raw(input, size))?,
            7 | 13 => {
                let exists = match std::fs::metadata(path) {
                    Ok(meta) => {
                        if mode == 13 {
                            meta.is_dir()
                        } else {
                            meta.is_file()
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                    Err(e) => return Err(e),
                };
                unsafe { out.write(u8::from(exists)) };
            }
            8 | 9 => {
                let dest = std::str::from_utf8(raw(input, size))
                    .map_err(|_| io::ErrorKind::InvalidInput)?;
                if dest.is_empty()
                    || dest.contains('\0')
                    || !std::fs::symlink_metadata(path)?.is_file()
                {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                if mode == 8 {
                    let mut source = std::fs::File::open(path)?;
                    let mut target = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(dest)?;
                    io::copy(&mut source, &mut target)?;
                } else {
                    std::fs::rename(path, dest)?;
                }
            }
            10 => std::fs::remove_file(path)?,
            11 => std::fs::create_dir(path)?,
            12 => std::fs::create_dir_all(path)?,
            14..=16 => {
                let mut names = Vec::new();
                for entry in std::fs::read_dir(path)? {
                    let entry = entry?;
                    if (mode == 15 && !entry.file_type()?.is_file())
                        || (mode == 16 && !entry.file_type()?.is_dir())
                    {
                        continue;
                    }
                    names.push(
                        entry
                            .file_name()
                            .into_string()
                            .map_err(|_| io::ErrorKind::InvalidData)?,
                    );
                }
                names.sort_unstable();
                let count = names.len() as u64;
                let result = string_array(
                    names.into_iter().map(|s| own(s.into_bytes())),
                    count,
                    file,
                    start,
                    end,
                );
                unsafe { out.cast::<NovaArguments>().write(result) };
            }
            17 => std::fs::remove_dir(path)?,
            18 => std::fs::remove_dir_all(path)?,
            29 | 30 => {
                let absolute = std::path::Path::new(path).is_absolute();
                unsafe { out.write(u8::from(absolute == (mode == 29))) };
            }
            21..=28 | 31..=33 => {
                use std::path::{Path, PathBuf};
                let p = Path::new(path);
                let second = || -> io::Result<&str> {
                    let text = std::str::from_utf8(raw(input, size))
                        .map_err(|_| io::ErrorKind::InvalidInput)?;
                    if text.contains('\0') || (mode != 28 && text.is_empty()) {
                        return Err(io::ErrorKind::InvalidInput.into());
                    }
                    Ok(text)
                };
                let value = match mode {
                    21 | 22 => p.join(second()?),
                    23 => normalize_path(p),
                    24 => p.parent().ok_or(io::ErrorKind::InvalidInput)?.to_owned(),
                    25 => PathBuf::from(p.file_name().ok_or(io::ErrorKind::InvalidInput)?),
                    26 => PathBuf::from(p.file_stem().ok_or(io::ErrorKind::InvalidInput)?),
                    27 => PathBuf::from(p.extension().unwrap_or_default()),
                    28 => {
                        let ext = second()?;
                        if ext.contains(std::path::is_separator) || p.file_name().is_none() {
                            return Err(io::ErrorKind::InvalidInput.into());
                        }
                        p.with_extension(ext)
                    }
                    31 => std::path::absolute(p)?,
                    32 => relative_path(p, Path::new(second()?))?,
                    33 => p.canonicalize()?,
                    _ => unreachable!(),
                };
                let text = value
                    .into_os_string()
                    .into_string()
                    .map_err(|_| io::ErrorKind::InvalidData)?;
                unsafe { out.cast::<NovaString>().write(own(text.into_bytes())) };
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
        Ok(())
    };
    run().err().map_or(0, packed_io_error)
}

fn read_scalar(input: &mut impl io::BufRead) -> io::Result<Option<char>> {
    let mut bytes = [0; 4];
    let Some(&first) = input.fill_buf()?.first() else {
        return Ok(None);
    };
    input.consume(1);
    bytes[0] = first;
    let width = match first {
        0..=127 => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    for byte in &mut bytes[1..width] {
        match input.fill_buf()?.first() {
            Some(&next @ 0x80..=0xbf) => *byte = next,
            _ => return Err(io::ErrorKind::InvalidData.into()),
        }
        input.consume(1);
    }
    Ok(std::str::from_utf8(&bytes[..width])
        .map_err(|_| io::ErrorKind::InvalidData)?
        .chars()
        .next())
}

/// Zero means present, u64::MAX means EOF, other values encode IO errors.
/// # Safety
/// out must point to writable u32 storage for mode 1 or NovaString otherwise.
#[no_mangle]
pub unsafe extern "C" fn nova_stdin_text(
    out: *mut u8,
    mode: u32,
    file: u32,
    start: u32,
    end: u32,
) -> u64 {
    use std::io::{BufRead, Read};
    let mut input = io::stdin().lock();
    if mode == 1 {
        return match read_scalar(&mut input) {
            Ok(Some(ch)) => {
                unsafe { out.cast::<u32>().write(ch as u32) };
                0
            }
            Ok(None) => u64::MAX,
            Err(error) => packed_io_error(error),
        };
    }
    let mut text = String::new();
    let read = match mode {
        0 => input.read_line(&mut text),
        2 => input.read_to_string(&mut text),
        _ => return packed_io_error(io::ErrorKind::InvalidInput.into()),
    };
    match read {
        Ok(0) => return u64::MAX,
        Err(error) => return packed_io_error(error),
        Ok(_) => {}
    }
    if mode == 0 && text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    let value = own_string(text.into_bytes(), file, start, end);
    unsafe { out.cast::<NovaString>().write(value) };
    0
}

#[cfg(test)]
mod tests {
    #[test]
    fn time_display_signed_milliseconds() {
        for stamp in [-1i64, i64::MIN, 0] {
            let mut out = std::mem::MaybeUninit::uninit();
            unsafe {
                super::nova_format_time(out.as_mut_ptr(), stamp as u64, 1, 0, 0, 0);
                let text = out.assume_init();
                assert_eq!(super::bytes(text, 0, 0, 0), format!("{stamp}ms").as_bytes());
                super::nova_string_release(text.owner.cast());
            }
        }
    }
    use super::*;
    use std::cell::RefCell;

    #[cfg(target_os = "linux")]
    #[test]
    fn file_write_reports_a_short_send_without_retrying() {
        use std::os::{fd::OwnedFd, unix::net::UnixStream};

        let (sender, _receiver) = UnixStream::pair().unwrap();
        sender.set_nonblocking(true).unwrap();
        let file = std::fs::File::from(OwnedFd::from(sender));
        let mut owner = NovaFile {
            references: std::cell::Cell::new(1),
            file: RefCell::new(Some(file)),
        };
        let bytes = vec![61; 8 * 1024 * 1024];
        let mut count = 0;
        let status = unsafe {
            nova_file_write(
                &mut count,
                &mut owner,
                bytes.as_ptr(),
                bytes.len() as u64,
                0,
                0,
                0,
            )
        };
        assert_eq!(status, 0);
        assert!((1..bytes.len() as u64).contains(&count), "{count}");
    }

    #[test]
    fn file_close_releases_the_os_resource_even_with_a_retained_snapshot() {
        let name = format!(
            "nova-file-close-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(name);
        let path_text = path.to_str().unwrap();
        let mut owner = std::ptr::null_mut();
        unsafe {
            let status = nova_file_open(
                &mut owner,
                path_text.as_ptr(),
                path_text.len() as u64,
                1,
                0,
                0,
                0,
            );
            assert_eq!(status, 0);
            nova_file_retain(owner);
            assert_eq!(nova_file_close(owner), 0);
            assert!((*owner).file.borrow().is_none());
            assert_eq!((*owner).references.get(), 1);
            release_file(owner);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn random_failure_preserves_the_destination_even_after_a_partial_fill() {
        let mut bytes = [71, 72, 73, 74];
        let failed = fill_random_using(&mut bytes, (0, 0, 0), |buffer| {
            buffer[..2].fill(17);
            19
        });
        assert_eq!(failed, 19);
        assert_eq!(bytes, [71, 72, 73, 74]);
        let succeeded = fill_random_using(&mut bytes, (0, 0, 0), |buffer| {
            buffer.fill(17);
            0
        });
        assert_eq!(succeeded, 0);
        assert_eq!(bytes, [17; 4]);
        assert_eq!(
            fill_random_using(&mut [], (0, 0, 0), |_| panic!("empty fill")),
            0
        );
    }

    #[test]
    fn clock_values_keep_monotonic_and_signed_wall_domains_separate() {
        use std::time::{Duration, UNIX_EPOCH};

        let start = nova_clock_monotonic_now();
        let first = nova_clock_elapsed(start);
        let later_wall = unix_milliseconds(UNIX_EPOCH + Duration::from_millis(12));
        let earlier_wall = unix_milliseconds(UNIX_EPOCH - Duration::from_nanos(100));
        assert_eq!((later_wall, earlier_wall), (12, -1));
        assert_eq!(unix_milliseconds(UNIX_EPOCH), 0);
        assert!(nova_clock_elapsed(start) >= first);
        assert_eq!(nova_clock_elapsed(u64::MAX), 0);
    }

    #[test]
    fn atomic_orders_reject_invalid_operations_and_preserve_concurrent_updates() {
        let value = 0u64;
        let handle = unsafe { nova_shared_new((&value as *const u64).cast(), 8, 8, None, 0, 0, 0) };
        let address = handle as usize;
        let mut observed = 99;
        unsafe {
            assert_eq!(nova_atomic_load(handle, 2, &mut observed), 1);
            assert_eq!(nova_atomic_store(handle, 55, 1), 1);
            assert_eq!(nova_atomic_exchange(handle, 0, 55, 0, 1, &mut observed), 2);
            assert_eq!(observed, 99);
            assert_eq!(nova_atomic_load(handle, 0, &mut observed), 0);
            assert_eq!(observed, 0);
        }
        let comparisons = [
            [true, false, false, false, false],
            [true, true, false, false, false],
            [true, false, false, false, false],
            [true, true, false, false, false],
            [true, true, false, false, true],
        ];
        for (success, allowed_failures) in comparisons.into_iter().enumerate() {
            for (failure, allowed) in allowed_failures.into_iter().enumerate() {
                observed = 99;
                unsafe {
                    assert_eq!(nova_atomic_store(handle, 0, 0), 0);
                    let status = nova_atomic_exchange(
                        handle,
                        0,
                        1,
                        success as u32,
                        failure as u32,
                        &mut observed,
                    );
                    assert_eq!((status, observed), if allowed { (0, 0) } else { (2, 99) });
                    assert_eq!(nova_atomic_load(handle, 0, &mut observed), 0);
                    assert_eq!(observed, u64::from(allowed));
                }
            }
        }
        assert_eq!(unsafe { nova_atomic_store(handle, 0, 0) }, 0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(move || {
                    let handle = address as *mut u8;
                    for _ in 0..128 {
                        let mut old = 0;
                        loop {
                            let mut observed = 0;
                            let status = unsafe {
                                nova_atomic_exchange(handle, old, old + 1, 3, 1, &mut observed)
                            };
                            if status == 0 {
                                break;
                            }
                            assert_eq!(status, 1);
                            old = observed;
                        }
                    }
                });
            }
        });
        unsafe {
            assert_eq!(nova_atomic_load(handle, 1, &mut observed), 0);
            assert_eq!(observed, 8 * 128);
            assert_eq!(nova_atomic_store(handle, u64::MAX, 2), 0);
            assert_eq!(nova_atomic_load(handle, 4, &mut observed), 0);
            assert_eq!(observed, u64::MAX);
            nova_shared_release(handle);
        }
    }

    #[test]
    fn builder_edit_ranges_match_scalar_vector() {
        let sample = "A한🙂e\u{301}";
        let mut builder = NovaArguments {
            handle: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe {
            nova_builder_write(&mut builder, 3, std::ptr::null(), 32, 0, 0, 0);
            let reserved = builder.handle;
            for index in 0..=6 {
                for remove in 0..=6 {
                    builder.length = 0;
                    nova_builder_write(
                        &mut builder,
                        0,
                        sample.as_ptr(),
                        sample.len() as u64,
                        0,
                        0,
                        0,
                    );
                    let mut reference: Vec<_> = sample.chars().collect();
                    let ok = nova_builder_edit(
                        &mut builder,
                        0,
                        index,
                        std::ptr::null(),
                        remove,
                        0,
                        0,
                        0,
                    );
                    let valid = index + remove <= reference.len() as u64;
                    assert_eq!(ok, u32::from(valid));
                    if valid {
                        reference.drain(index as usize..(index + remove) as usize);
                    }
                    let inserted = "가🙂";
                    let ok = nova_builder_edit(
                        &mut builder,
                        1,
                        index,
                        inserted.as_ptr(),
                        inserted.len() as u64,
                        0,
                        0,
                        0,
                    );
                    let at = index as usize;
                    assert_eq!(ok, u32::from(at <= reference.len()));
                    if at <= reference.len() {
                        reference.splice(at..at, inserted.chars());
                    }
                    assert_eq!(builder.handle, reserved);
                    assert_eq!(builder.length as usize, reference.len());
                    let data = nova_array_data(builder.handle).cast::<u32>();
                    for (i, ch) in reference.iter().enumerate() {
                        assert_eq!(data.add(i).read(), *ch as u32);
                    }
                }
            }
            nova_array_release(builder.handle);
        }
    }

    #[test]
    fn builder_reuses_reserved_storage_until_shared() {
        let mut builder = NovaArguments {
            handle: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe {
            nova_builder_write(&mut builder, 3, std::ptr::null(), 64, 0, 0, 0);
            let reserved = builder.handle;
            for _ in 0..32 {
                nova_builder_write(&mut builder, 0, b"x".as_ptr(), 1, 0, 0, 0);
                assert_eq!(reserved, builder.handle);
            }
            nova_array_retain(reserved);
            nova_builder_write(&mut builder, 2, std::ptr::null(), 0x1f642, 0, 0, 0);
            assert_ne!(reserved, builder.handle);
            assert_eq!(builder.length, 33);
            assert_eq!(
                nova_array_data(builder.handle).cast::<u32>().add(32).read(),
                0x1f642
            );
            nova_array_release(reserved);
            nova_array_release(builder.handle);
        }
    }

    #[test]
    fn utf8_validation_borrows_input_and_agrees_with_decoder() {
        for sample in [
            &b""[..],
            b"a\0b",
            "한🙂".as_bytes(),
            &[0xf4, 0x8f, 0xbf, 0xbf],
            &[65, 0x80],
            &[0xc0, 0x80],
            &[0xed, 0xa0, 0x80],
            &[0xf4, 0x90, 0x80, 0x80],
            &[0xe2, 0x82],
        ] {
            let len = sample.len() as u64;
            let handle = nova_array_new(len, 1, 0, 0, 0);
            unsafe {
                if len != 0 {
                    std::ptr::copy_nonoverlapping(
                        sample.as_ptr(),
                        nova_array_data(handle),
                        sample.len(),
                    );
                }
                let valid = nova_string_is_valid_utf8(handle, len, 0, 0, 0);
                assert_eq!(utf8_input(handle, len, 0, 0, 0), sample);
                let mut out = std::mem::MaybeUninit::uninit();
                let offset = nova_string_from_utf8(out.as_mut_ptr(), handle, len, 0, 0, 0);
                nova_array_release(handle);
                assert_eq!(valid, u32::from(offset == u64::MAX));
                match std::str::from_utf8(sample) {
                    Ok(_) => {
                        assert_eq!(valid, 1);
                        let text = out.assume_init();
                        assert_eq!(bytes(text, 0, 0, 0), sample);
                        nova_string_release(text.owner.cast());
                    }
                    Err(error) => assert_eq!(offset, error.valid_up_to() as u64),
                }
            }
            assert_eq!(LIVE_STRINGS.get(), 0);
        }
    }

    #[test]
    fn scalar_ranges_agree_with_char_vectors_and_release_results() {
        for text in ["", "abc", "한🙂日", "e\u{301}\0ß👩‍💻"] {
            let scalars: Vec<char> = text.chars().collect();
            for first in 0..=scalars.len() + 1 {
                for second in 0..=scalars.len() + 1 {
                    for by_count in [false, true] {
                        let last = if by_count { first + second } else { second };
                        let expected = scalars.get(first..last);
                        let mut out = std::mem::MaybeUninit::uninit();
                        let status = unsafe {
                            nova_string_slice_scalars(
                                out.as_mut_ptr(),
                                text.as_ptr(),
                                text.len() as u64,
                                first as u64,
                                second as u64,
                                u32::from(by_count),
                                0,
                                0,
                                0,
                            )
                        };
                        assert_eq!(status, u32::from(expected.is_none()));
                        if let Some(chars) = expected {
                            let value = unsafe { out.assume_init() };
                            let reference: String = chars.iter().collect();
                            unsafe {
                                assert_eq!(bytes(value, 0, 0, 0), reference.as_bytes());
                                nova_string_release(value.owner.cast());
                            }
                        }
                        assert_eq!(LIVE_STRINGS.get(), 0);
                    }
                }
            }
        }
    }

    #[test]
    fn split_once_leaves_misses_empty_and_returns_independent_owners() {
        let input = own_string(b"a:b:c".to_vec(), 0, 0, 0);
        let mut left = std::mem::MaybeUninit::uninit();
        let mut right = std::mem::MaybeUninit::uninit();
        unsafe {
            let mut split = |sep: &[u8]| {
                nova_string_split_once(
                    left.as_mut_ptr(),
                    right.as_mut_ptr(),
                    input.ptr,
                    input.len,
                    sep.as_ptr(),
                    sep.len() as u64,
                    0,
                    0,
                    0,
                )
            };
            assert_eq!(split(b"!"), 0);
            assert_eq!(LIVE_STRINGS.get(), 1);
            assert_eq!(split(b":"), 1);
            nova_string_release(input.owner.cast());
            let (a, b) = (left.assume_init(), right.assume_init());
            assert_eq!(bytes(a, 0, 0, 0), b"a");
            nova_string_release(a.owner.cast());
            assert_eq!(bytes(b, 0, 0, 0), b"b:c");
            nova_string_release(b.owner.cast());
        }
        assert_eq!(LIVE_STRINGS.get(), 0);
    }

    #[test]
    fn split_fields_outlive_input_and_release_with_last_owner() {
        let source = own_string("a,,한".as_bytes().to_vec(), 0, 0, 0);
        let mut out = std::mem::MaybeUninit::uninit();
        unsafe {
            nova_string_split(
                out.as_mut_ptr(),
                source.ptr,
                source.len,
                b",".as_ptr(),
                1,
                0,
                0,
                0,
                0,
            );
            nova_string_release(source.owner.cast());
            let array = out.assume_init();
            assert_eq!(array.length, 3);
            nova_array_retain(array.handle);
            nova_array_release(array.handle);
            let slots = nova_array_data(array.handle).cast::<NovaString>();
            assert_eq!(bytes(*slots.add(2), 0, 0, 0), "한".as_bytes());
            assert_eq!(LIVE_STRINGS.get(), 2);
            nova_array_release(array.handle);
        }
        assert_eq!(LIVE_STRINGS.get(), 0);
    }

    #[test]
    fn argument_strings_release_only_after_the_last_array_owner() {
        let empty = arguments(std::iter::empty(), 0, 0, 0);
        assert!(empty.handle.is_null());
        assert_eq!(empty.length, 0);
        let array = arguments(
            ["one", "", "한글"]
                .into_iter()
                .map(std::ffi::OsString::from),
            0,
            0,
            0,
        );
        assert_eq!((array.length, array.capacity), (3, 3));
        unsafe {
            let slots = nova_array_data(array.handle).cast::<NovaString>();
            assert_eq!(bytes(*slots.add(2), 0, 0, 0), "한글".as_bytes());
            nova_array_retain(array.handle);
            nova_array_release(array.handle);
            assert_eq!(LIVE_STRINGS.get(), 2);
            nova_array_release(array.handle);
        }
        assert_eq!(LIVE_STRINGS.get(), 0);
    }

    #[test]
    fn interpolation_releases_its_parts_and_preserves_a_retained_alias() {
        let left = own_string(b"left".to_vec(), 0, 0, 0);
        let right = own_string(b"right".to_vec(), 0, 0, 0);
        let mut out = std::mem::MaybeUninit::<NovaString>::uninit();
        unsafe {
            nova_string_retain(left.owner.cast());
            nova_concat(out.as_mut_ptr(), [left, right].as_ptr(), 2, 0, 0, 0);
            let result = out.assume_init();
            assert_eq!(bytes(result, 0, 0, 0), b"leftright");
            assert_eq!(bytes(left, 0, 0, 0), b"left");
            assert_eq!(LIVE_STRINGS.get(), 2);
            nova_string_release(result.owner.cast());
            nova_string_release(left.owner.cast());
        }
        assert_eq!(LIVE_STRINGS.get(), 0);
    }

    thread_local! {
        static SLOT_EVENTS: RefCell<Vec<(bool, u64)>> = const { RefCell::new(Vec::new()) };
    }

    #[repr(C)]
    struct TestSlot {
        first: u64,
        id: u64,
    }

    unsafe extern "C" fn retain_slot(slot: *mut u8) {
        let id = unsafe { (*slot.cast::<TestSlot>()).id };
        SLOT_EVENTS.with(|events| events.borrow_mut().push((true, id)));
    }

    unsafe extern "C" fn release_slot(slot: *mut u8) {
        let id = unsafe { (*slot.cast::<TestSlot>()).id };
        SLOT_EVENTS.with(|events| events.borrow_mut().push((false, id)));
    }

    #[test]
    fn array_storage_preserves_aligned_pointer_values_after_detach_and_growth() {
        let left = Box::new(21u64);
        let right = Box::new(42u64);
        let alignment = std::mem::align_of::<*const u64>();
        let stride = std::mem::size_of::<*const u64>() as u64;
        unsafe {
            let original = nova_array_new(1, stride, 0, 0, 0);
            let original_data = nova_array_data(original).cast::<*const u64>();
            assert_eq!(original_data.align_offset(alignment), 0);
            original_data.write(std::ptr::from_ref(left.as_ref()));
            nova_array_retain(original);

            let detached = nova_array_prepare_write(original, 1, 1, 1, stride, None, None, 0, 0, 0);
            let detached_data = nova_array_data(detached).cast::<*const u64>();
            assert_ne!(original_data, detached_data);
            assert_eq!(detached_data.align_offset(alignment), 0);
            assert_eq!(*detached_data.read(), 21);
            detached_data.write(std::ptr::from_ref(right.as_ref()));
            assert_eq!(*original_data.read(), 21);
            nova_array_release(original);

            let grown = nova_array_reserve(detached, 1, 1, 4, stride, None, None, 0, 0, 0);
            let grown_data = nova_array_data(grown).cast::<*const u64>();
            assert_eq!(grown_data.align_offset(alignment), 0);
            assert_eq!(*grown_data.read(), 42);
            grown_data.add(3).write(std::ptr::from_ref(left.as_ref()));
            assert_eq!(*grown_data.add(3).read(), 21);
            nova_array_release(grown);
        }
    }

    #[test]
    fn unique_array_resize_transfers_slots_without_retain_or_release() {
        unsafe {
            let stride = std::mem::size_of::<TestSlot>() as u64;
            let mut owner = nova_array_new_owned(2, stride, retain_slot, release_slot, 0, 0, 0);
            let slots = nova_array_data(owner).cast::<TestSlot>();
            for (index, id) in [7, 13].into_iter().enumerate() {
                slots.add(index).write(TestSlot { first: 0, id });
            }
            nova_array_set_initialized(owner, 2);
            let mut capacity = 2;
            for next in [16, 1024, 3, 2] {
                owner = nova_array_reserve(owner, 2, capacity, next, stride, None, None, 0, 0, 0);
                capacity = next;
                let data = nova_array_data(owner).cast::<TestSlot>();
                assert_eq!((*data).id, 7);
                assert_eq!((*data.add(1)).id, 13);
            }
            nova_array_release(owner);
        }
        SLOT_EVENTS.with(|events| {
            assert_eq!(*events.borrow(), [(false, 13), (false, 7)]);
        });
    }

    #[test]
    fn owned_array_callbacks_only_visit_the_initialized_prefix() {
        unsafe {
            let stride = std::mem::size_of::<TestSlot>() as u64;
            let original = nova_array_new_owned(3, stride, retain_slot, release_slot, 0, 0, 0);
            let slots = nova_array_data(original).cast::<TestSlot>();
            for (index, id) in [7, 13, 99].into_iter().enumerate() {
                slots.add(index).write(TestSlot { first: 0, id });
            }
            nova_array_set_initialized(original, 2);
            nova_array_retain(original);
            let copy = nova_array_prepare_write(original, 2, 3, 4, stride, None, None, 0, 0, 0);
            assert_ne!(copy, original);
            nova_array_release(copy);
            nova_array_release(original);
        }
        SLOT_EVENTS.with(|events| {
            assert_eq!(
                *events.borrow(),
                [
                    (true, 7),
                    (true, 13),
                    (false, 13),
                    (false, 7),
                    (false, 13),
                    (false, 7)
                ]
            );
        });
    }

    #[test]
    fn nested_array_release_releases_each_slot_only_for_the_last_outer_owner() {
        unsafe {
            let inner = nova_array_new(1, 4, 0, 0, 0);
            let stride = (3 * std::mem::size_of::<u64>()) as u64;
            let outer = nova_array_new_nested(2, stride, 0, 0, 0);
            let slots = nova_array_data(outer);
            for index in 0..2 {
                nova_array_retain(inner);
                slots
                    .add(index * stride as usize)
                    .cast::<*mut u8>()
                    .write(inner);
            }
            nova_array_set_initialized(outer, 2);
            nova_array_retain(outer);
            let header = &*inner.cast::<ArrayAllocation>();
            nova_array_release(outer);
            assert_eq!(header.references.get(), 3);
            nova_array_release(outer);
            assert_eq!(header.references.get(), 1);
            nova_array_release(inner);
        }
    }

    #[test]
    fn shortened_nested_owner_does_not_release_the_transferred_slot() {
        unsafe {
            let child = nova_array_new(1, 4, 0, 0, 0);
            let stride = (3 * std::mem::size_of::<u64>()) as u64;
            let outer = nova_array_new_nested(1, stride, 0, 0, 0);
            nova_array_retain(child);
            nova_array_data(outer).cast::<*mut u8>().write(child);
            nova_array_set_initialized(outer, 1);
            nova_array_retain(outer);
            let unique = nova_array_prepare_write(outer, 1, 1, 1, stride, None, None, 0, 0, 0);
            assert_ne!(outer, unique);
            let popped = nova_array_data(unique).cast::<*mut u8>().read();
            assert_eq!(popped, child);
            nova_array_set_initialized(unique, 0);
            nova_array_release(unique);
            nova_array_release(outer);
            let header = &*child.cast::<ArrayAllocation>();
            assert_eq!(header.references.get(), 2);
            nova_array_release(popped);
            assert_eq!(header.references.get(), 1);
            nova_array_release(child);
        }
    }

    #[test]
    fn float_parse_rounds_once_and_distinguishes_range_from_syntax() {
        // The second decimal rounds down to the exact midpoint if first read as f64.
        assert_eq!(
            parse_float_bits("1.000000059604644775390625", 32),
            Ok(0x3f800000)
        );
        assert_eq!(
            parse_float_bits("1.000000059604644775390626", 32),
            Ok(0x3f800001)
        );
        for width in [32, 64] {
            assert_eq!(
                parse_float_bits("-0e+99999", width),
                Ok(1u64 << (width - 1))
            );
            for invalid in [
                "+", "-.", ".", "1e", "1e9999x", " 0", "0 ", "0x10", "1\0", "NaN!",
            ] {
                assert_eq!(parse_float_bits(invalid, width), Err(1));
            }
            for outside in ["1e9999", "-1e9999", "1e-9999", "-1e-9999"] {
                assert_eq!(parse_float_bits(outside, width), Err(2));
            }
        }
    }

    #[test]
    fn p09_actual_formatters_match_independent_shortest_rational_oracle() {
        for row in include_str!("../../../tools/tests/fixtures/float-format.tsv").lines() {
            let row: Vec<_> = row.split('\t').collect();
            let bits = u64::from_str_radix(row[1], 16).unwrap();
            let mut out = std::mem::MaybeUninit::<NovaString>::uninit();
            unsafe {
                if row[0] == "32" {
                    nova_format_f32(out.as_mut_ptr(), bits as u32, 0, 1, 2);
                } else {
                    nova_format_f64(out.as_mut_ptr(), bits, 0, 1, 2);
                }
                let out = out.assume_init();
                let value = bytes(out, 0, 1, 2);
                assert_eq!(value, row[2].as_bytes(), "{row:?}");
                let width = row[0].parse().unwrap();
                let expected = match (row[2], width) {
                    ("NaN", 32) => 0x7fc00000,
                    ("NaN", 64) => 0x7ff8000000000000,
                    _ => bits,
                };
                assert_eq!(
                    parse_float_bits(std::str::from_utf8(value).unwrap(), width),
                    Ok(expected),
                    "{row:?}"
                );
                assert!(!value.contains(&b'e') && !value.contains(&b'E'));
                nova_string_release(out.owner.cast());
            }
        }
    }
}
