use super::*;

/// Every use of a callback must either invoke it or forward it along
/// another proven nonescaping path. IDs refer to the original declarations.
pub struct CallbackRoute {
    pub call: HirId,
    pub function: HirId,
    pub reference: HirId,
    pub argument: HirId,
    pub index: usize,
    pub invocations: Vec<HirId>,
    /// Recursive call, forwarding argument and the destination parameter.
    pub recursive_calls: Vec<(HirId, HirId, HirId)>,
    pub traversals: Vec<HirId>,
    pub forwards: Vec<CallbackRoute>,
}

pub struct CallbackSite<'a> {
    pub route: CallbackRoute,
    pub captures: &'a [LambdaCapture],
    pub lifted: LiftedLambda,
}

// Each active callback parameter identifies one lifted body and the
// generated parameter labels expected by named recursive calls.
type ActiveCallbacks = HashMap<HirId, (HirId, Vec<SymbolId>)>;

impl Module {
    /// Pass the environment beside a typed function pointer. The original
    /// function remains available for other callbacks with different layouts.
    pub fn lift_callbacks(
        &mut self,
        call: HirId,
        function: HirId,
        sites: Vec<CallbackSite<'_>>,
    ) -> Result<(), LoweringError> {
        self.lift_callback_chain(call, function, sites, &mut ActiveCallbacks::new())
    }

    fn lift_callback_chain(
        &mut self,
        call: HirId,
        function: HirId,
        mut sites: Vec<CallbackSite<'_>>,
        active: &mut ActiveCallbacks,
    ) -> Result<(), LoweringError> {
        let start = self.nodes.len();
        let instance = self.instantiate_template(function, &[])?;
        let copies: std::collections::BTreeMap<_, _> = (start..=instance.0)
            .filter_map(|i| {
                self.specialization_source(HirId(i))
                    .map(|source| (source, HirId(i)))
            })
            .collect();
        let head = self.ungroup(self.nodes[call.0].children[0]);
        self.clear_specialization_target(self.nodes[call.0].children[0]);
        self.captured_locals.insert(head, instance);
        // Insert from right to left so all original argument indices stay valid.
        let mut forwarded = std::collections::BTreeMap::<_, Vec<_>>::new();
        sites.sort_unstable_by_key(|site| std::cmp::Reverse(site.route.index));
        let mut registered = Vec::new();
        for CallbackSite {
            route,
            captures,
            lifted,
        } in sites
        {
            let CallbackRoute {
                reference,
                argument: original,
                index,
                invocations,
                recursive_calls,
                traversals,
                forwards,
                ..
            } = route;
            let mut fields = Vec::with_capacity(captures.len());
            let mut labels = Vec::with_capacity(captures.len());
            let callback = self.nodes[instance.0].children[index];
            let source_index = self.nodes[call.0]
                .children
                .iter()
                .position(|id| *id == original)
                .ok_or(LoweringError::MalformedAst)?;
            let named = matches!(self.nodes[original.0].kind, HirKind::NamedArgument { .. });
            let callback_type = self.nodes[callback.0].children[0];
            let (span, origin) = (self.nodes[callback.0].span, self.nodes[callback.0].origin);
            let (caller_span, caller_origin) =
                (self.nodes[reference.0].span, self.nodes[reference.0].origin);
            let consumes = captures.iter().any(|c| c.consumed);
            if lifted.local {
                let name = match self.nodes[lifted.function.0].kind {
                    HirKind::Function { name, .. } | HirKind::Parameter { name, .. } => name,
                    _ => return Err(LoweringError::MalformedAst),
                };
                self.nodes[reference.0].kind = HirKind::Name(name);
                self.captured_locals.insert(reference, lifted.function);
            }
            for (offset, capture) in captures.iter().enumerate() {
                let change = capture.mode == PassingMode::Change;
                let owned = capture.mode == PassingMode::Take;
                let transfer = owned && (!lifted.local || consumes);
                let (storage, loan) = lifted.fields[offset];
                let ty = self.append_specialization_type(&capture.ty, span, origin);
                let name = self.append_symbol(&format!("$env{}_{}", reference.0, offset));
                let field = HirId(self.nodes.len());
                self.nodes.push(HirNode {
                    kind: HirKind::Parameter {
                        name,
                        name_span: span,
                        take: transfer.then_some(span),
                        change: change.then_some(span),
                    },
                    span,
                    origin,
                    children: vec![ty],
                });
                fields.push((field, None));
                labels.push(name);
                self.nodes[instance.0]
                    .children
                    .insert(index + offset, field);
                let argument =
                    self.callback_argument(capture, storage, transfer, caller_span, caller_origin);
                if let Some(loan) = loan {
                    self.capture_loans.insert(argument, vec![loan]);
                }
                let argument = if named {
                    let id =
                        self.named_callback_argument(name, argument, caller_span, caller_origin);
                    // MIR records a change borrow at the named argument, while
                    // ordinary reads are recorded on the inner expression.
                    if let Some(loan) = loan {
                        self.capture_loans.insert(id, vec![loan]);
                    }
                    id
                } else {
                    argument
                };
                self.nodes[call.0]
                    .children
                    .insert(source_index + offset, argument);

                // A moved environment is borrowed for repeatable callbacks. A
                // consuming body instead transfers it at invocation, so a second
                // invocation is rejected by the ordinary move analysis.
                let ty = self.append_specialization_type(&capture.ty, span, origin);
                let parameter = HirId(self.nodes.len());
                self.nodes.push(HirNode {
                    kind: HirKind::FunctionParameterType {
                        take: (owned && consumes).then_some(span),
                        change: change.then_some(span),
                    },
                    span,
                    origin,
                    children: vec![ty],
                });
                self.nodes[callback_type.0]
                    .children
                    .insert(offset, parameter);
                // Traversals borrow the enclosing adapter's parameters on
                // every iteration; they do not store or own the captures.
                for traversal in &traversals {
                    let target = *copies.get(traversal).ok_or(LoweringError::MalformedAst)?;
                    self.visitor_fields.entry(target).or_default().push(field);
                }
                for invocation in &invocations {
                    let target = *copies.get(invocation).ok_or(LoweringError::MalformedAst)?;
                    let at = self.nodes[target.0].span;
                    let argument =
                        self.callback_argument(capture, field, owned && consumes, at, origin);
                    self.nodes[target.0].children.insert(1 + offset, argument);
                }
            }
            let HirKind::Function { parameters, .. } = &mut self.nodes[instance.0].kind else {
                return Err(LoweringError::MalformedAst);
            };
            *parameters += captures.len();
            let parameter = self.nodes[function.0].children[index];
            active.insert(parameter, (instance, labels));
            registered.push(parameter);
            // Reborrow the current frame's fields under the destination's labels.
            for (target, arg, destination) in recursive_calls {
                let (callee, names) = active
                    .get(&destination)
                    .ok_or(LoweringError::MalformedAst)?;
                let target = *copies.get(&target).ok_or(LoweringError::MalformedAst)?;
                let arg = *copies.get(&arg).ok_or(LoweringError::MalformedAst)?;
                let head = self.nodes[target.0].children[0];
                self.clear_specialization_target(head);
                self.captured_locals.insert(self.ungroup(head), *callee);
                let at = self.nodes[target.0]
                    .children
                    .iter()
                    .position(|id| *id == arg)
                    .ok_or(LoweringError::MalformedAst)?;
                let named = matches!(self.nodes[arg.0].kind, HirKind::NamedArgument { .. });
                let (span, origin) = (self.nodes[arg.0].span, self.nodes[arg.0].origin);
                for (offset, (capture, &(field, _))) in captures.iter().zip(&fields).enumerate() {
                    let value = self.callback_argument(capture, field, false, span, origin);
                    let value = if named {
                        let name = *names.get(offset).ok_or(LoweringError::MalformedAst)?;
                        self.named_callback_argument(name, value, span, origin)
                    } else {
                        value
                    };
                    self.nodes[target.0].children.insert(at + offset, value);
                }
            }
            // The next receiver borrows from this instance's parameters,
            // never from the original caller's locals.
            for mut route in forwards {
                let copy = |id| copies.get(&id).copied().ok_or(LoweringError::MalformedAst);
                route.call = copy(route.call)?;
                route.reference = copy(route.reference)?;
                route.argument = copy(route.argument)?;
                forwarded
                    .entry((route.call, route.function))
                    .or_default()
                    .push(CallbackSite {
                        route,
                        captures,
                        lifted: LiftedLambda {
                            function: callback,
                            fields: fields.clone(),
                            local: true,
                        },
                    });
            }
        }
        for ((call, function), sites) in forwarded {
            self.lift_callback_chain(call, function, sites, active)?;
        }
        for parameter in registered {
            active.remove(&parameter);
        }
        Ok(())
    }

    fn named_callback_argument(
        &mut self,
        name: SymbolId,
        value: HirId,
        span: Span,
        origin: SourceOrigin,
    ) -> HirId {
        let id = HirId(self.nodes.len());
        self.nodes.push(HirNode {
            kind: HirKind::NamedArgument {
                name,
                name_span: span,
                colon: span,
            },
            span,
            origin,
            children: vec![value],
        });
        id
    }

    fn callback_argument(
        &mut self,
        capture: &LambdaCapture,
        binding: HirId,
        take: bool,
        span: Span,
        origin: SourceOrigin,
    ) -> HirId {
        let value = self.capture_argument(capture, binding, span, origin);
        if take {
            self.take_capture(value, span, origin)
        } else if capture.mode == PassingMode::Change {
            let id = HirId(self.nodes.len());
            self.nodes.push(HirNode {
                kind: HirKind::Change { keyword: span },
                span,
                origin,
                children: vec![value],
            });
            id
        } else {
            value
        }
    }
}
