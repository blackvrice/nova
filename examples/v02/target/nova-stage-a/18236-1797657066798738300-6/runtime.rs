//! P03 private runtime, compiled with panic=abort and linked to the emitted object.
//! C symbols are internal compiler/runtime boundaries, not the public Nova FFI ABI.
use std::io::{self, Write};
use std::sync::atomic::{fence, AtomicUsize, Ordering};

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

fn arguments(
    args: impl ExactSizeIterator<Item = std::ffi::OsString>,
    file: u32,
    start: u32,
    end: u32,
) -> NovaArguments {
    let count = args.len() as u64;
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
    for arg in args {
        if length >= count {
            fatal("Invalid argument count", file, start, end);
        }
        let value = arg
            .into_string()
            .unwrap_or_else(|_| fatal("Program argument is not valid Unicode", file, start, end));
        let string = own_string(value.into_bytes(), file, start, end);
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
    if capacity == new_capacity
        && !handle.is_null()
        && unsafe { &*handle.cast::<ArrayAllocation>() }
            .references
            .get()
            == 1
    {
        return handle;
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
mod grapheme {
// Unicode 18.0.0. Generated by tools/tests/generate-graphemes.mjs.
// UNICODE LICENSE V3
//
// COPYRIGHT AND PERMISSION NOTICE
//
// Copyright © 1991-2026 Unicode, Inc.
//
// NOTICE TO USER: Carefully read the following legal agreement. BY
// DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
// SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
// TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
// DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.
//
// Permission is hereby granted, free of charge, to any person obtaining a
// copy of data files and any associated documentation (the "Data Files") or
// software and any associated documentation (the "Software") to deal in the
// Data Files or Software without restriction, including without limitation
// the rights to use, copy, modify, merge, publish, distribute, and/or sell
// copies of the Data Files or Software, and to permit persons to whom the
// Data Files or Software are furnished to do so, provided that either (a)
// this copyright and permission notice appear with all copies of the Data
// Files or Software, or (b) this copyright and permission notice appear in
// associated Documentation.
//
// THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
// KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
// MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
// THIRD PARTY RIGHTS.
//
// IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
// BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
// OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
// WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
// ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
// FILES OR SOFTWARE.
//
// Except as contained in this notice, the name of a copyright holder shall
// not be used in advertising or otherwise to promote the sale, use or other
// dealings in these Data Files or Software without prior written
// authorization of the copyright holder.
const OTHER: u8 = 0;
const CR: u8 = 1;
const LF: u8 = 2;
const CONTROL: u8 = 3;
const EXTEND: u8 = 4;
const ZWJ: u8 = 5;
const REGIONAL_INDICATOR: u8 = 6;
const PREPEND: u8 = 7;
const SPACINGMARK: u8 = 8;
const L: u8 = 9;
const V: u8 = 10;
const T: u8 = 11;
const LV: u8 = 12;
const LVT: u8 = 13;
#[rustfmt::skip]
static TRANSITIONS: &[u32] = &[
    0x3, 0x502, 0x583, 0x681, 0x703, 0x1000, 0x3f83, 0x5000,
    0x5490, 0x5500, 0x5683, 0x5710, 0x5780, 0x18044, 0x1b800, 0x241c4,
    0x24500, 0x2c8c4, 0x2df00, 0x2dfc4, 0x2e000, 0x2e0c4, 0x2e180, 0x2e244,
    0x2e300, 0x2e3c4, 0x2e500, 0x30007, 0x30300, 0x30844, 0x30d80, 0x30e03,
    0x30e80, 0x325c4, 0x33000, 0x33844, 0x33880, 0x36b44, 0x36e87, 0x36f00,
    0x36fc4, 0x37280, 0x373c4, 0x37480, 0x37544, 0x37700, 0x38787, 0x38800,
    0x388c4, 0x38900, 0x39844, 0x3a580, 0x3d344, 0x3d880, 0x3f5c4, 0x3fa00,
    0x3fec4, 0x3ff00, 0x40b44, 0x40d00, 0x40dc4, 0x41200, 0x412c4, 0x41400,
    0x414c4, 0x41700, 0x42cc4, 0x42e00, 0x44807, 0x44900, 0x44bc4, 0x45000,
    0x46544, 0x47107, 0x471c4, 0x48188, 0x48200, 0x48aa0, 0x49d44, 0x49d88,
    0x49e44, 0x49e80, 0x49f08, 0x4a0c4, 0x4a488, 0x4a6e4, 0x4a708, 0x4a800,
    0x4a8c4, 0x4ac20, 0x4b000, 0x4b144, 0x4b200, 0x4bc20, 0x4c000, 0x4c0c4,
    0x4c108, 0x4c200, 0x4caa0, 0x4d480, 0x4d520, 0x4d880, 0x4d920, 0x4d980,
    0x4db20, 0x4dd00, 0x4de44, 0x4de80, 0x4df44, 0x4df88, 0x4e0c4, 0x4e280,
    0x4e388, 0x4e480, 0x4e588, 0x4e6e4, 0x4e700, 0x4ebc4, 0x4ec00, 0x4ee20,
    0x4ef00, 0x4efa0, 0x4f000, 0x4f144, 0x4f200, 0x4f820, 0x4f900, 0x4ff44,
    0x4ff80, 0x500c4, 0x50188, 0x50200, 0x51e44, 0x51e80, 0x51f08, 0x520c4,
    0x52180, 0x523c4, 0x52480, 0x525c4, 0x52700, 0x528c4, 0x52900, 0x53844,
    0x53900, 0x53ac4, 0x53b00, 0x540c4, 0x54188, 0x54200, 0x54aa0, 0x55480,
    0x55520, 0x55880, 0x55920, 0x55a00, 0x55aa0, 0x55d00, 0x55e44, 0x55e80,
    0x55f08, 0x560c4, 0x56300, 0x563c4, 0x56488, 0x56500, 0x56588, 0x566e4,
    0x56700, 0x57144, 0x57200, 0x57ca0, 0x57d44, 0x58000, 0x580c4, 0x58108,
    0x58200, 0x58aa0, 0x59480, 0x59520, 0x59880, 0x59920, 0x59a00, 0x59aa0,
    0x59d00, 0x59e44, 0x59e80, 0x59f44, 0x5a008, 0x5a0c4, 0x5a280, 0x5a388,
    0x5a480, 0x5a588, 0x5a6e4, 0x5a700, 0x5a9c4, 0x5ac00, 0x5ae20, 0x5af00,
    0x5afa0, 0x5b000, 0x5b144, 0x5b200, 0x5b8a0, 0x5b900, 0x5c144, 0x5c180,
    0x5df44, 0x5df88, 0x5e044, 0x5e088, 0x5e180, 0x5e308, 0x5e480, 0x5e508,
    0x5e6c4, 0x5e700, 0x5ebc4, 0x5ec00, 0x60044, 0x60088, 0x60244, 0x60280,
    0x60aa0, 0x61480, 0x61520, 0x61d00, 0x61e44, 0x61e80, 0x61f44, 0x62088,
    0x62280, 0x62344, 0x62480, 0x62544, 0x626e4, 0x62700, 0x62ac4, 0x62b80,
    0x62c20, 0x62d80, 0x63144, 0x63200, 0x640c4, 0x64108, 0x64200, 0x65e44,
    0x65e80, 0x65f08, 0x65fc4, 0x66088, 0x66144, 0x66188, 0x66280, 0x66344,
    0x66480, 0x66544, 0x66700, 0x66ac4, 0x66b80, 0x67144, 0x67200, 0x67988,
    0x67a00, 0x68044, 0x68108, 0x68200, 0x68aa0, 0x69dc4, 0x69e80, 0x69f44,
    0x69f88, 0x6a0c4, 0x6a280, 0x6a308, 0x6a480, 0x6a508, 0x6a6e4, 0x6a707,
    0x6a780, 0x6abc4, 0x6ac00, 0x6b144, 0x6b200, 0x6c0c4, 0x6c108, 0x6c200,
    0x6e544, 0x6e580, 0x6e7c4, 0x6e808, 0x6e944, 0x6ea80, 0x6eb44, 0x6eb80,
    0x6ec08, 0x6efc4, 0x6f000, 0x6f908, 0x6fa00, 0x718c4, 0x71900, 0x71988,
    0x71a44, 0x71d80, 0x723c4, 0x72780, 0x758c4, 0x75900, 0x75988, 0x75a44,
    0x75e80, 0x76444, 0x76780, 0x78c44, 0x78d00, 0x79ac4, 0x79b00, 0x79bc4,
    0x79c00, 0x79cc4, 0x79d00, 0x79f08, 0x7a000, 0x7b8c4, 0x7bf88, 0x7c044,
    0x7c280, 0x7c344, 0x7c400, 0x7c6c4, 0x7cc00, 0x7ccc4, 0x7de80, 0x7e344,
    0x7e380, 0x80020, 0x81580, 0x816c4, 0x81888, 0x81944, 0x81c00, 0x81ce4,
    0x81d44, 0x81d88, 0x81ec4, 0x81fa0, 0x82000, 0x82820, 0x82b08, 0x82c44,
    0x82d20, 0x82f44, 0x830a0, 0x83100, 0x832a0, 0x83380, 0x83720, 0x838c4,
    0x83aa0, 0x84144, 0x84180, 0x84208, 0x842c4, 0x84380, 0x846c4, 0x84720,
    0x84780, 0x84ec4, 0x84f00, 0x88009, 0x8b00a, 0x8d40b, 0x90000, 0x9aec4,
    0x9b000, 0xb8944, 0xb8b00, 0xb9944, 0xb9a80, 0xba944, 0xbaa00, 0xbb944,
    0xbba00, 0xbc020, 0xbda44, 0xbdb08, 0xbdbc4, 0xbdf08, 0xbe344, 0xbe388,
    0xbe4c4, 0xbe964, 0xbe9c4, 0xbea00, 0xbeec4, 0xbef00, 0xc05c4, 0xc0703,
    0xc07c4, 0xc0800, 0xc42c4, 0xc4380, 0xc54c4, 0xc5500, 0xc9044, 0xc9188,
    0xc93c4, 0xc9488, 0xc9600, 0xc9808, 0xc9944, 0xc9988, 0xc9cc4, 0xc9e00,
    0xd0bc4, 0xd0c88, 0xd0dc4, 0xd0e00, 0xd1020, 0xd2a88, 0xd2b44, 0xd2b88,
    0xd2c44, 0xd2f80, 0xd3064, 0xd3080, 0xd3144, 0xd3180, 0xd32c4, 0xd3688,
    0xd39c4, 0xd3e80, 0xd3fc4, 0xd4000, 0xd5844, 0xd7880, 0xd8044, 0xd8208,
    0xd8280, 0xd85a0, 0xd8680, 0xd89a0, 0xd9a44, 0xd9f08, 0xda144, 0xda264,
    0xda2a0, 0xda680, 0xdb5c4, 0xdba00, 0xdc044, 0xdc108, 0xdc1a0, 0xdd088,
    0xdd144, 0xdd308, 0xdd444, 0xdd5e4, 0xdd644, 0xdd720, 0xdd800, 0xddda0,
    0xddf00, 0xdf344, 0xdf388, 0xdf444, 0xdf508, 0xdf6c4, 0xdf708, 0xdf7c4,
    0xdfa00, 0xe1208, 0xe1644, 0xe1a08, 0xe1b44, 0xe1c00, 0xe6844, 0xe6980,
    0xe6a44, 0xe7088, 0xe7144, 0xe7480, 0xe76c4, 0xe7700, 0xe7a44, 0xe7ae0,
    0xe7b88, 0xe7c44, 0xe7d00, 0xee044, 0xf0000, 0x100583, 0x100604, 0x1006c5,
    0x100703, 0x100800, 0x101403, 0x101780, 0x101e10, 0x101e80, 0x102490, 0x102500,
    0x103003, 0x103800, 0x106844, 0x107880, 0x109110, 0x109180, 0x109c90, 0x109d00,
    0x10ca10, 0x10cd00, 0x10d490, 0x10d580, 0x118d10, 0x118e00, 0x119410, 0x119480,
    0x11e790, 0x11e800, 0x11f490, 0x11fa00, 0x11fc10, 0x11fd80, 0x126110, 0x126180,
    0x12d510, 0x12d600, 0x12db10, 0x12db80, 0x12e010, 0x12e080, 0x12fd90, 0x12ff80,
    0x130010, 0x130280, 0x130710, 0x130780, 0x130890, 0x130900, 0x130a10, 0x130b00,
    0x130c10, 0x130c80, 0x130e90, 0x130f00, 0x131010, 0x131080, 0x131110, 0x131200,
    0x131310, 0x131380, 0x131510, 0x131580, 0x131710, 0x131800, 0x131c10, 0x131d80,
    0x132010, 0x132080, 0x132110, 0x132180, 0x132410, 0x132a00, 0x132f90, 0x133080,
    0x133190, 0x133200, 0x133290, 0x133380, 0x133410, 0x133480, 0x133d90, 0x133e00,
    0x133f10, 0x134000, 0x134910, 0x134c00, 0x134c90, 0x134d00, 0x134d90, 0x134e80,
    0x135010, 0x135100, 0x135390, 0x135400, 0x135510, 0x135600, 0x135810, 0x135900,
    0x135e90, 0x135f80, 0x136210, 0x136300, 0x136410, 0x136480, 0x136710, 0x136800,
    0x136890, 0x136900, 0x136990, 0x136a80, 0x137490, 0x137580, 0x137810, 0x137b00,
    0x137b90, 0x137d80, 0x137e90, 0x137f00, 0x138110, 0x138180, 0x138290, 0x138300,
    0x138410, 0x138700, 0x138790, 0x138800, 0x138910, 0x138980, 0x138a10, 0x138a80,
    0x138b10, 0x138b80, 0x138e90, 0x138f00, 0x139090, 0x139100, 0x139410, 0x139480,
    0x139990, 0x139a80, 0x13a210, 0x13a280, 0x13a390, 0x13a400, 0x13a610, 0x13a680,
    0x13a710, 0x13a780, 0x13a990, 0x13ab00, 0x13ab90, 0x13ac00, 0x13b190, 0x13b280,
    0x13ca90, 0x13cc00, 0x13d090, 0x13d100, 0x13d810, 0x13d880, 0x13df90, 0x13e000,
    0x149a10, 0x149b00, 0x158290, 0x158400, 0x158d90, 0x158e80, 0x15a810, 0x15a880,
    0x15aa90, 0x15ab00, 0x1677c4, 0x167900, 0x16bfc4, 0x16c000, 0x16f044, 0x170000,
    0x181544, 0x181810, 0x181880, 0x181e90, 0x181f00, 0x184cc4, 0x184d80, 0x194b90,
    0x194c00, 0x194c90, 0x194d00, 0x5337c4, 0x533980, 0x533a44, 0x533f00, 0x534f44,
    0x535000, 0x537844, 0x537900, 0x540144, 0x540180, 0x540344, 0x540380, 0x5405c4,
    0x540600, 0x541188, 0x5412c4, 0x541388, 0x541400, 0x541644, 0x541680, 0x544008,
    0x544100, 0x545a08, 0x546244, 0x546300, 0x547044, 0x547900, 0x547fc4, 0x548000,
    0x549344, 0x549700, 0x54a3c4, 0x54a908, 0x54a9c4, 0x54aa00, 0x54b009, 0x54be80,
    0x54c044, 0x54c188, 0x54c200, 0x54c4a0, 0x54c600, 0x54c7a0, 0x54d9c4, 0x54da08,
    0x54db44, 0x54dd08, 0x54de44, 0x54df08, 0x54e064, 0x54e080, 0x54f020, 0x54f2c4,
    0x54f300, 0x54f3a0, 0x54f800, 0x54fd20, 0x54ff80, 0x5514c4, 0x551788, 0x5518c4,
    0x551988, 0x551ac4, 0x551b80, 0x5521c4, 0x552200, 0x552644, 0x552688, 0x552700,
    0x553020, 0x553800, 0x5538a0, 0x553a00, 0x553d20, 0x553d80, 0x553e44, 0x553e80,
    0x553f20, 0x554000, 0x555844, 0x555880, 0x555944, 0x555a80, 0x555bc4, 0x555c80,
    0x555f44, 0x556000, 0x5560c4, 0x556100, 0x557020, 0x557588, 0x557644, 0x557708,
    0x557800, 0x557a88, 0x557b64, 0x557b80, 0x55e020, 0x55ed80, 0x55f188, 0x55f2c4,
    0x55f308, 0x55f444, 0x55f488, 0x55f580, 0x55f608, 0x55f6c4, 0x55f700, 0x6bd80a,
    0x6be380, 0x6be58b, 0x6bfe00, 0x7d8f44, 0x7d8f80, 0x7f0044, 0x7f0800, 0x7f1044,
    0x7f1800, 0x7f7f83, 0x7f8000, 0x7fcf44, 0x7fd000, 0x7ff803, 0x7ffe00, 0x80fec4,
    0x80ff00, 0x817044, 0x817080, 0x81bb44, 0x81bd80, 0x850020, 0x8500c4, 0x850200,
    0x8502c4, 0x850380, 0x850644, 0x850820, 0x850a00, 0x850aa0, 0x850c00, 0x850ca0,
    0x851b00, 0x851c44, 0x851d80, 0x851fe4, 0x852000, 0x8572c4, 0x857380, 0x869244,
    0x869400, 0x86b4c4, 0x86b700, 0x8755c4, 0x875680, 0x8765c4, 0x876800, 0x877844,
    0x878000, 0x87a344, 0x87a880, 0x87c144, 0x87c300, 0x880008, 0x8800c4, 0x880108,
    0x880180, 0x881c44, 0x882380, 0x883844, 0x883880, 0x8839c4, 0x883a80, 0x883fc4,
    0x884108, 0x884180, 0x885808, 0x8859c4, 0x885b88, 0x885cc4, 0x885d80, 0x885e87,
    0x885f00, 0x886144, 0x886180, 0x886687, 0x886700, 0x888044, 0x8881a0, 0x8893c4,
    0x889608, 0x8896c4, 0x8899e4, 0x889a44, 0x889a80, 0x88a220, 0x88a288, 0x88a3a0,
    0x88a400, 0x88b9c4, 0x88ba00, 0x88c044, 0x88c108, 0x88c180, 0x88d988, 0x88db44,
    0x88df88, 0x88e044, 0x88e080, 0x88e107, 0x88e200, 0x88e4c4, 0x88e680, 0x88e708,
    0x88e7c4, 0x88e800, 0x891608, 0x8917c4, 0x891908, 0x891a44, 0x891c00, 0x891f44,
    0x891f80, 0x8920c4, 0x892100, 0x896fc4, 0x897008, 0x8971c4, 0x897580, 0x898044,
    0x898108, 0x898200, 0x899dc4, 0x899e80, 0x899f44, 0x899f88, 0x89a044, 0x89a088,
    0x89a280, 0x89a388, 0x89a480, 0x89a588, 0x89a6c4, 0x89a700, 0x89abc4, 0x89ac00,
    0x89b108, 0x89b200, 0x89b344, 0x89b680, 0x89b844, 0x89ba80, 0x89c020, 0x89c500,
    0x89c5a0, 0x89c600, 0x89c720, 0x89c780, 0x89c820, 0x89db00, 0x89dc44, 0x89dc88,
    0x89ddc4, 0x89e080, 0x89e144, 0x89e180, 0x89e2c4, 0x89e300, 0x89e3c4, 0x89e508,
    0x89e580, 0x89e608, 0x89e744, 0x89e864, 0x89e887, 0x89e944, 0x89e980, 0x89f0c4,
    0x89f180, 0x8a1a88, 0x8a1c44, 0x8a2008, 0x8a2144, 0x8a2288, 0x8a2344, 0x8a2380,
    0x8a2f44, 0x8a2f80, 0x8a5844, 0x8a5888, 0x8a59c4, 0x8a5c88, 0x8a5d44, 0x8a5d88,
    0x8a5ec4, 0x8a5f08, 0x8a5fc4, 0x8a6088, 0x8a6144, 0x8a6200, 0x8ad7c4, 0x8ad808,
    0x8ad944, 0x8adb00, 0x8adc08, 0x8ade44, 0x8adf08, 0x8adfc4, 0x8ae080, 0x8aee44,
    0x8aef00, 0x8b1808, 0x8b19c4, 0x8b1d88, 0x8b1ec4, 0x8b1f08, 0x8b1fc4, 0x8b2080,
    0x8b55c4, 0x8b5608, 0x8b56c4, 0x8b5708, 0x8b5844, 0x8b5c00, 0x8b8ec4, 0x8b8f08,
    0x8b8fc4, 0x8b9000, 0x8b9144, 0x8b9308, 0x8b93c4, 0x8b9600, 0x8c1608, 0x8c17c4,
    0x8c1c08, 0x8c1cc4, 0x8c1d80, 0x8c8020, 0x8c8380, 0x8c84a0, 0x8c8500, 0x8c8620,
    0x8c8a00, 0x8c8aa0, 0x8c8b80, 0x8c8c20, 0x8c9844, 0x8c9888, 0x8c9b00, 0x8c9b88,
    0x8c9c80, 0x8c9dc4, 0x8c9f64, 0x8c9f87, 0x8ca008, 0x8ca087, 0x8ca108, 0x8ca1c4,
    0x8ca200, 0x8ce888, 0x8cea44, 0x8cec00, 0x8ced44, 0x8cee08, 0x8cf044, 0x8cf080,
    0x8cf208, 0x8cf280, 0x8d0020, 0x8d00c4, 0x8d05a0, 0x8d19c4, 0x8d1c88, 0x8d1d60,
    0x8d1dc4, 0x8d1f80, 0x8d23e4, 0x8d2400, 0x8d2820, 0x8d28c4, 0x8d2b88, 0x8d2cc4,
    0x8d2e20, 0x8d4207, 0x8d4544, 0x8d4b88, 0x8d4c44, 0x8d4ce4, 0x8d4d00, 0x8d8520,
    0x8d8580, 0x8db044, 0x8db088, 0x8db144, 0x8db288, 0x8db344, 0x8db388, 0x8db400,
    0x8e1788, 0x8e1844, 0x8e1b80, 0x8e1c44, 0x8e1f08, 0x8e1fc4, 0x8e2000, 0x8e4944,
    0x8e5400, 0x8e5488, 0x8e5544, 0x8e5888, 0x8e5944, 0x8e5a08, 0x8e5ac4, 0x8e5b80,
    0x8e98c4, 0x8e9b80, 0x8e9d44, 0x8e9d80, 0x8e9e44, 0x8e9f00, 0x8e9fc4, 0x8ea307,
    0x8ea3c4, 0x8ea400, 0x8ec508, 0x8ec780, 0x8ec844, 0x8ec900, 0x8ec988, 0x8ecac4,
    0x8ecb08, 0x8ecbc4, 0x8ecc00, 0x8ef844, 0x8ef8a0, 0x8ef900, 0x8f79c4, 0x8f7a88,
    0x8f7b80, 0x8f8044, 0x8f8107, 0x8f8188, 0x8f8220, 0x8f8880, 0x8f8920, 0x8f9a08,
    0x8f9b44, 0x8f9d80, 0x8f9f08, 0x8fa044, 0x8fa164, 0x8fa180, 0x8fad44, 0x8fad80,
    0x9a1803, 0x9a2044, 0x9a2080, 0x9a23c4, 0x9a2b00, 0xb08f44, 0xb09508, 0xb096c4,
    0xb09800, 0xb57844, 0xb57a80, 0xb59844, 0xb59b80, 0xb6b18a, 0xb6b200, 0xb6b38a,
    0xb6b580, 0xb7a7c4, 0xb7a800, 0xb7a888, 0xb7c400, 0xb7c7c4, 0xb7c980, 0xb7f244,
    0xb7f280, 0xb7f844, 0xb7f900, 0xde4ec4, 0xde4f80, 0xde5003, 0xde5200, 0xe78044,
    0xe79700, 0xe79844, 0xe7a380, 0xe893c4, 0xe89480, 0xe8b2c4, 0xe8b500, 0xe8b6c4,
    0xe8b983, 0xe8bdc4, 0xe8c180, 0xe8c2c4, 0xe8c600, 0xe8d544, 0xe8d700, 0xe92144,
    0xe92280, 0xe92844, 0xe92980, 0xe92dc4, 0xe92e80, 0xe92fc4, 0xe93000, 0xe94044,
    0xe94100, 0xed0044, 0xed1b80, 0xed1dc4, 0xed3680, 0xed3ac4, 0xed3b00, 0xed4244,
    0xed4280, 0xed4dc4, 0xed5000, 0xed50c4, 0xed5800, 0xf00044, 0xf00380, 0xf00444,
    0xf00c80, 0xf00dc4, 0xf01100, 0xf011c4, 0xf01280, 0xf01344, 0xf01580, 0xf047c4,
    0xf04800, 0xf09844, 0xf09b80, 0xf15744, 0xf15780, 0xf17644, 0xf17800, 0xf27644,
    0xf27800, 0xf2f744, 0xf2f800, 0xf371c4, 0xf37200, 0xf37344, 0xf37380, 0xf37744,
    0xf37800, 0xf37ac4, 0xf37b00, 0xf46844, 0xf46b80, 0xf4a244, 0xf4a580, 0xf80210,
    0xf80280, 0xf81610, 0xf81800, 0xf84a10, 0xf85000, 0xf85790, 0xf85880, 0xf86010,
    0xf86080, 0xf86790, 0xf86880, 0xf87b10, 0xf88000, 0xf8b810, 0xf8b900, 0xf8bf10,
    0xf8c000, 0xf8c710, 0xf8c780, 0xf8c890, 0xf8cd80, 0xf8d790, 0xf8f306, 0xf90000,
    0xf90090, 0xf90800, 0xf90d10, 0xf90d80, 0xf91790, 0xf91800, 0xf91910, 0xf91d80,
    0xf91e10, 0xf92000, 0xf92490, 0xf93000, 0xf93310, 0xf99100, 0xf99210, 0xf9ca00,
    0xf9cb10, 0xf9cc00, 0xf9cc90, 0xf9ce00, 0xf9cf10, 0xf9f880, 0xf9f990, 0xf9fb00,
    0xf9fb90, 0xf9fdc4, 0xfa0010, 0xfa7f00, 0xfa7f90, 0xfa9f00, 0xfaa490, 0xfaa780,
    0xfaa810, 0xfab400, 0xfab790, 0xfab880, 0xfab990, 0xfabd80, 0xfac390, 0xfac400,
    0xfac510, 0xfac700, 0xfac810, 0xfac880, 0xfaca90, 0xfacb80, 0xfad210, 0xfad300,
    0xfad410, 0xfad480, 0xfad890, 0xfad980, 0xfade10, 0xfade80, 0xfae110, 0xfae280,
    0xfae890, 0xfaea00, 0xfaee10, 0xfaef80, 0xfaf090, 0xfaf100, 0xfaf190, 0xfaf200,
    0xfaf410, 0xfaf480, 0xfaf790, 0xfaf800, 0xfaf990, 0xfafa00, 0xfafd10, 0xfb2800,
    0xfb4010, 0xfb6300, 0xfb6590, 0xfb6980, 0xfb6a90, 0xfb7300, 0xfb7490, 0xfb7500,
    0xfb7590, 0xfb7880, 0xfb7990, 0xfb8000, 0xfbee10, 0xfbf880, 0xfc0610, 0xfc0800,
    0xfc2410, 0xfc2800, 0xfc2d10, 0xfc3000, 0xfc4410, 0xfc4800, 0xfc5710, 0xfc5800,
    0xfc5e10, 0xfc6000, 0xfc6110, 0xfc6800, 0xfc6c90, 0xfc8000, 0xfc8610, 0xfc9d80,
    0xfc9e10, 0xfca300, 0xfca390, 0xfd0000, 0xfd2c10, 0xfd3000, 0xfd3710, 0xfd8000,
    0xfe0010, 0xffff00, 0x7000003, 0x7001044, 0x7004003, 0x7008044, 0x700f803, 0x7080000,
];


fn properties(ch: char) -> u8 {
    let cp = ch as u32;
    match cp {
        0xac00..=0xd7a3 => {
            if (cp - 0xac00) % 28 == 0 {
                LV
            } else {
                LVT
            }
        }
        0x20..=0x7e => OTHER,
        _ => {
            let end = TRANSITIONS.partition_point(|entry| entry >> 7 <= cp);
            (TRANSITIONS[end - 1] & 127) as u8
        }
    }
}

// UAX #29 extended grapheme clusters. State summarizes the suffix before
// the next scalar so arbitrarily long runs never require a backward scan.
pub(crate) fn starts(text: &str) -> impl Iterator<Item = usize> + '_ {
    let mut previous = CONTROL;
    let mut odd_ri = false;
    let mut pictographic = false;
    let mut after_emoji_zwj = false;
    let mut linked = false;
    text.char_indices().filter_map(move |(index, ch)| {
        let bits = properties(ch);
        let class = bits & 15;
        let emoji = bits & 16 != 0;
        let indic = bits >> 5;
        let boundary = match (previous, class) {
            (CR, LF) => false,
            (CR | LF | CONTROL, _) | (_, CR | LF | CONTROL) => true,
            (L, L | V | LV | LVT) | (LV | V, V | T) | (LVT | T, T) => false,
            (_, EXTEND | ZWJ | SPACINGMARK) | (PREPEND, _) => false,
            _ if linked && indic == 1 => false,
            _ if after_emoji_zwj && emoji => false,
            (_, REGIONAL_INDICATOR) if odd_ri => false,
            _ => true,
        };
        odd_ri = class == REGIONAL_INDICATOR && !odd_ri;
        after_emoji_zwj = pictographic && class == ZWJ;
        pictographic = emoji || (pictographic && class == EXTEND);
        // Unicode 18 GB9c allows a linker even without a preceding consonant.
        linked = indic == 3 || (linked && indic == 2);
        previous = class;
        boundary.then_some(index)
    })
}

}
mod map {
//! Owning hash table for monomorphized Nova keys and values.
//! Hash and equality are supplied by the same key specialization.
use super::{fatal, ElementOperation};
use std::alloc::{alloc, dealloc, Layout};
use std::cell::Cell;
use std::collections::HashMap;
use std::ptr::{copy_nonoverlapping, NonNull};

type HashKey = unsafe extern "C" fn(*const u8) -> u64;
type EqualKeys = unsafe extern "C" fn(*const u8, *const u8) -> u32;

// Signed and unsigned keys of the same width have identical bitwise equality.
// LLVM i1 occupies a byte in memory but only its low bit is significant.
macro_rules! scalar_key {
    ($hash:ident, $equal:ident, $ty:ty, $mask:expr) => {
        /// Safety: key points to an initialized scalar of the indicated width.
        #[no_mangle]
        pub unsafe extern "C" fn $hash(key: *const u8) -> u64 {
            u64::from(unsafe { key.cast::<$ty>().read_unaligned() } & $mask)
        }

        /// Safety: both keys meet the corresponding hash callback's requirements.
        #[no_mangle]
        pub unsafe extern "C" fn $equal(left: *const u8, right: *const u8) -> u32 {
            unsafe { u32::from($hash(left) == $hash(right)) }
        }
    };
}

scalar_key!(nova_map_hash_bool, nova_map_equal_bool, u8, 1);
scalar_key!(nova_map_hash_i8, nova_map_equal_i8, u8, u8::MAX);
scalar_key!(nova_map_hash_i16, nova_map_equal_i16, u16, u16::MAX);
scalar_key!(nova_map_hash_i32, nova_map_equal_i32, u32, u32::MAX);
scalar_key!(nova_map_hash_i64, nova_map_equal_i64, u64, u64::MAX);

/// Safety: key points to a live NovaString.
#[no_mangle]
pub unsafe extern "C" fn nova_map_hash_string(key: *const u8) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut state = DefaultHasher::new();
    state.write(unsafe { super::bytes(*key.cast::<super::NovaString>(), 0, 0, 0) });
    state.finish()
}

/// Safety: both keys point to live NovaStrings.
#[no_mangle]
pub unsafe extern "C" fn nova_map_equal_string(left: *const u8, right: *const u8) -> u32 {
    unsafe {
        u32::from(
            super::bytes(*left.cast::<super::NovaString>(), 0, 0, 0)
                == super::bytes(*right.cast::<super::NovaString>(), 0, 0, 0),
        )
    }
}

struct Entry {
    storage: NonNull<u8>,
    next: Option<usize>,
}

enum Slot {
    Occupied(Entry),
    Vacant(Option<usize>),
}

pub struct NovaMap {
    references: Cell<usize>,
    layout: Layout,
    key_size: usize,
    value_size: usize,
    value_offset: usize,
    hash: HashKey,
    equal: EqualKeys,
    drop_key: Option<ElementOperation>,
    drop_value: Option<ElementOperation>,
    source: (u32, u32, u32),
    // Only slot indices move on rehash. The order of the randomized index
    // never controls the order of user destructors.
    heads: HashMap<u64, usize>,
    slots: Vec<Slot>,
    free: Option<usize>,
    length: usize,
}

impl NovaMap {
    fn occupied(&self, index: usize) -> &Entry {
        match &self.slots[index] {
            Slot::Occupied(entry) => entry,
            Slot::Vacant(_) => std::process::abort(),
        }
    }

    fn allocation_failed(&self) -> ! {
        let (file, start, end) = self.source;
        fatal("Map allocation failed", file, start, end)
    }

    // Return both the matching slot and its predecessor in this hash chain.
    unsafe fn find(&self, hash: u64, key: *const u8) -> Option<(usize, Option<usize>)> {
        let mut cursor = self.heads.get(&hash).copied();
        let mut previous = None;
        while let Some(index) = cursor {
            let entry = self.occupied(index);
            if unsafe { (self.equal)(entry.storage.as_ptr(), key) } != 0 {
                return Some((index, previous));
            }
            previous = cursor;
            cursor = entry.next;
        }
        None
    }

    unsafe fn take_value(&self, slot: *mut u8, out: *mut u8) {
        unsafe {
            copy_nonoverlapping(slot.add(self.value_offset), out, self.value_size);
            if let Some(release) = self.drop_key {
                release(slot);
            }
        }
    }
}

impl Drop for NovaMap {
    fn drop(&mut self) {
        for slot in self.slots.iter().rev() {
            let Slot::Occupied(entry) = slot else {
                continue;
            };
            let ptr = entry.storage.as_ptr();
            // Every occupied slot contains both owners. Removed slots have
            // already transferred the value and released the key.
            unsafe {
                if let Some(release) = self.drop_value {
                    release(ptr.add(self.value_offset));
                }
                if let Some(release) = self.drop_key {
                    release(ptr);
                }
                dealloc(ptr, self.layout);
            }
        }
    }
}

// Nova values on both x64 targets have alignment at most 8. Give even
// zero-sized fields a distinct, aligned address for their Drop callbacks.
fn entry_layout(key: usize, value: usize) -> Option<(Layout, usize)> {
    let field = |size: usize| Layout::from_size_align(size.max(1), 8).ok();
    field(key)?.extend(field(value)?).ok()
}

/// # Safety
/// Sizes must match the specialized payloads. Callbacks must honor their
/// argument types and may not reenter the map. Equal keys must hash alike.
#[no_mangle]
pub unsafe extern "C" fn nova_map_new(
    key_size: u64,
    value_size: u64,
    hash: HashKey,
    equal: EqualKeys,
    drop_key: Option<ElementOperation>,
    drop_value: Option<ElementOperation>,
    file: u32,
    start: u32,
    end: u32,
) -> *mut NovaMap {
    let (key_size, value_size) = (key_size as usize, value_size as usize);
    let (layout, value_offset) = entry_layout(key_size, value_size)
        .unwrap_or_else(|| fatal("Map entry size overflow", file, start, end));
    let ptr = unsafe { alloc(Layout::new::<NovaMap>()) }.cast::<NovaMap>();
    if ptr.is_null() {
        fatal("Map allocation failed", file, start, end);
    }
    unsafe {
        ptr.write(NovaMap {
            references: Cell::new(1),
            layout,
            key_size,
            value_size,
            value_offset,
            hash,
            equal,
            drop_key,
            drop_value,
            source: (file, start, end),
            heads: HashMap::new(),
            slots: Vec::new(),
            free: None,
            length: 0,
        });
    }
    ptr
}

/// # Safety
/// The handle is live. A retained snapshot is read-only, not a new owner.
#[no_mangle]
pub unsafe extern "C" fn nova_map_retain(handle: *mut NovaMap) {
    if let Some(map) = unsafe { handle.as_ref() } {
        map.references.set(
            map.references
                .get()
                .checked_add(1)
                .unwrap_or_else(|| std::process::abort()),
        );
    }
}

/// # Safety
/// Relinquish one live reference or pass null for a moved handle.
#[no_mangle]
pub unsafe extern "C" fn nova_map_release(handle: *mut NovaMap) {
    if let Some(map) = unsafe { handle.as_ref() } {
        if map.references.get() == 1 {
            unsafe { drop(Box::from_raw(handle)) };
        } else {
            map.references.set(map.references.get() - 1);
        }
    }
}

/// # Safety
/// The slot holds an initialized handle or a moved null handle.
#[no_mangle]
pub unsafe extern "C" fn nova_map_element_retain(slot: *mut *mut NovaMap) {
    unsafe { nova_map_retain(slot.read()) };
}

/// # Safety
/// The slot relinquishes one reference or holds a moved null handle.
#[no_mangle]
pub unsafe extern "C" fn nova_map_element_release(slot: *mut *mut NovaMap) {
    unsafe { nova_map_release(slot.read()) };
}

/// # Safety
/// The handle is live for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn nova_map_length(handle: *const NovaMap) -> u64 {
    unsafe { (*handle).length as u64 }
}

/// Advance a zero-based slot cursor, skipping removed entries. The cursor
/// lives in the caller, so nested visits have independent positions.
///
/// # Safety
/// The map must stay live and structurally unchanged throughout iteration.
/// The cursor starts at zero. All three output slots are disjoint, writable
/// and aligned. Returned pointers are read-only borrows of the entry.
#[no_mangle]
pub unsafe extern "C" fn nova_map_next(
    handle: *const NovaMap,
    cursor: *mut u64,
    key: *mut *const u8,
    value: *mut *const u8,
) -> u32 {
    let map = unsafe { &*handle };
    let Ok(start) = usize::try_from(unsafe { cursor.read() }) else {
        return 0;
    };
    for (index, slot) in map.slots.iter().enumerate().skip(start) {
        if let Slot::Occupied(entry) = slot {
            let storage = entry.storage.as_ptr();
            unsafe {
                cursor.write((index + 1) as u64);
                key.write(storage);
                value.write(storage.add(map.value_offset));
            }
            return 1;
        }
    }
    unsafe { cursor.write(map.slots.len() as u64) };
    0
}

/// # Safety
/// The key is borrowed. A non-null result is borrowed until the next
/// structural mutation or release of the owner.
#[no_mangle]
pub unsafe extern "C" fn nova_map_get(handle: *const NovaMap, key: *const u8) -> *const u8 {
    let map = unsafe { &*handle };
    let Some((index, _)) = (unsafe { map.find((map.hash)(key), key) }) else {
        return std::ptr::null();
    };
    unsafe { map.occupied(index).storage.as_ptr().add(map.value_offset) }
}

/// # Safety
/// Exclusive access. Transfer both inputs. The disjoint output receives
/// the previous value only when the result is 1.
#[no_mangle]
pub unsafe extern "C" fn nova_map_insert(
    handle: *mut NovaMap,
    key: *const u8,
    value: *const u8,
    out: *mut u8,
) -> u32 {
    let map = unsafe { &mut *handle };
    let hash = unsafe { (map.hash)(key) };
    let found = unsafe { map.find(hash, key) };
    let storage = if let Some((index, _)) = found {
        let storage = map.occupied(index).storage;
        unsafe { map.take_value(storage.as_ptr(), out) };
        storage
    } else {
        let next = map.heads.get(&hash).copied();
        if (next.is_none() && map.heads.try_reserve(1).is_err())
            || (map.free.is_none() && map.slots.try_reserve(1).is_err())
        {
            map.allocation_failed();
        }
        let storage =
            NonNull::new(unsafe { alloc(map.layout) }).unwrap_or_else(|| map.allocation_failed());
        let slot = Slot::Occupied(Entry { storage, next });
        let index = if let Some(index) = map.free {
            let Slot::Vacant(free) = map.slots[index] else {
                std::process::abort()
            };
            map.free = free;
            map.slots[index] = slot;
            index
        } else {
            map.slots.push(slot);
            map.slots.len() - 1
        };
        map.heads.insert(hash, index);
        map.length += 1;
        storage
    };
    unsafe {
        copy_nonoverlapping(key, storage.as_ptr(), map.key_size);
        copy_nonoverlapping(
            value,
            storage.as_ptr().add(map.value_offset),
            map.value_size,
        );
    }
    u32::from(found.is_some())
}

/// # Safety
/// Exclusive access. The search key stays borrowed. Only a successful
/// removal initializes the disjoint output with the old value.
#[no_mangle]
pub unsafe extern "C" fn nova_map_remove(
    handle: *mut NovaMap,
    key: *const u8,
    out: *mut u8,
) -> u32 {
    let map = unsafe { &mut *handle };
    let hash = unsafe { (map.hash)(key) };
    let Some((index, previous)) = (unsafe { map.find(hash, key) }) else {
        return 0;
    };
    let Slot::Occupied(entry) = std::mem::replace(&mut map.slots[index], Slot::Vacant(map.free))
    else {
        std::process::abort()
    };
    if let Some(previous) = previous {
        let Slot::Occupied(parent) = &mut map.slots[previous] else {
            std::process::abort()
        };
        parent.next = entry.next;
    } else if let Some(next) = entry.next {
        map.heads.insert(hash, next);
    } else {
        map.heads.remove(&hash);
    }
    map.free = Some(index);
    map.length -= 1;
    unsafe {
        map.take_value(entry.storage.as_ptr(), out);
        dealloc(entry.storage.as_ptr(), map.layout);
    }
    1
}

}
#[cfg(test)]
mod map_tests;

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
    let data = unsafe {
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
    };
    if let Err(error) = std::str::from_utf8(data) {
        return error.valid_up_to() as u64;
    }
    let mut value = allocate(data.len(), file, start, end);
    value.extend_from_slice(data);
    unsafe { out.write(own_string(value, file, start, end)) };
    u64::MAX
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
        if !digit.is_ascii_digit() {
            return 1;
        }
        magnitude =
            magnitude.and_then(|value| value.checked_mul(10)?.checked_add(u64::from(digit - b'0')));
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
    if output
        .write_all(value)
        .and_then(|_| output.write_all(b"\n"))
        .and_then(|_| output.flush())
        .is_err()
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
        length = length
            .checked_add(value.len())
            .filter(|&len| len <= isize::MAX as usize)
            .unwrap_or_else(|| fatal("String length overflow", file, start, end));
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
mod tests {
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
                assert!(!value.contains(&b'e') && !value.contains(&b'E'));
                nova_string_release(out.owner.cast());
            }
        }
    }
}
