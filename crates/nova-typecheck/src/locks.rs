use crate::{Checker, Context};
use nova_hir::{HirId, HirKind, SymbolId};
use nova_resolve::{DefinitionKind, Resolution};
use nova_types::{
    EnumShape, EnumVariant, LockKind, StructField, StructId, StructShape, SumFamily, SumKey, Type,
    TypeId,
};

impl Checker<'_> {
    pub(super) fn mutex_initializer_expected(&self, context: Context) -> Option<TypeId> {
        let Type::Enum(id) = self.ty(context.expected?) else {
            return None;
        };
        (LockKind::of(id)? == LockKind::Mutex).then_some(*self.result.lock_payloads.get(&id)?)
    }

    pub(super) fn finish_mutex_new(&mut self, id: HirId, context: Context) -> Type {
        let node = &self.module.nodes()[id.0];
        let argument = node.children[1];
        let payload = if let Some(expected) = self.mutex_initializer_expected(context) {
            if self.mismatch(argument, expected, context.expected_span) {
                return Type::Error;
            }
            expected
        } else {
            self.result.type_table[argument.0]
        };
        if self.needs_drop(self.ty(payload))
            && !matches!(
                self.module.nodes()[self.module.ungroup(argument).0].kind,
                HirKind::Take { .. }
            )
        {
            self.report(
                2201,
                self.module.nodes()[argument.0].span,
                "Mutex::new requires explicit take for an owned payload",
                None,
            );
            return Type::Error;
        }
        self.intern_lock_handle(id, LockKind::Mutex, payload)
    }

    pub(super) fn finish_mutex_lock(&mut self, id: HirId, ty: Type) -> Type {
        let Type::Enum(mutex) = ty else {
            return Type::Error;
        };
        let guard = self.intern_lock_handle(id, LockKind::Guard, self.result.lock_payloads[&mutex]);
        let error = self.prelude_enum(nova_types::MUTEX_ERROR);
        self.intern_sum(
            id,
            SumKey {
                family: SumFamily::Result,
                arguments: vec![guard, error],
            },
            true,
        )
    }

    pub(super) fn finish_guard_view(&mut self, id: HirId, ty: Type, mutable: bool) -> Type {
        let Type::Enum(guard) = ty else {
            return Type::Error;
        };
        let head = self.module.nodes()[id.0].children[0];
        let receiver = self.module.ungroup(self.module.nodes()[head.0].children[0]);
        let local = matches!(self.resolved.references[receiver.0], Some(Resolution::Definition(def))
            if matches!(self.resolved.definitions[def.0].kind, DefinitionKind::Local(_) | DefinitionKind::Parameter(_))
                && !self.resolved.definitions[def.0].constant);
        if !local {
            self.report(
                4202,
                self.module.nodes()[receiver.0].span,
                "guard views require a local guard owner",
                None,
            );
            return Type::Error;
        }
        if mutable && !self.check_change_place(receiver) {
            return Type::Error;
        }
        let payload = self.result.lock_payloads[&guard];
        if !nova_types::supports_span_element(self.ty(payload), mutable, &self.result.structs) {
            self.report(
                1102,
                self.module.nodes()[id.0].span,
                "unsupported guard view element type",
                None,
            );
            return Type::Error;
        }
        if mutable {
            Type::Span(payload)
        } else {
            Type::ReadOnlySpan(payload)
        }
    }

    pub(super) fn lock_kind(&self, id: HirId, name: SymbolId) -> Option<LockKind> {
        let spelling = self.module.symbol(name)?;
        if self.type_definition(id, name).is_some() {
            return None;
        }
        match spelling {
            "Mutex" => Some(LockKind::Mutex),
            "Guard" => Some(LockKind::Guard),
            _ => None,
        }
    }

    pub(super) fn lock_type_syntax(&mut self, id: HirId) -> Option<Type> {
        let node = &self.module.nodes()[id.0];
        let HirKind::GenericType { name, .. } = node.kind else {
            return None;
        };
        let kind = self.lock_kind(id, name)?;
        let [argument] = node.children.as_slice() else {
            self.report(
                2101,
                node.span,
                &format!("{} requires one type argument", kind.name()),
                None,
            );
            return Some(Type::Error);
        };
        Some(self.intern_lock_handle(id, kind, self.result.type_table[argument.0]))
    }

    pub(super) fn intern_lock_handle(
        &mut self,
        source: HirId,
        kind: LockKind,
        payload: TypeId,
    ) -> Type {
        if self.ty(payload) == Type::Error {
            return Type::Error;
        }
        let next = self.lock_instances.len();
        let index = self
            .lock_instances
            .entry(payload)
            .or_insert((next, source))
            .0;
        let Some(id) = kind.id(index) else {
            self.report(
                8901,
                self.module.nodes()[source.0].span,
                "too many Mutex and Guard types",
                None,
            );
            return Type::Error;
        };
        if self.result.lock_payloads.contains_key(&id) {
            return Type::Enum(id);
        }
        let storage = Type::Shared(payload);
        self.result.types.intern(storage);
        let fields = vec![StructField {
            name: "0".into(),
            ty: storage,
            mutable: false,
        }];
        let mut shape = EnumShape {
            name: kind.name().into(),
            variants: vec![EnumVariant {
                name: "$storage".into(),
                fields: fields.clone(),
                layout: None,
            }],
        };
        let layout = nova_types::enum_layout(&mut shape, &self.result.structs)
            .expect("fixed-size lock handle layout");
        let sid = StructId(id.0);
        self.result.structs.insert(
            sid,
            StructShape {
                name: shape.name.clone(),
                fields,
                class: false,
                user_drop: false,
                layout: Some(layout),
            },
        );
        self.result.enums.insert(id, shape);
        self.result.field_sources.insert(sid, vec![]);
        self.result.lock_payloads.insert(id, payload);
        Type::Enum(id)
    }

    pub(super) fn check_lock_payloads(&mut self) {
        let mut rejected: Vec<_> = self
            .lock_instances
            .iter()
            .filter_map(|(&payload, &(_, at))| {
                self.result
                    .thread_safety(payload)
                    .is_some_and(|safety| !safety.sendable)
                    .then_some(at)
            })
            .collect();
        rejected.sort_unstable();
        for at in rejected {
            self.report(
                4202,
                self.module.nodes()[at.0].span,
                "Mutex payload must be Sendable",
                None,
            );
        }
    }
}
