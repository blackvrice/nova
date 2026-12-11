use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadCapture {
    pub binding: HirId,
    pub source: HirId,
    pub name: SymbolId,
    pub ty: SpecializationType,
}

impl Module {
    pub fn captured_local(&self, reference: HirId) -> Option<HirId> {
        self.captured_locals.get(&reference).copied()
    }

    pub fn lifted_literal(&self, item: HirId) -> Option<HirId> {
        let node = self.node(item)?;
        let HirKind::Function { parameters, .. } = node.kind else {
            return None;
        };
        match self.nodes[node.children[parameters].0].kind {
            HirKind::InferredReturn(literal) => Some(literal),
            _ => None,
        }
    }

    /// Immutable borrows become leading read parameters of the lifted function.
    /// Call arguments retain binding identity even when a nested scope shadows a name.
    pub fn lift_static_lambda(
        &mut self,
        literal: HirId,
        calls: &[(HirId, HirId)],
        environment: &[ReadCapture],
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
            let ty = self.append_specialization_type(&capture.ty, site, origin);
            let parameter = HirNode {
                kind: HirKind::Parameter {
                    name: self.append_symbol(&format!("$capture{}", capture.binding.0)),
                    name_span: site,
                    take: None,
                    change: None,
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
        if !hidden.is_empty() {
            // A nested call may already have generated arguments pointing at an
            // outer declaration. Route those through this environment as well.
            let parameters: HashMap<_, _> = environment
                .iter()
                .map(|c| c.binding)
                .zip(hidden.iter().copied())
                .collect();
            let mut pending = vec![body];
            while let Some(id) = pending.pop() {
                let node = &self.nodes[id.0];
                if let Some(&parameter) = self
                    .captured_local(id)
                    .or_else(|| binding_of(id))
                    .and_then(|binding| parameters.get(&binding))
                {
                    self.captured_locals.insert(id, parameter);
                }
                pending.extend_from_slice(&node.children);
            }
        }
        children.splice(0..0, hidden);
        let parameters = children.len();
        let name = self.append_symbol(&format!("$lambda{}", literal.0));
        self.nodes[literal.0].children.clear();
        self.nodes[literal.0].kind = HirKind::Unit;
        if !environment.is_empty() && !calls.iter().any(|&(head, _)| head == literal) {
            self.nodes[literal.0].kind = HirKind::ClosureEnvironment;
            for capture in environment {
                let site = self.nodes[capture.source.0].span;
                let argument = self.capture_argument(capture, site, origin);
                self.nodes[literal.0].children.push(argument);
            }
        }
        for &(head, call) in calls {
            self.nodes[head.0].kind = HirKind::Name(name);
            let mut arguments = Vec::new();
            for capture in environment {
                let site = &self.nodes[head.0];
                arguments.push(self.capture_argument(capture, site.span, site.origin));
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
        children.push(push(HirKind::InferredReturn(literal), arrow, vec![]));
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
        Ok(())
    }

    fn capture_argument(
        &mut self,
        capture: &ReadCapture,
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
        self.captured_locals.insert(argument, capture.binding);
        argument
    }
}
