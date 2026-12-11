use super::*;

impl Module {
    pub fn is_lifted_lambda(&self, item: HirId) -> bool {
        let Some(node) = self.node(item) else {
            return false;
        };
        matches!(node.kind, HirKind::Function { parameters, .. } if self.nodes[node.children[parameters].0].kind == HirKind::InferredReturn)
    }

    /// A capture-free literal used only as a direct callee needs no environment.
    /// Retain its source span, but put the body in its own function and scope.
    pub fn lift_static_lambda(
        &mut self,
        literal: HirId,
        heads: &[HirId],
    ) -> Result<(), LoweringError> {
        let unit = self.owner(literal).ok_or(LoweringError::MalformedAst)?;
        let node = &self.nodes[literal.0];
        let HirKind::Lambda {
            keyword,
            captures: 0,
            arrow,
            ..
        } = node.kind
        else {
            return Err(LoweringError::MalformedAst);
        };
        let (origin, span) = (node.origin, node.span);
        let mut children = node.children.clone();
        let mut body = children.pop().ok_or(LoweringError::MalformedAst)?;
        let parameters = children.len();
        if children.iter().any(|p| {
            !matches!(self.nodes[p.0].kind, HirKind::LambdaParameter { .. })
                || self.nodes[p.0].children.len() != 1
        }) || heads.iter().any(|&id| {
            id != literal && !matches!(self.node(id).map(|n| &n.kind), Some(HirKind::Name(_)))
        }) {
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
        let name = self.append_symbol(&format!("$lambda{}", literal.0));
        self.nodes[literal.0].children.clear();
        self.nodes[literal.0].kind = HirKind::Unit;
        for &head in heads {
            self.nodes[head.0].kind = HirKind::Name(name);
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
        children.push(push(HirKind::InferredReturn, arrow, vec![]));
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
}
