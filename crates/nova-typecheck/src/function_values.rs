use crate::{Checker, Context, Work};
use nova_hir::{HirId, HirKind, PassingMode};
use nova_resolve::{DefId, DefinitionKind};
use nova_types::{FunctionTypeId, Type, TypeId};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct FunctionPointerSignature {
    pub parameters: Vec<(PassingMode, TypeId)>,
    pub result: TypeId,
}

impl Checker<'_> {
    pub(super) fn function_pointer_head(&self, head: HirId) -> Option<FunctionTypeId> {
        let Type::FunctionPointer(id) = self.ty(self.result.type_table[head.0]) else {
            return None;
        };
        Some(id)
    }

    pub(super) fn schedule_function_pointer_arguments(
        &mut self,
        call: HirId,
        context: Context,
        work: &mut Vec<Work>,
    ) {
        let node = &self.module.nodes()[call.0];
        let signature = self.function_pointer_head(node.children[0]);
        for (index, &argument) in node.children[1..].iter().enumerate().rev() {
            let parameter = signature.and_then(|id| {
                self.result.function_pointer_signatures[id.0]
                    .parameters
                    .get(index)
                    .copied()
            });
            if let Some((PassingMode::Change, _)) = parameter {
                let argument = self.module.ungroup(self.argument_value(argument));
                if matches!(self.module.nodes()[argument.0].kind, HirKind::Change { .. }) {
                    self.change_arguments.insert(argument.0);
                }
            }
            work.push(Work::Enter(
                argument,
                Context {
                    expected: parameter.map(|(_, ty)| ty),
                    expected_span: None,
                    direct_callee: false,
                    ..context
                },
            ));
        }
    }

    pub(super) fn finish_function_pointer_call(&mut self, call: HirId, id: FunctionTypeId) {
        let node = &self.module.nodes()[call.0];
        let signature = self.result.function_pointer_signatures[id.0].clone();
        if self.has_named(call) || node.children.len() != signature.parameters.len() + 1 {
            self.report(
                2201,
                node.span,
                "function pointer calls require all arguments in parameter order",
                None,
            );
            self.set(call, Type::Error);
            return;
        }
        let mut wrong = false;
        for (&argument, &(mode, expected)) in node.children[1..].iter().zip(&signature.parameters) {
            if self.mismatch(argument, expected, None)
                || self.ty(self.result.type_table[argument.0]) == Type::Error
            {
                wrong = true;
                continue;
            }
            let value = &self.module.nodes()[self.module.ungroup(argument).0];
            let required = match mode {
                PassingMode::Take if !matches!(value.kind, HirKind::Take { .. }) => Some("take"),
                PassingMode::Change if !matches!(value.kind, HirKind::Change { .. }) => {
                    Some("change")
                }
                _ => None,
            };
            if let Some(required) = required {
                self.report(
                    2201,
                    value.span,
                    &format!("argument requires explicit {required}"),
                    None,
                );
                wrong = true;
            }
        }
        if !wrong {
            wrong = self.check_argument_loans(
                node.children[1..]
                    .iter()
                    .zip(&signature.parameters)
                    .map(|(&argument, &(mode, _))| (argument, mode, false)),
            );
        }
        if wrong {
            self.set(call, Type::Error);
        } else {
            self.result.type_table[call.0] = signature.result;
            self.result.function_pointer_calls.insert(call, id);
        }
    }

    pub(super) fn intern_function_pointer(
        &mut self,
        site: HirId,
        signature: FunctionPointerSignature,
    ) -> Type {
        if self.ty(signature.result) == Type::Error
            || signature
                .parameters
                .iter()
                .any(|&(_, ty)| self.ty(ty) == Type::Error)
        {
            return Type::Error;
        }
        let result = self.ty(signature.result);
        if result.span_element().is_some()
            && result
                .span_return_origin(signature.parameters.iter().map(|&(_, ty)| self.ty(ty)))
                .is_none()
        {
            self.report(
                4202,
                self.module.nodes()[site.0].span,
                "a function pointer returning a span requires one matching span parameter",
                None,
            );
            return Type::Error;
        }
        if let Some(&id) = self.function_pointer_shapes.get(&signature) {
            return Type::FunctionPointer(id);
        }
        if self.result.function_pointer_signatures.len() >= 4096 {
            self.report(
                8901,
                self.module.nodes()[site.0].span,
                "too many function pointer signatures",
                None,
            );
            return Type::Error;
        }
        let id = FunctionTypeId(self.result.function_pointer_signatures.len());
        self.function_pointer_shapes.insert(signature.clone(), id);
        self.result.function_pointer_signatures.push(signature);
        Type::FunctionPointer(id)
    }

    pub(super) fn function_pointer_type(&mut self, id: HirId) -> Type {
        let node = &self.module.nodes()[id.0];
        let Some((&result, parameters)) = node.children.split_last() else {
            return Type::Error;
        };
        let signature = FunctionPointerSignature {
            parameters: parameters
                .iter()
                .map(|&parameter| {
                    (
                        self.module.nodes()[parameter.0].kind.passing_mode(),
                        self.result.type_table[parameter.0],
                    )
                })
                .collect(),
            result: self.result.type_table[result.0],
        };
        self.intern_function_pointer(id, signature)
    }

    pub(super) fn function_needs_context(&self, def: DefId) -> bool {
        self.resolved.overloads.contains_key(&def.0)
            || matches!(self.resolved.definitions[def.0].kind,
                DefinitionKind::Function(item) if self.module.is_template_node(item))
    }

    pub(super) fn function_value(
        &mut self,
        site: HirId,
        def: DefId,
        expected: Option<TypeId>,
    ) -> Type {
        if !self.function_needs_context(def) {
            return self.named_function_pointer(site, def);
        }
        let group = self.resolved.overloads.get(&def.0);
        let span = self.module.nodes()[site.0].span;
        let expected = expected.map(|id| self.ty(id));
        if expected == Some(Type::Error) {
            return Type::Error;
        }
        let Some(Type::FunctionPointer(sig)) = expected else {
            if group.is_none() {
                return self.named_function_pointer(site, def);
            }
            self.report(
                2201,
                span,
                "overloaded function value requires an expected function type",
                None,
            );
            return Type::Error;
        };
        let signature = self.result.function_pointer_signatures[sig.0].clone();
        let arguments = signature
            .parameters
            .iter()
            .enumerate()
            .map(|(at, &(mode, ty))| (at, ty, mode))
            .collect::<Vec<_>>();
        let candidates = group.cloned().unwrap_or_else(|| vec![def]);
        let mut selected = None;
        for candidate in candidates {
            let DefinitionKind::Function(item) = self.resolved.definitions[candidate.0].kind else {
                continue;
            };
            if !self.module.visible_from(item, span.file()) {
                continue;
            }
            let modes = self
                .module
                .function_parameters(item)
                .iter()
                .map(|p| self.module.nodes()[p.0].kind.passing_mode());
            if !modes.eq(signature.parameters.iter().map(|p| p.0)) {
                continue;
            }
            let request = if self.module.is_template_node(item) {
                let Some((_, request)) =
                    self.infer_overload(item, &arguments, site, Some(signature.result))
                else {
                    continue;
                };
                Some(request)
            } else {
                let Some(actual) = &self.result.signatures[candidate.0] else {
                    continue;
                };
                if actual.return_type != signature.result
                    || !actual
                        .parameters
                        .iter()
                        .copied()
                        .eq(signature.parameters.iter().map(|p| p.1))
                {
                    continue;
                }
                None
            };
            if selected.replace((candidate, request)).is_some() {
                self.report(
                    2201,
                    span,
                    "ambiguous function value: multiple exact signatures",
                    None,
                );
                return Type::Error;
            }
        }
        let Some((candidate, request)) = selected else {
            self.report(
                2101,
                span,
                "no visible function matches the exact function pointer signature",
                None,
            );
            return Type::Error;
        };
        let target = match request {
            Some(request) => match self.specialized_overload(request) {
                Some(def) => def,
                None => return Type::Error,
            },
            None => candidate,
        };
        self.named_function_pointer(site, target)
    }

    fn named_function_pointer(&mut self, source: HirId, definition: DefId) -> Type {
        let declaration = &self.resolved.definitions[definition.0];
        let signature = match declaration.kind {
            DefinitionKind::Function(item)
                if !self.module.is_template_node(item)
                    && self.module.method_owner(item).is_none() =>
            {
                self.result.signatures[definition.0]
                    .as_ref()
                    .map(|signature| FunctionPointerSignature {
                        parameters: self
                            .module
                            .function_parameters(item)
                            .iter()
                            .zip(signature.parameters.iter().copied())
                            .map(|(&node, ty)| {
                                (self.module.nodes()[node.0].kind.passing_mode(), ty)
                            })
                            .collect(),
                        result: signature.return_type,
                    })
            }
            _ => None,
        };
        let Some(signature) = signature else {
            self.report(
                1102,
                self.module.nodes()[source.0].span,
                "function values require a concrete free function",
                declaration.span,
            );
            return Type::Error;
        };
        let ty = self.intern_function_pointer(source, signature);
        if ty != Type::Error {
            self.result.function_values.insert(source, definition);
        }
        ty
    }
}
