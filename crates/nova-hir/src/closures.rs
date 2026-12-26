use super::*;
mod callback;
mod choice;
mod visitor;
pub use callback::{CallbackRoute, CallbackSite};
pub use choice::LambdaChoices;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LambdaCapture {
    pub binding: HirId,
    pub source: HirId,
    pub name: SymbolId,
    pub ty: SpecializationType,
    pub mode: PassingMode,
    pub consumed: bool,
    pub mutable: bool,
}

/// Static calling convention chosen only after checking every use of a value.
pub enum LambdaSite {
    Direct,
    Callback {
        signature: SpecializationType,
    },
    /// A capture-free literal becomes the value of its lifted function.
    Pointer {
        signature: Option<SpecializationType>,
    },
    Local {
        block: HirId,
        statement: HirId,
    },
    /// Each call head maps to its own environment binding in the caller.
    Returned {
        function: HirId,
        storage: std::collections::BTreeMap<HirId, HirId>,
    },
    Choice {
        signature: HirId,
        owner: SymbolId,
        variant: SymbolId,
        consumes: bool,
    },
    Worker {
        statement: Option<HirId>,
        spawns: Vec<HirId>,
    },
}

/// Single-variant storage lets a consuming invocation transfer the complete
/// payload through an ordinary exhaustive match, without permitting partial moves.
#[derive(Clone, Copy)]
struct OwnedBundle {
    declaration: HirId,
    owner: SymbolId,
    variant: SymbolId,
}

type ForwardedLoans = HashMap<HirId, std::collections::BTreeSet<(HirId, bool)>>;
type CaptureField = (HirId, Option<(HirId, bool)>);

#[derive(Clone)]
pub struct LiftedLambda {
    pub function: HirId,
    fields: Vec<CaptureField>,
    local: bool,
}

struct LambdaLayout<'a> {
    literal: HirId,
    site: &'a LambdaSite,
    environment: &'a [LambdaCapture],
    bundle: Option<OwnedBundle>,
    immediate: bool,
    consumes: bool,
}

impl LambdaLayout<'_> {
    fn returns_multiple_captures(&self) -> bool {
        matches!(self.site, LambdaSite::Returned { .. }) && self.environment.len() > 1
    }
}

impl Module {
    fn bundle_type(
        &mut self,
        literal: HirId,
        environment: &[LambdaCapture],
    ) -> Result<OwnedBundle, LoweringError> {
        let unit = self.owner(literal).ok_or(LoweringError::MalformedAst)?;
        let (span, origin) = (self.nodes[literal.0].span, self.nodes[literal.0].origin);
        let owner = self.append_symbol(&format!("$env{}", literal.0));
        let variant = self.append_symbol("$fields");
        let fields = environment
            .iter()
            .map(|c| self.append_specialization_type(&c.ty, self.nodes[c.source.0].span, origin))
            .collect();
        let payload = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind: HirKind::Variant {
                name: variant,
                name_span: span,
            },
            span,
            origin,
            children: fields,
        });
        let declaration = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind: HirKind::Enum {
                name: owner,
                name_span: span,
            },
            span,
            origin,
            children: vec![payload],
        });
        self.nodes[self.units[unit].root.0]
            .children
            .push(declaration);
        Ok(OwnedBundle {
            declaration,
            owner,
            variant,
        })
    }

    pub fn captured_local(&self, reference: HirId) -> Option<HirId> {
        self.captured_locals.get(&reference).copied()
    }

    /// Creation reference and exclusivity for a mutable binding's capture or use.
    pub fn capture_loans(&self, id: HirId) -> &[(HirId, bool)] {
        self.capture_loans.get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn has_capture_loans(&self) -> bool {
        !self.capture_loans.is_empty()
    }

    pub fn lifted_literal(&self, item: HirId) -> Option<HirId> {
        let node = self.node(item)?;
        let HirKind::Function { parameters, .. } = node.kind else {
            return None;
        };
        match self.nodes[node.children[parameters].0].kind {
            HirKind::LambdaReturn(literal) => Some(literal),
            _ => None,
        }
    }

    pub fn worker_entry(&self, spawn: HirId) -> Option<HirId> {
        self.worker_entries.get(&spawn).copied()
    }

    /// Captures become leading parameters of the lifted function. Owned fields
    /// live in locals created at the binding, even if the lambda is never called.
    /// Call arguments retain binding identity even when a nested scope shadows a name.
    pub fn lift_static_lambda(
        &mut self,
        literal: HirId,
        calls: &[(HirId, HirId)],
        environment: &[LambdaCapture],
        site: LambdaSite,
        binding_of: impl Fn(HirId) -> Option<HirId>,
    ) -> Result<HirId, LoweringError> {
        self.lift_callback_value(literal, calls, environment, site, binding_of)
            .map(|lifted| lifted.function)
    }

    pub fn lift_callback_value(
        &mut self,
        literal: HirId,
        calls: &[(HirId, HirId)],
        environment: &[LambdaCapture],
        site: LambdaSite,
        binding_of: impl Fn(HirId) -> Option<HirId>,
    ) -> Result<LiftedLambda, LoweringError> {
        let unit = self.owner(literal).ok_or(LoweringError::MalformedAst)?;
        let node = &self.nodes[literal.0];
        let HirKind::Lambda {
            keyword,
            captures,
            arrow,
            ..
        } = node.kind
        else {
            return Err(LoweringError::MalformedAst);
        };
        let (origin, span) = (node.origin, node.span);
        let mut children = node.children.clone();
        let mut body = children.pop().ok_or(LoweringError::MalformedAst)?;
        let explicit: Vec<_> = children.drain(..captures).collect();
        if matches!(site, LambdaSite::Pointer { .. })
            && (!explicit.is_empty() || !environment.is_empty())
        {
            return Err(LoweringError::MalformedAst);
        }
        let immediate = matches!(site, LambdaSite::Callback { .. })
            || calls.iter().any(|&(head, _)| head == literal);
        // A consuming call takes the whole owned environment, including fields
        // only read by its body. Ordinary calls borrow those fields repeatedly.
        let consumes = (immediate && !matches!(site, LambdaSite::Callback { .. }))
            || environment.iter().any(|capture| capture.consumed)
            || matches!(site, LambdaSite::Worker { .. })
            || matches!(site, LambdaSite::Choice { consumes: true, .. });
        let mut layout = LambdaLayout {
            literal,
            site: &site,
            environment,
            bundle: None,
            immediate,
            consumes,
        };
        if (layout.returns_multiple_captures() && consumes)
            || (matches!(site, LambdaSite::Worker { .. }) && !environment.is_empty())
        {
            layout.bundle = Some(self.bundle_type(literal, environment)?);
        }
        let declared_result = self.apply_lambda_signature(&layout, &children)?;
        let bundle = layout.bundle;
        if (!explicit.is_empty() && explicit.len() != environment.len())
            || children.iter().any(|p| {
                !matches!(self.nodes[p.0].kind, HirKind::LambdaParameter { .. })
                    || self.nodes[p.0].children.len() != 1
            })
            || calls.iter().any(|&(id, _)| {
                id != literal && !matches!(self.node(id).map(|n| &n.kind), Some(HirKind::Name(_)))
            })
        {
            return Err(LoweringError::MalformedAst);
        }
        for parameter in &children {
            let node = &mut self.nodes[parameter.0];
            let HirKind::LambdaParameter {
                name,
                name_span,
                take,
                change,
            } = node.kind
            else {
                unreachable!()
            };
            node.kind = HirKind::Parameter {
                name,
                name_span,
                take,
                change,
            };
        }

        let mut hidden = Vec::new();
        for (index, capture) in environment.iter().enumerate() {
            let site = self.nodes[capture.source.0].span;
            if bundle.is_some() {
                let id = *explicit.get(index).ok_or(LoweringError::MalformedAst)?;
                self.nodes[id.0].kind = HirKind::Binder {
                    name: self.append_symbol(&format!("$capture{}", capture.binding.0)),
                    name_span: site,
                };
                hidden.push(id);
                continue;
            }
            let ty = self.append_specialization_type(&capture.ty, site, origin);
            let parameter = HirNode {
                kind: HirKind::Parameter {
                    name: self.append_symbol(&format!("$capture{}", capture.binding.0)),
                    name_span: site,
                    take: (consumes && capture.mode == PassingMode::Take).then_some(site),
                    change: (capture.mode == PassingMode::Change).then_some(site),
                },
                span: site,
                origin,
                children: vec![ty],
            };
            if let Some(&id) = explicit.get(index) {
                self.nodes[id.0] = parameter;
                hidden.push(id);
            } else {
                hidden.push(HirId(self.nodes.len()));
                self.nodes.push(parameter);
            }
        }
        let forwarded = self.rebind_captures(body, environment, &hidden, binding_of);
        let unpack = if let Some(bundle) = bundle {
            let (parameter, value, pattern) = self.consuming_parameter(literal, bundle, hidden);
            hidden = vec![parameter];
            Some((value, pattern))
        } else {
            None
        };
        children.splice(0..0, hidden);
        let parameters = children.len();
        let name = self.append_symbol(&format!("$lambda{}", literal.0));
        let fields = self.store_captures(&layout, &forwarded)?;
        self.rewrite_lambda_calls(&layout, calls, name, &fields, &forwarded)?;
        let expression_body = !matches!(self.nodes[body.0].kind, HirKind::Block);
        let mut push = |kind, span, children| {
            let id = HirId(self.nodes.len());
            self.nodes.push(HirNode {
                kind,
                span,
                origin,
                children,
            });
            id
        };
        let result = if let Some(declared) = declared_result {
            declared
        } else {
            let types = matches!(site, LambdaSite::Worker { .. })
                .then(|| push(HirKind::UnitType, arrow, vec![]))
                .into_iter()
                .collect();
            push(HirKind::LambdaReturn(literal), arrow, types)
        };
        children.push(result);
        if expression_body {
            let returned = push(HirKind::Return, span, vec![body]);
            body = push(HirKind::Block, span, vec![returned]);
        }
        if let Some((value, pattern)) = unpack {
            let arm = push(HirKind::Arm, span, vec![pattern, body]);
            let dispatch = push(HirKind::Match { keyword: span }, span, vec![value, arm]);
            body = push(HirKind::Block, span, vec![dispatch]);
        }
        children.push(body);
        let function = push(
            HirKind::Function {
                pure: None,
                no_panic: None,
                name,
                name_span: keyword,
                parameters,
            },
            span,
            children,
        );
        self.nodes[self.units[unit].root.0].children.push(function);
        if let LambdaSite::Worker { spawns, .. } = &site {
            for &spawn in spawns {
                self.worker_entries.insert(spawn, function);
            }
        }
        if matches!(site, LambdaSite::Returned { .. }) {
            // The factory may be imported. Bind its private implementation by
            // identity without exposing generated names to the importing module.
            for &(head, _) in calls {
                self.captured_locals.insert(head, function);
            }
        }
        if matches!(
            site,
            LambdaSite::Pointer { .. } | LambdaSite::Callback { .. }
        ) {
            self.nodes[literal.0].kind = HirKind::Name(name);
            self.captured_locals.insert(literal, function);
        }
        Ok(LiftedLambda {
            function,
            fields,
            local: matches!(site, LambdaSite::Local { .. }),
        })
    }

    fn apply_lambda_signature(
        &mut self,
        layout: &LambdaLayout<'_>,
        children: &[HirId],
    ) -> Result<Option<HirId>, LoweringError> {
        let LambdaLayout {
            literal,
            environment,
            site,
            bundle,
            ..
        } = *layout;
        let (span, origin) = (self.nodes[literal.0].span, self.nodes[literal.0].origin);
        // Reuse each expected parameter type and the expected result once.
        // Keep explicit parameter annotations alongside their expected types so
        // aliases and generic instances are compared by resolved type identity.
        let signature = match site {
            LambdaSite::Direct
            | LambdaSite::Worker {
                statement: None, ..
            } => None,
            LambdaSite::Choice { signature, .. } => Some(*signature),
            LambdaSite::Callback { signature } => {
                Some(self.append_specialization_type(signature, span, origin))
            }
            LambdaSite::Pointer { signature } => signature
                .as_ref()
                .map(|ty| self.append_specialization_type(ty, span, origin)),
            LambdaSite::Local { statement, .. }
            | LambdaSite::Worker {
                statement: Some(statement),
                ..
            } => {
                let binding = &mut self.nodes[statement.0];
                let HirKind::Binding { has_type, .. } = &mut binding.kind else {
                    return Err(LoweringError::MalformedAst);
                };
                std::mem::take(has_type).then(|| binding.children.remove(0))
            }
            LambdaSite::Returned { function, .. } => {
                // The callee is statically known. Only its environment crosses
                // the return boundary, using the ordinary owned result ABI.
                let HirKind::Function { parameters, .. } = self.nodes[function.0].kind else {
                    return Err(LoweringError::MalformedAst);
                };
                if environment
                    .iter()
                    .any(|capture| capture.mode != PassingMode::Take)
                {
                    return Err(LoweringError::MalformedAst);
                }
                let ty = match environment {
                    [] => SpecializationType::Primitive("void"),
                    [capture] => capture.ty.clone(),
                    _ => match bundle {
                        Some(bundle) => SpecializationType::Nominal(bundle.declaration),
                        None => SpecializationType::Tuple(
                            environment.iter().map(|c| c.ty.clone()).collect(),
                        ),
                    },
                };
                let replacement = self.append_specialization_type(&ty, span, origin);
                Some(std::mem::replace(
                    &mut self.nodes[function.0].children[parameters],
                    replacement,
                ))
            }
        };
        if let Some(signature) = signature {
            let mut types = std::mem::take(&mut self.nodes[signature.0].children);
            let result = types.pop().ok_or(LoweringError::MalformedAst)?;
            if types.len() != children.len() {
                return Err(LoweringError::MalformedAst);
            }
            for (&parameter, expected) in children.iter().zip(types) {
                let written =
                    std::mem::replace(&mut self.nodes[parameter.0].children, vec![expected]);
                self.nodes[expected.0].children.extend(written);
            }
            self.nodes[signature.0].kind = HirKind::LambdaReturn(literal);
            self.nodes[signature.0].span = self.nodes[result.0].span;
            self.nodes[signature.0].children.push(result);
        }
        Ok(signature)
    }

    fn rebind_captures(
        &mut self,
        body: HirId,
        environment: &[LambdaCapture],
        hidden: &[HirId],
        binding_of: impl Fn(HirId) -> Option<HirId>,
    ) -> ForwardedLoans {
        let mut forwarded = ForwardedLoans::new();
        if !hidden.is_empty() {
            // A nested call may already have generated arguments pointing at an
            // outer declaration. Route those through this environment as well.
            let parameters: HashMap<_, _> = environment
                .iter()
                .map(|c| c.binding)
                .zip(hidden.iter().copied())
                .collect();
            let mut nested = std::collections::HashSet::new();
            let mut borrowed = Vec::new();
            let mut pending = vec![body];
            while let Some(id) = pending.pop() {
                let node = &self.nodes[id.0];
                if let Some(binding) = self.captured_local(id).or_else(|| binding_of(id)) {
                    if let Some(&parameter) = parameters.get(&binding) {
                        self.captured_locals.insert(id, parameter);
                        if let Some(loans) = self.capture_loans.get(&id) {
                            if loans.iter().any(|&(start, _)| start == id) {
                                nested.insert(id);
                            }
                            borrowed.push((binding, id));
                        }
                    }
                }
                pending.extend_from_slice(&node.children);
            }
            // A call into another closure reborrows its environment. Keep the
            // original loan live until construction of the forwarding closure.
            for (binding, id) in borrowed {
                self.capture_loans.get_mut(&id).unwrap().retain(|&loan| {
                    if nested.contains(&loan.0) {
                        return true;
                    }
                    forwarded.entry(binding).or_default().insert(loan);
                    false
                });
            }
        }
        forwarded
    }

    fn consuming_parameter(
        &mut self,
        literal: HirId,
        bundle: OwnedBundle,
        hidden: Vec<HirId>,
    ) -> (HirId, HirId, HirId) {
        let (span, origin) = (self.nodes[literal.0].span, self.nodes[literal.0].origin);
        let name = self.append_symbol(&format!("$storage{}", literal.0));
        let ty = self.append_specialization_type(
            &SpecializationType::Nominal(bundle.declaration),
            span,
            origin,
        );
        let parameter = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind: HirKind::Parameter {
                name,
                name_span: span,
                take: Some(span),
                change: None,
            },
            span,
            origin,
            children: vec![ty],
        });
        let pattern = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind: HirKind::PatternVariant {
                owner: bundle.owner,
                owner_span: span,
                name: bundle.variant,
                name_span: span,
                arguments: true,
            },
            span,
            origin,
            children: hidden,
        });
        let reference = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind: HirKind::Name(name),
            span,
            origin,
            children: vec![],
        });
        let value = self.take_capture(reference, span, origin);
        (parameter, value, pattern)
    }

    fn store_captures(
        &mut self,
        layout: &LambdaLayout<'_>,
        forwarded: &ForwardedLoans,
    ) -> Result<Vec<CaptureField>, LoweringError> {
        let LambdaLayout {
            literal,
            environment,
            site,
            bundle,
            immediate,
            ..
        } = *layout;
        let multiple = layout.returns_multiple_captures();
        let (span, origin) = (self.nodes[literal.0].span, self.nodes[literal.0].origin);
        self.nodes[literal.0].children.clear();
        self.nodes[literal.0].kind = HirKind::Unit;
        let variant = match site {
            LambdaSite::Choice { owner, variant, .. } => Some((*owner, *variant)),
            _ => bundle.map(|bundle| (bundle.owner, bundle.variant)),
        };
        if let Some((owner, variant)) = variant {
            let head = HirId(self.nodes.len());
            self.nodes.push(HirNode {
                kind: HirKind::VariantPath {
                    owner,
                    owner_span: span,
                    name: variant,
                    name_span: span,
                },
                span,
                origin,
                children: vec![],
            });
            self.nodes[literal.0].kind = HirKind::Call;
            self.nodes[literal.0].children.push(head);
        } else if multiple {
            self.nodes[literal.0].kind = HirKind::Tuple;
        }
        let mut fields = Vec::with_capacity(environment.len());
        let mut initializers = Vec::new();
        for capture in environment {
            let span = self.nodes[capture.source.0].span;
            let mut field = capture.binding;
            let mut loan = None;
            if matches!(site, LambdaSite::Choice { .. } | LambdaSite::Worker { .. }) {
                let source = self.capture_argument(capture, field, span, origin);
                let value = self.take_capture(source, span, origin);
                self.nodes[literal.0].children.push(value);
            } else if matches!(site, LambdaSite::Returned { .. }) {
                let argument = self.capture_argument(capture, field, span, origin);
                let value = if multiple {
                    self.take_capture(argument, span, origin)
                } else {
                    self.nodes[literal.0].kind = HirKind::Take { keyword: span };
                    argument
                };
                self.nodes[literal.0].children.push(value);
            } else if !immediate {
                let argument = self.capture_argument(capture, field, span, origin);
                if capture.mode == PassingMode::Take {
                    let value = self.take_capture(argument, span, origin);
                    field = HirId(self.nodes.len());
                    let name = self.append_symbol(&format!("$field{}", field.0));
                    self.nodes.push(HirNode {
                        kind: HirKind::Binding {
                            name,
                            name_span: span,
                            has_type: false,
                            mutable: false,
                            constant: false,
                        },
                        span,
                        origin,
                        children: vec![value],
                    });
                    initializers.push(field);
                } else {
                    if capture.mutable {
                        let origin = (argument, capture.mode == PassingMode::Change);
                        let loans = self.capture_loans.entry(argument).or_default();
                        loans.push(origin);
                        if let Some(previous) = forwarded.get(&field) {
                            loans.extend(previous);
                        }
                        loan = Some(origin);
                    }
                    self.nodes[literal.0].kind = HirKind::ClosureEnvironment;
                    self.nodes[literal.0].children.push(argument);
                }
            }
            fields.push((field, loan));
        }
        if matches!(site, LambdaSite::Worker { .. }) {
            let value = HirId(self.nodes.len());
            let children = std::mem::take(&mut self.nodes[literal.0].children);
            let kind =
                std::mem::replace(&mut self.nodes[literal.0].kind, HirKind::WorkerEnvironment);
            self.nodes.push(HirNode {
                kind,
                span,
                origin,
                children,
            });
            self.nodes[literal.0].children.push(value);
        }
        if !initializers.is_empty() {
            let LambdaSite::Local { block, statement } = site else {
                return Err(LoweringError::MalformedAst);
            };
            let statements = &mut self.nodes[block.0].children;
            let at = statements
                .iter()
                .position(|&id| id == *statement)
                .ok_or(LoweringError::MalformedAst)?;
            statements.splice(at..at, initializers);
        }
        Ok(fields)
    }

    fn rewrite_lambda_calls(
        &mut self,
        layout: &LambdaLayout<'_>,
        calls: &[(HirId, HirId)],
        name: SymbolId,
        fields: &[CaptureField],
        forwarded: &ForwardedLoans,
    ) -> Result<(), LoweringError> {
        let LambdaLayout {
            environment,
            site,
            bundle,
            immediate,
            consumes,
            ..
        } = *layout;
        let multiple = layout.returns_multiple_captures();
        for &(head, call) in calls {
            self.nodes[head.0].kind = HirKind::Name(name);
            let mut arguments = Vec::new();
            for (index, (capture, &(field, loan))) in environment.iter().zip(fields).enumerate() {
                if index > 0 && bundle.is_some() {
                    break;
                }
                let field = match site {
                    LambdaSite::Returned { storage, .. } => {
                        *storage.get(&head).ok_or(LoweringError::MalformedAst)?
                    }
                    _ => field,
                };
                let head_node = &self.nodes[head.0];
                let (span, origin) = (head_node.span, head_node.origin);
                let mut argument = self.capture_argument(capture, field, span, origin);
                if multiple && bundle.is_none() {
                    let index = self.append_symbol(&index.to_string());
                    let receiver = argument;
                    argument = HirId(self.nodes.len());
                    self.nodes.push(HirNode {
                        kind: HirKind::TupleProjection {
                            index,
                            index_span: span,
                        },
                        span,
                        origin,
                        children: vec![receiver],
                    });
                } else if consumes && capture.mode == PassingMode::Take {
                    argument = self.take_capture(argument, span, origin);
                } else if capture.mode == PassingMode::Change {
                    let target = argument;
                    argument = HirId(self.nodes.len());
                    self.nodes.push(HirNode {
                        kind: HirKind::Change { keyword: span },
                        span,
                        origin,
                        children: vec![target],
                    });
                }
                if let Some(loan) = loan {
                    self.capture_loans.insert(argument, vec![loan]);
                } else if immediate {
                    if let Some(previous) = forwarded.get(&field) {
                        self.capture_loans
                            .insert(argument, previous.iter().copied().collect());
                    }
                }
                arguments.push(argument);
            }
            self.nodes[call.0].children.splice(1..1, arguments);
        }
        Ok(())
    }

    fn capture_argument(
        &mut self,
        capture: &LambdaCapture,
        binding: HirId,
        span: Span,
        origin: SourceOrigin,
    ) -> HirId {
        let argument = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind: HirKind::Name(capture.name),
            span,
            origin,
            children: vec![],
        });
        self.captured_locals.insert(argument, binding);
        argument
    }

    fn take_capture(&mut self, argument: HirId, span: Span, origin: SourceOrigin) -> HirId {
        let id = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind: HirKind::Take { keyword: span },
            span,
            origin,
            children: vec![argument],
        });
        id
    }
}
