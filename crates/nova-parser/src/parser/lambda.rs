use super::*;

impl Parser<'_> {
    pub(super) fn lambda_expression(&mut self) -> AstNodeId {
        let keyword = self.bump().span;
        let before = self.diagnostics.count();
        let mut children = Vec::new();
        let explicit = self.kind() == TokenKind::LeftBracket;
        if explicit {
            self.lambda_list(&mut children, true);
        }
        let captures = children.len();
        self.lambda_list(&mut children, false);
        let arrow = self.expect(TokenKind::Symbol(Symbol::FatArrow)).span;
        let outer_loop = std::mem::take(&mut self.loop_depth);
        let body = if self.kind() == TokenKind::LeftBrace {
            self.block()
        } else {
            self.expression(0)
        };
        self.loop_depth = outer_loop;
        children.push(body);
        if self.diagnostics.count() != before {
            return self.node(NodeKind::Error, keyword.start(), children);
        }
        self.node(
            NodeKind::Lambda {
                keyword,
                explicit,
                captures,
                arrow,
            },
            keyword.start(),
            children,
        )
    }

    fn lambda_list(&mut self, children: &mut Vec<AstNodeId>, capture: bool) {
        let (left, right) = if capture {
            (TokenKind::LeftBracket, TokenKind::RightBracket)
        } else {
            (TokenKind::LeftParen, TokenKind::RightParen)
        };
        self.open(left);
        if capture && self.kind() == right {
            self.report(1101, self.current().span, "expected a captured name");
        }
        while self.kind() != right
            && !self.at_end()
            && !matches!(
                self.kind(),
                TokenKind::Eof
                    | TokenKind::RightBrace
                    | TokenKind::LeftBrace
                    | TokenKind::RightParen
                    | TokenKind::RightBracket
                    | TokenKind::Symbol(Symbol::FatArrow)
                    | TokenKind::Keyword(Keyword::Func)
            )
        {
            let start = self.current().span.start();
            let take = (self.kind() == TokenKind::Keyword(Keyword::Take)).then(|| self.bump().span);
            let change = (take.is_none() && self.kind() == TokenKind::Keyword(Keyword::Change))
                .then(|| self.bump().span);
            if self.kind() != TokenKind::Identifier {
                self.report(
                    1101,
                    self.current().span,
                    "expected a lambda parameter or capture name",
                );
                if self.kind() == TokenKind::Comma {
                    self.bump();
                    continue;
                }
                break;
            }
            let name = self.bump().span;
            let mut types = Vec::new();
            let kind = if capture {
                NodeKind::Capture { name, take, change }
            } else {
                if self.eat(TokenKind::Colon) {
                    types.push(self.type_node());
                }
                NodeKind::LambdaParameter { name, take, change }
            };
            children.push(self.node(kind, start, types));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.close(right);
    }
}
