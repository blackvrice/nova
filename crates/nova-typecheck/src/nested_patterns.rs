//! P24 flat typed pattern arena and bounded, memoized constructor usefulness.
//! No value-domain Cartesian expansion and no recursively owned pattern trees.
use crate::Checker;
use nova_hir::{HirId, HirKind};
use nova_types::{EnumRegistry, StructId, StructRegistry, SumFamily, SumRegistry, Type, VariantId};
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

pub const PATTERN_NODE_LIMIT: usize = 10_000;
pub const MATRIX_TASK_LIMIT: usize = 100_000;
pub const MATRIX_CELL_LIMIT: usize = 1_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecursivePatternKind {
    Wildcard,
    NamedField,
    Group,
    Bool(bool),
    Char(char),
    Integer(nova_types::IntegerValue),
    IntegerRange(nova_types::IntegerValue, nova_types::IntegerValue),
    Float(nova_types::FloatValue),
    Unit,
    Struct(StructId),
    Tuple(StructId),
    Variant(VariantId),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecursivePattern {
    pub ty: Type,
    pub kind: RecursivePatternKind,
    pub children: Vec<HirId>,
    /// Explicit Struct/Tuple/Variant component indices, aligned with checked children.
    pub field_indices: Vec<usize>,
}

// Source children include the marker; checked children select real declaration slots.
struct RestComponents {
    children: Vec<HirId>,
    indices: Vec<usize>,
    types: Vec<Type>,
    annotations: Vec<Option<HirId>>,
}
fn rest_components(
    children: &[HirId],
    rest: usize,
    fields: &[Type],
    annotations: &[HirId],
) -> RestComponents {
    let explicit = children.len() - 1;
    let mut result = RestComponents {
        children: Vec::with_capacity(explicit),
        indices: Vec::with_capacity(explicit),
        types: Vec::with_capacity(children.len()),
        annotations: Vec::with_capacity(children.len()),
    };
    for (at, &child) in children.iter().enumerate() {
        if at == rest {
            result.types.push(Type::Unit);
            result.annotations.push(None);
            continue;
        }
        let index = if at < rest {
            at
        } else {
            fields.len().saturating_sub(explicit) + at - 1
        };
        result.children.push(child);
        result.indices.push(index);
        result
            .types
            .push(fields.get(index).copied().unwrap_or(Type::Error));
        result.annotations.push(annotations.get(index).copied());
    }
    result
}

impl Checker<'_> {
    fn is_owned_user_enum(&self, ty: Type) -> bool {
        matches!(ty, Type::Enum(id) if !self.result.sums.contains_key(&id)) && self.needs_drop(ty)
    }

    pub(super) fn is_nested_match(&self, id: HirId) -> bool {
        let node = &self.module.nodes()[id.0];
        let ty = self.ty(self.result.type_table[node.children[0].0]);
        if self.owned_projection(node.children[0]).is_some()
            || matches!(
                ty,
                Type::Tuple(_) | Type::Unit | Type::Struct(_) | Type::Char
            )
            || (matches!(ty, Type::Enum(_)) && self.needs_drop(ty))
            || ty.numeric()
        {
            return true;
        }
        self.module.nodes()[id.0].children[1..].iter().any(|&arm| {
            if self.module.nodes()[arm.0].kind != HirKind::Arm {
                return false;
            }
            if self.module.nodes()[arm.0].children.len() == 3 {
                return true;
            }
            let pattern = &self.module.nodes()[self.module.nodes()[arm.0].children[0].0];
            match pattern.kind {
                HirKind::Wildcard | HirKind::PatternBoolean(_) | HirKind::PatternNone => false,
                HirKind::PatternVariant { .. } => pattern.children.iter().any(|c| {
                    !matches!(
                        self.module.nodes()[c.0].kind,
                        HirKind::Binder { .. } | HirKind::Wildcard
                    )
                }),
                _ => true,
            }
        })
    }

    fn type_recursive_pattern(
        &mut self,
        root: HirId,
        ty: Type,
        annotation: Option<nova_source::Span>,
        count: &mut usize,
        limit_message: &str,
        scrutinee: HirId,
    ) -> bool {
        let mut valid = true;
        let before = self.result.diagnostics.len();
        let mut names = BTreeSet::new();
        let consumes = matches!(
            self.module.nodes()[self.module.ungroup(scrutinee).0].kind,
            HirKind::Take { .. } | HirKind::Call
        );
        let owns_value = consumes
            || matches!(
                self.module.nodes()[self.module.ungroup(scrutinee).0].kind,
                HirKind::Try { .. } | HirKind::VariantPath { .. } | HirKind::None | HirKind::Tuple
            );
        let mut whole = root;
        while self.module.nodes()[whole.0].kind == HirKind::PatternGroup {
            whole = self.module.nodes()[whole.0].children[0];
        }
        let restrict_fields = matches!(ty, Type::Struct(_) | Type::Tuple(_))
            || self.owned_projection(scrutinee).is_some();
        let mut work = vec![(root, ty, annotation, restrict_fields, false)];
        while let Some((pattern, expected, annotation, restrict_fields, needs_enum_take)) =
            work.pop()
        {
            *count += 1;
            if *count == PATTERN_NODE_LIMIT + 1 {
                self.enum_limit(self.module.nodes()[pattern.0].span, limit_message);
                valid = false;
            }
            let p = &self.module.nodes()[pattern.0];
            let mut pattern_children = p.children.clone();
            let mut field_indices = vec![];
            let mut fields = vec![];
            let mut field_annotations = vec![];
            let mut component_annotations: Option<Vec<Option<HirId>>> = None;
            let kind = match p.kind {
                HirKind::Binder { name, .. } => {
                    if self.module.borrows_closure_payload(pattern) {
                        // The synthesized dispatch arm forwards a read snapshot.
                    } else if self.result.requires_move(expected) {
                        if restrict_fields && pattern != whole {
                            self.report(4103, p.span, "cannot bind an owned field in a product pattern; move the whole owner instead", annotation);
                            valid = false;
                        } else if !owns_value {
                            self.report(
                                4103,
                                p.span,
                                "use take on the whole owner before binding an owned payload",
                                Some(self.module.nodes()[scrutinee.0].span),
                            );
                            valid = false;
                        }
                    } else if self.needs_drop(expected) {
                        if restrict_fields {
                            self.report(4103, p.span, "cannot bind an owned field in a product pattern; move the whole owner instead", annotation);
                            valid = false;
                        } else if !consumes
                            && (needs_enum_take || self.is_owned_user_enum(expected))
                        {
                            self.report(
                                4103,
                                p.span,
                                "use take on the whole enum before binding its owned payload",
                                Some(self.module.nodes()[scrutinee.0].span),
                            );
                            valid = false;
                        }
                    }
                    if !names.insert(name.0) || self.resolved.declaration_ids[pattern.0].is_none() {
                        valid = false;
                    }
                    RecursivePatternKind::Wildcard
                }
                HirKind::Wildcard | HirKind::PatternRest => RecursivePatternKind::Wildcard,
                HirKind::PatternField { .. } => {
                    fields.push(expected);
                    RecursivePatternKind::NamedField
                }
                HirKind::PatternGroup => {
                    fields.push(expected);
                    RecursivePatternKind::Group
                }
                HirKind::PatternInteger {
                    ref spelling,
                    minus,
                    ..
                } => {
                    if let Some(kind) = expected.integer() {
                        if let Some(value) = crate::integer(spelling, minus.is_some(), kind) {
                            RecursivePatternKind::Integer(value)
                        } else {
                            self.report(
                                2102,
                                p.span,
                                "integer pattern is outside component range",
                                annotation,
                            );
                            RecursivePatternKind::Wildcard
                        }
                    } else {
                        if expected != Type::Error {
                            self.report(
                                2101,
                                p.span,
                                "integer pattern requires integer component",
                                annotation,
                            );
                        }
                        RecursivePatternKind::Wildcard
                    }
                }
                HirKind::PatternIntegerRange { .. } => {
                    pattern_children.clear();
                    if let Some(kind) = expected.integer() {
                        fields.extend([expected; 2]);
                        let endpoint = |index: usize| {
                            let HirKind::PatternInteger {
                                spelling, minus, ..
                            } = &self.module.nodes()[p.children[index].0].kind
                            else {
                                unreachable!("validated range endpoint")
                            };
                            crate::integer(spelling, minus.is_some(), kind)
                        };
                        match (endpoint(0), endpoint(1)) {
                            (Some(low), Some(high)) if low.value() <= high.value() => {
                                RecursivePatternKind::IntegerRange(low, high)
                            }
                            (Some(_), Some(_)) => {
                                self.report(
                                    2201,
                                    p.span,
                                    "integer range pattern is reversed",
                                    annotation,
                                );
                                RecursivePatternKind::Wildcard
                            }
                            _ => RecursivePatternKind::Wildcard,
                        }
                    } else {
                        if expected != Type::Error {
                            self.report(
                                2101,
                                p.span,
                                "integer range pattern requires integer component",
                                annotation,
                            );
                        }
                        RecursivePatternKind::Wildcard
                    }
                }
                HirKind::PatternFloat {
                    ref spelling,
                    digits,
                    minus,
                } => {
                    if let Some(kind) = expected.float() {
                        match nova_types::FloatValue::parse_decimal(kind, spelling) {
                            Ok(value) => RecursivePatternKind::Float(if minus.is_some() {
                                value.negated()
                            } else {
                                value
                            }),
                            Err(_) => {
                                self.report(
                                    2102,
                                    digits,
                                    "float pattern is outside component finite range",
                                    annotation,
                                );
                                RecursivePatternKind::Wildcard
                            }
                        }
                    } else {
                        if expected != Type::Error {
                            self.report(
                                2101,
                                p.span,
                                "float pattern requires Float32 or Float64 component",
                                annotation,
                            );
                        }
                        RecursivePatternKind::Wildcard
                    }
                }
                HirKind::PatternCharacter(value) => {
                    if expected != Type::Char && expected != Type::Error {
                        self.report(
                            2101,
                            p.span,
                            "char pattern requires Char component",
                            annotation,
                        );
                    }
                    RecursivePatternKind::Char(value)
                }
                HirKind::PatternBoolean(value) => {
                    if expected != Type::Bool && expected != Type::Error {
                        self.report(
                            2101,
                            p.span,
                            "Bool pattern requires Bool component",
                            annotation,
                        );
                    }
                    RecursivePatternKind::Bool(value)
                }
                HirKind::PatternUnit => {
                    if expected != Type::Unit && expected != Type::Error {
                        self.report(
                            2101,
                            p.span,
                            "Unit pattern requires Unit component",
                            annotation,
                        );
                    }
                    RecursivePatternKind::Unit
                }
                HirKind::PatternStruct { name, name_span } => {
                    let mut structure = None;
                    if expected != Type::Error {
                        if let Some(def) = self.type_definition(pattern, name) {
                            match self.resolved.definitions[def.0].kind {
                                nova_resolve::DefinitionKind::Struct(declaration) => {
                                    let def = match expected {
                                        Type::Struct(actual) if matches!(self.resolved.definitions[actual.0].kind, nova_resolve::DefinitionKind::Struct(instance) if self.module.specialization_template(instance) == Some(declaration)) => {
                                            nova_resolve::DefId(actual.0)
                                        }
                                        _ => def,
                                    };
                                    let sid = StructId(def.0);
                                    if expected != Type::Struct(sid) {
                                        self.report(
                                            2101,
                                            name_span,
                                            "pattern struct differs from component",
                                            annotation,
                                        );
                                    } else if self.constructor_visible(def, name_span) {
                                        structure = Some(sid);
                                        fields = self.result.structs[&sid]
                                            .fields
                                            .iter()
                                            .map(|f| f.ty)
                                            .collect();
                                        field_annotations = self
                                            .result
                                            .field_sources
                                            .get(&sid)
                                            .cloned()
                                            .unwrap_or_default();
                                        if p.children.iter().any(|c| {
                                            matches!(
                                                self.module.nodes()[c.0].kind,
                                                HirKind::PatternField { .. } | HirKind::PatternRest
                                            )
                                        }) {
                                            if let Some(mapping) =
                                                self.struct_pattern_mapping(pattern, sid)
                                            {
                                                let explicit = p
                                                    .children
                                                    .iter()
                                                    .copied()
                                                    .filter(|c| {
                                                        self.module.nodes()[c.0].kind
                                                            != HirKind::PatternRest
                                                    })
                                                    .collect::<Vec<_>>();
                                                let mut canonical = explicit
                                                    .iter()
                                                    .copied()
                                                    .zip(mapping.iter().copied())
                                                    .collect::<Vec<_>>();
                                                canonical.sort_by_key(|(_, at)| *at);
                                                pattern_children = canonical
                                                    .iter()
                                                    .map(|(child, _)| *child)
                                                    .collect();
                                                field_indices =
                                                    canonical.iter().map(|(_, at)| *at).collect();
                                                // Keep Source slots aligned independently of canonical checked order.
                                                let original_fields = fields;
                                                let mut selected = mapping.iter();
                                                fields = Vec::with_capacity(p.children.len());
                                                let mut annotations =
                                                    Vec::with_capacity(p.children.len());
                                                for &child in &p.children {
                                                    if self.module.nodes()[child.0].kind
                                                        == HirKind::PatternRest
                                                    {
                                                        fields.push(Type::Unit);
                                                        annotations.push(None);
                                                    } else {
                                                        let &index = selected
                                                            .next()
                                                            .expect("mapped explicit struct field");
                                                        fields.push(original_fields[index]);
                                                        annotations.push(
                                                            field_annotations.get(index).copied(),
                                                        );
                                                    }
                                                }
                                                component_annotations = Some(annotations);
                                            } else {
                                                valid = false;
                                                fields.clear();
                                                field_annotations.clear();
                                            }
                                        } else if fields.len() != p.children.len() {
                                            self.report(
                                                2201,
                                                p.span,
                                                "struct pattern arity does not match",
                                                annotation,
                                            );
                                        }
                                        if field_indices.is_empty()
                                            && !pattern_children.is_empty()
                                            && !p.children.iter().any(|c| {
                                                self.module.nodes()[c.0].kind
                                                    == HirKind::PatternRest
                                            })
                                        {
                                            field_indices = (0..pattern_children.len()).collect();
                                        }
                                    }
                                }
                                nova_resolve::DefinitionKind::TypeAlias(_) => self.report(
                                    1102,
                                    name_span,
                                    "alias struct pattern heads are unsupported",
                                    None,
                                ),
                                _ => self.report(
                                    2101,
                                    name_span,
                                    "struct pattern head requires a struct",
                                    annotation,
                                ),
                            }
                        } else {
                            self.struct_type_name(pattern, name);
                        }
                    }
                    if let Some(sid) = structure {
                        RecursivePatternKind::Struct(sid)
                    } else {
                        valid = false;
                        RecursivePatternKind::Wildcard
                    }
                }
                HirKind::PatternTuple
                    if expected == Type::Unit
                        && matches!(
                            p.children.as_slice(),
                            [rest] if self.module.nodes()[rest.0].kind == HirKind::PatternRest
                        ) =>
                {
                    pattern_children.clear();
                    fields.push(Type::Unit);
                    RecursivePatternKind::Unit
                }
                HirKind::PatternTuple => {
                    if let Type::Tuple(tuple) = expected {
                        fields = self.result.structs[&tuple]
                            .fields
                            .iter()
                            .map(|f| f.ty)
                            .collect();
                        field_annotations = self
                            .result
                            .field_sources
                            .get(&tuple)
                            .cloned()
                            .unwrap_or_default();
                        let rest = p
                            .children
                            .iter()
                            .position(|id| self.module.nodes()[id.0].kind == HirKind::PatternRest);
                        let explicit = p.children.len() - usize::from(rest.is_some());
                        if rest.is_none() && fields.len() != explicit
                            || rest.is_some() && explicit > fields.len()
                        {
                            self.report(
                                2201,
                                p.span,
                                "tuple pattern arity does not match",
                                annotation,
                            );
                        }
                        if let Some(rest) = rest {
                            let selected =
                                rest_components(&p.children, rest, &fields, &field_annotations);
                            pattern_children = selected.children;
                            field_indices = selected.indices;
                            fields = selected.types;
                            component_annotations = Some(selected.annotations);
                        } else {
                            field_indices = (0..explicit).collect();
                        }
                        RecursivePatternKind::Tuple(tuple)
                    } else {
                        if expected != Type::Error {
                            self.report(
                                2101,
                                p.span,
                                "tuple pattern requires Tuple component",
                                annotation,
                            );
                        }
                        RecursivePatternKind::Wildcard
                    }
                }
                HirKind::PatternVariant { .. } | HirKind::PatternNone => {
                    let path_span = match p.kind {
                        HirKind::PatternVariant {
                            owner_span,
                            name_span,
                            ..
                        } => nova_source::Span::new(
                            owner_span.file(),
                            owner_span.start(),
                            name_span.end(),
                        )
                        .expect("pattern path"),
                        _ => p.span,
                    };
                    let variant = if expected == Type::Error {
                        None
                    } else if self.sum_head(pattern).is_some() {
                        let tid = self.result.types.intern(expected);
                        let v = self.prepare_sum(pattern, Some(tid));
                        if v.is_none() {
                            let (_, name) = self.sum_head(pattern).expect("sum head");
                            if matches!(name, "Some" | "None" | "Success" | "Error") {
                                self.report(
                                    2101,
                                    path_span,
                                    "pattern sum family differs from component",
                                    annotation,
                                );
                            } else {
                                self.sum_error(pattern, pattern, Some(tid));
                            }
                        }
                        v
                    } else {
                        let alias = if let HirKind::PatternVariant { owner, .. } = p.kind {
                            self.type_definition(pattern, owner).is_some_and(|def| {
                                matches!(
                                    self.resolved.definitions[def.0].kind,
                                    nova_resolve::DefinitionKind::TypeAlias(_)
                                )
                            })
                        } else {
                            false
                        };
                        if alias {
                            self.report(
                                1102,
                                path_span,
                                "alias variant heads are unsupported",
                                None,
                            );
                            None
                        } else {
                            self.resolve_variant(pattern, Some(expected))
                        }
                    };
                    if let Some(v) = variant {
                        if expected != Type::Enum(v.enumeration) {
                            self.report(
                                2101,
                                path_span,
                                "pattern Enum differs from component",
                                annotation,
                            );
                        } else {
                            let shape = &self.result.enums[&v.enumeration];
                            fields = shape.variants[v.index]
                                .fields
                                .iter()
                                .map(|f| f.ty)
                                .collect();
                            let offset = shape.variants[..v.index]
                                .iter()
                                .map(|v| v.fields.len())
                                .sum::<usize>();
                            field_annotations = self
                                .result
                                .field_sources
                                .get(&StructId(v.enumeration.0))
                                .map(|s| {
                                    s.iter().skip(offset).take(fields.len()).copied().collect()
                                })
                                .unwrap_or_default();
                            let rest = p.children.iter().position(|id| {
                                self.module.nodes()[id.0].kind == HirKind::PatternRest
                            });
                            let explicit = p.children.len() - usize::from(rest.is_some());
                            let arity_matches = if rest.is_some() {
                                explicit <= fields.len()
                            } else {
                                explicit == fields.len()
                            };
                            if !arity_matches {
                                self.report(
                                    2201,
                                    p.span,
                                    "variant pattern arity does not match",
                                    annotation,
                                );
                            }
                            if let Some(rest) = rest {
                                let selected =
                                    rest_components(&p.children, rest, &fields, &field_annotations);
                                pattern_children = selected.children;
                                field_indices = selected.indices;
                                fields = selected.types;
                                component_annotations = Some(selected.annotations);
                            } else {
                                field_indices = (0..explicit).collect();
                            }
                        }
                        RecursivePatternKind::Variant(v)
                    } else {
                        valid = false;
                        RecursivePatternKind::Wildcard
                    }
                }
                _ => {
                    valid = false;
                    RecursivePatternKind::Wildcard
                }
            };
            if let Some(def) = self.resolved.declaration_ids[pattern.0] {
                self.result.definition_types[def.0] = self.result.types.intern(expected);
            }
            self.set(pattern, expected);
            self.result.recursive_patterns[pattern.0] = Some(RecursivePattern {
                ty: expected,
                kind,
                children: pattern_children,
                field_indices,
            });
            let restrict_fields = restrict_fields
                || matches!(
                    kind,
                    RecursivePatternKind::Struct(_) | RecursivePatternKind::Tuple(_)
                );
            let needs_enum_take = needs_enum_take
                || (matches!(kind, RecursivePatternKind::Variant(_))
                    && self.is_owned_user_enum(expected));
            for (at, &child) in p.children.iter().enumerate().rev() {
                work.push((
                    child,
                    fields.get(at).copied().unwrap_or(Type::Error),
                    if matches!(
                        kind,
                        RecursivePatternKind::NamedField | RecursivePatternKind::Group
                    ) {
                        annotation
                    } else if let Some(annotations) = &component_annotations {
                        annotations[at].map(|s| self.module.nodes()[s.0].span)
                    } else {
                        field_annotations
                            .get(at)
                            .map(|s| self.module.nodes()[s.0].span)
                    },
                    restrict_fields,
                    needs_enum_take,
                ));
            }
        }
        valid && self.result.diagnostics.len() == before && ty != Type::Error
    }

    pub(super) fn prepare_destructuring(&mut self, id: HirId) -> bool {
        let node = &self.module.nodes()[id.0];
        let HirKind::DestructuringBinding {
            constant,
            mutable,
            keyword,
            colon,
            equals,
        } = node.kind
        else {
            return false;
        };
        let pattern = node.children[0];
        let annotation = colon.map(|_| node.children[1]);
        let initializer = *node.children.last().expect("binding initializer");
        self.result.destructuring_bindings[id.0] = Some(crate::DestructuringBinding {
            constant,
            mutable,
            pattern,
            annotation,
            initializer,
            keyword,
            colon,
            equals,
        });
        let ty = self
            .ty(self.result.coercions[initializer.0]
                .unwrap_or(self.result.type_table[initializer.0]));
        let mut count = 0;
        if !self.type_recursive_pattern(
            pattern,
            ty,
            annotation.map(|a| self.module.nodes()[a.0].span),
            &mut count,
            "binding source pattern node limit: 10000",
            initializer,
        ) {
            return false;
        }
        let mut all = vec![];
        let mut work = vec![pattern];
        while let Some(p) = work.pop() {
            all.push(p);
            work.extend(self.module.nodes()[p.0].children.iter().rev().copied());
        }
        let report = match analyze(
            (&self.result.structs, &self.result.enums, &self.result.sums),
            &self.result.recursive_patterns,
            &all,
            &[pattern],
            &[false],
            ty,
        ) {
            Ok(report) => report,
            Err(limit) => {
                self.enum_limit(keyword, limit.message());
                return false;
            }
        };
        if !report.missing.is_empty() {
            let component = all
                .iter()
                .find(|p| {
                    match self.result.recursive_patterns[p.0]
                        .as_ref()
                        .expect("typed pattern")
                        .kind
                    {
                        RecursivePatternKind::Bool(_)
                        | RecursivePatternKind::Char(_)
                        | RecursivePatternKind::Integer(_)
                        | RecursivePatternKind::IntegerRange(..)
                        | RecursivePatternKind::Float(_) => true,
                        RecursivePatternKind::Variant(v) => {
                            self.result.enums[&v.enumeration].variants.len() > 1
                        }
                        _ => false,
                    }
                })
                .copied()
                .unwrap_or(pattern);
            self.report(
                3103,
                self.module.nodes()[pattern.0].span,
                if constant {
                    "refutable const binding pattern"
                } else if mutable {
                    "refutable var binding pattern"
                } else {
                    "refutable let binding pattern"
                },
                None,
            );
            let diagnostic = self.result.diagnostics.last_mut().expect("binding error");
            diagnostic.secondary.push(nova_diagnostics::Label {
                span: self.module.nodes()[component.0].span,
                message: "refutable component".into(),
            });
            for witness in report.missing {
                diagnostic.notes.push(format!("missing: {witness}"));
            }
            if report.more_missing {
                diagnostic
                    .notes
                    .push("additional missing patterns omitted".into());
            }
            return false;
        }
        true
    }

    pub(super) fn prepare_nested_match(&mut self, id: HirId) {
        self.result.nested_matches.insert(id.0);
        let node = &self.module.nodes()[id.0];
        let HirKind::Match { .. } = node.kind else {
            return;
        };
        let ty = self.ty(self.result.type_table[node.children[0].0]);
        let mut valid = matches!(
            ty,
            Type::Bool | Type::Enum(_) | Type::Tuple(_) | Type::Unit | Type::Struct(_) | Type::Char
        ) || ty.numeric();
        if !valid && ty != Type::Error {
            self.report(
                2101,
                self.module.nodes()[node.children[0].0].span,
                "match requires Bool, numeric, Char, Copy struct, Copy sum, Copy Tuple or Unit",
                None,
            );
        }
        let before = self.result.diagnostics.len();
        let mut count = 0;
        for (ordinal, &arm) in node.children[1..].iter().enumerate() {
            if self.module.nodes()[arm.0].kind != HirKind::Arm {
                valid = false;
                continue;
            }
            let root = self.module.nodes()[arm.0].children[0];
            if ordinal == 1025 {
                self.enum_limit(self.module.nodes()[root.0].span, "match arm limit: 1025");
                valid = false;
            }
            valid &= self.type_recursive_pattern(
                root,
                ty,
                None,
                &mut count,
                "match source pattern node limit: 10000",
                node.children[0],
            );
            self.set(arm, Type::Unit);
        }
        valid &= self.result.diagnostics.len() == before && ty != Type::Error;
        if !valid {
            self.invalid_nested_matches.insert(id.0);
            return;
        }
        if !node.children[1..]
            .iter()
            .any(|arm| self.module.nodes()[arm.0].children.len() == 3)
        {
            self.finish_nested_coverage(id);
        }
    }

    pub(super) fn finish_nested_coverage(&mut self, id: HirId) {
        if self.invalid_nested_matches.contains(&id.0) {
            return;
        }
        let node = &self.module.nodes()[id.0];
        let HirKind::Match { keyword } = node.kind else {
            return;
        };
        let ty = self.ty(self.result.type_table[node.children[0].0]);
        let roots = node.children[1..]
            .iter()
            .map(|arm| self.module.nodes()[arm.0].children[0])
            .collect::<Vec<_>>();
        let guarded = node.children[1..]
            .iter()
            .map(|arm| self.module.nodes()[arm.0].children.len() == 3)
            .collect::<Vec<_>>();
        let mut all = vec![];
        let mut work = roots.iter().rev().copied().collect::<Vec<_>>();
        while let Some(pattern) = work.pop() {
            all.push(pattern);
            work.extend(
                self.result.recursive_patterns[pattern.0]
                    .as_ref()
                    .expect("valid pattern")
                    .children
                    .iter()
                    .rev()
                    .copied(),
            );
        }
        let result = analyze(
            (&self.result.structs, &self.result.enums, &self.result.sums),
            &self.result.recursive_patterns,
            &all,
            &roots,
            &guarded,
            ty,
        );
        let report = match result {
            Ok(report) => report,
            Err(limit) => {
                self.enum_limit(keyword, limit.message());
                return;
            }
        };
        for (at, covering) in report.unreachable {
            let pattern = roots[at];
            self.report(
                3102,
                self.module.nodes()[pattern.0].span,
                "unreachable match arm",
                None,
            );
            let diagnostic = self.result.diagnostics.last_mut().expect("coverage error");
            for &previous in covering.iter().take(8) {
                diagnostic.secondary.push(nova_diagnostics::Label {
                    span: self.module.nodes()[roots[previous].0].span,
                    message: "covering pattern".into(),
                });
            }
            if covering.len() > 8 {
                diagnostic
                    .notes
                    .push("additional covering patterns omitted".into());
            }
        }
        if !report.missing.is_empty() {
            self.report(3101, keyword, "incomplete match", None);
            let diagnostic = self.result.diagnostics.last_mut().expect("coverage error");
            for witness in report.missing {
                diagnostic.notes.push(format!("missing: {witness}"));
            }
            if report.more_missing {
                diagnostic
                    .notes
                    .push("additional missing cases omitted".into());
            }
        } else {
            self.result.exhaustive_matches.insert(id.0);
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Constructor {
    Bool(bool),
    Char(char),
    Integer(nova_types::IntKind, i128),
    IntegerRange(nova_types::IntKind, i128, i128),
    Float(nova_types::FloatKind, u64),
    Unit,
    Struct(StructId),
    Tuple(StructId),
    Variant(VariantId),
    Opaque,
}
impl Constructor {
    fn integer_interval(self) -> Option<(nova_types::IntKind, i128, i128)> {
        match self {
            Self::Integer(kind, value) => Some((kind, value, value)),
            Self::IntegerRange(kind, low, high) => Some((kind, low, high)),
            _ => None,
        }
    }

    fn overlaps(self, other: Self) -> bool {
        match (self.integer_interval(), other.integer_interval()) {
            (Some((kind, low, high)), Some((other_kind, other_low, other_high))) => {
                kind == other_kind && low <= other_high && other_low <= high
            }
            _ => self == other,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Pattern {
    constructor: Option<Constructor>,
    children: Vec<usize>,
}
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Key {
    types: Vec<Type>,
    rows: Vec<Vec<usize>>,
    candidate: Vec<usize>,
}
#[derive(Clone, Copy, Debug)]
struct Answer {
    useful: bool,
    winner: Option<(Constructor, usize)>,
}
struct Task {
    key: std::sync::Arc<Key>,
    answer: Option<Answer>,
    choice: usize,
    waiting: Option<(Constructor, usize)>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Limit {
    Tasks,
    Cells,
}
impl Limit {
    fn message(self) -> &'static str {
        match self {
            Self::Tasks => "match matrix subproblem limit: 100000",
            Self::Cells => "match live matrix cell limit: 1000000",
        }
    }
}
struct Engine<'a> {
    structs: &'a StructRegistry,
    enums: &'a EnumRegistry,
    sums: &'a SumRegistry,
    patterns: Vec<Pattern>,
    interned: HashMap<Pattern, usize>,
    tasks: Vec<Task>,
    memo: HashMap<u64, Vec<usize>>,
    cells: usize,
}
impl<'a> Engine<'a> {
    fn new(structs: &'a StructRegistry, enums: &'a EnumRegistry, sums: &'a SumRegistry) -> Self {
        let wildcard = Pattern {
            constructor: None,
            children: vec![],
        };
        Self {
            structs,
            enums,
            sums,
            patterns: vec![wildcard.clone()],
            interned: HashMap::from([(wildcard, 0)]),
            tasks: vec![],
            memo: HashMap::new(),
            cells: 0,
        }
    }
    fn pattern(&mut self, p: Pattern) -> usize {
        if let Some(&id) = self.interned.get(&p) {
            return id;
        }
        let id = self.patterns.len();
        self.patterns.push(p.clone());
        self.interned.insert(p, id);
        id
    }
    fn task(&mut self, key: Key) -> Result<usize, Limit> {
        let fingerprint = Self::fingerprint(&key);
        if let Some(ids) = self.memo.get(&fingerprint) {
            if let Some(&id) = ids.iter().find(|&&id| *self.tasks[id].key == key) {
                return Ok(id);
            }
        }
        if self.tasks.len() == MATRIX_TASK_LIMIT {
            return Err(Limit::Tasks);
        }
        let cells = key
            .rows
            .iter()
            .map(Vec::len)
            .sum::<usize>()
            .checked_add(key.candidate.len())
            .ok_or(Limit::Cells)?;
        if cells > MATRIX_CELL_LIMIT - self.cells {
            return Err(Limit::Cells);
        }
        self.cells += cells;
        let id = self.tasks.len();
        let key = std::sync::Arc::new(key);
        self.memo.entry(fingerprint).or_default().push(id);
        self.tasks.push(Task {
            key,
            answer: None,
            choice: 0,
            waiting: None,
        });
        Ok(id)
    }
    fn fields(&self, constructor: Constructor) -> Vec<Type> {
        match constructor {
            Constructor::Struct(id) | Constructor::Tuple(id) => {
                self.structs[&id].fields.iter().map(|f| f.ty).collect()
            }
            Constructor::Variant(id) => self.enums[&id.enumeration].variants[id.index]
                .fields
                .iter()
                .map(|f| f.ty)
                .collect(),
            _ => vec![],
        }
    }
    fn constructors(&self, key: &Key) -> Vec<Constructor> {
        let candidate = self.patterns[key.candidate[0]].constructor;
        if let Some(kind) = key.types[0].integer() {
            if !matches!(candidate, Some(Constructor::Integer(..)))
                && (matches!(candidate, Some(Constructor::IntegerRange(..)))
                    || key.rows.iter().any(|row| {
                        matches!(
                            self.patterns[row[0]].constructor,
                            Some(Constructor::IntegerRange(..))
                        )
                    }))
            {
                let (_, low, high) = candidate
                    .and_then(Constructor::integer_interval)
                    .unwrap_or((kind, kind.min(), kind.max()));
                // Membership in every row is constant between consecutive boundaries.
                let mut cuts = BTreeSet::from([low, high + 1]);
                for row in &key.rows {
                    if let Some((_, start, end)) = self.patterns[row[0]]
                        .constructor
                        .and_then(Constructor::integer_interval)
                    {
                        cuts.insert(start.clamp(low, high + 1));
                        cuts.insert((end + 1).clamp(low, high + 1));
                    }
                }
                return cuts
                    .iter()
                    .zip(cuts.iter().skip(1))
                    .map(|(&start, &end)| Constructor::IntegerRange(kind, start, end - 1))
                    .collect();
            }
        }
        if let Some(c) = candidate {
            return vec![c];
        }
        if let Some(kind) = key.types[0].integer() {
            let mut observed = key
                .rows
                .iter()
                .filter_map(|r| match self.patterns[r[0]].constructor {
                    Some(Constructor::Integer(k, v)) if k == kind => Some(v),
                    _ => None,
                })
                .collect::<BTreeSet<_>>();
            if !observed.is_empty() {
                let mut missing = kind.min();
                for &value in &observed {
                    if value != missing {
                        break;
                    }
                    missing += 1;
                }
                if missing <= kind.max() {
                    observed.insert(missing);
                }
                return observed
                    .into_iter()
                    .map(|v| Constructor::Integer(kind, v))
                    .collect();
            }
        }
        // Finite equality classes plus one nonempty complement, including all NaNs.
        if let Some(kind) = key.types[0].float() {
            let observed = key
                .rows
                .iter()
                .filter_map(|row| match self.patterns[row[0]].constructor {
                    Some(Constructor::Float(k, bits)) if k == kind => Some(bits),
                    _ => None,
                })
                .collect::<BTreeSet<_>>();
            if !observed.is_empty() {
                return observed
                    .into_iter()
                    .map(|bits| Constructor::Float(kind, bits))
                    .chain(std::iter::once(Constructor::Opaque))
                    .collect();
            }
        }
        // P31 partitions observed char values plus one representative of their complement.
        // With no concrete rows, retain the existing opaque-only witness and fast path.
        if key.types[0] == Type::Char {
            let mut observed = key
                .rows
                .iter()
                .filter_map(|r| match self.patterns[r[0]].constructor {
                    Some(Constructor::Char(c)) => Some(c),
                    _ => None,
                })
                .collect::<BTreeSet<_>>();
            if !observed.is_empty() {
                let mut missing = 0u32;
                for &value in &observed {
                    if value as u32 != missing {
                        break;
                    }
                    missing += 1;
                    if missing == 0xd800 {
                        missing = 0xe000;
                    }
                }
                if let Some(c) = char::from_u32(missing) {
                    observed.insert(c);
                }
                return observed.into_iter().map(Constructor::Char).collect();
            }
        }
        // Default matrix: an unconstrained column need not enumerate its domain.
        if key
            .rows
            .iter()
            .all(|r| self.patterns[r[0]].constructor.is_none())
        {
            return vec![Constructor::Opaque];
        }
        match key.types[0] {
            Type::Bool => vec![Constructor::Bool(false), Constructor::Bool(true)],
            Type::Unit => vec![Constructor::Unit],
            Type::Tuple(id) => vec![Constructor::Tuple(id)],
            Type::Struct(id) => vec![Constructor::Struct(id)],
            Type::Enum(id) => {
                let mut indexes = (0..self.enums[&id].variants.len()).collect::<Vec<_>>();
                if self
                    .sums
                    .get(&id)
                    .is_some_and(|key| key.family == SumFamily::Option)
                {
                    indexes.reverse();
                }
                indexes
                    .into_iter()
                    .map(|index| {
                        Constructor::Variant(VariantId {
                            enumeration: id,
                            index,
                        })
                    })
                    .collect()
            }
            _ => vec![Constructor::Opaque],
        }
    }
    fn fingerprint(key: &Key) -> u64 {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        key.types.len().hash(&mut hash);
        for ty in &key.types {
            ty.hash(&mut hash);
        }
        key.rows.len().hash(&mut hash);
        for row in &key.rows {
            row.len().hash(&mut hash);
            for pattern in row {
                pattern.hash(&mut hash);
            }
        }
        key.candidate.len().hash(&mut hash);
        for pattern in &key.candidate {
            pattern.hash(&mut hash);
        }
        hash.finish()
    }
    fn projected_slot(&self, row: &[usize], arity: usize, column: usize) -> usize {
        if column >= arity {
            return row[column - arity + 1];
        }
        let pattern = &self.patterns[row[0]];
        if pattern.constructor.is_none() {
            0
        } else {
            pattern.children[column]
        }
    }
    fn specialized_task(
        &mut self,
        parent: usize,
        constructor: Constructor,
    ) -> Result<usize, Limit> {
        let key = self.tasks[parent].key.clone();
        let fields = self.fields(constructor);
        let arity = fields.len();
        let columns = arity + key.candidate.len() - 1;
        let selected = key
            .rows
            .iter()
            .enumerate()
            .filter_map(|(at, row)| {
                let p = &self.patterns[row[0]];
                p.constructor
                    .map_or(true, |head| head.overlaps(constructor))
                    .then_some(at)
            })
            .collect::<Vec<_>>();
        let cells = columns
            .checked_mul(selected.len() + 1)
            .ok_or(Limit::Cells)?;
        if cells > MATRIX_CELL_LIMIT {
            return Err(Limit::Cells);
        }
        // Hash/compare a borrowed specialization before allocating its rows.
        // Cache hits allocate no matrix cells and consume no subproblem budget.
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        columns.hash(&mut hash);
        for ty in fields.iter().chain(&key.types[1..]) {
            ty.hash(&mut hash);
        }
        selected.len().hash(&mut hash);
        for &at in &selected {
            columns.hash(&mut hash);
            for column in 0..columns {
                self.projected_slot(&key.rows[at], arity, column)
                    .hash(&mut hash);
            }
        }
        columns.hash(&mut hash);
        for column in 0..columns {
            self.projected_slot(&key.candidate, arity, column)
                .hash(&mut hash);
        }
        if let Some(ids) = self.memo.get(&hash.finish()) {
            for &id in ids {
                let old = &self.tasks[id].key;
                if old.types.iter().eq(fields.iter().chain(&key.types[1..]))
                    && old.rows.len() == selected.len()
                    && old.candidate.len() == columns
                    && old.rows.iter().zip(&selected).all(|(row, &at)| {
                        row.len() == columns
                            && row.iter().enumerate().all(|(column, &p)| {
                                p == self.projected_slot(&key.rows[at], arity, column)
                            })
                    })
                    && old
                        .candidate
                        .iter()
                        .enumerate()
                        .all(|(column, &p)| p == self.projected_slot(&key.candidate, arity, column))
                {
                    return Ok(id);
                }
            }
        }
        if self.tasks.len() == MATRIX_TASK_LIMIT {
            return Err(Limit::Tasks);
        }
        if cells > MATRIX_CELL_LIMIT - self.cells {
            return Err(Limit::Cells);
        }
        let rows = selected
            .iter()
            .map(|&at| {
                (0..columns)
                    .map(|column| self.projected_slot(&key.rows[at], arity, column))
                    .collect()
            })
            .collect();
        let candidate = (0..columns)
            .map(|column| self.projected_slot(&key.candidate, arity, column))
            .collect();
        let types = fields
            .into_iter()
            .chain(key.types[1..].iter().copied())
            .collect();
        self.task(Key {
            types,
            rows,
            candidate,
        })
    }
    fn useful(&mut self, key: Key) -> Result<usize, Limit> {
        let root = self.task(key)?;
        let mut stack = vec![root];
        while let Some(&id) = stack.last() {
            if self.tasks[id].answer.is_some() {
                stack.pop();
                continue;
            }
            if self.tasks[id].key.rows.is_empty() {
                self.tasks[id].answer = Some(Answer {
                    useful: true,
                    winner: None,
                });
                continue;
            }
            if self.tasks[id]
                .key
                .rows
                .iter()
                .any(|row| row.iter().all(|&p| self.patterns[p].constructor.is_none()))
            {
                self.tasks[id].answer = Some(Answer {
                    useful: false,
                    winner: None,
                });
                continue;
            }
            if self.tasks[id].key.candidate.is_empty() {
                self.tasks[id].answer = Some(Answer {
                    useful: self.tasks[id].key.rows.is_empty(),
                    winner: None,
                });
                continue;
            }
            if let Some((constructor, child)) = self.tasks[id].waiting {
                let answer = self.tasks[child].answer.expect("completed child");
                if answer.useful {
                    self.tasks[id].answer = Some(Answer {
                        useful: true,
                        winner: Some((constructor, child)),
                    });
                    continue;
                }
                self.tasks[id].waiting = None;
                self.tasks[id].choice += 1;
            }
            let choices = self.constructors(&self.tasks[id].key);
            let Some(&constructor) = choices.get(self.tasks[id].choice) else {
                self.tasks[id].answer = Some(Answer {
                    useful: false,
                    winner: None,
                });
                continue;
            };
            let child = self.specialized_task(id, constructor)?;
            self.tasks[id].waiting = Some((constructor, child));
            stack.push(child);
        }
        Ok(root)
    }
    fn witness(&mut self, mut id: usize) -> Vec<usize> {
        let mut work = vec![];
        while let Some((constructor, child)) = self.tasks[id].answer.expect("answer").winner {
            work.push(constructor);
            id = child;
        }
        let mut values: std::collections::VecDeque<_> =
            self.tasks[id].key.candidate.iter().copied().collect();
        while let Some(constructor) = work.pop() {
            let arity = self.fields(constructor).len();
            let children = values.drain(..arity).collect();
            let pattern = if constructor == Constructor::Opaque {
                0
            } else {
                self.pattern(Pattern {
                    constructor: Some(constructor),
                    children,
                })
            };
            values.push_front(pattern);
        }
        values.into_iter().collect()
    }
    fn render(&self, root: usize) -> String {
        enum Part {
            Node(usize),
            Text(String),
        }
        let mut work = vec![Part::Node(root)];
        let mut out = String::new();
        while let Some(part) = work.pop() {
            match part {
                Part::Text(text) => out.push_str(&text),
                Part::Node(id) => {
                    let p = &self.patterns[id];
                    let head = match p.constructor {
                        None | Some(Constructor::Opaque) => {
                            out.push('_');
                            continue;
                        }
                        Some(Constructor::Bool(value)) => {
                            out.push_str(if value { "true" } else { "false" });
                            continue;
                        }
                        Some(Constructor::Integer(_, v)) => {
                            out.push_str(&v.to_string());
                            continue;
                        }
                        Some(Constructor::IntegerRange(_, low, high)) => {
                            out.push_str(&low.to_string());
                            if low != high {
                                out.push_str(" through ");
                                out.push_str(&high.to_string());
                            }
                            continue;
                        }
                        Some(Constructor::Float(kind, bits)) => {
                            out.push_str(&match kind {
                                nova_types::FloatKind::F32 => {
                                    format!("{:?}", f32::from_bits(bits as u32))
                                }
                                nova_types::FloatKind::F64 => format!("{:?}", f64::from_bits(bits)),
                            });
                            continue;
                        }
                        Some(Constructor::Char(c)) => {
                            out.push('\'');
                            out.extend(c.escape_default());
                            out.push('\'');
                            continue;
                        }
                        Some(Constructor::Unit) => {
                            out.push_str("()");
                            continue;
                        }
                        Some(Constructor::Struct(id)) => self.structs[&id].name.clone(),
                        Some(Constructor::Tuple(_)) => String::new(),
                        Some(Constructor::Variant(v)) => format!(
                            "{}::{}",
                            self.sums
                                .get(&v.enumeration)
                                .map(|key| match key.family {
                                    SumFamily::Option => "Option",
                                    SumFamily::Result => "Result",
                                })
                                .unwrap_or(&self.enums[&v.enumeration].name),
                            self.enums[&v.enumeration].variants[v.index].name
                        ),
                    };
                    out.push_str(&head);
                    if p.children.is_empty() {
                        if matches!(p.constructor, Some(Constructor::Struct(_))) {
                            out.push_str("()");
                        }
                        continue;
                    }
                    out.push('(');
                    work.push(Part::Text(
                        if matches!(p.constructor, Some(Constructor::Tuple(_)))
                            && p.children.len() == 1
                        {
                            ",)"
                        } else {
                            ")"
                        }
                        .into(),
                    ));
                    for (at, &child) in p.children.iter().enumerate().rev() {
                        work.push(Part::Node(child));
                        if at > 0 {
                            work.push(Part::Text(", ".into()));
                        }
                    }
                }
            }
        }
        out
    }
    fn intersects(&self, first: usize, second: usize) -> bool {
        let mut work = vec![(first, second)];
        while let Some((first, second)) = work.pop() {
            let a = &self.patterns[first];
            let b = &self.patterns[second];
            let (Some(a_head), Some(b_head)) = (a.constructor, b.constructor) else {
                continue;
            };
            if !a_head.overlaps(b_head) {
                return false;
            }
            work.extend(a.children.iter().zip(&b.children).map(|(&a, &b)| (a, b)));
        }
        true
    }
}
struct Report {
    unreachable: Vec<(usize, Vec<usize>)>,
    missing: Vec<String>,
    more_missing: bool,
}
fn analyze(
    registries: (&StructRegistry, &EnumRegistry, &SumRegistry),
    patterns: &[Option<RecursivePattern>],
    all: &[HirId],
    roots: &[HirId],
    guarded: &[bool],
    ty: Type,
) -> Result<Report, Limit> {
    let mut engine = Engine::new(registries.0, registries.1, registries.2);
    let mut mapped = HashMap::new();
    for &id in all.iter().rev() {
        let p = patterns[id.0].as_ref().expect("typed pattern");
        if matches!(
            p.kind,
            RecursivePatternKind::NamedField | RecursivePatternKind::Group
        ) {
            mapped.insert(id.0, mapped[&p.children[0].0]);
            continue;
        }
        let constructor = match p.kind {
            RecursivePatternKind::Wildcard => None,
            RecursivePatternKind::NamedField | RecursivePatternKind::Group => {
                unreachable!("transparent pattern wrapper")
            }
            RecursivePatternKind::Bool(b) => Some(Constructor::Bool(b)),
            RecursivePatternKind::Char(c) => Some(Constructor::Char(c)),
            RecursivePatternKind::Float(v) => {
                let magnitude = v.bits() & ((1u64 << (v.kind().bits() - 1)) - 1);
                Some(Constructor::Float(
                    v.kind(),
                    if magnitude == 0 { 0 } else { v.bits() },
                ))
            }
            RecursivePatternKind::Integer(v) => Some(Constructor::Integer(v.kind(), v.value())),
            RecursivePatternKind::IntegerRange(low, high) => Some(Constructor::IntegerRange(
                low.kind(),
                low.value(),
                high.value(),
            )),
            RecursivePatternKind::Unit => Some(Constructor::Unit),
            RecursivePatternKind::Struct(id) => Some(Constructor::Struct(id)),
            RecursivePatternKind::Tuple(id) => Some(Constructor::Tuple(id)),
            RecursivePatternKind::Variant(v) => Some(Constructor::Variant(v)),
        };
        let children = if let RecursivePatternKind::Struct(sid) | RecursivePatternKind::Tuple(sid) =
            p.kind
        {
            let mut children = vec![0; registries.0[&sid].fields.len()];
            for (&at, child) in p.field_indices.iter().zip(&p.children) {
                children[at] = mapped[&child.0];
            }
            children
        } else if let RecursivePatternKind::Variant(v) = p.kind {
            let mut children = vec![0; registries.1[&v.enumeration].variants[v.index].fields.len()];
            for (&at, child) in p.field_indices.iter().zip(&p.children) {
                children[at] = mapped[&child.0];
            }
            children
        } else {
            p.children.iter().map(|id| mapped[&id.0]).collect()
        };
        let pattern = engine.pattern(Pattern {
            constructor,
            children,
        });
        mapped.insert(id.0, pattern);
    }
    let mut rows = vec![];
    let mut reachable: Vec<usize> = vec![];
    let mut unreachable = vec![];
    for (at, root) in roots.iter().enumerate() {
        let pattern = mapped[&root.0];
        let task = engine.useful(Key {
            types: vec![ty],
            rows: rows.clone(),
            candidate: vec![pattern],
        })?;
        if !engine.tasks[task].answer.expect("usefulness").useful {
            unreachable.push((
                at,
                reachable
                    .iter()
                    .copied()
                    .filter(|&previous| engine.intersects(pattern, mapped[&roots[previous].0]))
                    .collect(),
            ));
        } else if !guarded[at] {
            rows.push(vec![pattern]);
            reachable.push(at);
        }
    }
    let mut missing = vec![];
    let mut more_missing = false;
    loop {
        let task = engine.useful(Key {
            types: vec![ty],
            rows: rows.clone(),
            candidate: vec![0],
        })?;
        if !engine.tasks[task].answer.expect("exhaustiveness").useful {
            break;
        }
        if missing.len() == 8 {
            more_missing = true;
            break;
        }
        let witness = engine.witness(task);
        missing.push(engine.render(witness[0]));
        // Each witness describes an uncovered region, including opaque/default
        // columns. Exclude that region to find the next deterministic example.
        rows.push(witness);
    }
    Ok(Report {
        unreachable,
        missing,
        more_missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(mut number: usize, width: usize) -> Key {
        let atoms = [
            Type::Bool,
            Type::Unit,
            Type::Char,
            Type::Int8,
            Type::UInt8,
            Type::Int16,
            Type::UInt16,
            Type::Int32,
            Type::UInt32,
            Type::Int64,
            Type::UInt64,
            Type::Float32,
            Type::Float64,
        ];
        let mut types = vec![Type::Bool; width];
        for slot in types.iter_mut().take(5) {
            *slot = atoms[number % atoms.len()];
            number /= atoms.len();
        }
        Key {
            types,
            rows: vec![],
            candidate: vec![0; width],
        }
    }
    #[test]
    fn p24_matrix_task_budget_exact_boundary_and_cache_hits() {
        let structs = StructRegistry::new();
        let enums = EnumRegistry::new();
        let sums = SumRegistry::new();
        let mut engine = Engine::new(&structs, &enums, &sums);
        for n in 0..MATRIX_TASK_LIMIT {
            engine.useful(key(n, 5)).unwrap();
        }
        assert_eq!(engine.tasks.len(), 100_000);
        assert_eq!(engine.cells, 500_000);
        let previous = engine.useful(key(0, 5)).unwrap();
        assert_eq!(previous, 0);
        assert_eq!(engine.tasks.len(), 100_000);
        assert_eq!(engine.useful(key(100_000, 5)), Err(Limit::Tasks));
    }
    #[test]
    fn p24_matrix_cell_budget_exact_boundary_and_preallocation_guard() {
        let structs = StructRegistry::new();
        let enums = EnumRegistry::new();
        let sums = SumRegistry::new();
        let mut engine = Engine::new(&structs, &enums, &sums);
        for n in 0..1000 {
            engine.useful(key(n, 1000)).unwrap();
        }
        assert_eq!(engine.cells, 1_000_000);
        engine.useful(key(0, 1000)).unwrap();
        assert_eq!(engine.useful(key(1000, 1000)), Err(Limit::Cells));
        assert_eq!(engine.tasks.len(), 1000);
    }
}

#[cfg(test)]
mod specialization_tests {
    use super::*;
    #[test]
    fn p24_borrowed_specialization_cache_and_expansion_preallocation_guard() {
        let tuple = StructId(0);
        let mut structs = StructRegistry::new();
        structs.insert(
            tuple,
            nova_types::StructShape {
                name: "tuple".into(),
                class: false,
                user_drop: false,
                fields: (0..1024)
                    .map(|i| nova_types::StructField {
                        name: i.to_string(),
                        ty: Type::Bool,
                        mutable: false,
                    })
                    .collect(),
                layout: None,
            },
        );
        let enums = EnumRegistry::new();
        let sums = SumRegistry::new();
        let mut engine = Engine::new(&structs, &enums, &sums);
        let pattern = engine.pattern(Pattern {
            constructor: Some(Constructor::Tuple(tuple)),
            children: vec![0; 1024],
        });
        let parent = engine
            .task(Key {
                types: vec![Type::Tuple(tuple)],
                rows: vec![vec![pattern]; 1000],
                candidate: vec![0],
            })
            .unwrap();
        assert_eq!(
            engine.specialized_task(parent, Constructor::Tuple(tuple)),
            Err(Limit::Cells)
        );
        assert_eq!(engine.tasks.len(), 1);
        assert_eq!(engine.cells, 1001);
        let parent = engine
            .task(Key {
                types: vec![Type::Tuple(tuple)],
                rows: vec![vec![pattern]],
                candidate: vec![0],
            })
            .unwrap();
        let child = engine
            .specialized_task(parent, Constructor::Tuple(tuple))
            .unwrap();
        let cells = engine.cells;
        let tasks = engine.tasks.len();
        // At the live-cell limit the already-interned expansion is still free.
        engine.cells = MATRIX_CELL_LIMIT;
        assert_eq!(
            engine.specialized_task(parent, Constructor::Tuple(tuple)),
            Ok(child)
        );
        assert_eq!(engine.tasks.len(), tasks);
        assert_eq!(engine.cells, MATRIX_CELL_LIMIT);
        engine.cells = cells;
    }
    #[test]
    fn p31_char_partition_observed_values_and_complement_keep_matrix_sound() {
        let structs = StructRegistry::default();
        let enums = EnumRegistry::default();
        let sums = SumRegistry::default();
        let mut engine = Engine::new(&structs, &enums, &sums);
        let a = engine.pattern(Pattern {
            constructor: Some(Constructor::Char('A')),
            children: vec![],
        });
        let b = engine.pattern(Pattern {
            constructor: Some(Constructor::Char('B')),
            children: vec![],
        });
        let mut key = Key {
            types: vec![Type::Char],
            rows: vec![vec![b], vec![a]],
            candidate: vec![0],
        };
        assert_eq!(
            engine.constructors(&key),
            vec![
                Constructor::Char('\0'),
                Constructor::Char('A'),
                Constructor::Char('B')
            ]
        );
        let task = engine.useful(key.clone()).unwrap();
        assert!(engine.tasks[task].answer.unwrap().useful);
        let witness = engine.witness(task);
        assert_eq!(engine.render(witness[0]), "'\\u{0}'");
        key.rows.push(vec![0]);
        let task = engine.useful(key).unwrap();
        assert!(!engine.tasks[task].answer.unwrap().useful);
    }
    #[test]
    fn p31_missing_char_representative_skips_surrogates_and_is_bounded_by_rows() {
        let structs = StructRegistry::default();
        let enums = EnumRegistry::default();
        let sums = SumRegistry::default();
        let mut engine = Engine::new(&structs, &enums, &sums);
        let rows = (0..0xd800)
            .map(|point| {
                vec![engine.pattern(Pattern {
                    constructor: Some(Constructor::Char(char::from_u32(point).unwrap())),
                    children: vec![],
                })]
            })
            .collect();
        let constructors = engine.constructors(&Key {
            types: vec![Type::Char],
            rows,
            candidate: vec![0],
        });
        assert_eq!(constructors.len(), 0xd801);
        assert_eq!(constructors.last(), Some(&Constructor::Char('\u{e000}')));
    }
    #[test]
    fn p32_integer_partition_matches_independent_small_domain_oracle() {
        let structs = StructRegistry::default();
        let enums = EnumRegistry::default();
        let sums = SumRegistry::default();
        for kind in [nova_types::IntKind::I8, nova_types::IntKind::U8] {
            for missing in [None, Some(kind.min()), Some(0), Some(kind.max())] {
                let mut engine = Engine::new(&structs, &enums, &sums);
                let rows = (kind.min()..=kind.max())
                    .filter(|v| Some(*v) != missing)
                    .map(|v| {
                        vec![engine.pattern(Pattern {
                            constructor: Some(Constructor::Integer(kind, v)),
                            children: vec![],
                        })]
                    })
                    .collect();
                let task = engine
                    .useful(Key {
                        types: vec![kind.ty()],
                        rows,
                        candidate: vec![0],
                    })
                    .unwrap();
                assert_eq!(engine.tasks[task].answer.unwrap().useful, missing.is_some());
                if let Some(value) = missing {
                    let witness = engine.witness(task);
                    assert_eq!(engine.render(witness[0]), value.to_string());
                }
            }
        }
    }
    #[test]
    fn p32_integer_complement_uses_exact_64_bit_bounds_without_domain_expansion() {
        let structs = StructRegistry::default();
        let enums = EnumRegistry::default();
        let sums = SumRegistry::default();
        for kind in [nova_types::IntKind::I64, nova_types::IntKind::U64] {
            let mut engine = Engine::new(&structs, &enums, &sums);
            let rows = [kind.min(), kind.max()]
                .into_iter()
                .map(|v| {
                    vec![engine.pattern(Pattern {
                        constructor: Some(Constructor::Integer(kind, v)),
                        children: vec![],
                    })]
                })
                .collect();
            let task = engine
                .useful(Key {
                    types: vec![kind.ty()],
                    rows,
                    candidate: vec![0],
                })
                .unwrap();
            let witness = engine.witness(task);
            assert_eq!(engine.render(witness[0]), (kind.min() + 1).to_string());
            assert!(engine.tasks.len() < 10);
        }
    }
    #[test]
    fn p41_float_partition_observed_bits_nonempty_complement_and_roundtrip_witness() {
        for kind in [nova_types::FloatKind::F32, nova_types::FloatKind::F64] {
            let structs = StructRegistry::new();
            let enums = EnumRegistry::new();
            let sums = SumRegistry::new();
            let mut engine = Engine::new(&structs, &enums, &sums);
            let mut key = Key {
                types: vec![kind.ty()],
                rows: vec![],
                candidate: vec![0],
            };
            assert_eq!(engine.constructors(&key), [Constructor::Opaque]);
            for spelling in ["0.0", "1.5", "-2.5", "1e-40"] {
                let v = nova_types::FloatValue::parse_decimal(kind, spelling).unwrap();
                let id = engine.pattern(Pattern {
                    constructor: Some(Constructor::Float(kind, v.bits())),
                    children: vec![],
                });
                key.rows.push(vec![id]);
                let printed = engine.render(id);
                assert_eq!(
                    nova_types::FloatValue::parse_decimal(kind, &printed).unwrap(),
                    v
                );
            }
            let constructors = engine.constructors(&key);
            assert_eq!(constructors.len(), 5);
            assert_eq!(constructors.last(), Some(&Constructor::Opaque));
            let task = engine.useful(key.clone()).unwrap();
            assert!(engine.tasks[task].answer.unwrap().useful);
            key.rows.push(vec![0]);
            let task = engine.useful(key).unwrap();
            assert!(!engine.tasks[task].answer.unwrap().useful);
        }
    }
}
