//! P12 declarations, nominal fields and finite by-value layouts.
use crate::interfaces::MethodAccess;
use crate::Checker;
use nova_hir::{HirId, HirKind, PassingMode, SymbolId};
use nova_resolve::{DefId, DefinitionKind, Resolution};
use nova_source::Span;
use nova_types::{struct_layout, FieldId, StructField, StructId, StructShape, Type};
use std::collections::{BTreeMap, BTreeSet};

#[derive(PartialEq, Eq, Hash)]
pub(super) enum ShapeKey {
    Tuple(Vec<Type>),
    Fixed(nova_types::TypeId, usize),
}

pub(super) struct ShapeRecord {
    first: HirId,
    // Unbuilt shapes still participate in source-ordered limit diagnostics.
    sid: Option<StructId>,
}

impl Checker<'_> {
    pub(super) fn type_definition(&self, id: HirId, name: SymbolId) -> Option<DefId> {
        let owner = self.module.owner(id)?;
        let scope = self.resolved.node_scopes[self.module.units()[owner].root.0]?;
        self.resolved.scopes[scope.0]
            .types
            .get(self.module.symbol(name)?)
            .copied()
    }
    pub(super) fn struct_type_name(&mut self, id: HirId, name: SymbolId) -> Type {
        if let Some(def) = self.type_definition(id, name) {
            if let DefinitionKind::Struct(declaration) | DefinitionKind::Enum(declaration) =
                self.resolved.definitions[def.0].kind
            {
                if self.module.generic_parameters(declaration).is_some() {
                    self.report(
                        2101,
                        self.module.nodes()[id.0].span,
                        &format!(
                            "generic {} requires type arguments",
                            self.nominal_kind(declaration)
                        ),
                        self.resolved.definitions[def.0].span,
                    );
                    return Type::Error;
                }
            }
            if matches!(
                self.resolved.definitions[def.0].kind,
                DefinitionKind::Interface(_)
            ) {
                self.report(
                    2101,
                    self.module.nodes()[id.0].span,
                    "an interface is a constraint and cannot be used as a value type",
                    self.resolved.definitions[def.0].span,
                );
                return Type::Error;
            }
            if matches!(
                self.resolved.definitions[def.0].kind,
                DefinitionKind::TypeAlias(_)
            ) {
                if self.reject_bare_generic_alias(id, name) {
                    return Type::Error;
                }
                return self
                    .result
                    .aliases
                    .get(&def.0)
                    .map_or(Type::Error, |&ty| self.ty(ty));
            }
            return if matches!(
                self.resolved.definitions[def.0].kind,
                DefinitionKind::Enum(_)
            ) {
                Type::Enum(nova_types::EnumId(def.0))
            } else {
                Type::Struct(StructId(def.0))
            };
        }
        let owner = self.module.owner(id).expect("type owner");
        let scope =
            self.resolved.node_scopes[self.module.units()[owner].root.0].expect("root scope");
        if !self.resolved.scopes[scope.0]
            .failed_types
            .contains(self.module.symbol(name).expect("type symbol"))
        {
            if self.module.symbol(name) == Some("StringBuilder") {
                return Type::StringBuilder;
            }
            if self.module.symbol(name) == Some("File") {
                return Type::File;
            }
            if let Some(ty) = self.prelude_enum_named(name) {
                return ty;
            }
            self.report(
                2001,
                self.module.nodes()[id.0].span,
                "undefined type name",
                None,
            );
        }
        Type::Error
    }
    pub(super) fn collect_structs(&mut self) {
        let declarations = self
            .resolved
            .definitions
            .iter()
            .enumerate()
            .filter_map(|(i, d)| match d.kind {
                DefinitionKind::Struct(id) if !self.module.is_template_node(id) => {
                    Some((StructId(i), id))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut invalid = BTreeSet::new();
        for (position, &(sid, id)) in declarations.iter().enumerate() {
            if let Some(arguments) = self.module.nominal_arguments(id) {
                for &argument in arguments {
                    self.type_syntax(argument);
                }
            }
            let node = &self.module.nodes()[id.0];
            let HirKind::Struct {
                name,
                name_span,
                class,
            } = node.kind
            else {
                continue;
            };
            if position >= 1024
                || node
                    .children
                    .iter()
                    .filter(|c| matches!(self.module.nodes()[c.0].kind, HirKind::Field { .. }))
                    .count()
                    > 1024
            {
                self.report(
                    8901,
                    name_span,
                    "P12 limit: 1024 structs per bundle and 1024 fields per struct",
                    None,
                );
                invalid.insert(sid);
            }
            let mut fields = vec![];
            let mut sources = vec![];
            let mut names = BTreeMap::new();
            for &field in &node.children {
                let f = &self.module.nodes()[field.0];
                if matches!(
                    f.kind,
                    HirKind::Function { .. } | HirKind::Implements { .. }
                ) {
                    continue;
                }
                let HirKind::Field {
                    name,
                    name_span,
                    mutable,
                    ..
                } = f.kind
                else {
                    invalid.insert(sid);
                    self.set(field, Type::Error);
                    continue;
                };
                let spelling = self.module.symbol(name).expect("field symbol");
                if let Some(previous) = names.insert(spelling, name_span) {
                    self.report(2002, name_span, "duplicate field", Some(previous));
                    invalid.insert(sid);
                }
                let ty_id = f.children[0];
                let tid = self.type_syntax(ty_id);
                let ty = self.ty(tid);
                if !ty.numeric()
                    && !matches!(
                        ty,
                        Type::Bool
                            | Type::Char
                            | Type::Unit
                            | Type::Struct(_)
                            | Type::Tuple(_)
                            | Type::Enum(_)
                            | Type::Array(_)
                            | Type::Shared(_)
                            | Type::Weak(_)
                            | Type::RawPointer { .. }
                            | Type::FunctionPointer(_)
                            | Type::String
                            | Type::Error
                    )
                {
                    self.report(
                        1102,
                        self.module.nodes()[ty_id.0].span,
                        "struct fields must be Copy or own strings or arrays",
                        None,
                    );
                    invalid.insert(sid);
                }
                if ty == Type::Error {
                    invalid.insert(sid);
                }
                fields.push(StructField {
                    name: spelling.into(),
                    ty,
                    mutable,
                });
                sources.push(field);
                self.set(field, Type::Unit);
            }
            self.result.structs.insert(
                sid,
                StructShape {
                    name: self.module.symbol(name).expect("struct symbol").into(),
                    fields,
                    layout: None,
                    class,
                    user_drop: node
                        .children
                        .iter()
                        .any(|&member| self.module.is_destructor(member)),
                },
            );
            self.result.field_sources.insert(sid, sources);
            self.set(id, Type::Unit);
        }
        self.collect_enums(&mut invalid);
        // Include signature/local annotations before visiting the mixed aggregate graph.
        for (index, node) in self.module.nodes().iter().enumerate() {
            if !self.module.is_abstract_node(HirId(index))
                && matches!(
                    node.kind,
                    HirKind::FixedArrayType { .. }
                        | HirKind::TupleType
                        | HirKind::NullableType
                        | HirKind::GenericType { .. }
                        | HirKind::BuiltinType(_)
                )
            {
                self.type_syntax(HirId(index));
            }
        }
        for (&sid, shape) in &self.result.structs {
            if shape.fields.iter().any(|f| f.ty == Type::Error) {
                invalid.insert(sid);
            }
        }
        let roots = self.result.structs.keys().copied().collect::<Vec<_>>();
        let mut colors = BTreeMap::new();
        for root in roots {
            if colors.contains_key(&root) {
                continue;
            }
            colors.insert(root, 1u8);
            let mut stack = vec![(root, 0usize)];
            while let Some(&(sid, next)) = stack.last() {
                let fields = &self.result.structs[&sid].fields;
                if next == fields.len() {
                    stack.pop();
                    colors.insert(sid, 2);
                    if !invalid.contains(&sid) {
                        if fields
                            .iter()
                            .any(|f| f.ty.aggregate().is_some_and(|dep| invalid.contains(&dep)))
                        {
                            invalid.insert(sid);
                            continue;
                        }
                        let computed = if let Some(enumeration) =
                            self.result.enums.get_mut(&nova_types::EnumId(sid.0))
                        {
                            nova_types::enum_layout(enumeration, &self.result.structs)
                        } else {
                            self.result.structs[&sid].compute_layout(&self.result.structs)
                        };
                        match computed {
                            Ok(layout) => {
                                self.result.structs.get_mut(&sid).expect("shape").layout =
                                    Some(layout)
                            }
                            Err(field) => {
                                invalid.insert(sid);
                                let span = self.aggregate_span(sid);
                                let source = self.result.field_sources[&sid].get(field).copied();
                                self.report(8901, span, "aggregate layout limit: depth 128, size 1048576, expanded fields 65536", source.map(|f| self.module.nodes()[f.0].span));
                                if !self.result.enums.is_empty() {
                                    self.result.diagnostics.last_mut().expect("layout diagnostic").notes.push("mixed aggregate limits: depth 128, size 1048576, expanded fields 65536".into());
                                }
                            }
                        }
                    }
                    continue;
                }
                stack.last_mut().expect("DFS frame").1 += 1;
                let Some(dep) = fields[next].ty.aggregate() else {
                    continue;
                };
                // Object storage is indirect. Its fields are checked at their own root.
                if self
                    .result
                    .structs
                    .get(&dep)
                    .is_some_and(|shape| shape.class)
                {
                    continue;
                }
                match colors.get(&dep).copied().unwrap_or(0) {
                    0 => {
                        colors.insert(dep, 1);
                        stack.push((dep, 0));
                    }
                    1 => {
                        let begin = stack
                            .iter()
                            .position(|(s, _)| *s == dep)
                            .expect("active dependency");
                        let cycle = stack[begin..].to_vec();
                        let source = self.aggregate_field_source(sid, next);
                        self.report(
                            2101,
                            self.module.nodes()[source.0].span,
                            "recursive by-value aggregate layout",
                            None,
                        );
                        for &(s, at) in &cycle {
                            invalid.insert(s);
                            let source_at = self.aggregate_field_source(s, at.saturating_sub(1));
                            if source_at != source {
                                self.result
                                    .diagnostics
                                    .last_mut()
                                    .expect("cycle diagnostic")
                                    .secondary
                                    .push(nova_diagnostics::Label {
                                        span: self.module.nodes()[source_at.0].span,
                                        message: "cycle element".into(),
                                    });
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    fn aggregate_field_source(&self, sid: StructId, index: usize) -> HirId {
        let at = self.result.field_sources[&sid][index];
        if matches!(self.module.nodes()[at.0].kind, HirKind::Field { .. }) {
            self.module.nodes()[at.0].children[0]
        } else {
            at
        }
    }
    fn aggregate_span(&self, sid: StructId) -> Span {
        if let Some(at) = self.result.sum_origins.get(&nova_types::EnumId(sid.0)) {
            self.module.nodes()[at.0].span
        } else if self.result.tuple_ids.contains(&sid) {
            self.module.nodes()[self.result.tuple_origins[&sid].0].span
        } else {
            self.resolved.definitions[sid.0].span.expect("struct span")
        }
    }
    pub(super) fn intern_tuple(&mut self, id: HirId, elements: Vec<Type>, ready: bool) -> Type {
        let node = &self.module.nodes()[id.0];
        let mut valid = true;
        if elements.len() > 1024 {
            self.report(8901, node.span, "tuple element limit: 1024", None);
            valid = false;
        }
        for (index, &ty) in elements.iter().enumerate() {
            if ty == Type::Error {
                valid = false;
            } else if !ty.numeric()
                && !matches!(
                    ty,
                    Type::Unit
                        | Type::Bool
                        | Type::Char
                        | Type::Struct(_)
                        | Type::Tuple(_)
                        | Type::Enum(_)
                        | Type::Array(_)
                        | Type::Shared(_)
                        | Type::Weak(_)
                        | Type::RawPointer { .. }
                        | Type::FunctionPointer(_)
                        | Type::String
                        | Type::Map(..)
                        | Type::File
                )
            {
                self.report(
                    1102,
                    node.children
                        .get(index)
                        .map_or(node.span, |child| self.module.nodes()[child.0].span),
                    "tuple elements must be Copy or own strings or arrays",
                    None,
                );
                valid = false;
            }
        }
        if !valid {
            return Type::Error;
        }
        self.intern_tuple_shape(id, ShapeKey::Tuple(elements), ready, false)
    }

    pub(super) fn intern_span_pair(&mut self, id: HirId, span: Type) -> Type {
        self.intern_tuple_shape(id, ShapeKey::Tuple(vec![span; 2]), true, true)
    }

    pub(super) fn intern_fixed_array(
        &mut self,
        id: HirId,
        element: nova_types::TypeId,
        length: usize,
        length_span: Span,
    ) -> Type {
        let node = &self.module.nodes()[id.0];
        let ty = self.ty(element);
        if !self
            .module
            .owner(id)
            .is_some_and(|i| self.module.units()[i].edition_02)
        {
            self.report(
                2101,
                node.span,
                "FixedArray requires Nova 0.2 extended syntax",
                None,
            );
        } else if length > 1024 {
            self.report(8901, length_span, "FixedArray length limit: 1024", None);
        } else if ty.numeric() || matches!(ty, Type::Bool | Type::Char) {
            return self.intern_tuple_shape(id, ShapeKey::Fixed(element, length), true, false);
        } else if ty != Type::Error {
            self.report(
                2101,
                node.span,
                "FixedArray requires a numeric, bool or char element",
                None,
            );
        }
        Type::Error
    }

    fn intern_tuple_shape(
        &mut self,
        id: HirId,
        shape: ShapeKey,
        ready: bool,
        span_pair: bool,
    ) -> Type {
        let node = &self.module.nodes()[id.0];
        let key = |at: HirId| {
            let span = self.module.nodes()[at.0].span;
            (span.file().as_u32(), span.start(), at.0)
        };
        let entry = self.tuple_shapes.entry(shape).and_modify(|record| {
            if key(id) < key(record.first) {
                record.first = id;
            }
        });
        if let std::collections::hash_map::Entry::Occupied(ref existing) = entry {
            if let Some(sid) = existing.get().sid {
                return if ready && self.result.structs[&sid].layout.is_none() {
                    Type::Error
                } else {
                    Type::Tuple(sid)
                };
            }
        }
        let record = ShapeRecord {
            first: id,
            sid: None,
        };
        if self.result.tuple_ids.len() >= 4096 {
            entry.or_insert(record);
            return Type::Error;
        }
        // Expand homogeneous elements only when creating the layout.
        let field = |(index, ty): (usize, Type)| StructField {
            name: index.to_string(),
            ty,
            mutable: true,
        };
        let (fields, fixed): (Vec<_>, _) = match entry.key() {
            ShapeKey::Tuple(elements) => (
                elements.iter().copied().enumerate().map(field).collect(),
                None,
            ),
            ShapeKey::Fixed(element, length) => {
                let ty = self
                    .result
                    .types
                    .get(*element)
                    .expect("checked fixed element");
                (
                    (0..*length).map(|index| field((index, ty))).collect(),
                    Some(*element),
                )
            }
        };
        let record = entry.or_insert(record);
        let sid = StructId(
            self.resolved.definitions.len() + self.result.tuple_ids.len() + self.result.sums.len(),
        );
        let layout = if span_pair {
            // The private x64 Span ABI is a data pointer and a 64-bit length.
            Some(nova_types::StructLayout {
                size: 32,
                align: 8,
                offsets: vec![0, 16],
                depth: 1,
                occurrences: 2,
            })
        } else if ready {
            match struct_layout(&fields, &self.result.structs) {
                Ok(layout) => Some(layout),
                Err(field) => {
                    self.report(
                        8901,
                        node.span,
                        "aggregate layout limit: depth 128, size 1048576, expanded fields 65536",
                        node.children
                            .get(field)
                            .map(|f| self.module.nodes()[f.0].span),
                    );
                    return Type::Error;
                }
            }
        } else {
            None
        };
        record.sid = Some(sid);
        self.result.tuple_ids.insert(sid);
        self.result.tuple_origins.insert(sid, id);
        if let Some(element) = fixed {
            self.result.fixed_arrays.insert(sid, element);
            self.result.field_sources.insert(
                sid,
                vec![node.children.first().copied().unwrap_or(id); fields.len()],
            );
        } else {
            self.result.field_sources.insert(sid, node.children.clone());
        }
        self.result.structs.insert(
            sid,
            StructShape {
                name: format!("tuple#{}", sid.0),
                fields,
                layout,
                class: false,
                user_drop: false,
            },
        );
        Type::Tuple(sid)
    }
    pub(super) fn check_tuple_limit(&mut self) {
        if self.tuple_shapes.len() > 4096 {
            let mut sources = self
                .tuple_shapes
                .values()
                .map(|record| record.first)
                .collect::<Vec<_>>();
            sources.sort_by_key(|at| {
                let span = self.module.nodes()[at.0].span;
                (span.file().as_u32(), span.start(), at.0)
            });
            self.report(
                8901,
                self.module.nodes()[sources[4096].0].span,
                "unique tuple shape limit: 4096",
                None,
            );
        }
    }
    pub(super) fn tuple_projection(&mut self, id: HirId, index: SymbolId, span: Span) {
        let recv = self.module.nodes()[id.0].children[0];
        let ty = self.ty(self.result.type_table[recv.0]);
        let Type::Tuple(sid) = ty else {
            if ty != Type::Error {
                self.report(2101, span, "numeric selector requires a tuple", None);
            }
            self.set(id, Type::Error);
            return;
        };
        if self.result.fixed_arrays.contains_key(&sid) {
            self.report(2101, span, "use brackets to index a FixedArray", None);
            self.set(id, Type::Error);
            return;
        }
        let index = self
            .module
            .symbol(index)
            .expect("selector symbol")
            .parse::<usize>()
            .ok();
        let Some(index) = index.filter(|&i| i < self.result.structs[&sid].fields.len()) else {
            self.report(2001, span, "tuple index is out of range", None);
            self.set(id, Type::Error);
            return;
        };
        let ty = self.result.structs[&sid].fields[index].ty;
        self.result.projections[id.0] = Some(FieldId {
            structure: sid,
            index,
        });
        self.set(id, ty);
    }
    pub(super) fn constructor_visible(&mut self, def: DefId, span: Span) -> bool {
        if let DefinitionKind::Function(id) = self.resolved.definitions[def.0].kind {
            if self.module.is_initializer(id) && !self.module.visible_from(id, span.file()) {
                self.report(
                    2004,
                    span,
                    if self.module.visibility(id) == nova_hir::Visibility::Private {
                        "initializer is private"
                    } else {
                        "initializer is internal to another package"
                    },
                    self.resolved.definitions[def.0].span,
                );
                return false;
            }
        }
        let DefinitionKind::Struct(id) = self.resolved.definitions[def.0].kind else {
            return true;
        };
        if !self.module.is_template_node(id)
            && self.result.structs[&StructId(def.0)].layout.is_none()
        {
            return false;
        }
        let mut valid = true;
        for &field in &self.module.nodes()[id.0].children {
            if matches!(self.module.nodes()[field.0].kind, HirKind::Field { .. })
                && !self.module.visible_from(field, span.file())
            {
                self.report(
                    2004,
                    span,
                    "constructor requires access to every field",
                    Some(self.module.nodes()[field.0].span),
                );
                valid = false;
            }
        }
        valid
    }
    pub(super) fn projection(&mut self, id: HirId, name: SymbolId, span: Span, direct: bool) {
        let direct = direct && self.method_heads.contains(&id.0);
        let recv = self.module.nodes()[id.0].children[0];
        let ty = self.ty(self.result.type_table[recv.0]);
        if matches!(ty, Type::RawPointer { .. }) {
            if direct && self.module.symbol(name) == Some("isNull") {
                self.result.pointer_null_tests.insert(id);
                self.set(id, Type::Function);
            } else {
                self.report(
                    5101,
                    span,
                    "raw pointers support only direct isNull() calls",
                    None,
                );
                self.set(id, Type::Error);
            }
            return;
        }
        if ty.numeric()
            || matches!(
                ty,
                Type::StringBuilder
                    | Type::String
                    | Type::Char
                    | Type::Bool
                    | Type::File
                    | Type::Enum(
                        nova_types::DURATION | nova_types::TIMESTAMP | nova_types::INSTANT
                    )
            )
            || matches!(ty, Type::Enum(id) if self.result.sums.contains_key(&id)
                || self.result.lock_payloads.contains_key(&id)
                || nova_types::atomic_kind(id).is_some())
        {
            self.primitive_projection(id, name, span, direct, ty);
            return;
        }
        if ty.shared_payload().is_some() {
            self.shared_projection(id, name, span, direct, ty);
            return;
        }
        if matches!(ty,Type::Tuple(sid) if self.result.fixed_arrays.contains_key(&sid)) {
            if matches!(
                self.module.symbol(name),
                Some(
                    "length"
                        | "isEmpty"
                        | "clone"
                        | "contains"
                        | "indexOf"
                        | "lastIndexOf"
                        | "binarySearch"
                        | "set"
                        | "asSpan"
                        | "asReadOnlySpan"
                        | "get"
                        | "getChange"
                        | "first"
                        | "last"
                        | "iter"
                        | "slice"
                        | "take"
                        | "skip"
                        | "readAt"
                        | "changeAt"
                        | "copyTo"
                        | "swap"
                        | "fill"
                        | "reverse"
                        | "sort"
                )
            ) {
                self.array_method_projection(id, name, span, direct);
            } else {
                self.report(
                    2101,
                    span,
                    "unsupported FixedArray method; length is fixed",
                    None,
                );
                self.set(id, Type::Error);
            }
            return;
        }
        if matches!(ty, Type::Array(_) | Type::Map(..)) || ty.span_element().is_some() {
            self.array_method_projection(id, name, span, direct);
            return;
        }
        let Type::Struct(sid) = ty else {
            if ty != Type::Error {
                self.report(
                    2101,
                    if direct {
                        self.module.nodes()[id.0].span
                    } else {
                        span
                    },
                    "field receiver must be a struct",
                    None,
                );
            }
            self.set(id, Type::Error);
            return;
        };
        let spelling = self.module.symbol(name).expect("field symbol");
        if let Some(&def) = self.resolved.methods.get(&(sid.0, spelling.to_owned())) {
            if !direct {
                self.report(
                    1102,
                    self.module.nodes()[id.0].span,
                    "bound method values are outside P22",
                    None,
                );
                self.set(id, Type::Error);
                return;
            }
            let def = if let Some(&selected) = self.overload_targets.get(&id.0) {
                selected
            } else if self.resolved.overloads.contains_key(&def.0) {
                // Delay receiver moves and mutable loans until argument types are known.
                self.result.method_callees[id.0] = Some(def);
                self.set(id, Type::Function);
                return;
            } else {
                def
            };
            let DefinitionKind::Function(method) = self.resolved.definitions[def.0].kind else {
                unreachable!()
            };
            let access = self.check_constrained_method(id, recv, name, Some(span), def);
            if access == MethodAccess::Denied {
                self.set(id, Type::Error);
                return;
            }
            // An interface call uses its proven witness. Direct lookup still
            // requires access to the concrete declaration.
            if access == MethodAccess::Direct && !self.module.visible_from(method, span.file()) {
                self.report(
                    2004,
                    span,
                    if self.module.visibility(method) == nova_hir::Visibility::Private {
                        "struct method is private"
                    } else {
                        "struct method is internal to another package"
                    },
                    self.resolved.definitions[def.0].span,
                );
                self.set(id, Type::Error);
            } else {
                let parameter = self.parameter(def, 0).expect("method receiver");
                let mode = self.module.nodes()[parameter.0].kind.passing_mode();
                let valid = match mode {
                    PassingMode::Change => self.check_change_place(recv),
                    PassingMode::Take if self.needs_drop(ty) => {
                        let place = self.module.ungroup(recv);
                        if self.module.nodes()[place.0].kind == HirKind::Index {
                            self.report_partial_move(place);
                            false
                        } else {
                            !self.check_read_owned_move(recv, false)
                        }
                    }
                    _ => true,
                };
                if valid {
                    self.result.method_callees[id.0] = Some(def);
                }
                self.set(id, if valid { Type::Function } else { Type::Error });
            }
            return;
        }
        self.project_field(id, name, span, sid);
    }
    pub(super) fn safe_field(&mut self, id: HirId, name: SymbolId, span: Span) {
        let recv = self.module.nodes()[id.0].children[0];
        let ty = self.ty(self.result.type_table[recv.0]);
        let payload = match ty {
            Type::Enum(e) => self
                .result
                .sums
                .get(&e)
                .filter(|s| s.family == nova_types::SumFamily::Option)
                .map(|s| s.arguments[0]),
            _ => None,
        };
        let Some(Type::Struct(sid)) = payload else {
            if ty != Type::Error {
                self.report(
                    2101,
                    span,
                    "safe field access requires Option of a structure",
                    None,
                );
            }
            self.set(id, Type::Error);
            return;
        };
        self.project_field(id, name, span, sid);
        let field = self.ty(self.result.type_table[id.0]);
        if field == Type::Error {
            return;
        }
        if self.needs_drop(Type::Struct(sid)) || self.needs_drop(field) {
            self.report(
                2101,
                span,
                "safe field access requires a Copy payload and field",
                None,
            );
            self.set(id, Type::Error);
            return;
        }
        let result = self.intern_sum(
            id,
            nova_types::SumKey {
                family: nova_types::SumFamily::Option,
                arguments: vec![field],
            },
            true,
        );
        self.set(id, result);
    }
    fn project_field(&mut self, id: HirId, name: SymbolId, span: Span, sid: StructId) {
        let recv = self.module.nodes()[id.0].children[0];
        let spelling = self.module.symbol(name).expect("field symbol");
        let Some(index) = self.result.structs[&sid]
            .fields
            .iter()
            .position(|f| f.name == spelling)
        else {
            let unavailable = self.resolved.definitions.get(sid.0).and_then(|def| {
                let DefinitionKind::Struct(instance) = def.kind else { return None };
                let hidden = self.module.deferred_implementation(instance)?;
                if !hidden.iter().any(|id| matches!(self.module.nodes()[id.0].kind, HirKind::Function { name: method, .. } if method == name)) {
                    return None;
                }
                self.module.generic_where(self.module.specialization_template(instance)?)
            });
            if let Some(clause) = unavailable {
                self.report(
                    2101,
                    span,
                    "method requires the conditional interface bounds",
                    Some(self.module.nodes()[clause.0].span),
                );
            } else {
                let message = if self.result.structs[&sid].class {
                    "undefined class field or method"
                } else {
                    "undefined struct field"
                };
                self.report(2001, span, message, None);
            }
            self.set(id, Type::Error);
            return;
        };
        let field = self.result.field_sources[&sid][index];
        if !self.module.visible_from(field, span.file()) {
            self.report(
                2004,
                span,
                if self.module.visibility(field) == nova_hir::Visibility::Private {
                    "struct field is private"
                } else {
                    "struct field is internal to another package"
                },
                Some(self.module.nodes()[field.0].span),
            );
            self.set(id, Type::Error);
            return;
        }
        let ty = self.result.structs[&sid].fields[index].ty;
        let field = FieldId {
            structure: sid,
            index,
        };
        self.result.projections[id.0] = Some(field);
        if self.is_initializer_self(recv) {
            self.result.initializer_fields.insert(id.0, field);
        }
        self.set(id, ty);
    }
    pub(super) fn assignment_target(&mut self, mut id: HirId) -> bool {
        if self.is_destructor_self(id) {
            self.report(
                4201,
                self.module.nodes()[id.0].span,
                "cannot replace self while its drop block is running",
                None,
            );
            return false;
        }
        let target = id;
        let mut path = vec![];
        loop {
            id = self.module.ungroup(id);
            let node = &self.module.nodes()[id.0];
            match node.kind {
                HirKind::Index => {
                    let base = node.children[0];
                    let ty = self.ty(self.result.type_table[base.0]);
                    if ty.span_element().is_some() {
                        if id == target
                            && matches!(self.module.nodes()[base.0].kind, HirKind::Name(_))
                        {
                            if matches!(ty, Type::Span(_)) {
                                return true;
                            }
                        } else {
                            self.report(
                                1102,
                                self.module.nodes()[target.0].span,
                                "projected assignment through a span is unsupported",
                                None,
                            );
                            return false;
                        }
                    }
                }
                HirKind::Projection { .. } | HirKind::TupleProjection { .. } => path.push(id),
                _ => break,
            }
            id = node.children[0];
        }
        let Some(Resolution::Definition(def)) = self.resolved.references[id.0] else {
            return false;
        };
        let d = &self.resolved.definitions[def.0];
        if !d.mutable {
            self.report(
                3004,
                self.module.nodes()[id.0].span,
                "assignment requires a mutable local var",
                d.span,
            );
            return false;
        }
        if let nova_resolve::DefinitionKind::Local(binding) = d.kind {
            self.result.mutable_uses.insert(binding);
        }
        for id in path.into_iter().rev() {
            let Some(field) = self.result.projections[id.0] else {
                return false;
            };
            if !self.result.structs[&field.structure].fields[field.index].mutable {
                let span = match self.module.nodes()[id.0].kind {
                    HirKind::Projection { name_span, .. } => name_span,
                    HirKind::TupleProjection { index_span, .. } => index_span,
                    _ => unreachable!(),
                };
                let source = self.result.field_sources[&field.structure][field.index];
                self.report(
                    3004,
                    span,
                    "assignment path crosses a let field",
                    Some(self.module.nodes()[source.0].span),
                );
                return false;
            }
        }
        true
    }
}
