use super::*;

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
    Local {
        block: HirId,
        statement: HirId,
    },
    /// Each call head maps to its own environment binding in the caller.
    Returned {
        function: HirId,
        storage: std::collections::BTreeMap<HirId, HirId>,
    },
}

impl Module {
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
    ) -> Result<(), LoweringError> {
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
        // Reuse each expected parameter type and the expected result once.
        // Keep explicit parameter annotations alongside their expected types so
        // aliases and generic instances are compared by resolved type identity.
        let mut declared_result = None;
        let signature = match &site {
            LambdaSite::Direct => None,
            LambdaSite::Local { statement, .. } => {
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
                let ty = match environment {
                    [] => &SpecializationType::Primitive("void"),
                    [capture] if capture.mode == PassingMode::Take => &capture.ty,
                    _ => return Err(LoweringError::MalformedAst),
                };
                let replacement = self.append_specialization_type(ty, span, origin);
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
            declared_result = Some(signature);
        }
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
        let immediate = calls.iter().any(|&(head, _)| head == literal);
        // A consuming call takes the whole owned environment, including fields
        // only read by its body. Ordinary calls borrow those fields repeatedly.
        let consumes = immediate || environment.iter().any(|capture| capture.consumed);
        let mut hidden = Vec::new();
        for (index, capture) in environment.iter().enumerate() {
            let site = self.nodes[capture.source.0].span;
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
        let mut forwarded = HashMap::<HirId, std::collections::BTreeSet<_>>::new();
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
        children.splice(0..0, hidden);
        let parameters = children.len();
        let name = self.append_symbol(&format!("$lambda{}", literal.0));
        self.nodes[literal.0].children.clear();
        self.nodes[literal.0].kind = HirKind::Unit;
        let mut fields = Vec::with_capacity(environment.len());
        let mut initializers = Vec::new();
        for capture in environment {
            let span = self.nodes[capture.source.0].span;
            let mut field = capture.binding;
            let mut loan = None;
            if matches!(site, LambdaSite::Returned { .. }) {
                let argument = self.capture_argument(capture, field, span, origin);
                self.nodes[literal.0].kind = HirKind::Take { keyword: span };
                self.nodes[literal.0].children.push(argument);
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
        if !initializers.is_empty() {
            let LambdaSite::Local { block, statement } = site else {
                return Err(LoweringError::MalformedAst);
            };
            let statements = &mut self.nodes[block.0].children;
            let at = statements
                .iter()
                .position(|&id| id == statement)
                .ok_or(LoweringError::MalformedAst)?;
            statements.splice(at..at, initializers);
        }
        for &(head, call) in calls {
            self.nodes[head.0].kind = HirKind::Name(name);
            let mut arguments = Vec::new();
            for (capture, &(field, loan)) in environment.iter().zip(&fields) {
                let field = match &site {
                    LambdaSite::Returned { storage, .. } => {
                        *storage.get(&head).ok_or(LoweringError::MalformedAst)?
                    }
                    _ => field,
                };
                let head_node = &self.nodes[head.0];
                let (span, origin) = (head_node.span, head_node.origin);
                let mut argument = self.capture_argument(capture, field, span, origin);
                if consumes && capture.mode == PassingMode::Take {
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
        children.push(
            declared_result.unwrap_or_else(|| push(HirKind::LambdaReturn(literal), arrow, vec![])),
        );
        if expression_body {
            let returned = push(HirKind::Return, span, vec![body]);
            body = push(HirKind::Block, span, vec![returned]);
        }
        children.push(body);
        let function = push(
            HirKind::Function {
                pure: None,
                name,
                name_span: keyword,
                parameters,
            },
            span,
            children,
        );
        self.nodes[self.units[unit].root.0].children.push(function);
        if matches!(site, LambdaSite::Returned { .. }) {
            // The factory may be imported. Bind its private implementation by
            // identity without exposing generated names to the importing module.
            for &(head, _) in calls {
                self.captured_locals.insert(head, function);
            }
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
