use super::*;
use std::collections::BTreeMap;

pub struct LambdaChoices<'a> {
    pub factory: HirId,
    pub signature: HirId,
    pub alternatives: Vec<(HirId, &'a [LambdaCapture])>,
    pub calls: Vec<(HirId, HirId)>,
    pub storage: BTreeMap<HirId, HirId>,
}

struct Alternative {
    variant: SymbolId,
    implementation: HirId,
    captures: usize,
}

impl Module {
    /// Generated dispatchers only pass these payload bindings by Read.
    pub fn borrows_closure_payload(&self, binder: HirId) -> bool {
        self.closure_reads.contains(&binder)
    }

    /// Represent a returned choice by an ordinary enum. Each arm invokes a
    /// statically selected implementation with the selected owned fields.
    pub fn lift_lambda_choices(
        &mut self,
        choice: LambdaChoices<'_>,
        binding_of: impl Fn(HirId) -> Option<HirId>,
    ) -> Result<(), LoweringError> {
        let LambdaChoices {
            factory,
            signature,
            alternatives,
            calls,
            storage,
        } = choice;
        let unit = self.owner(factory).ok_or(LoweringError::MalformedAst)?;
        let (span, origin) = (self.nodes[factory.0].span, self.nodes[factory.0].origin);
        let HirKind::Function {
            parameters: factory_parameters,
            ..
        } = self.nodes[factory.0].kind
        else {
            return Err(LoweringError::MalformedAst);
        };
        let first = alternatives.first().ok_or(LoweringError::MalformedAst)?.0;
        let literal = &self.nodes[first.0];
        let HirKind::Lambda { captures, .. } = literal.kind else {
            return Err(LoweringError::MalformedAst);
        };
        let labels = literal.children[captures..literal.children.len() - 1]
            .iter()
            .map(|parameter| match self.nodes[parameter.0].kind {
                HirKind::LambdaParameter { name, .. } => Ok(name),
                _ => Err(LoweringError::MalformedAst),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let consumes = alternatives
            .iter()
            .any(|(_, captures)| captures.iter().any(|capture| capture.consumed));
        let owner = self.append_symbol(&format!("$closure{}", factory.0));
        let types = self.nodes[signature.0].children.clone();
        let (&result, parameters) = types.split_last().ok_or(LoweringError::MalformedAst)?;
        let result = self.clone_choice_type(result);
        let parameter_types = parameters
            .iter()
            .map(|parameter| self.clone_choice_type(self.nodes[parameter.0].children[0]))
            .collect::<Vec<_>>();
        let mut variants = Vec::with_capacity(alternatives.len());
        let mut implementations = Vec::with_capacity(alternatives.len());
        let count = alternatives.len();
        for (index, (literal, environment)) in alternatives.into_iter().enumerate() {
            let variant = self.append_symbol(&format!("$case{}", literal.0));
            let fields = environment
                .iter()
                .map(|capture| {
                    self.append_specialization_type(
                        &capture.ty,
                        self.nodes[capture.source.0].span,
                        origin,
                    )
                })
                .collect();
            variants.push(self.choice_node(
                literal,
                HirKind::Variant {
                    name: variant,
                    name_span: self.nodes[literal.0].span,
                },
                fields,
            ));
            let signature = if index + 1 == count {
                signature
            } else {
                self.clone_choice_type(signature)
            };
            let implementation = self.lift_static_lambda(
                literal,
                &[],
                environment,
                LambdaSite::Choice {
                    signature,
                    owner,
                    variant,
                    consumes,
                },
                &binding_of,
            )?;
            implementations.push(Alternative {
                variant,
                implementation,
                captures: environment.len(),
            });
        }
        let declaration = self.choice_node(
            factory,
            HirKind::Enum {
                name: owner,
                name_span: span,
            },
            variants,
        );
        let ty = SpecializationType::Nominal(declaration);
        self.nodes[self.units[unit].root.0]
            .children
            .push(declaration);
        let replacement = self.append_specialization_type(&ty, span, origin);
        self.nodes[factory.0].children[factory_parameters] = replacement;

        let invoke = self.append_symbol(&format!("$invoke{}", factory.0));
        let environment = self.append_symbol(&format!("$environment{}", factory.0));
        let storage_type = self.append_specialization_type(&ty, span, origin);
        let mut header = vec![self.choice_node(
            factory,
            HirKind::Parameter {
                name: environment,
                name_span: span,
                take: consumes.then_some(span),
                change: None,
            },
            vec![storage_type],
        )];
        let mut modes = Vec::with_capacity(parameters.len());
        for ((&parameter, ty), name) in parameters.iter().zip(parameter_types).zip(labels) {
            let HirKind::FunctionParameterType { take, change } = self.nodes[parameter.0].kind
            else {
                return Err(LoweringError::MalformedAst);
            };
            let binding = self.choice_node(
                parameter,
                HirKind::Parameter {
                    name,
                    name_span: self.nodes[parameter.0].span,
                    take,
                    change,
                },
                vec![ty],
            );
            header.push(binding);
            modes.push((name, binding, self.nodes[parameter.0].kind.passing_mode()));
        }

        let environment = self.choice_reference(factory, environment, header[0]);
        let scrutinee = if consumes {
            self.take_capture(environment, span, origin)
        } else {
            environment
        };
        let mut branches = vec![scrutinee];
        for alternative in implementations {
            branches.push(self.choice_arm(factory, owner, alternative, &modes, consumes));
        }
        let dispatch = self.choice_node(factory, HirKind::Match { keyword: span }, branches);
        let body = self.choice_node(factory, HirKind::Block, vec![dispatch]);
        let count = header.len();
        header.extend([result, body]);
        let dispatcher = self.choice_node(
            factory,
            HirKind::Function {
                pure: None,
                no_panic: None,
                name: invoke,
                name_span: span,
                parameters: count,
            },
            header,
        );
        self.nodes[self.units[unit].root.0]
            .children
            .push(dispatcher);
        for (head, call) in calls {
            let binding = *storage.get(&head).ok_or(LoweringError::MalformedAst)?;
            self.nodes[head.0].kind = HirKind::Name(invoke);
            self.captured_locals.insert(head, dispatcher);
            let storage_name = self.append_symbol(&format!("$choice{}", binding.0));
            let mut argument = self.choice_reference(head, storage_name, binding);
            if consumes {
                let node = &self.nodes[argument.0];
                argument = self.take_capture(argument, node.span, node.origin);
            }
            self.nodes[call.0].children.insert(1, argument);
        }
        Ok(())
    }

    fn choice_arm(
        &mut self,
        source: HirId,
        owner: SymbolId,
        alternative: Alternative,
        parameters: &[(SymbolId, HirId, PassingMode)],
        consumes: bool,
    ) -> HirId {
        let implementation = alternative.implementation;
        let HirKind::Function { name, .. } = self.nodes[implementation.0].kind else {
            unreachable!("lifted lambda is a function");
        };
        let head = self.choice_reference(source, name, implementation);
        let mut call = vec![head];
        let mut pattern = Vec::with_capacity(alternative.captures);
        let span = self.nodes[source.0].span;
        for index in 0..alternative.captures {
            let name = self.append_symbol(&format!("$field{}_{}", implementation.0, index));
            let field = self.choice_node(
                source,
                HirKind::Binder {
                    name,
                    name_span: span,
                },
                vec![],
            );
            pattern.push(field);
            if !consumes {
                self.closure_reads.insert(field);
            }
            let reference = self.choice_reference(source, name, field);
            let mode = if consumes {
                PassingMode::Take
            } else {
                PassingMode::Read
            };
            call.push(self.forward_choice_argument(source, reference, mode));
        }
        for &(name, binding, mode) in parameters {
            let reference = self.choice_reference(source, name, binding);
            call.push(self.forward_choice_argument(source, reference, mode));
        }
        let pattern = self.choice_node(
            source,
            HirKind::PatternVariant {
                owner,
                owner_span: span,
                name: alternative.variant,
                name_span: span,
                arguments: !pattern.is_empty(),
            },
            pattern,
        );
        let value = self.choice_node(source, HirKind::Call, call);
        let returned = self.choice_node(source, HirKind::Return, vec![value]);
        let body = self.choice_node(source, HirKind::Block, vec![returned]);
        self.choice_node(source, HirKind::Arm, vec![pattern, body])
    }

    fn forward_choice_argument(
        &mut self,
        source: HirId,
        argument: HirId,
        mode: PassingMode,
    ) -> HirId {
        let span = self.nodes[source.0].span;
        let kind = match mode {
            PassingMode::Read => return argument,
            PassingMode::Take => HirKind::Take { keyword: span },
            PassingMode::Change => HirKind::Change { keyword: span },
        };
        self.choice_node(source, kind, vec![argument])
    }

    fn choice_reference(&mut self, source: HirId, name: SymbolId, binding: HirId) -> HirId {
        let reference = self.choice_node(source, HirKind::Name(name), vec![]);
        self.captured_locals.insert(reference, binding);
        reference
    }

    fn choice_node(&mut self, source: HirId, kind: HirKind, children: Vec<HirId>) -> HirId {
        let previous = &self.nodes[source.0];
        let id = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            span: previous.span,
            origin: previous.origin,
            kind,
            children,
        });
        id
    }

    fn clone_choice_type(&mut self, source: HirId) -> HirId {
        let children = self.nodes[source.0].children.clone();
        let children = children
            .into_iter()
            .map(|child| self.clone_choice_type(child))
            .collect();
        self.choice_node(source, self.nodes[source.0].kind.clone(), children)
    }
}
