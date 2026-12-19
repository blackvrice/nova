use super::*;

// Turn a built-in traversal into an ordinary typed callback site. The collection
// is evaluated once and borrowed for the entire call, including empty slices.
impl Module {
    pub fn lower_indexed_visitor(
        &mut self,
        call: HirId,
        collection: BuiltinType,
        element: &'static str,
    ) -> Result<(), LoweringError> {
        let unit = self.owner(call).ok_or(LoweringError::MalformedAst)?;
        let node = &self.nodes[call.0];
        let (span, origin) = (node.span, node.origin);
        let &[head, argument] = node.children.as_slice() else {
            return Err(LoweringError::MalformedAst);
        };
        let &[receiver] = self.nodes[head.0].children.as_slice() else {
            return Err(LoweringError::MalformedAst);
        };
        let name = self.append_symbol(&format!("$visit{}", call.0));
        let data = self.append_symbol("$data");
        let visit = self.append_symbol("visit");
        let cursor = self.append_symbol("$index");
        let length = self.append_symbol("length");
        let item = SpecializationType::Primitive(element);
        let index = SpecializationType::Primitive("uint64");
        let collection_type = self.append_specialization_type(
            &SpecializationType::Builtin(collection, vec![item.clone()]),
            span,
            origin,
        );
        let callback = self.append_specialization_type(
            &SpecializationType::FunctionPointer(
                vec![
                    (PassingMode::Read, index.clone()),
                    (PassingMode::Read, item),
                ],
                Box::new(SpecializationType::Primitive("void")),
            ),
            span,
            origin,
        );
        let cursor_type = self.append_specialization_type(&index, span, origin);
        let mut push = |kind, children| {
            let id = HirId(self.nodes.len());
            self.nodes.push(HirNode {
                kind,
                children,
                span,
                origin,
            });
            id
        };
        let param = |name| HirKind::Parameter {
            name,
            name_span: span,
            take: None,
            change: None,
        };
        let source = push(param(data), vec![collection_type]);
        let visitor = push(param(visit), vec![callback]);
        let result = push(HirKind::UnitType, vec![]);
        let zero = push(HirKind::Integer("0".into()), vec![]);
        let init = push(
            HirKind::Binding {
                name: cursor,
                name_span: span,
                has_type: true,
                mutable: true,
                constant: false,
            },
            vec![cursor_type, zero],
        );
        let i = push(HirKind::Name(cursor), vec![]);
        let receiver_ref = push(HirKind::Name(data), vec![]);
        let method = push(
            HirKind::Projection {
                name: length,
                name_span: span,
            },
            vec![receiver_ref],
        );
        let len = push(HirKind::Call, vec![method]);
        let condition = push(HirKind::Binary(Symbol::Less), vec![i, len]);
        let target = push(HirKind::Name(visit), vec![]);
        let key = push(HirKind::Name(cursor), vec![]);
        let base = push(HirKind::Name(data), vec![]);
        let offset = push(HirKind::Name(cursor), vec![]);
        let value = push(HirKind::Index, vec![base, offset]);
        let invoke = push(HirKind::Call, vec![target, key, value]);
        let statement = push(HirKind::ExpressionStatement, vec![invoke]);
        let dest = push(HirKind::Name(cursor), vec![]);
        let current = push(HirKind::Name(cursor), vec![]);
        let one = push(HirKind::Integer("1".into()), vec![]);
        let next = push(HirKind::Binary(Symbol::Plus), vec![current, one]);
        let advance = push(HirKind::Assignment, vec![dest, next]);
        let body = push(HirKind::Block, vec![statement, advance]);
        let traversal = push(HirKind::While, vec![condition, body]);
        let block = push(HirKind::Block, vec![init, traversal]);
        let function = push(
            HirKind::Function {
                pure: None,
                name,
                name_span: span,
                parameters: 2,
            },
            vec![source, visitor, result, block],
        );
        self.nodes[self.units[unit].root.0].children.push(function);
        self.nodes[head.0].kind = HirKind::Name(name);
        self.nodes[head.0].children.clear();
        self.nodes[call.0].children = vec![head, receiver, argument];
        Ok(())
    }
}
