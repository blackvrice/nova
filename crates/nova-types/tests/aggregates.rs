use nova_types::{
    struct_layout, ConstValue, StructField, StructId, StructLayout, StructRegistry, StructShape,
    Type,
};
#[test]
fn shared_and_weak_are_move_handles_with_payload_thread_requirements() {
    use nova_types::{is_copy_value, needs_drop, ThreadSafety, TypeInterner};
    let mut types = TypeInterner::default();
    let mut registry = StructRegistry::new();
    let mut guarded = StructShape {
        name: "Guard".into(),
        fields: vec![],
        user_drop: true,
        layout: None,
    };
    guarded.layout = Some(guarded.compute_layout(&registry).unwrap());
    registry.insert(StructId(0), guarded);
    let guard = types.intern(Type::Struct(StructId(0)));
    let scalar = types.intern(Type::Int32);
    let text = types.intern(Type::String);
    let unresolved = types.intern(Type::Error);
    let both = ThreadSafety {
        sendable: true,
        shareable: true,
    };
    let neither = ThreadSafety {
        sendable: false,
        shareable: false,
    };
    let read_only = ThreadSafety {
        sendable: false,
        shareable: true,
    };
    assert_eq!(types.thread_safety(guard, &registry), Some(read_only));
    for make in [Type::Shared, Type::Weak] {
        let handle = make(scalar);
        assert!(!is_copy_value(handle, &registry));
        assert!(needs_drop(handle, &registry));
        let mut fields = vec![StructField {
            name: "field".into(),
            ty: handle,
            mutable: false,
        }];
        let layout = struct_layout(&fields, &registry).unwrap();
        assert_eq!((layout.size, layout.align), (8, 8));
        let safe = types.intern(handle);
        assert_eq!(types.thread_safety(safe, &registry), Some(both));
        for payload in [guard, text] {
            let unsafe_handle = types.intern(make(payload));
            assert_eq!(types.thread_safety(unsafe_handle, &registry), Some(neither));
        }
        let unknown = types.intern(make(unresolved));
        assert_eq!(types.thread_safety(unknown, &registry), None);
        fields.push(StructField {
            name: "independent".into(),
            ty: Type::Struct(StructId(0)),
            mutable: false,
        });
        let shape = StructShape {
            name: "Mixed".into(),
            layout: Some(struct_layout(&fields, &registry).unwrap()),
            fields,
            user_drop: false,
        };
        registry.insert(StructId(1), shape);
        let mixed = types.intern(Type::Struct(StructId(1)));
        assert_eq!(types.thread_safety(mixed, &registry), Some(read_only));
    }
}

#[test]
fn malformed_child_layout_is_rejected_without_arithmetic_panics() {
    for (align, depth, size) in [
        (0, 1, 0),
        (3, 1, 0),
        (8, usize::MAX, 0),
        (8, 1, usize::MAX),
        (8, 1, 3),
    ] {
        let mut shapes = StructRegistry::new();
        shapes.insert(
            StructId(1),
            StructShape {
                name: "bad".into(),
                fields: vec![],
                user_drop: false,
                layout: Some(StructLayout {
                    size,
                    align,
                    depth,
                    occurrences: 0,
                    offsets: vec![],
                }),
            },
        );
        assert_eq!(
            struct_layout(
                &[StructField {
                    name: "f".into(),
                    ty: Type::Struct(StructId(1)),
                    mutable: false
                }],
                &shapes
            ),
            Err(0)
        );
    }
}
#[test]
fn deeply_malformed_const_payload_drop_uses_no_recursive_host_stack() {
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| {
            let mut value = ConstValue::Unit;
            for _ in 0..30_000 {
                value = ConstValue::Struct(StructId(1), vec![value]);
            }
            drop(value);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn p13_deep_mixed_tuple_struct_payload_drop_is_iterative() {
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| {
            let mut value = ConstValue::Unit;
            for index in 0..30000 {
                value = if index % 2 == 0 {
                    ConstValue::Tuple(StructId(1), vec![value])
                } else {
                    ConstValue::Struct(StructId(2), vec![value])
                };
            }
            drop(value);
        })
        .unwrap()
        .join()
        .unwrap();
}
