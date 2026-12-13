use super::*;

/// A nonescaping function parameter used exclusively as a call head.
pub struct CallbackSite<'a> {
    pub reference: HirId,
    pub captures: &'a [LambdaCapture],
    pub argument: HirId,
    pub index: usize,
    pub invocations: Vec<HirId>,
    pub lifted: LiftedLambda,
}

impl Module {
    /// Pass the environment beside a typed function pointer. The original
    /// function remains available for other callbacks with different layouts.
    pub fn lift_callbacks(
        &mut self,
        call: HirId,
        function: HirId,
        mut sites: Vec<CallbackSite<'_>>,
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
        self.captured_locals.insert(head, instance);
        // Insert from right to left so all original argument indices stay valid.
        sites.sort_unstable_by_key(|site| std::cmp::Reverse(site.index));
        for CallbackSite {
            reference,
            captures,
            argument: original,
            index,
            invocations,
            lifted,
        } in sites
        {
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
                let HirKind::Function { name, .. } = self.nodes[lifted.function.0].kind else {
                    return Err(LoweringError::MalformedAst);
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
                self.nodes[instance.0]
                    .children
                    .insert(index + offset, field);
                let argument =
                    self.callback_argument(capture, storage, transfer, caller_span, caller_origin);
                if let Some(loan) = loan {
                    self.capture_loans.insert(argument, vec![loan]);
                }
                let argument = if named {
                    let id = HirId(self.nodes.len());
                    self.nodes.push(HirNode {
                        kind: HirKind::NamedArgument {
                            name,
                            name_span: caller_span,
                            colon: caller_span,
                        },
                        span: caller_span,
                        origin: caller_origin,
                        children: vec![argument],
                    });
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
        }
        Ok(())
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
