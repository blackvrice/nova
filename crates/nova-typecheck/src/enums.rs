use crate::Checker;
use nova_hir::{HirId, HirKind, SymbolId};
use nova_resolve::DefinitionKind;
use nova_types::{
    EnumId, EnumShape, EnumVariant, StructField, StructId, StructShape, Type, VariantId,
    BOUNDARY_ERROR, DURATION, ENV_ERROR, INSTANT, PARSE_ERROR, RANDOM_ERROR, RANDOM_STATE,
    TIMESTAMP, UTF8_ERROR,
};
use nova_types::{
    LockKind, ATOMIC_ORDER_ERROR, FILE_MODE, IO_ERROR, IO_ERROR_KIND, MEMORY_ORDER, MUTEX_ERROR,
    THREAD_ERROR, THREAD_HANDLE,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MatchPattern {
    Variant(VariantId),
    Bool(bool),
    Wildcard,
}

impl Checker<'_> {
    pub(super) fn prelude_enum_named(&mut self, name: SymbolId) -> Option<Type> {
        let id = match self.module.symbol(name)? {
            "BoundaryError" => BOUNDARY_ERROR,
            "Utf8Error" => UTF8_ERROR,
            "ParseError" => PARSE_ERROR,
            "EnvError" => ENV_ERROR,
            "Instant" => INSTANT,
            "Duration" => DURATION,
            "Timestamp" => TIMESTAMP,
            "RandomError" => RANDOM_ERROR,
            "RandomState" => RANDOM_STATE,
            "FileMode" => FILE_MODE,
            "IoErrorKind" => IO_ERROR_KIND,
            "IoError" => IO_ERROR,
            "MemoryOrder" => MEMORY_ORDER,
            "AtomicOrderError" => ATOMIC_ORDER_ERROR,
            "ThreadHandle" => THREAD_HANDLE,
            "ThreadError" => THREAD_ERROR,
            "MutexError" => MUTEX_ERROR,
            _ => return None,
        };
        Some(self.prelude_enum(id))
    }

    pub(super) fn prelude_enum(&mut self, id: EnumId) -> Type {
        let sid = StructId(id.0);
        if !self.result.enums.contains_key(&id) {
            let (name, variants): (&str, &[(&str, &[Type])]) = match id {
                BOUNDARY_ERROR => (
                    "BoundaryError",
                    &[("InvalidRange", &[]), ("NotCharBoundary", &[])],
                ),
                UTF8_ERROR => (
                    "Utf8Error",
                    &[("InvalidBytes", &[Type::UInt64, self.byte_array_type()])],
                ),
                PARSE_ERROR => ("ParseError", &[("InvalidInput", &[]), ("OutOfRange", &[])]),
                ENV_ERROR => (
                    "EnvError",
                    &[("InvalidName", &[]), ("InvalidEncoding", &[])],
                ),
                INSTANT => ("Instant", &[("MonotonicTicks", &[Type::UInt64])]),
                DURATION => ("Duration", &[("Nanoseconds", &[Type::UInt64])]),
                TIMESTAMP => ("Timestamp", &[("UnixMilliseconds", &[Type::Int64])]),
                RANDOM_ERROR => ("RandomError", &[("OsFailure", &[Type::Int32])]),
                RANDOM_STATE => ("RandomState", &[("State", &[Type::UInt64])]),
                FILE_MODE => (
                    "FileMode",
                    &[("Read", &[]), ("Write", &[]), ("Append", &[])],
                ),
                IO_ERROR_KIND => (
                    "IoErrorKind",
                    &[
                        ("InvalidInput", &[]),
                        ("NotFound", &[]),
                        ("PermissionDenied", &[]),
                        ("AlreadyExists", &[]),
                        ("Interrupted", &[]),
                        ("Other", &[]),
                        ("BrokenPipe", &[]),
                    ],
                ),
                IO_ERROR => {
                    let kind = self.prelude_enum(IO_ERROR_KIND);
                    (
                        "IoError",
                        &[
                            ("OpenFailed", &[kind, Type::Int32]),
                            ("CloseFailed", &[kind, Type::Int32]),
                            ("ReadFailed", &[kind, Type::Int32]),
                            ("WriteFailed", &[kind, Type::Int32]),
                            ("FlushFailed", &[kind, Type::Int32]),
                        ],
                    )
                }
                MEMORY_ORDER => (
                    "MemoryOrder",
                    &[
                        ("Relaxed", &[]),
                        ("Acquire", &[]),
                        ("Release", &[]),
                        ("AcqRel", &[]),
                        ("SeqCst", &[]),
                    ],
                ),
                ATOMIC_ORDER_ERROR => (
                    "AtomicOrderError",
                    &[
                        ("InvalidLoad", &[]),
                        ("InvalidStore", &[]),
                        ("InvalidCompareExchange", &[]),
                    ],
                ),
                THREAD_HANDLE => {
                    let bits = self.result.types.intern(Type::UInt64);
                    let storage = Type::Shared(bits);
                    self.result.types.intern(storage);
                    ("ThreadHandle", &[("$storage", &[storage])])
                }
                THREAD_ERROR => (
                    "ThreadError",
                    &[("SpawnFailed", &[Type::Int32]), ("JoinFailed", &[])],
                ),
                MUTEX_ERROR => ("MutexError", &[("AlreadyLocked", &[])]),
                id if nova_types::atomic_kind(id).is_some() => {
                    let bits = self.result.types.intern(Type::UInt64);
                    let storage = Type::Shared(bits);
                    self.result.types.intern(storage);
                    ("Atomic", &[("$storage", &[storage])])
                }
                _ => unreachable!("unknown prelude enum"),
            };
            let mut shape = EnumShape {
                name: name.into(),
                variants: variants
                    .iter()
                    .map(|&(name, fields)| EnumVariant {
                        name: name.into(),
                        fields: fields
                            .iter()
                            .enumerate()
                            .map(|(index, &ty)| StructField {
                                name: index.to_string(),
                                ty,
                                mutable: false,
                            })
                            .collect(),
                        layout: None,
                    })
                    .collect(),
            };
            let layout = nova_types::enum_layout(&mut shape, &self.result.structs)
                .expect("valid built-in enum layout");
            self.result.structs.insert(
                sid,
                StructShape {
                    name: shape.name.clone(),
                    fields: shape
                        .variants
                        .iter()
                        .flat_map(|v| v.fields.iter().cloned())
                        .collect(),
                    class: false,
                    user_drop: false,
                    layout: Some(layout),
                },
            );
            self.result.enums.insert(id, shape);
            self.result.field_sources.insert(sid, vec![]);
        }
        Type::Enum(id)
    }

    pub(super) fn enum_limit(&mut self, span: nova_source::Span, message: &str) {
        self.report(8901, span, message, None);
        self.result
            .diagnostics
            .last_mut()
            .expect("limit diagnostic")
            .notes
            .push(message.into());
    }
    pub(super) fn collect_enums(&mut self, invalid: &mut BTreeSet<StructId>) {
        let declarations = self
            .resolved
            .definitions
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                if let DefinitionKind::Enum(id) = d.kind {
                    (!self.module.is_template_node(id)).then_some((EnumId(i), id))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        for (position, (eid, id)) in declarations.into_iter().enumerate() {
            let node = &self.module.nodes()[id.0];
            let HirKind::Enum { name, name_span } = node.kind else {
                continue;
            };
            if let Some(arguments) = self.module.nominal_arguments(id) {
                for &argument in arguments {
                    self.type_syntax(argument);
                }
            }
            let sid = StructId(eid.0);
            let mut variants = vec![];
            let mut flat = vec![];
            let mut sources = vec![];
            let mut names = BTreeMap::new();
            if position >= 1024 {
                if position == 1024 {
                    self.enum_limit(name_span, "Enum count limit: 1024");
                }
                invalid.insert(sid);
            }
            let children =
                node.children.iter().copied().filter(|id| {
                    !matches!(self.module.nodes()[id.0].kind, HirKind::Implements { .. })
                });
            for (index, variant) in children.enumerate() {
                let v = &self.module.nodes()[variant.0];
                let HirKind::Variant { name, name_span } = v.kind else {
                    invalid.insert(sid);
                    continue;
                };
                let spelling = self.module.symbol(name).expect("variant name");
                if let Some(previous) = names.insert(spelling, name_span) {
                    self.report(2002, name_span, "duplicate variant", Some(previous));
                }
                if index == 1024 {
                    self.enum_limit(name_span, "variant count limit: 1024");
                    invalid.insert(sid);
                }
                let mut fields = vec![];
                for (at, &ty_node) in v.children.iter().enumerate() {
                    let tid = self.type_syntax(ty_node);
                    let ty = self.ty(tid);
                    if at == 1024 {
                        self.enum_limit(
                            self.module.nodes()[ty_node.0].span,
                            "payload component limit: 1024",
                        );
                        invalid.insert(sid);
                    }
                    if ty == Type::Error {
                        invalid.insert(sid);
                    } else if !ty.numeric()
                        && !matches!(
                            ty,
                            Type::Unit
                                | Type::Bool
                                | Type::Char
                                | Type::Array(_)
                                | Type::String
                                | Type::Shared(_)
                                | Type::Weak(_)
                                | Type::RawPointer { .. }
                                | Type::FunctionPointer(_)
                        )
                        && ty.aggregate().is_none()
                    {
                        self.report(
                            1102,
                            self.module.nodes()[ty_node.0].span,
                            "Enum payload must be Copy or own strings or arrays",
                            None,
                        );
                        invalid.insert(sid);
                    }
                    fields.push(StructField {
                        name: at.to_string(),
                        ty,
                        mutable: false,
                    });
                    sources.push(ty_node);
                }
                flat.extend(fields.iter().cloned());
                variants.push(EnumVariant {
                    name: spelling.into(),
                    fields,
                    layout: None,
                });
                self.set(variant, Type::Unit);
            }
            self.result.enums.insert(
                eid,
                EnumShape {
                    name: self.module.symbol(name).expect("enum name").into(),
                    variants,
                },
            );
            self.result.structs.insert(
                sid,
                StructShape {
                    name: self.module.symbol(name).expect("enum name").into(),
                    fields: flat,
                    layout: None,
                    class: false,
                    user_drop: false,
                },
            );
            self.result.field_sources.insert(sid, sources);
            self.set(id, Type::Unit);
        }
    }

    pub(super) fn resolve_variant(
        &mut self,
        id: HirId,
        expected: Option<Type>,
    ) -> Option<VariantId> {
        if self.result.variants[id.0].is_some() {
            return self.result.variants[id.0];
        }
        if !self.attempted_variants.insert(id.0) {
            return None;
        }
        let (owner, owner_span, name, name_span) = match self.module.nodes()[id.0].kind {
            HirKind::VariantPath {
                owner,
                owner_span,
                name,
                name_span,
            }
            | HirKind::PatternVariant {
                owner,
                owner_span,
                name,
                name_span,
                ..
            } => (owner, owner_span, name, name_span),
            _ => return None,
        };
        let Some(def) = self.type_definition(id, owner) else {
            let root = self.module.units()[self.module.owner(id).expect("owner")].root;
            let scope = self.resolved.node_scopes[root.0].expect("root scope");
            if !self.resolved.scopes[scope.0]
                .failed_types
                .contains(self.module.symbol(owner).expect("type name"))
            {
                if let Some(Type::Enum(enumeration)) = self.prelude_enum_named(owner) {
                    return self.find_variant(id, enumeration, name, name_span);
                }
                self.report(2001, owner_span, "undefined Enum type", None);
            }
            return None;
        };
        if matches!(
            self.resolved.definitions[def.0].kind,
            DefinitionKind::TypeAlias(_)
        ) {
            self.report(
                1102,
                self.module.nodes()[id.0].span,
                "alias variant heads are unsupported",
                None,
            );
            return None;
        }
        let DefinitionKind::Enum(declaration) = self.resolved.definitions[def.0].kind else {
            self.report(2101, owner_span, "variant owner must be Enum", None);
            return None;
        };
        let enumeration = if let Some(variables) = self.module.generic_parameters(declaration) {
            let target = self.module.specialization_target(id).or_else(|| {
                let Type::Enum(expected) = expected? else {
                    return None;
                };
                let DefinitionKind::Enum(instance) =
                    self.resolved.definitions.get(expected.0)?.kind
                else {
                    return None;
                };
                (self.module.specialization_template(instance) == Some(declaration))
                    .then_some(instance)
            });
            let Some(instance) = target else {
                if !self.module.nodes()[declaration.0].children.iter().any(|&child| {
                    matches!(self.module.nodes()[child.0].kind, HirKind::Variant { name: candidate, .. } if candidate == name)
                }) {
                    self.report(2001, name_span, "undefined variant", None);
                } else if expected.is_some_and(|ty| ty != Type::Error) {
                    self.report(2101, owner_span, "generic enum differs from expected type", None);
                } else if expected.is_none() {
                    let (symbol, declared) = variables[0];
                    let variable = self.module.symbol(symbol).unwrap_or("?");
                    self.report(2101, owner_span, &format!("cannot infer type argument {variable}; annotate the result"), Some(declared));
                }
                return None;
            };
            EnumId(self.resolved.declaration_ids[instance.0]?.0)
        } else {
            EnumId(def.0)
        };
        self.find_variant(id, enumeration, name, name_span)
    }

    fn find_variant(
        &mut self,
        id: HirId,
        enumeration: EnumId,
        name: SymbolId,
        name_span: nova_source::Span,
    ) -> Option<VariantId> {
        if matches!(enumeration, INSTANT | RANDOM_STATE | THREAD_HANDLE)
            || LockKind::of(enumeration).is_some()
        {
            let name = &self.result.enums[&enumeration].name;
            self.report(
                2101,
                name_span,
                &format!("{name} has no public variants"),
                None,
            );
            return None;
        }
        let shape = &self.result.enums[&enumeration];
        let Some(index) = shape
            .variants
            .iter()
            .position(|v| Some(v.name.as_str()) == self.module.symbol(name))
        else {
            self.report(2001, name_span, "undefined variant", None);
            return None;
        };
        let variant = VariantId { enumeration, index };
        self.result.variants[id.0] = Some(variant);
        Some(variant)
    }

    pub(super) fn finish_variant(&mut self, id: HirId, callee: bool, expected: Option<Type>) {
        if let Some(variant) = self.resolve_variant(id, expected) {
            if callee {
                self.set(id, Type::Unit);
            } else if !self.result.enums[&variant.enumeration].variants[variant.index]
                .fields
                .is_empty()
            {
                self.report(
                    2201,
                    self.module.nodes()[id.0].span,
                    "payload variant requires arguments",
                    None,
                );
                self.set(id, Type::Error);
            } else {
                self.set(id, Type::Enum(variant.enumeration));
            }
        } else {
            self.set(id, Type::Error);
        }
    }
    pub(super) fn finish_variant_call(&mut self, id: HirId) {
        let v = self.result.variants[id.0].expect("checked variant");
        let node = &self.module.nodes()[id.0];
        let fields = self.result.enums[&v.enumeration].variants[v.index]
            .fields
            .clone();
        let mut wrong = fields.len() != node.children.len() - 1;
        if wrong {
            self.report(
                2201,
                node.span,
                "variant argument arity does not match",
                None,
            );
        }
        for (&arg, field) in node.children[1..].iter().zip(fields) {
            let tid = self.result.types.intern(field.ty);
            wrong |= self.mismatch(arg, tid, None)
                || self.ty(self.result.type_table[arg.0]) == Type::Error
                || self.check_read_owned_move(arg, false);
        }
        self.set(
            id,
            if wrong {
                Type::Error
            } else {
                Type::Enum(v.enumeration)
            },
        );
    }

    pub(super) fn prepare_match(&mut self, id: HirId) {
        if self.is_nested_match(id) {
            self.prepare_nested_match(id);
            return;
        }
        let node = &self.module.nodes()[id.0];
        let HirKind::Match { keyword } = node.kind else {
            return;
        };
        let ty = self.ty(self.result.type_table[node.children[0].0]);
        let domain = match ty {
            Type::Bool => 2,
            Type::Enum(e) => self.result.enums[&e].variants.len(),
            Type::Error => 0,
            _ => {
                self.report(
                    2101,
                    self.module.nodes()[node.children[0].0].span,
                    "match requires Bool or Enum",
                    None,
                );
                0
            }
        };
        let mut covered = vec![None; domain];
        for (index, &arm) in node.children[1..].iter().enumerate() {
            if self.module.nodes()[arm.0].kind != HirKind::Arm {
                continue;
            }
            let pattern = self.module.nodes()[arm.0].children[0];
            let p = &self.module.nodes()[pattern.0];
            if index == 1025 {
                self.enum_limit(p.span, "match arm limit: 1025");
            }
            let mut cases = vec![];
            match p.kind {
                HirKind::Wildcard => {
                    self.result.patterns[pattern.0] = Some(MatchPattern::Wildcard);
                    cases.extend(0..domain);
                }
                HirKind::PatternBoolean(b) => {
                    self.result.patterns[pattern.0] = Some(MatchPattern::Bool(b));
                    if ty == Type::Bool {
                        cases.push(usize::from(b));
                    } else if ty != Type::Error {
                        self.report(2101, p.span, "Bool pattern requires Bool scrutinee", None);
                    }
                }
                HirKind::PatternNone | HirKind::PatternVariant { .. } => {
                    let (owner_span, name_span) = match p.kind {
                        HirKind::PatternVariant {
                            owner_span,
                            name_span,
                            ..
                        } => (owner_span, name_span),
                        _ => (p.span, p.span),
                    };
                    let builtin = self.sum_head(pattern).is_some();
                    let expected = self.result.types.intern(ty);
                    let variant = if builtin {
                        self.prepare_sum(pattern, Some(expected))
                    } else {
                        self.resolve_variant(pattern, Some(ty))
                    };
                    if builtin && variant.is_none() {
                        self.sum_error(pattern, pattern, Some(expected));
                    }
                    if let Some(v) = variant {
                        self.result.patterns[pattern.0] = Some(MatchPattern::Variant(v));
                        if ty == Type::Enum(v.enumeration) {
                            cases.push(v.index);
                        } else if ty != Type::Error {
                            self.report(
                                2101,
                                nova_source::Span::new(
                                    owner_span.file(),
                                    owner_span.start(),
                                    name_span.end(),
                                )
                                .expect("path span"),
                                "pattern Enum differs from scrutinee",
                                None,
                            );
                        }
                        let fields = self.result.enums[&v.enumeration].variants[v.index]
                            .fields
                            .clone();
                        if fields.len() != p.children.len() {
                            self.report(2201, p.span, "variant pattern arity does not match", None);
                        }
                        for (at, &binder) in p.children.iter().enumerate() {
                            let bt = fields.get(at).map_or(Type::Error, |f| f.ty);
                            if let Some(def) = self.resolved.declaration_ids[binder.0] {
                                self.result.definition_types[def.0] = self.result.types.intern(bt);
                            }
                            self.set(binder, bt);
                        }
                    }
                }
                _ => {}
            }
            if !cases.is_empty() && cases.iter().all(|&at| covered[at].is_some()) {
                self.report(3102, p.span, "unreachable match arm", None);
                let mut previous = cases
                    .iter()
                    .filter_map(|&at| covered[at])
                    .collect::<Vec<HirId>>();
                previous.sort_by_key(|at| self.module.nodes()[at.0].span.start());
                previous.dedup();
                for at in previous {
                    self.result
                        .diagnostics
                        .last_mut()
                        .expect("arm diagnostic")
                        .secondary
                        .push(nova_diagnostics::Label {
                            span: self.module.nodes()[at.0].span,
                            message: "covering pattern".into(),
                        });
                }
            }
            for at in cases {
                if covered[at].is_none() {
                    covered[at] = Some(pattern);
                }
            }
            self.set(pattern, Type::Unit);
            self.set(arm, Type::Unit);
        }
        if domain > 0 && covered.iter().any(Option::is_none) {
            self.report(3101, keyword, "incomplete match", None);
            let missing = covered
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_none())
                .map(|(at, _)| match ty {
                    Type::Enum(e) => self.result.enums[&e].variants[at].name.clone(),
                    _ => if at == 0 { "false" } else { "true" }.into(),
                })
                .collect::<Vec<_>>();
            self.result
                .diagnostics
                .last_mut()
                .expect("coverage diagnostic")
                .notes
                .push(format!("missing: {}", missing.join(", ")));
        } else if domain > 0 {
            self.result.exhaustive_matches.insert(id.0);
        }
    }
}
