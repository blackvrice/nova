use super::*;

thread_local! {
    static FINALIZED: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

unsafe extern "C" fn finalize(handle: *mut u8) {
    // Simulate a read method on self during destruction.
    unsafe {
        nova_class_retain(handle);
        let id = handle.cast::<usize>().read();
        FINALIZED.with(|values| values.borrow_mut().push(id));
        nova_class_release(handle);
    }
}

#[test]
fn snapshots_pin_the_same_fields_until_final_release() {
    let before = LIVE_CLASSES.get();
    FINALIZED.with(|values| values.borrow_mut().clear());
    unsafe {
        let owner = nova_class_new(8, 8, finalize, 1, 2, 3);
        owner.cast::<usize>().write(17);
        let snapshot = owner;
        nova_class_retain(snapshot);
        owner.cast::<usize>().write(29);
        nova_class_release(owner);
        assert_eq!(LIVE_CLASSES.get(), before + 1);
        assert_eq!(snapshot.cast::<usize>().read(), 29);
        FINALIZED.with(|values| assert!(values.borrow().is_empty()));
        nova_class_release(snapshot);
        FINALIZED.with(|values| assert_eq!(*values.borrow(), [29]));
        assert_eq!(LIVE_CLASSES.get(), before);
        nova_class_release(std::ptr::null_mut());
        nova_class_retain(std::ptr::null_mut());
    }
}

unsafe extern "C" fn empty(_handle: *mut u8) {}

#[test]
fn empty_class_instances_have_distinct_live_addresses() {
    let before = LIVE_CLASSES.get();
    unsafe {
        let a = nova_class_new(0, 1, empty, 1, 2, 3);
        let b = nova_class_new(0, 1, empty, 1, 2, 3);
        assert_ne!(a, b);
        nova_class_release(b);
        nova_class_release(a);
    }
    assert_eq!(LIVE_CLASSES.get(), before);
}
