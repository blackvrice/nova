mod lambda;

use crate::{Parsed, ParserOptions, SyntheticToken};
use nova_ast::{Arena, AstNodeId, NodeKind, Visibility};
use nova_diagnostics::{Label, SourceErrors};
use nova_source::{FileId, Span};
use nova_syntax::{Keyword, Symbol, Token, TokenKind};

pub(crate) struct Parser<'a> {
    tokens: &'a [Token],
    extended: bool,
    pending_assignment: Option<Token>,
    text: &'a str,
    cursor: usize,
    last_end: usize,
    file: FileId,
    text_len: usize,
    arena: Arena,
    diagnostics: SourceErrors,
    synthetic: Vec<SyntheticToken>,
    delimiters: Vec<Token>,
    depth: usize,
    pattern_depth: usize,
    loop_depth: usize,
    options: ParserOptions,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(
        tokens: &'a [Token],
        options: ParserOptions,
        file: FileId,
        text: &'a str,
        extended: bool,
    ) -> Self {
        Self {
            tokens,
            extended,
            pending_assignment: None,
            text,
            cursor: 0,
            last_end: 0,
            file,
            text_len: text.len(),
            // Normalized tokens include punctuation that has no AST node.
            // Bound the initial reservation for large, mostly invalid inputs.
            arena: Arena::with_capacity((tokens.len() / 2).min(4096)),
            diagnostics: SourceErrors::default(),
            synthetic: vec![],
            delimiters: vec![],
            depth: 0,
            pattern_depth: 0,
            loop_depth: 0,
            options,
        }
    }

    pub(crate) fn run(mut self) -> Parsed {
        let mut items = vec![];
        while self.kind() != TokenKind::Eof {
            if self.at_end() {
                self.bump();
                continue;
            }
            let start = self.current().span.start();
            if self.kind() == TokenKind::Keyword(Keyword::Use) {
                items.push(self.import());
            } else if self.kind() == TokenKind::Symbol(Symbol::At) {
                items.push(self.c_export());
            } else if matches!(
                self.kind(),
                TokenKind::Keyword(Keyword::Public | Keyword::Internal | Keyword::Private)
            ) {
                items.push(self.visible());
            } else if self.at_function() || self.at_no_panic() {
                items.push(self.function());
            } else if matches!(
                self.kind(),
                TokenKind::Keyword(Keyword::Struct | Keyword::Class)
            ) {
                items.push(self.structure());
            } else if self.kind() == TokenKind::Keyword(Keyword::Foreign) {
                items.push(self.foreign());
            } else if self.kind() == TokenKind::Keyword(Keyword::Interface) {
                items.push(self.interface());
            } else if self.kind() == TokenKind::Keyword(Keyword::Enum) {
                items.push(self.enum_declaration());
            } else if self.kind() == TokenKind::Keyword(Keyword::Type) {
                items.push(self.type_alias());
            } else if self.kind() == TokenKind::Keyword(Keyword::Const) {
                items.push(self.global_constant());
            } else {
                if self.kind() != TokenKind::Error {
                    self.report(
                        1102,
                        self.current().span,
                        "only function and const declarations are supported at top level",
                    );
                }
                self.recover_item();
                items.push(self.node(NodeKind::Error, start, vec![]));
            }
        }
        let root = self
            .arena
            .insert(NodeKind::Root, self.span(0, self.text_len), items)
            .expect("all parser nodes are within their source file");
        Parsed {
            arena: self.arena,
            root,
            diagnostics: self.diagnostics.finish("parser"),
            synthetic_tokens: self.synthetic,
        }
    }

    fn import(&mut self) -> AstNodeId {
        let keyword = self.bump().span;
        let mut children = vec![];
        loop {
            let token = self.expect(TokenKind::Identifier);
            if token.span.start() == token.span.end() {
                break;
            }
            children.push(self.node(NodeKind::ImportSegment, token.span.start(), vec![]));
            if !self.eat(TokenKind::Symbol(Symbol::ColonColon)) {
                break;
            }
        }
        let alias = if self.eat(TokenKind::Keyword(Keyword::As)) {
            Some(self.expect(TokenKind::Identifier).span)
        } else {
            None
        };
        if children.is_empty() {
            self.report(1102, keyword, "expected a module name");
        }
        if !self.at_end() && self.kind() != TokenKind::Eof {
            self.report(
                1102,
                self.current().span,
                "expected end of module or item import",
            );
            self.recover_item_tail();
        } else if self.at_end() {
            self.bump();
        }
        self.node(
            NodeKind::Import { alias, keyword },
            keyword.start(),
            children,
        )
    }
    fn c_export(&mut self) -> AstNodeId {
        let start = self.bump().span.start();
        let before = self.diagnostics.count();
        self.contextual("symbol");
        self.open(TokenKind::LeftParen);
        let symbol = self.expect(TokenKind::String).span;
        self.close(TokenKind::RightParen);
        while self.at_end() {
            self.bump();
        }
        let keyword = self.expect(TokenKind::Keyword(Keyword::Public)).span;
        if !self.at_function() {
            self.report(
                1102,
                self.current().span,
                "a C export requires a public function",
            );
            self.recover_item_tail();
            return self.node(NodeKind::Error, start, vec![]);
        }
        let child = self.function();
        let kind = if self.diagnostics.count() == before {
            NodeKind::Visible {
                visibility: Visibility::Public,
                keyword,
                c_symbol: Some(symbol),
            }
        } else {
            NodeKind::Error
        };
        self.node(kind, start, vec![child])
    }

    fn visible(&mut self) -> AstNodeId {
        let token = self.bump();
        let visibility = match token.kind {
            TokenKind::Keyword(Keyword::Public) => Visibility::Public,
            TokenKind::Keyword(Keyword::Private) => Visibility::Private,
            _ => Visibility::Internal,
        };
        let child = match self.kind() {
            _ if self.at_function() || self.at_no_panic() => self.function(),
            TokenKind::Keyword(Keyword::Const) => self.global_constant(),
            TokenKind::Keyword(Keyword::Struct | Keyword::Class) => self.structure(),
            TokenKind::Keyword(Keyword::Interface) => self.interface(),
            TokenKind::Keyword(Keyword::Enum) => self.enum_declaration(),
            TokenKind::Keyword(Keyword::Type) => self.type_alias(),
            _ => {
                self.report(
                    if self.kind() == TokenKind::Keyword(Keyword::Use) {
                        1102
                    } else {
                        1101
                    },
                    self.current().span,
                    "visibility requires a direct function or global const declaration",
                );
                self.recover_item_tail();
                self.node(NodeKind::Error, token.span.end(), vec![])
            }
        };
        self.node(
            NodeKind::Visible {
                visibility,
                keyword: token.span,
                c_symbol: None,
            },
            token.span.start(),
            vec![child],
        )
    }
    fn type_alias(&mut self) -> AstNodeId {
        let diagnostics = self.diagnostics.count();
        let keyword = self.bump().span;
        let name = self.expect(TokenKind::Identifier).span;
        let mut children = vec![];
        let angles = self.type_parameters(&mut children);
        let equals = self.expect(TokenKind::Symbol(Symbol::Equal)).span;
        let target = self.type_node();
        if !self.at_end() && !matches!(self.kind(), TokenKind::Eof | TokenKind::RightBrace) {
            self.report(1101, self.current().span, "expected alias declaration end");
            self.recover_item_tail();
        }
        let alias = if self.diagnostics.count() == diagnostics {
            children.push(target);
            self.node(
                NodeKind::TypeAlias {
                    keyword,
                    name,
                    equals,
                    angles,
                },
                keyword.start(),
                children,
            )
        } else {
            self.node(NodeKind::Error, keyword.start(), vec![target])
        };
        if self.at_end() {
            self.bump();
        }
        alias
    }
    fn enum_declaration(&mut self) -> AstNodeId {
        let start = self.bump().span.start();
        let name = self.expect(TokenKind::Identifier).span;
        let mut variants = Vec::new();
        let angles = self.type_parameters(&mut variants);
        let type_parameters = variants.len();
        variants.extend(self.implements_clause());
        let first_variant = variants.len();
        self.open(TokenKind::LeftBrace);
        while !matches!(
            self.kind(),
            TokenKind::RightBrace
                | TokenKind::Eof
                | TokenKind::Keyword(
                    Keyword::Func | Keyword::Enum | Keyword::Struct | Keyword::Class
                )
        ) {
            if self.at_end() {
                self.bump();
                continue;
            }
            if self.kind() != TokenKind::Identifier {
                self.report(
                    1102,
                    self.current().span,
                    "expected a positional Copy variant",
                );
                self.recover_statement();
                if self.kind() != TokenKind::RightBrace && !self.at_end() {
                    self.bump();
                }
                continue;
            }
            let v = self.bump().span;
            let mut payload = vec![];
            if self.kind() == TokenKind::LeftParen {
                self.open(TokenKind::LeftParen);
                if self.kind() == TokenKind::RightParen {
                    self.report(
                        1102,
                        self.current().span,
                        "nullary variant declarations omit parentheses",
                    );
                }
                while !matches!(
                    self.kind(),
                    TokenKind::RightParen | TokenKind::RightBrace | TokenKind::Eof
                ) {
                    let before = self.cursor;
                    payload.push(self.type_node());
                    if !self.eat(TokenKind::Comma) || before == self.cursor {
                        break;
                    }
                }
                self.close(TokenKind::RightParen);
            }
            variants.push(self.node(NodeKind::Variant { name: v }, v.start(), payload));
            if self.at_end() {
                self.bump();
            } else if self.kind() != TokenKind::RightBrace {
                self.report(
                    if unsupported(self.kind()) { 1102 } else { 1101 },
                    self.current().span,
                    "expected variant END",
                );
                self.recover_statement();
            }
        }
        if self.kind() == TokenKind::Keyword(Keyword::Func)
            && self.tokens.get(self.cursor + 3).is_some_and(|t| {
                t.kind == TokenKind::Identifier
                    && self.text.get(t.span.start()..t.span.end()) == Some("self")
            })
        {
            self.report(
                1102,
                self.current().span,
                "Enum instance methods are outside P22",
            );
            let mut braces = 0usize;
            while self.kind() != TokenKind::Eof {
                if self.kind() == TokenKind::LeftBrace {
                    braces += 1;
                } else if self.kind() == TokenKind::RightBrace {
                    if braces == 0 {
                        break;
                    }
                    braces -= 1;
                    self.bump();
                    if braces == 0 {
                        break;
                    }
                    continue;
                }
                self.bump();
            }
        }
        self.close(TokenKind::RightBrace);
        if variants.len() == first_variant {
            self.report(1102, name, "empty enums are outside P14");
        }
        self.node(
            if name.start() == name.end() {
                NodeKind::Error
            } else {
                NodeKind::Enum {
                    name,
                    type_parameters,
                    angles,
                }
            },
            start,
            variants,
        )
    }

    fn match_statement(&mut self) -> AstNodeId {
        let keyword = self.bump().span;
        if !self.enter() {
            self.recover_statement();
            return self.node(NodeKind::Error, keyword.start(), vec![]);
        }
        let value = self.expression(0);
        self.open(TokenKind::LeftBrace);
        let mut children = vec![value];
        while !matches!(
            self.kind(),
            TokenKind::RightBrace | TokenKind::Eof | TokenKind::Keyword(Keyword::Func)
        ) {
            if self.at_end() {
                self.bump();
                continue;
            }
            let before = self.cursor;
            let start = self.current().span.start();
            let diagnostics_before = self.diagnostics.count();
            let pattern = self.pattern();
            let mut arm_children = vec![pattern];
            if self.kind() == TokenKind::Keyword(Keyword::If) {
                let keyword = self.bump().span;
                let condition = self.expression(0);
                arm_children.push(self.node(
                    NodeKind::MatchGuard { keyword },
                    keyword.start(),
                    vec![condition],
                ));
            }
            if self.kind() != TokenKind::Symbol(Symbol::FatArrow) {
                self.report(
                    if self.at_end() || self.kind() == TokenKind::Keyword(Keyword::If) {
                        1101
                    } else {
                        1102
                    },
                    self.current().span,
                    "expected match arm =>; this pattern extension is unsupported",
                );
                while !matches!(
                    self.kind(),
                    TokenKind::Symbol(Symbol::FatArrow) | TokenKind::RightBrace | TokenKind::Eof
                ) && !self.at_end()
                {
                    self.bump();
                }
            }
            self.expect(TokenKind::Symbol(Symbol::FatArrow));
            let body = self.block();
            arm_children.push(body);
            children.push(self.node(
                if self.diagnostics.count() == diagnostics_before {
                    NodeKind::Arm
                } else {
                    NodeKind::Error
                },
                start,
                arm_children,
            ));
            if !self.eat(TokenKind::Comma) && !self.at_end() && self.kind() != TokenKind::RightBrace
            {
                self.report(1101, self.current().span, "expected arm END or comma");
                self.recover_statement();
            }
            if before == self.cursor {
                self.bump();
            }
        }
        let closed = self.kind() == TokenKind::RightBrace;
        self.close(TokenKind::RightBrace);
        self.depth -= 1;
        self.node(
            if closed {
                NodeKind::Match { keyword }
            } else {
                NodeKind::Error
            },
            keyword.start(),
            children,
        )
    }

    fn pattern(&mut self) -> AstNodeId {
        let start = self.current().span.start();
        let compound = self.kind() == TokenKind::LeftParen
            || self.kind() == TokenKind::Identifier
                && self.tokens.get(self.cursor + 1).is_some_and(|t| {
                    matches!(
                        t.kind,
                        TokenKind::Symbol(Symbol::ColonColon) | TokenKind::LeftParen
                    )
                });
        if compound && self.pattern_depth == self.options.max_nesting {
            self.report(
                8901,
                self.current().span,
                "P24 pattern nesting limit exceeded",
            );
            if let Some(diagnostic) = self.diagnostics.last_detail_mut() {
                diagnostic.notes.push(format!(
                    "configured nesting limit: {}",
                    self.options.max_nesting
                ));
            }
            while !matches!(
                self.kind(),
                TokenKind::RightParen
                    | TokenKind::RightBrace
                    | TokenKind::Eof
                    | TokenKind::Symbol(Symbol::FatArrow)
            ) {
                self.bump();
            }
            return self.node(NodeKind::Error, start, vec![]);
        }
        if compound {
            self.pattern_depth += 1;
        }
        let result = self.pattern_inner();
        if compound {
            self.pattern_depth -= 1;
        }
        result
    }

    fn pattern_rest(&mut self, subject: &str) -> AstNodeId {
        let first = self.bump().span;
        if self.kind() != TokenKind::Dot || first.end() != self.current().span.start() {
            self.report(
                1102,
                first,
                &format!("{subject} rest requires adjacent dots"),
            );
            return self.node(NodeKind::Error, first.start(), vec![]);
        }
        self.bump();
        self.node(NodeKind::PatternRest, first.start(), vec![])
    }

    fn pattern_inner(&mut self) -> AstNodeId {
        let token = self.current();
        let start = token.span.start();
        if matches!(
            token.kind,
            TokenKind::Integer | TokenKind::Float | TokenKind::Symbol(Symbol::Minus)
        ) {
            let first = self.numeric_pattern();
            if self.kind() != TokenKind::Keyword(Keyword::Through) {
                return first;
            }
            let through = self.bump().span;
            let last = self.numeric_pattern();
            let integer = |id| {
                matches!(
                    self.arena.get(id).expect("numeric pattern").kind,
                    NodeKind::PatternInteger { .. }
                )
            };
            let kind = if integer(first) && integer(last) {
                NodeKind::PatternIntegerRange { through }
            } else {
                self.report(1102, through, "range pattern requires two integer literals");
                NodeKind::Error
            };
            return self.node(kind, start, vec![first, last]);
        }
        if token.kind == TokenKind::Character {
            self.bump();
            return self.node(NodeKind::PatternCharacter, start, vec![]);
        }
        if token.kind == TokenKind::Keyword(Keyword::None) {
            self.bump();
            return self.node(NodeKind::PatternNone, start, vec![]);
        }
        if let TokenKind::Keyword(Keyword::True | Keyword::False) = token.kind {
            self.bump();
            return self.node(
                NodeKind::PatternBoolean(token.kind == TokenKind::Keyword(Keyword::True)),
                start,
                vec![],
            );
        }
        if token.kind == TokenKind::LeftParen {
            self.open(TokenKind::LeftParen);
            if self.kind() == TokenKind::RightParen {
                self.close(TokenKind::RightParen);
                return self.node(NodeKind::PatternUnit, start, vec![]);
            }
            let mut has_rest = self.kind() == TokenKind::Dot;
            let first = if has_rest {
                self.pattern_rest("tuple")
            } else {
                self.pattern()
            };
            if !self.eat(TokenKind::Comma) {
                let closed = self.kind() == TokenKind::RightParen;
                self.close(TokenKind::RightParen);
                let id = self.node(
                    if !closed {
                        NodeKind::Error
                    } else if has_rest {
                        NodeKind::PatternTuple
                    } else {
                        NodeKind::PatternGroup
                    },
                    start,
                    vec![first],
                );
                if !closed && !has_rest {
                    self.report(
                        1102,
                        self.arena.get(id).expect("pattern").span,
                        "expected a comma or closing parenthesis in pattern",
                    );
                }
                return id;
            }
            let mut children = vec![first];
            while !matches!(
                self.kind(),
                TokenKind::RightParen
                    | TokenKind::RightBrace
                    | TokenKind::Eof
                    | TokenKind::Symbol(Symbol::FatArrow)
            ) {
                let before = self.cursor;
                if self.kind() == TokenKind::Dot {
                    if has_rest {
                        self.report(
                            1102,
                            self.current().span,
                            "tuple pattern permits only one rest",
                        );
                    }
                    has_rest = true;
                    children.push(self.pattern_rest("tuple"));
                } else {
                    if self.kind() == TokenKind::Identifier
                        && self
                            .tokens
                            .get(self.cursor + 1)
                            .is_some_and(|t| t.kind == TokenKind::Colon)
                    {
                        self.report(
                            1102,
                            self.current().span,
                            "named tuple patterns are unsupported",
                        );
                    }
                    children.push(self.pattern());
                }
                if !self.eat(TokenKind::Comma) || before == self.cursor {
                    break;
                }
            }
            let closed = self.kind() == TokenKind::RightParen;
            self.close(TokenKind::RightParen);
            return self.node(
                if closed {
                    NodeKind::PatternTuple
                } else {
                    NodeKind::Error
                },
                start,
                children,
            );
        }
        if token.kind == TokenKind::Identifier {
            self.bump();
            if self.text.get(token.span.start()..token.span.end()) == Some("_") {
                return self.node(NodeKind::Wildcard, start, vec![]);
            }
            if self.kind() == TokenKind::LeftParen {
                self.open(TokenKind::LeftParen);
                let mut children = vec![];
                let mut has_rest = false;
                while !matches!(
                    self.kind(),
                    TokenKind::RightParen
                        | TokenKind::RightBrace
                        | TokenKind::Eof
                        | TokenKind::Symbol(Symbol::FatArrow)
                ) {
                    let before = self.cursor;
                    if self.kind() == TokenKind::Dot {
                        if has_rest {
                            self.report(
                                1102,
                                self.current().span,
                                "struct pattern permits only one rest",
                            );
                        }
                        has_rest = true;
                        children.push(self.pattern_rest("struct"));
                        if !matches!(self.kind(), TokenKind::Comma | TokenKind::RightParen) {
                            self.report(
                                1102,
                                self.current().span,
                                "struct rest does not bind a value",
                            );
                        }
                    } else if self.kind() == TokenKind::Identifier
                        && self
                            .tokens
                            .get(self.cursor + 1)
                            .is_some_and(|t| t.kind == TokenKind::Colon)
                    {
                        let name = self.bump().span;
                        // A trailing label binds at the label's identifier span.
                        let shorthand = self.text.get(name.start()..name.end()) != Some("_")
                            && self.tokens.get(self.cursor + 1).is_some_and(|token| {
                                matches!(token.kind, TokenKind::Comma | TokenKind::RightParen)
                            });
                        let binder = shorthand
                            .then(|| self.node(NodeKind::Binder { name }, name.start(), vec![]));
                        let colon = self.bump().span;
                        let pattern = binder.unwrap_or_else(|| self.pattern());
                        children.push(self.node(
                            NodeKind::PatternField { name, colon },
                            name.start(),
                            vec![pattern],
                        ));
                    } else {
                        children.push(self.pattern());
                    }
                    if !self.eat(TokenKind::Comma) || before == self.cursor {
                        break;
                    }
                }
                let closed = self.kind() == TokenKind::RightParen;
                self.close(TokenKind::RightParen);
                return self.node(
                    if closed {
                        NodeKind::PatternStruct { name: token.span }
                    } else {
                        NodeKind::Error
                    },
                    start,
                    children,
                );
            }
            if self.kind() != TokenKind::Symbol(Symbol::ColonColon) {
                return self.node(NodeKind::Binder { name: token.span }, start, vec![]);
            }
            self.bump();
            let name = self.expect(TokenKind::Identifier).span;
            if name.start() == name.end() {
                return self.node(NodeKind::Error, start, vec![]);
            }
            let arguments = self.kind() == TokenKind::LeftParen;
            let mut children = vec![];
            let mut closed = true;
            if arguments {
                self.open(TokenKind::LeftParen);
                let mut has_rest = false;
                while !matches!(
                    self.kind(),
                    TokenKind::RightParen
                        | TokenKind::RightBrace
                        | TokenKind::Eof
                        | TokenKind::Symbol(Symbol::FatArrow)
                ) {
                    if self.kind() == TokenKind::Dot {
                        if has_rest {
                            self.report(
                                1102,
                                self.current().span,
                                "payload pattern permits only one rest",
                            );
                        }
                        has_rest = true;
                        children.push(self.pattern_rest("payload"));
                    } else {
                        if self.kind() == TokenKind::Identifier
                            && self
                                .tokens
                                .get(self.cursor + 1)
                                .is_some_and(|t| t.kind == TokenKind::Colon)
                        {
                            self.report(
                                1102,
                                self.current().span,
                                "named payload patterns are unsupported",
                            );
                        }
                        let before = self.cursor;
                        children.push(self.pattern());
                        if before == self.cursor {
                            break;
                        }
                    }
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                closed = self.kind() == TokenKind::RightParen;
                self.close(TokenKind::RightParen);
            }
            return self.node(
                if closed {
                    NodeKind::PatternVariant {
                        owner: token.span,
                        name,
                        arguments,
                    }
                } else {
                    NodeKind::Error
                },
                start,
                children,
            );
        }
        self.report(1102, token.span, "pattern form is outside P24");
        if !matches!(
            self.kind(),
            TokenKind::RightParen
                | TokenKind::Comma
                | TokenKind::RightBrace
                | TokenKind::Eof
                | TokenKind::Symbol(Symbol::FatArrow)
        ) {
            self.bump();
        }
        self.node(NodeKind::Error, start, vec![])
    }

    fn numeric_pattern(&mut self) -> AstNodeId {
        let start = self.current().span.start();
        let minus = if self.kind() == TokenKind::Symbol(Symbol::Minus) {
            Some(self.bump().span)
        } else {
            None
        };
        let floating = self.kind() == TokenKind::Float;
        if !matches!(self.kind(), TokenKind::Integer | TokenKind::Float) {
            self.report(
                1102,
                self.current().span,
                "numeric pattern requires INT or FLOAT",
            );
            return self.node(NodeKind::Error, start, vec![]);
        }
        let digits = self.bump().span;
        self.node(
            if floating {
                NodeKind::PatternFloat { digits, minus }
            } else {
                NodeKind::PatternInteger { digits, minus }
            },
            start,
            vec![],
        )
    }

    fn structure(&mut self) -> AstNodeId {
        let class = self.kind() == TokenKind::Keyword(Keyword::Class);
        let start = self.bump().span.start();
        let name = self.expect(TokenKind::Identifier).span;
        let mut fields = Vec::new();
        let angles = self.type_parameters(&mut fields);
        let type_parameters = fields.len();
        fields.extend(self.implements_clause());
        if self.kind() == TokenKind::Keyword(Keyword::Where) {
            let condition = self.where_clause();
            if type_parameters == 0 || fields.len() == type_parameters {
                self.report(
                    1102,
                    name,
                    "a struct where clause requires generic parameters and implements",
                );
            } else {
                fields.push(condition);
            }
        }
        self.open(TokenKind::LeftBrace);
        while !matches!(self.kind(), TokenKind::RightBrace | TokenKind::Eof) {
            if matches!(
                self.kind(),
                TokenKind::Keyword(
                    Keyword::Struct | Keyword::Class | Keyword::Use | Keyword::Const
                )
            ) {
                self.report(
                    1102,
                    self.current().span,
                    "unsupported struct member or missing closing brace",
                );
                break;
            }
            if self.at_end() {
                self.bump();
                continue;
            }
            let field_start = self.current().span.start();
            let visibility_keyword = matches!(
                self.kind(),
                TokenKind::Keyword(Keyword::Public | Keyword::Private | Keyword::Internal)
            )
            .then_some(self.current().span);
            let visibility = match self.kind() {
                TokenKind::Keyword(Keyword::Public) => {
                    self.bump();
                    Visibility::Public
                }
                TokenKind::Keyword(Keyword::Private) => {
                    self.bump();
                    Visibility::Private
                }
                TokenKind::Keyword(Keyword::Internal) => {
                    self.bump();
                    Visibility::Internal
                }
                _ => Visibility::Internal,
            };
            if self.kind() == TokenKind::Keyword(Keyword::Drop) {
                let keyword = self.bump().span;
                if let Some(span) = visibility_keyword {
                    self.report(1102, span, "drop blocks cannot have a visibility modifier");
                }
                let body = self.block();
                fields.push(self.node(
                    NodeKind::Destructor { keyword },
                    keyword.start(),
                    vec![body],
                ));
                if self.at_end() {
                    self.bump();
                }
                continue;
            }
            if self.kind() == TokenKind::Keyword(Keyword::Init) {
                fields.push(self.function_inner(
                    Some((field_start, visibility, visibility_keyword)),
                    false,
                    None,
                ));
                continue;
            }
            if self.at_function() {
                let offset = usize::from(self.kind() == TokenKind::Keyword(Keyword::Pure));
                let receiver = self.tokens.get(self.cursor + 3 + offset).copied();
                if self.diagnostics.last_matches(
                    self.current().span,
                    "field initializers and unsupported members are outside P12",
                ) && !receiver.is_some_and(|t| {
                    t.kind == TokenKind::Identifier
                        && self.text.get(t.span.start()..t.span.end()) == Some("self")
                }) {
                    break;
                }
                fields.push(self.function_inner(
                    Some((field_start, visibility, visibility_keyword)),
                    false,
                    None,
                ));
                continue;
            }
            if !matches!(self.kind(), TokenKind::Keyword(Keyword::Let | Keyword::Var)) {
                self.report(
                    1102,
                    self.current().span,
                    "P12 struct members must be typed let/var fields",
                );
                let before = self.cursor;
                self.recover_statement();
                if before == self.cursor {
                    self.bump();
                }
                fields.push(self.node(NodeKind::Error, field_start, vec![]));
                continue;
            }
            let mutable = self.bump().kind == TokenKind::Keyword(Keyword::Var);
            let name = self.expect(TokenKind::Identifier).span;
            self.expect(TokenKind::Colon);
            let ty = self.type_node();
            fields.push(self.node(
                NodeKind::Field {
                    name,
                    mutable,
                    visibility,
                },
                field_start,
                vec![ty],
            ));
            if self.at_end() {
                self.bump();
            } else if !matches!(self.kind(), TokenKind::RightBrace | TokenKind::Eof) {
                self.report(
                    1102,
                    self.current().span,
                    "field initializers and unsupported members are outside P12",
                );
                self.recover_statement();
            }
        }
        self.close(TokenKind::RightBrace);
        self.node(
            NodeKind::Struct {
                class,
                name,
                type_parameters,
                angles,
            },
            start,
            fields,
        )
    }
    fn fill_none_at(&self, at: usize) -> bool {
        let Some(tokens) = self.tokens.get(at..at + 3) else {
            return false;
        };
        tokens[0].kind == TokenKind::Symbol(Symbol::Question)
            && tokens[1].kind == tokens[0].kind
            && tokens[2].kind == TokenKind::Symbol(Symbol::Equal)
            && tokens
                .windows(2)
                .all(|w| w[0].span.end() == w[1].span.start())
    }
    fn compound_at(&self, at: usize) -> Option<Symbol> {
        let first = self.tokens.get(at)?;
        let second = self.tokens.get(at + 1)?;
        if first.span.end() != second.span.start() {
            return None;
        }
        use Symbol::*;
        match (first.kind, second.kind) {
            (
                TokenKind::Symbol(
                    op @ (Plus | Minus | Star | Slash | Percent | BitAnd | BitOr | BitXor),
                ),
                TokenKind::Symbol(Equal),
            ) => Some(op),
            (TokenKind::Symbol(Star), TokenKind::Symbol(Star))
                if self.tokens.get(at + 2).is_some_and(|t| {
                    t.kind == TokenKind::Symbol(Equal) && t.span.start() == second.span.end()
                }) =>
            {
                Some(Power)
            }
            (TokenKind::Symbol(Less), TokenKind::Symbol(LessEqual)) => Some(ShiftLeft),
            (TokenKind::Symbol(Greater), TokenKind::Symbol(GreaterEqual)) => Some(ShiftRight),
            _ => None,
        }
    }
    fn assignment_ahead(&self) -> bool {
        let mut at = self.cursor;
        if self.tokens[at].kind != TokenKind::Identifier {
            return false;
        }
        at += 1;
        while let Some(token) = self.tokens.get(at) {
            match token.kind {
                TokenKind::Dot => match self.tokens.get(at + 1).map(|token| token.kind) {
                    Some(TokenKind::Identifier | TokenKind::Integer | TokenKind::Float) => at += 2,
                    _ => return false,
                },
                TokenKind::LeftBracket => {
                    at += 1;
                    let mut depth = 1;
                    while depth != 0 {
                        match self.tokens.get(at).map(|token| token.kind) {
                            Some(TokenKind::LeftBracket) => depth += 1,
                            Some(TokenKind::RightBracket) => depth -= 1,
                            None
                            | Some(
                                TokenKind::Eof
                                | TokenKind::RightBrace
                                | TokenKind::Keyword(Keyword::Func),
                            ) => return false,
                            _ => {}
                        }
                        at += 1;
                    }
                }
                TokenKind::Symbol(Symbol::Equal) => return true,
                _ if self.extended && (self.fill_none_at(at) || self.compound_at(at).is_some()) => {
                    return true
                }
                _ => return false,
            }
        }
        false
    }
    fn projection(&mut self, receiver: AstNodeId) -> AstNodeId {
        let start = self.arena.get(receiver).expect("receiver").span.start();
        self.bump();
        if matches!(self.kind(), TokenKind::Integer | TokenKind::Float) {
            let token = self.bump();
            let spelling = &self.text[token.span.start()..token.span.end()];
            let parts = spelling.split('.').collect::<Vec<_>>();
            if parts.len() <= 2 && parts.iter().all(|part| canonical_index(part)) {
                let mut value = receiver;
                let mut offset = token.span.start();
                for part in parts {
                    let index = self.span(offset, offset + part.len());
                    value = self
                        .arena
                        .insert(
                            NodeKind::TupleProjection { index },
                            self.span(start, index.end()),
                            vec![value],
                        )
                        .expect("projection subspans");
                    offset = index.end() + 1;
                }
                return value;
            }
            self.report(
                1102,
                token.span,
                "tuple selector must be canonical decimal digits",
            );
            return self.node(NodeKind::Error, start, vec![receiver]);
        }
        if self.kind() == TokenKind::Symbol(Symbol::Minus) {
            let span = self.bump().span;
            self.report(1102, span, "tuple selector cannot be negative");
            if self.kind() == TokenKind::Integer {
                self.bump();
            }
            return self.node(NodeKind::Error, start, vec![receiver]);
        }
        // The ownership prefix is a method name only after a dot.
        let name = if self.kind() == TokenKind::Keyword(Keyword::Take) {
            self.bump().span
        } else {
            self.expect(TokenKind::Identifier).span
        };
        self.node(NodeKind::Projection { name }, start, vec![receiver])
    }
    fn current(&self) -> Token {
        self.pending_assignment.unwrap_or(self.tokens[self.cursor])
    }
    fn kind(&self) -> TokenKind {
        self.current().kind
    }
    fn at_end(&self) -> bool {
        matches!(self.kind(), TokenKind::End(_))
    }
    fn bump(&mut self) -> Token {
        let token = self.current();
        if self.pending_assignment.take().is_some() {
            self.last_end = token.span.end();
            return token;
        }
        if token.kind != TokenKind::Eof {
            self.cursor += 1;
            self.last_end = token.span.end();
        }
        token
    }
    fn eat(&mut self, kind: TokenKind) -> bool {
        if self.kind() == kind {
            self.bump();
            true
        } else {
            false
        }
    }
    fn span(&self, start: usize, end: usize) -> Span {
        Span::new(self.file, start, end).expect("parser constructs ordered source ranges")
    }
    fn point(&self) -> Span {
        let start = self.current().span.start();
        self.span(start, start)
    }
    fn node(&mut self, kind: NodeKind, mut start: usize, children: Vec<AstNodeId>) -> AstNodeId {
        let mut end = self.last_end.max(start);
        for &id in &children {
            let child = self
                .arena
                .get(id)
                .expect("parser only connects existing arena nodes");
            start = start.min(child.span.start());
            end = end.max(child.span.end());
        }
        self.arena
            .insert(kind, self.span(start, end), children)
            .expect("parent span is constructed to contain every child")
    }
    fn report(&mut self, code: u16, span: Span, message: &str) {
        self.diagnostics.report(code, span, message);
    }
    fn expect(&mut self, kind: TokenKind) -> Token {
        if self.kind() == kind {
            return self.bump();
        }
        let span = self.point();
        if self.kind() != TokenKind::Error {
            self.report(1101, span, &format!("expected {kind:?}"));
            if let (Some(diagnostic), Some(open)) =
                (self.diagnostics.last_detail_mut(), self.delimiters.last())
            {
                diagnostic.secondary.push(Label {
                    span: open.span,
                    message: "delimiter opened here".into(),
                });
            }
        }
        self.synthetic.push(SyntheticToken { kind, span });
        Token { kind, span }
    }
    fn open(&mut self, kind: TokenKind) -> Token {
        let token = self.expect(kind);
        self.delimiters.push(token);
        token
    }
    fn close(&mut self, kind: TokenKind) {
        self.expect(kind);
        self.delimiters.pop();
    }
    fn enter(&mut self) -> bool {
        if self.depth == self.options.max_nesting {
            self.report(
                if self.loop_depth > 0 { 8901 } else { 1102 },
                self.current().span,
                "parser nesting limit exceeded (P01 max_nesting)",
            );
            if let Some(diagnostic) = self.diagnostics.last_detail_mut() {
                diagnostic.notes.push(format!(
                    "configured nesting limit: {}",
                    self.options.max_nesting
                ));
            }
            false
        } else {
            self.depth += 1;
            true
        }
    }
    fn recover_item(&mut self) {
        // Always consume the trigger before searching for the next declaration.
        self.bump();
        self.recover_item_tail();
    }
    fn recover_item_tail(&mut self) {
        while !matches!(
            self.kind(),
            TokenKind::Eof
                | TokenKind::Keyword(
                    Keyword::Func
                        | Keyword::Struct
                        | Keyword::Class
                        | Keyword::Enum
                        | Keyword::Type
                        | Keyword::Const
                        | Keyword::Use
                        | Keyword::Public
                        | Keyword::Internal
                        | Keyword::Private
                )
        ) {
            self.bump();
        }
    }
    fn statement_boundary(&self) -> bool {
        self.at_end()
            || matches!(
                self.kind(),
                TokenKind::RightBrace
                    | TokenKind::Eof
                    | TokenKind::Keyword(
                        Keyword::Func
                            | Keyword::Let
                            | Keyword::Var
                            | Keyword::Const
                            | Keyword::Return
                            | Keyword::If
                            | Keyword::While
                            | Keyword::Break
                            | Keyword::Continue
                            | Keyword::Else
                    )
            )
    }
    fn recover_statement(&mut self) {
        // Nested unsupported constructs are skipped as a unit. Their `}` must
        // not accidentally close the enclosing function.
        let mut braces = 0usize;
        while self.kind() != TokenKind::Eof {
            if braces == 0 && self.statement_boundary() {
                break;
            }
            match self.kind() {
                TokenKind::LeftBrace => braces += 1,
                TokenKind::RightBrace if braces > 0 => braces -= 1,
                _ => {}
            }
            self.bump();
        }
    }

    fn at_no_panic(&self) -> bool {
        let span = self.current().span;
        self.extended
            && self.kind() == TokenKind::Identifier
            && self.text.get(span.start()..span.end()) == Some("noPanic")
    }

    fn at_function(&self) -> bool {
        matches!(
            self.kind(),
            TokenKind::Keyword(Keyword::Func | Keyword::Pure)
        )
    }

    fn contextual(&mut self, expected: &str) {
        let word = self.expect(TokenKind::Identifier).span;
        if self.text.get(word.start()..word.end()) != Some(expected) {
            self.report(
                1102,
                word,
                match expected {
                    "c" => "foreign declarations require the c adapter",
                    "library" => "expected a library declaration",
                    _ => "expected @symbol on a C function",
                },
            );
        }
    }

    fn foreign(&mut self) -> AstNodeId {
        let start = self.bump().span.start();
        let before = self.diagnostics.count();
        self.contextual("c");
        let name = self.expect(TokenKind::Identifier).span;
        self.open(TokenKind::LeftBrace);
        while self.at_end() {
            self.bump();
        }
        self.contextual("library");
        let library = self.expect(TokenKind::String).span;
        if !self.at_end() && self.kind() != TokenKind::RightBrace {
            self.report(
                1101,
                self.current().span,
                "expected library declaration END",
            );
        }
        let mut functions = vec![];
        while !matches!(self.kind(), TokenKind::RightBrace | TokenKind::Eof) {
            if self.at_end() {
                self.bump();
                continue;
            }
            let member_start = self.current().span.start();
            let symbol = if self.eat(TokenKind::Symbol(Symbol::At)) {
                self.contextual("symbol");
                self.open(TokenKind::LeftParen);
                let symbol = self.expect(TokenKind::String).span;
                self.close(TokenKind::RightParen);
                while self.at_end() {
                    self.bump();
                }
                Some(symbol)
            } else {
                None
            };
            if self.kind() != TokenKind::Keyword(Keyword::Func) {
                self.report(
                    1102,
                    self.current().span,
                    "expected a foreign function signature",
                );
                break;
            }
            functions.push(self.function_inner(None, true, Some((member_start, symbol))));
        }
        self.close(TokenKind::RightBrace);
        if functions.is_empty() {
            self.report(1102, name, "a foreign block requires at least one function");
        }
        let kind = if self.diagnostics.count() == before {
            NodeKind::Foreign { name, library }
        } else {
            NodeKind::Error
        };
        self.node(kind, start, functions)
    }

    fn function(&mut self) -> AstNodeId {
        self.function_inner(None, false, None)
    }

    fn interface(&mut self) -> AstNodeId {
        let start = self.bump().span.start();
        let name = self.expect(TokenKind::Identifier).span;
        let mut children = vec![];
        let angles = self.type_parameters(&mut children);
        let type_parameters = children.len();
        self.open(TokenKind::LeftBrace);
        while !matches!(self.kind(), TokenKind::RightBrace | TokenKind::Eof) {
            if self.at_end() {
                self.bump();
            } else if self.at_function() {
                let start = self.current().span.start();
                children.push(self.function_inner(
                    Some((start, Visibility::Internal, None)),
                    true,
                    None,
                ));
            } else {
                self.report(
                    1102,
                    self.current().span,
                    "expected an interface method signature",
                );
                break;
            }
        }
        self.close(TokenKind::RightBrace);
        self.node(
            NodeKind::Interface {
                name,
                type_parameters,
                angles,
            },
            start,
            children,
        )
    }

    fn interface_names(&mut self, separator: TokenKind) -> Vec<AstNodeId> {
        let mut names = vec![];
        loop {
            let name = self.expect(TokenKind::Identifier).span;
            let mut args = vec![];
            let angles = if self.kind() == TokenKind::Symbol(Symbol::Less) {
                let left = self.bump().span;
                let (right, _) = self.type_arguments(&mut args, false);
                Some((left, right))
            } else {
                None
            };
            names.push(self.node(NodeKind::InterfaceName { name, angles }, name.start(), args));
            if !self.eat(separator) {
                break;
            }
        }
        names
    }

    fn implements_clause(&mut self) -> Option<AstNodeId> {
        if self.kind() != TokenKind::Keyword(Keyword::Implements) {
            return None;
        }
        let keyword = self.bump().span;
        let interfaces = self.interface_names(TokenKind::Comma);
        Some(self.node(
            NodeKind::Implements { keyword },
            keyword.start(),
            interfaces,
        ))
    }

    fn where_clause(&mut self) -> AstNodeId {
        let keyword = self.bump().span;
        let mut constraints = vec![];
        loop {
            let parameter = self.expect(TokenKind::Identifier).span;
            let implements = self.expect(TokenKind::Keyword(Keyword::Implements)).span;
            let names = self.interface_names(TokenKind::Symbol(Symbol::Plus));
            constraints.push(self.node(
                NodeKind::Constraint {
                    parameter,
                    implements,
                },
                parameter.start(),
                names,
            ));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.node(NodeKind::Where { keyword }, keyword.start(), constraints)
    }

    fn type_parameters(
        &mut self,
        children: &mut Vec<AstNodeId>,
    ) -> Option<(nova_source::Span, nova_source::Span)> {
        if self.kind() != TokenKind::Symbol(Symbol::Less) {
            return None;
        }
        let left = self.bump().span;
        loop {
            let name = self.expect(TokenKind::Identifier).span;
            children.push(self.node(NodeKind::TypeParameter { name }, name.start(), vec![]));
            if !self.eat(TokenKind::Comma)
                || matches!(
                    self.kind(),
                    TokenKind::Symbol(Symbol::Greater | Symbol::GreaterEqual)
                )
            {
                break;
            }
        }
        let right = self.close_type_arguments();
        Some((left, right))
    }

    fn function_inner(
        &mut self,
        method: Option<(usize, Visibility, Option<nova_source::Span>)>,
        requirement: bool,
        foreign: Option<(usize, Option<nova_source::Span>)>,
    ) -> AstNodeId {
        let start = foreign.map_or_else(
            || method.map_or(self.current().span.start(), |m| m.0),
            |f| f.0,
        );
        let initializer = self.kind() == TokenKind::Keyword(Keyword::Init);
        let pure = (self.kind() == TokenKind::Keyword(Keyword::Pure)).then(|| self.bump().span);
        let no_panic =
            (method.is_none() && foreign.is_none() && !requirement && self.at_no_panic())
                .then(|| self.bump().span);
        let keyword = if initializer {
            self.bump().span
        } else {
            self.expect(TokenKind::Keyword(Keyword::Func)).span
        };
        let name = if initializer {
            keyword
        } else {
            self.expect(TokenKind::Identifier).span
        };
        let mut children = vec![];
        let generic_header = if method.is_none() && foreign.is_none() {
            self.type_parameters(&mut children)
                .map(|(left, right)| (left, right, children.len()))
        } else {
            None
        };
        if self.kind() == TokenKind::Symbol(Symbol::Less) {
            self.report(
                1102,
                self.current().span,
                "generic parameters are supported on free functions",
            );
            self.recover_item();
            return self.node(NodeKind::Error, start, vec![]);
        }
        if generic_header.is_some() {
            if let Some(span) = no_panic {
                self.report(1102, span, "noPanic requires a concrete function body");
            }
        }
        let left_paren = self.current().span;
        self.open(TokenKind::LeftParen);
        let mut receiver_comma = None;
        if method.is_some() && !initializer {
            let take = (self.kind() == TokenKind::Keyword(Keyword::Take)).then(|| self.bump().span);
            let change = (take.is_none() && self.kind() == TokenKind::Keyword(Keyword::Change))
                .then(|| self.bump().span);
            if self.kind() == TokenKind::Identifier
                && self
                    .text
                    .get(self.current().span.start()..self.current().span.end())
                    == Some("self")
            {
                let name = self.bump().span;
                children.push(self.node(
                    NodeKind::Receiver { name, take, change },
                    take.or(change).unwrap_or(name).start(),
                    vec![],
                ));
                if self.kind() == TokenKind::Comma {
                    receiver_comma = Some(self.bump().span);
                } else if self.kind() != TokenKind::RightParen {
                    self.report(
                        1102,
                        self.current().span,
                        "self receiver cannot have a type annotation or default",
                    );
                    self.skip_list_element();
                }
            } else {
                self.report(
                    1102,
                    self.current().span,
                    "method requires self as its first parameter",
                );
                self.skip_list_element();
                if self.kind() == TokenKind::Comma {
                    self.bump();
                }
            }
        }
        while !matches!(
            self.kind(),
            TokenKind::RightParen
                | TokenKind::LeftBrace
                | TokenKind::Eof
                | TokenKind::Keyword(Keyword::Func)
        ) && !self.at_end()
        {
            let before = self.cursor;
            let take = (self.kind() == TokenKind::Keyword(Keyword::Take)).then(|| self.bump().span);
            let change = (take.is_none() && self.kind() == TokenKind::Keyword(Keyword::Change))
                .then(|| self.bump().span);
            if self.kind() != TokenKind::Identifier {
                self.report(1102, self.current().span, "expected a typed parameter");
                self.skip_list_element();
            } else {
                let parameter_name = self.bump().span;
                self.expect(TokenKind::Colon);
                let ty = self.type_node();
                let mut parameter_children = vec![ty];
                if self.kind() == TokenKind::Symbol(Symbol::Equal) {
                    let equals = self.bump().span;
                    if requirement {
                        self.report(
                            1102,
                            equals,
                            if foreign.is_some() {
                                "foreign parameters cannot have defaults"
                            } else {
                                "interface parameters cannot have defaults"
                            },
                        );
                    }
                    let value = self.expression(0);
                    parameter_children.push(self.node(
                        NodeKind::DefaultValue { equals },
                        equals.start(),
                        vec![value],
                    ));
                }
                children.push(self.node(
                    NodeKind::Parameter {
                        name: parameter_name,
                        take,
                        change,
                    },
                    take.or(change).unwrap_or(parameter_name).start(),
                    parameter_children,
                ));
            }
            if self.eat(TokenKind::Comma) {
                if self.kind() == TokenKind::RightParen {
                    break;
                }
            } else if matches!(
                self.kind(),
                TokenKind::Identifier | TokenKind::Keyword(Keyword::Take | Keyword::Change)
            ) {
                self.expect(TokenKind::Comma);
            } else {
                break;
            }
            if self.cursor == before {
                self.bump();
            }
        }
        let right_paren = self.current().span;
        self.close(TokenKind::RightParen);
        let parameters = children.len() - generic_header.map_or(0, |(_, _, count)| count);
        let has_return_type = self.eat(TokenKind::Symbol(Symbol::Arrow));
        if has_return_type {
            children.push(self.type_node());
        }
        if requirement {
            if self.at_end() {
                self.bump();
            } else if self.kind() == TokenKind::LeftBrace {
                self.report(
                    1102,
                    self.current().span,
                    if foreign.is_some() {
                        "foreign functions cannot have a body"
                    } else {
                        "interface methods declare a signature without a body"
                    },
                );
                self.block();
            } else if self.kind() != TokenKind::RightBrace {
                self.report(
                    1101,
                    self.current().span,
                    if foreign.is_some() {
                        "expected foreign signature END"
                    } else {
                        "expected interface signature END"
                    },
                );
            }
            if let Some((_, symbol)) = foreign {
                return self.node(
                    NodeKind::ForeignFunction {
                        name,
                        symbol,
                        parameters,
                        has_return_type,
                    },
                    start,
                    children,
                );
            }
            return self.node(
                NodeKind::InterfaceMethod {
                    pure,
                    keyword,
                    name,
                    left_paren,
                    right_paren,
                    receiver_comma,
                    parameters,
                    has_return_type,
                },
                start,
                children,
            );
        }
        if self.kind() == TokenKind::Keyword(Keyword::Where) {
            if generic_header.is_none() {
                self.report(
                    1102,
                    self.current().span,
                    "where requires a generic function",
                );
            }
            children.push(self.where_clause());
        }
        let body = self.block();
        children.push(body);
        self.node(
            if let Some((_, visibility, visibility_keyword)) = method {
                if initializer {
                    NodeKind::Initializer {
                        keyword,
                        visibility,
                        visibility_keyword,
                        left_paren,
                        right_paren,
                        parameters,
                        has_return_type,
                    }
                } else {
                    NodeKind::Method {
                        pure,
                        keyword,
                        name,
                        visibility,
                        visibility_keyword,
                        left_paren,
                        right_paren,
                        receiver_comma,
                        parameters,
                        has_return_type,
                    }
                }
            } else if let Some((left_angle, right_angle, type_parameters)) = generic_header {
                NodeKind::GenericFunction {
                    pure,
                    name,
                    type_parameters,
                    parameters,
                    has_return_type,
                    left_angle,
                    right_angle,
                }
            } else {
                NodeKind::Function {
                    pure,
                    no_panic,
                    name,
                    parameters,
                    has_return_type,
                }
            },
            start,
            children,
        )
    }
    fn skip_list_element(&mut self) {
        let mut nested = 0usize;
        while !matches!(
            self.kind(),
            TokenKind::Eof | TokenKind::Keyword(Keyword::Func)
        ) {
            if nested == 0
                && (matches!(
                    self.kind(),
                    TokenKind::Comma
                        | TokenKind::RightParen
                        | TokenKind::RightBracket
                        | TokenKind::LeftBrace
                ) || self.at_end())
            {
                break;
            }
            match self.kind() {
                TokenKind::LeftParen | TokenKind::LeftBracket => nested += 1,
                TokenKind::RightParen | TokenKind::RightBracket if nested > 0 => nested -= 1,
                _ => {}
            }
            self.bump();
        }
    }
    fn type_arguments(
        &mut self,
        children: &mut Vec<AstNodeId>,
        fixed: bool,
    ) -> (nova_source::Span, Option<nova_source::Span>) {
        let mut length = None;
        loop {
            let before = self.cursor;
            children.push(self.type_node());
            if !self.eat(TokenKind::Comma)
                || self.cursor == before
                || matches!(
                    self.kind(),
                    TokenKind::Symbol(Symbol::Greater | Symbol::GreaterEqual)
                )
            {
                break;
            }
            if fixed && children.len() == 1 && self.kind() == TokenKind::Integer {
                let span = self.bump().span;
                if !self.text[span.start()..span.end()]
                    .bytes()
                    .all(|b| b.is_ascii_digit())
                {
                    self.report(1102, span, "FixedArray length must be a decimal integer");
                    self.eat(TokenKind::Comma);
                    return (self.close_type_arguments(), None);
                }
                length = Some(span);
                self.eat(TokenKind::Comma);
                break;
            }
        }
        (self.close_type_arguments(), length)
    }

    fn close_type_arguments(&mut self) -> nova_source::Span {
        // Split >= only in a closing type argument list, preserving both source spans.
        if self.kind() == TokenKind::Symbol(Symbol::GreaterEqual) {
            let original = self.bump().span;
            let close = self.span(original.start(), original.start() + 1);
            self.pending_assignment = Some(Token {
                kind: TokenKind::Symbol(Symbol::Equal),
                span: self.span(original.start() + 1, original.end()),
            });
            self.last_end = close.end();
            close
        } else {
            self.expect(TokenKind::Symbol(Symbol::Greater)).span
        }
    }

    fn type_node(&mut self) -> AstNodeId {
        self.type_node_with_comparison(false)
    }

    fn type_node_with_comparison(&mut self, comparison: bool) -> AstNodeId {
        let start = self.current().span.start();
        if !self.enter() {
            self.skip_list_element();
            return self.node(NodeKind::Error, start, vec![]);
        }
        let wrapper = match self.kind() {
            TokenKind::Symbol(Symbol::Star) => {
                let star = self.bump().span;
                let change =
                    (self.kind() == TokenKind::Keyword(Keyword::Change)).then(|| self.bump().span);
                Some(NodeKind::PointerType { star, change })
            }
            TokenKind::Keyword(Keyword::Shared | Keyword::Weak) => {
                let weak = self.kind() == TokenKind::Keyword(Keyword::Weak);
                Some(NodeKind::SharedType {
                    keyword: self.bump().span,
                    weak,
                })
            }
            _ => None,
        };
        let outer_start = start;
        let start = self.current().span.start();
        let mut value = match self.kind() {
            // A following named declaration is a recovery boundary for a missing type.
            TokenKind::Keyword(Keyword::Func)
                if self
                    .tokens
                    .get(self.cursor + 1)
                    .is_some_and(|token| token.kind == TokenKind::LeftParen) =>
            {
                let before_errors = self.diagnostics.count();
                self.bump();
                self.open(TokenKind::LeftParen);
                let mut children = Vec::new();
                while !matches!(
                    self.kind(),
                    TokenKind::RightParen
                        | TokenKind::Eof
                        | TokenKind::LeftBrace
                        | TokenKind::RightBrace
                        | TokenKind::Symbol(Symbol::Arrow)
                ) && !self.at_end()
                {
                    let before = self.cursor;
                    let parameter = self.current().span.start();
                    let take = (self.kind() == TokenKind::Keyword(Keyword::Take))
                        .then(|| self.bump().span);
                    let change = (take.is_none()
                        && self.kind() == TokenKind::Keyword(Keyword::Change))
                    .then(|| self.bump().span);
                    let ty = self.type_node();
                    children.push(self.node(
                        NodeKind::FunctionParameterType { take, change },
                        parameter,
                        vec![ty],
                    ));
                    if self.cursor == before || !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                self.close(TokenKind::RightParen);
                self.expect(TokenKind::Symbol(Symbol::Arrow));
                children.push(self.type_node_with_comparison(comparison));
                let kind = if self.diagnostics.count() == before_errors {
                    NodeKind::FunctionType
                } else {
                    NodeKind::Error
                };
                self.node(kind, start, children)
            }
            TokenKind::Identifier => {
                let name = self.bump().span;
                if !comparison && self.eat(TokenKind::Symbol(Symbol::Less)) {
                    let mut children = vec![];
                    let (close, length) = self.type_arguments(
                        &mut children,
                        self.extended
                            && self.text.get(name.start()..name.end()) == Some("FixedArray"),
                    );
                    self.node(
                        if close.start() == close.end() {
                            NodeKind::Error
                        } else if let Some(length) = length {
                            NodeKind::FixedArrayType { name, length }
                        } else {
                            NodeKind::GenericType { name }
                        },
                        start,
                        children,
                    )
                } else if self.kind() == TokenKind::Symbol(Symbol::ColonColon) {
                    self.report(
                        1102,
                        self.current().span,
                        "qualified type syntax is unsupported",
                    );
                    self.skip_list_element();
                    self.node(NodeKind::Error, start, vec![])
                } else {
                    self.node(NodeKind::NamedType, start, vec![])
                }
            }
            TokenKind::LeftParen => {
                self.open(TokenKind::LeftParen);
                if self.kind() == TokenKind::RightParen {
                    self.close(TokenKind::RightParen);
                    self.node(NodeKind::UnitType, start, vec![])
                } else {
                    let mut children = vec![self.type_node()];
                    self.expect(TokenKind::Comma);
                    while !matches!(
                        self.kind(),
                        TokenKind::RightParen | TokenKind::Eof | TokenKind::RightBrace
                    ) {
                        let before = self.cursor;
                        children.push(self.type_node());
                        if !self.eat(TokenKind::Comma) || before == self.cursor {
                            break;
                        }
                    }
                    self.close(TokenKind::RightParen);
                    self.node(NodeKind::TupleType, start, children)
                }
            }
            _ => {
                self.expect(TokenKind::Identifier);
                self.node(NodeKind::Error, start, vec![])
            }
        };
        if let Some(kind) = wrapper {
            value = self.node(kind, outer_start, vec![value]);
        }
        while self.eat(TokenKind::Symbol(Symbol::Question)) {
            value = self.node(NodeKind::NullableType, outer_start, vec![value]);
        }
        self.depth -= 1;
        value
    }

    fn block(&mut self) -> AstNodeId {
        self.block_with_binding(None)
    }
    fn block_with_binding(&mut self, binding: Option<(usize, AstNodeId)>) -> AstNodeId {
        let start = binding.map_or_else(|| self.current().span.start(), |(at, _)| at);
        if !self.enter() {
            self.recover_statement();
            return self.node(NodeKind::Error, start, vec![]);
        }
        self.open(TokenKind::LeftBrace);
        let mut statements = vec![];
        if let Some((_, id)) = binding {
            statements.push(id)
        }
        while !matches!(
            self.kind(),
            TokenKind::RightBrace
                | TokenKind::Eof
                | TokenKind::Keyword(Keyword::Func | Keyword::Else)
        ) {
            if self.at_end() {
                self.bump();
                continue;
            }
            let before = self.cursor;
            statements.push(self.statement());
            if before == self.cursor {
                self.bump();
            }
        }
        self.close(TokenKind::RightBrace);
        self.depth -= 1;
        self.node(NodeKind::Block, start, statements)
    }
    fn global_constant(&mut self) -> AstNodeId {
        self.statement()
    }
    fn destructuring_binding(&mut self) -> AstNodeId {
        let keyword = self.bump();
        let before = self.diagnostics.count();
        let pattern = self.pattern();
        let mut children = vec![pattern];
        let colon = if self.kind() == TokenKind::Colon {
            Some(self.bump().span)
        } else {
            None
        };
        if colon.is_some() {
            children.push(self.type_node());
        }
        if matches!(self.kind(), TokenKind::Keyword(Keyword::If | Keyword::Else)) {
            self.report(1102, self.current().span, "binding guards are unsupported");
            while !matches!(
                self.kind(),
                TokenKind::Symbol(Symbol::Equal) | TokenKind::RightBrace | TokenKind::Eof
            ) && !self.at_end()
            {
                self.bump();
            }
        }
        let equals = self.expect(TokenKind::Symbol(Symbol::Equal)).span;
        children.push(self.expression(0));
        if matches!(self.kind(), TokenKind::Keyword(Keyword::If | Keyword::Else)) {
            self.report(
                1102,
                self.current().span,
                "binding guards and let-else are unsupported",
            );
            self.recover_statement();
        }
        let id = self.node(
            if self.diagnostics.count() == before {
                NodeKind::DestructuringBinding {
                    constant: keyword.kind == TokenKind::Keyword(Keyword::Const),
                    mutable: keyword.kind == TokenKind::Keyword(Keyword::Var),
                    keyword: keyword.span,
                    colon,
                    equals,
                }
            } else {
                NodeKind::Error
            },
            keyword.span.start(),
            children,
        );
        if self.at_end() {
            self.bump();
        } else if !matches!(self.kind(), TokenKind::RightBrace | TokenKind::Eof) {
            self.report(1101, self.current().span, "expected destructuring END");
            self.recover_statement();
        }
        id
    }
    fn statement(&mut self) -> AstNodeId {
        let start = self.current().span.start();
        if self.kind() == TokenKind::Keyword(Keyword::Unsafe) {
            let keyword = self.bump().span;
            let block = self.block();
            return self.node(NodeKind::Unsafe { keyword }, start, vec![block]);
        }
        if self.kind() == TokenKind::Keyword(Keyword::If) {
            return self.if_statement();
        }
        if self.kind() == TokenKind::Keyword(Keyword::While) {
            return self.while_statement();
        }
        if matches!(
            self.kind(),
            TokenKind::Keyword(Keyword::For | Keyword::Loop)
        ) {
            return self.range_loop_statement();
        }
        if self.kind() == TokenKind::Keyword(Keyword::Match) {
            return self.match_statement();
        }
        if matches!(
            self.kind(),
            TokenKind::Keyword(Keyword::Let | Keyword::Var | Keyword::Const)
        ) && (self
            .tokens
            .get(self.cursor + 1)
            .is_some_and(|t| t.kind == TokenKind::LeftParen)
            || self
                .tokens
                .get(self.cursor + 1)
                .is_some_and(|t| t.kind == TokenKind::Identifier)
                && self.tokens.get(self.cursor + 2).is_some_and(|t| {
                    matches!(
                        t.kind,
                        TokenKind::Symbol(Symbol::ColonColon) | TokenKind::LeftParen
                    )
                }))
        {
            return self.destructuring_binding();
        }
        let id = match self.kind() {
            TokenKind::Identifier
                if self.extended
                    && &self.text[start..self.current().span.end()] == "defer"
                    && self
                        .tokens
                        .get(self.cursor + 1)
                        .is_some_and(|t| t.kind == TokenKind::Identifier) =>
            {
                self.bump();
                let call = self.expression(0);
                self.node(NodeKind::Defer, start, vec![call])
            }
            TokenKind::Keyword(Keyword::Let | Keyword::Var | Keyword::Const)
            | TokenKind::Keyword(Keyword::Using)
                if self.extended || self.kind() != TokenKind::Keyword(Keyword::Using) =>
            {
                let keyword = self.bump().kind;
                let mutable = keyword == TokenKind::Keyword(Keyword::Var);
                let constant = keyword == TokenKind::Keyword(Keyword::Const);
                let name = self.expect(TokenKind::Identifier).span;
                let has_type = self.eat(TokenKind::Colon);
                let mut children = vec![];
                if has_type {
                    children.push(self.type_node());
                }
                self.expect(TokenKind::Symbol(Symbol::Equal));
                children.push(self.expression(0));
                let binding = self.node(
                    NodeKind::Binding {
                        name,
                        has_type,
                        mutable,
                        constant,
                    },
                    start,
                    children,
                );
                if keyword == TokenKind::Keyword(Keyword::Using) {
                    let block = self.block_with_binding(Some((start, binding)));
                    return self.node(NodeKind::Using, start, vec![block]);
                }
                binding
            }
            TokenKind::Identifier if self.assignment_ahead() => {
                self.bump();
                let mut target = self.node(NodeKind::Name, start, vec![]);
                loop {
                    target = match self.kind() {
                        TokenKind::LeftBracket => self.index_expression(target),
                        TokenKind::Dot => self.projection(target),
                        _ => break,
                    };
                }
                let kind = if self.fill_none_at(self.cursor) {
                    self.bump();
                    self.bump();
                    NodeKind::FillNone
                } else if let Some(op) = self.compound_at(self.cursor) {
                    self.bump();
                    if op == Symbol::Power {
                        self.bump();
                    }
                    NodeKind::CompoundAssignment(op)
                } else {
                    NodeKind::Assignment
                };
                self.bump();
                let value = self.expression(0);
                self.node(kind, start, vec![target, value])
            }
            TokenKind::Keyword(Keyword::Break | Keyword::Continue) => {
                let kind = if self.bump().kind == TokenKind::Keyword(Keyword::Break) {
                    NodeKind::Break
                } else {
                    NodeKind::Continue
                };
                if !self.at_end() && !matches!(self.kind(), TokenKind::RightBrace | TokenKind::Eof)
                {
                    self.report(
                        1102,
                        self.current().span,
                        "jump labels and values are unsupported",
                    );
                    self.recover_statement();
                }
                self.node(kind, start, vec![])
            }
            TokenKind::Keyword(Keyword::Return) => {
                self.bump();
                let children = if self.statement_boundary() {
                    vec![]
                } else {
                    vec![self.expression(0)]
                };
                self.node(NodeKind::Return, start, children)
            }
            _ => {
                let expression = self.expression(0);
                self.node(NodeKind::ExpressionStatement, start, vec![expression])
            }
        };
        if self.at_end() {
            self.bump();
        } else if !matches!(self.kind(), TokenKind::RightBrace | TokenKind::Eof) {
            let code = if unsupported(self.kind()) { 1102 } else { 1101 };
            self.report(
                code,
                self.current().span,
                "expected statement END; syntax is outside the P01/P04 grammar",
            );
            self.recover_statement();
        }
        id
    }
    fn if_statement(&mut self) -> AstNodeId {
        let start = self.current().span.start();
        if !self.enter() {
            self.bump();
            self.recover_statement();
            return self.node(NodeKind::Error, start, vec![]);
        }
        self.bump();
        let condition = self.expression(0);
        let then_block = self.block();
        let mut children = vec![condition, then_block];
        if self.eat(TokenKind::Keyword(Keyword::Else)) {
            children.push(if self.kind() == TokenKind::Keyword(Keyword::If) {
                self.if_statement()
            } else {
                self.block()
            });
        }
        self.depth -= 1;
        self.node(NodeKind::If, start, children)
    }

    fn while_statement(&mut self) -> AstNodeId {
        let start = self.current().span.start();
        self.loop_depth += 1;
        if !self.enter() {
            self.bump();
            self.recover_statement();
            self.loop_depth -= 1;
            return self.node(NodeKind::Error, start, vec![]);
        }
        self.bump();
        let condition = self.expression(0);
        let body = self.block();
        self.depth -= 1;
        self.loop_depth -= 1;
        self.node(NodeKind::While, start, vec![condition, body])
    }

    fn range_loop_statement(&mut self) -> AstNodeId {
        let token = self.current();
        let keyword = token.span;
        self.loop_depth += 1;
        if !self.enter() {
            self.bump();
            self.recover_statement();
            self.loop_depth -= 1;
            return self.node(NodeKind::Error, keyword.start(), vec![]);
        }
        self.bump();
        let id = if token.kind == TokenKind::Keyword(Keyword::Loop) {
            let body = self.block();
            self.node(NodeKind::Loop { keyword }, keyword.start(), vec![body])
        } else {
            if self.kind() == TokenKind::LeftParen {
                self.report(
                    1102,
                    self.current().span,
                    "range binder destructuring is unsupported",
                );
            }
            let name = self.expect(TokenKind::Identifier).span;
            if name.start() == name.end() {
                self.recover_statement();
                self.depth -= 1;
                self.loop_depth -= 1;
                return self.node(NodeKind::Error, keyword.start(), vec![]);
            }
            if self.text.get(name.start()..name.end()) == Some("_") {
                self.report(1102, name, "wildcard range binder is unsupported");
            }
            let binder = self.node(NodeKind::Binder { name }, name.start(), vec![]);
            let in_keyword = self.expect(TokenKind::Keyword(Keyword::In)).span;
            let start = self.expression(0);
            let expr = self.arena.get(start).expect("collection");
            let iter=matches!(expr.kind,NodeKind::Call)&&expr.children.first().and_then(|head|self.arena.get(*head)).is_some_and(|head|matches!(head.kind,NodeKind::Projection{name} if self.text.get(name.start()..name.end())==Some("iter")));
            if iter && self.kind() == TokenKind::LeftBrace {
                let body = self.block();
                self.node(
                    NodeKind::ForIter {
                        keyword,
                        in_keyword,
                    },
                    keyword.start(),
                    vec![binder, start, body],
                )
            } else if !matches!(
                self.kind(),
                TokenKind::Keyword(Keyword::Until | Keyword::Through)
            ) {
                let at = self.arena.get(start).expect("parsed bound").span;
                self.report(1102, at, "for requires an integer until/through range");
                if self.kind() == TokenKind::LeftBrace {
                    self.block();
                } else {
                    self.recover_statement();
                }
                self.node(NodeKind::Error, keyword.start(), vec![])
            } else {
                let op = self.bump();
                let end = self.expression(0);
                let range = self.span(
                    self.arena.get(start).expect("start").span.start(),
                    self.arena.get(end).expect("end").span.end(),
                );
                while matches!(
                    self.kind(),
                    TokenKind::Keyword(Keyword::Until | Keyword::Through)
                ) {
                    let chained = self.bump().span;
                    self.report(1103, chained, "range operators cannot be chained");
                    self.expression(0);
                }
                let body = self.block();
                self.node(
                    NodeKind::For {
                        keyword,
                        in_keyword,
                        operator: op.span,
                        inclusive: op.kind == TokenKind::Keyword(Keyword::Through),
                        range,
                    },
                    keyword.start(),
                    vec![binder, start, end, body],
                )
            }
        };
        self.depth -= 1;
        self.loop_depth -= 1;
        id
    }

    fn expression(&mut self, minimum: u8) -> AstNodeId {
        let start = self.current().span.start();
        if !self.enter() {
            self.skip_list_element();
            return self.node(NodeKind::Error, start, vec![]);
        }
        let mut left = self.prefix();
        let mut comparison = None;
        loop {
            if self.kind() == TokenKind::LeftParen && minimum <= 15 {
                left = self.call(left);
                continue;
            }
            if self.kind() == TokenKind::LeftBracket && minimum <= 15 {
                left = self.index_expression(left);
                continue;
            }
            if self.kind() == TokenKind::Keyword(Keyword::As) && minimum <= 15 {
                let keyword = self.bump().span;
                let target = self.type_node_with_comparison(true);
                let cast_start = self.arena.get(left).expect("parsed operand").span.start();
                left = self.node(NodeKind::Cast { keyword }, cast_start, vec![left, target]);
                continue;
            }
            if self.kind() == TokenKind::Dot && minimum <= 15 {
                left = self.projection(left);
                continue;
            }
            if self.kind() == TokenKind::Keyword(Keyword::Exists) && minimum <= 15 {
                let keyword = self.bump().span;
                let exists_start = self.arena.get(left).expect("parsed operand").span.start();
                left = self.node(NodeKind::Exists { keyword }, exists_start, vec![left]);
                continue;
            }
            // Leave generic closing brackets separate outside expression context.
            if self.extended
                && self.kind() == TokenKind::Symbol(Symbol::Question)
                && self.tokens.get(self.cursor + 1).is_some_and(|t| {
                    t.kind == TokenKind::Dot && self.current().span.end() == t.span.start()
                })
            {
                self.bump();
                self.bump();
                let name = self.expect(TokenKind::Identifier).span;
                left = self.node(NodeKind::SafeField { name }, start, vec![left]);
                continue;
            }
            let next = self.tokens.get(self.cursor + 1);
            let adjacent = self.extended
                && next.is_some_and(|t| {
                    t.span.start() == self.current().span.end() && t.kind == self.kind()
                });
            if let TokenKind::Symbol(op @ (Symbol::Increment | Symbol::Decrement)) = self.kind() {
                self.bump();
                left = self.node(
                    NodeKind::Step {
                        increment: op == Symbol::Increment,
                        postfix: true,
                    },
                    start,
                    vec![left],
                );
                continue;
            }
            if minimum <= 1 && adjacent && self.kind() == TokenKind::Symbol(Symbol::Question) {
                self.bump();
                self.bump();
                let fallback = self.expression(1);
                left = self.node(NodeKind::Coalesce, start, vec![left, fallback]);
                continue;
            }
            if self.extended && minimum == 0 && self.eat(TokenKind::Symbol(Symbol::Question)) {
                let yes = self.expression(0);
                self.expect(TokenKind::Colon);
                let no = self.expression(0);
                left = self.node(NodeKind::Conditional, start, vec![left, yes, no]);
                continue;
            }
            let pair = match self.kind() {
                TokenKind::Symbol(Symbol::Star) if adjacent => Some((Symbol::Power, 14)),
                TokenKind::Symbol(Symbol::Less) if adjacent => Some((Symbol::ShiftLeft, 9)),
                TokenKind::Symbol(Symbol::Greater) if adjacent => Some((Symbol::ShiftRight, 9)),
                _ => None,
            };
            let Some((operator, precedence)) = pair.or_else(|| binary(self.kind())) else {
                break;
            };
            if precedence < minimum {
                break;
            }
            let token = self.bump();
            if pair.is_some() {
                self.bump();
            }
            if precedence == 5 {
                if let Some(first) = comparison {
                    self.report(1103, token.span, "comparison operators cannot be chained");
                    if let Some(diagnostic) = self.diagnostics.last_detail_mut() {
                        diagnostic.secondary.push(Label {
                            span: first,
                            message: "first comparison operator".into(),
                        });
                    }
                } else {
                    comparison = Some(token.span);
                }
            }
            let right = self.expression(if operator == Symbol::Power {
                13
            } else {
                precedence + 1
            });
            left = self.node(NodeKind::Binary(operator), start, vec![left, right]);
        }
        self.depth -= 1;
        left
    }
    fn prefix(&mut self) -> AstNodeId {
        if self.kind() == TokenKind::Identifier
            && self
                .tokens
                .get(self.cursor + 1)
                .is_some_and(|t| t.kind == TokenKind::Symbol(Symbol::Less))
        {
            let mut depth = 0usize;
            let mut explicit = false;
            for (at, token) in self.tokens.iter().enumerate().skip(self.cursor + 1) {
                match token.kind {
                    TokenKind::Symbol(Symbol::Less) => {
                        depth += 1;
                        if depth > self.options.max_nesting {
                            break;
                        }
                    }
                    TokenKind::Symbol(Symbol::Greater) if depth > 0 => {
                        depth -= 1;
                        if depth == 0 {
                            explicit = self
                                .tokens
                                .get(at + 1)
                                .is_some_and(|t| t.kind == TokenKind::Symbol(Symbol::ColonColon));
                            break;
                        }
                    }
                    TokenKind::End(_)
                    | TokenKind::Eof
                    | TokenKind::LeftBrace
                    | TokenKind::RightBrace => break,
                    _ => {}
                }
            }
            if explicit {
                let start = self.current().span.start();
                self.report(
                    1102,
                    self.current().span,
                    "explicit generic constructor syntax is unsupported",
                );
                self.skip_list_element();
                return self.node(NodeKind::Error, start, vec![]);
            }
        }
        let token = self.current();
        let start = token.span.start();
        let kind = match token.kind {
            TokenKind::Keyword(Keyword::Lambda) => return self.lambda_expression(),
            TokenKind::Keyword(Keyword::Try) => {
                self.bump();
                let operand = self.expression(13);
                return self.node(
                    NodeKind::Try {
                        keyword: token.span,
                    },
                    start,
                    vec![operand],
                );
            }
            TokenKind::Symbol(op @ (Symbol::Increment | Symbol::Decrement)) => {
                self.bump();
                let operand = self.expression(15);
                return self.node(
                    NodeKind::Step {
                        increment: op == Symbol::Increment,
                        postfix: false,
                    },
                    start,
                    vec![operand],
                );
            }
            TokenKind::Keyword(mode @ (Keyword::Take | Keyword::Change)) => {
                self.bump();
                let operand = self.expression(13);
                let kind = if mode == Keyword::Take {
                    NodeKind::Take {
                        keyword: token.span,
                    }
                } else {
                    NodeKind::Change {
                        keyword: token.span,
                    }
                };
                return self.node(kind, start, vec![operand]);
            }
            TokenKind::Symbol(
                operator @ (Symbol::Plus | Symbol::Minus | Symbol::BitNot | Symbol::Bang),
            ) => {
                self.bump();
                let operand = self.expression(13);
                return self.node(NodeKind::Prefix(operator), start, vec![operand]);
            }
            TokenKind::Integer => NodeKind::Integer,
            TokenKind::Float => NodeKind::Float,
            TokenKind::Character => NodeKind::Character,
            TokenKind::String | TokenKind::RawString => NodeKind::String,
            TokenKind::Identifier
                if self
                    .tokens
                    .get(self.cursor + 1)
                    .is_some_and(|t| t.kind == TokenKind::Symbol(Symbol::ColonColon)) =>
            {
                let owner = self.bump().span;
                self.bump();
                let name = if self.kind() == TokenKind::Keyword(Keyword::Exists) {
                    self.bump().span
                } else {
                    self.expect(TokenKind::Identifier).span
                };
                if name.start() == name.end() {
                    return self.node(NodeKind::Error, start, vec![]);
                }
                return self.node(NodeKind::VariantPath { owner, name }, start, vec![]);
            }
            TokenKind::Identifier => NodeKind::Name,
            TokenKind::Keyword(Keyword::None) => NodeKind::None,
            TokenKind::Keyword(Keyword::True) => NodeKind::Boolean(true),
            TokenKind::Keyword(Keyword::False) => NodeKind::Boolean(false),
            TokenKind::LeftBracket => return self.array_literal(),
            TokenKind::LeftParen => {
                self.open(TokenKind::LeftParen);
                if self.kind() == TokenKind::RightParen {
                    self.close(TokenKind::RightParen);
                    return self.node(NodeKind::Unit, start, vec![]);
                }
                let value = self.expression(0);
                if self.eat(TokenKind::Comma) {
                    let mut children = vec![value];
                    while !matches!(
                        self.kind(),
                        TokenKind::RightParen | TokenKind::Eof | TokenKind::RightBrace
                    ) {
                        let before = self.cursor;
                        children.push(self.expression(0));
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                        if before == self.cursor {
                            break;
                        }
                    }
                    self.close(TokenKind::RightParen);
                    return self.node(NodeKind::Tuple, start, children);
                }
                self.close(TokenKind::RightParen);
                return self.node(NodeKind::Group, start, vec![value]);
            }
            TokenKind::StringStart => return self.interpolated_string(),
            TokenKind::Error => {
                self.bump();
                return self.node(NodeKind::Error, start, vec![]);
            }
            _ => {
                let code = if unsupported(token.kind) { 1102 } else { 1101 };
                self.report(code, token.span, "expected a Stage A expression");
                // Keep closing tokens and synchronization points for their owner.
                if !self.statement_boundary()
                    && !matches!(
                        token.kind,
                        TokenKind::LeftBrace
                            | TokenKind::RightParen
                            | TokenKind::RightBracket
                            | TokenKind::Comma
                            | TokenKind::InterpolationEnd
                            | TokenKind::StringEnd
                    )
                {
                    self.recover_statement();
                }
                return self.node(NodeKind::Error, start, vec![]);
            }
        };
        self.bump();
        self.node(kind, start, vec![])
    }
    fn array_literal(&mut self) -> AstNodeId {
        let start = self.open(TokenKind::LeftBracket).span.start();
        let mut elements = vec![];
        while !matches!(
            self.kind(),
            TokenKind::RightBracket
                | TokenKind::RightParen
                | TokenKind::RightBrace
                | TokenKind::Eof
                | TokenKind::Keyword(Keyword::Func)
        ) && !self.at_end()
        {
            elements.push(self.expression(0));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        let closed = self.kind() == TokenKind::RightBracket;
        self.close(TokenKind::RightBracket);
        self.node(
            if closed {
                NodeKind::Array
            } else {
                NodeKind::Error
            },
            start,
            elements,
        )
    }
    fn index_expression(&mut self, receiver: AstNodeId) -> AstNodeId {
        let start = self
            .arena
            .get(receiver)
            .expect("indexed expression")
            .span
            .start();
        self.open(TokenKind::LeftBracket);
        let index = self.expression(0);
        let closed = self.kind() == TokenKind::RightBracket;
        self.close(TokenKind::RightBracket);
        self.node(
            if closed {
                NodeKind::Index
            } else {
                NodeKind::Error
            },
            start,
            vec![receiver, index],
        )
    }
    fn call(&mut self, callee: AstNodeId) -> AstNodeId {
        let start = self.arena.get(callee).expect("callee exists").span.start();
        self.open(TokenKind::LeftParen);
        let mut children = vec![callee];
        while !matches!(
            self.kind(),
            TokenKind::RightParen
                | TokenKind::Eof
                | TokenKind::RightBrace
                | TokenKind::Keyword(Keyword::Func)
        ) && !self.at_end()
        {
            let before = self.cursor;
            if self.kind() == TokenKind::Identifier
                && self
                    .tokens
                    .get(self.cursor + 1)
                    .is_some_and(|t| t.kind == TokenKind::Colon)
            {
                let name = self.bump().span;
                let colon = self.bump().span;
                let value = self.expression(0);
                children.push(self.node(
                    NodeKind::NamedArgument { name, colon },
                    name.start(),
                    vec![value],
                ));
            } else {
                children.push(self.expression(0));
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
            if before == self.cursor {
                self.bump();
            }
        }
        self.close(TokenKind::RightParen);
        self.node(NodeKind::Call, start, children)
    }
    // Called only after parsing the entire expression, including any ternary.
    fn integer_format(&mut self) -> NodeKind {
        let end = self.last_end;
        let colon = self.bump();
        let token = self.current();
        if token.kind == TokenKind::Integer {
            self.bump();
            let raw = &self.text[token.span.start()..token.span.end()];
            if colon.span.start() == end
                && colon.span.end() == token.span.start()
                && self.current().span.start() == token.span.end()
                && self.kind() == TokenKind::InterpolationEnd
                && matches!(
                    raw.as_bytes(),
                    [b'0', b'1'..=b'9'] | [b'0', b'1'..=b'9', b'0'..=b'9']
                )
            {
                if let Ok(width @ 1..=64) = raw[1..].parse::<u8>() {
                    return NodeKind::FormattedInterpolation(width);
                }
            }
        }
        self.report(
            1101,
            token.span,
            "expected integer format :01 through :064 without spaces",
        );
        while !matches!(
            self.kind(),
            TokenKind::InterpolationEnd | TokenKind::StringEnd | TokenKind::Eof
        ) {
            self.bump();
        }
        NodeKind::Interpolation
    }

    fn interpolated_string(&mut self) -> AstNodeId {
        let start = self.open(TokenKind::StringStart).span.start();
        let mut children = vec![];
        while !matches!(self.kind(), TokenKind::StringEnd | TokenKind::Eof) {
            let before = self.cursor;
            let part_start = self.current().span.start();
            match self.kind() {
                TokenKind::StringText => {
                    self.bump();
                    children.push(self.node(NodeKind::StringText, part_start, vec![]));
                }
                TokenKind::InterpolationStart => {
                    self.open(TokenKind::InterpolationStart);
                    let value = self.expression(0);
                    let kind = if self.extended
                        && self.text.as_bytes()[start] == b'$'
                        && self.kind() == TokenKind::Colon
                    {
                        self.integer_format()
                    } else {
                        NodeKind::Interpolation
                    };
                    self.close(TokenKind::InterpolationEnd);
                    children.push(self.node(kind, part_start, vec![value]));
                }
                TokenKind::Error => {
                    self.bump();
                    children.push(self.node(NodeKind::Error, part_start, vec![]));
                }
                _ => {
                    self.report(
                        1101,
                        self.current().span,
                        "expected string text or interpolation",
                    );
                    break;
                }
            }
            if before == self.cursor {
                self.bump();
            }
        }
        self.close(TokenKind::StringEnd);
        self.node(NodeKind::InterpolatedString, start, children)
    }
}

fn binary(kind: TokenKind) -> Option<(Symbol, u8)> {
    let TokenKind::Symbol(operator) = kind else {
        return None;
    };
    let precedence = match operator {
        Symbol::OrOr => 2,
        Symbol::AndAnd => 3,
        Symbol::EqualEqual
        | Symbol::BangEqual
        | Symbol::Less
        | Symbol::LessEqual
        | Symbol::Greater
        | Symbol::GreaterEqual => 5,
        Symbol::Plus | Symbol::Minus => 11,
        Symbol::Star | Symbol::Slash | Symbol::Percent => 12,
        Symbol::BitOr => 6,
        Symbol::BitXor => 7,
        Symbol::BitAnd => 8,
        _ => return None,
    };
    Some((operator, precedence))
}

fn unsupported(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Dot
            | TokenKind::Symbol(
                Symbol::Equal
                    | Symbol::Question
                    | Symbol::ColonColon
                    | Symbol::At
                    | Symbol::FatArrow
            )
            | TokenKind::Keyword(
                Keyword::Struct
                    | Keyword::Class
                    | Keyword::Enum
                    | Keyword::Interface
                    | Keyword::For
                    | Keyword::Loop
                    | Keyword::Match
                    | Keyword::None
                    | Keyword::Change
                    | Keyword::Shared
                    | Keyword::Weak
                    | Keyword::View
                    | Keyword::Using
                    | Keyword::Try
                    | Keyword::Pure
                    | Keyword::Static
                    | Keyword::Foreign
                    | Keyword::Unsafe
                    | Keyword::Until
                    | Keyword::Through
                    | Keyword::Exists
                    | Keyword::Use
                    | Keyword::Type
                    | Keyword::Lambda
                    | Keyword::Public
                    | Keyword::Private
                    | Keyword::Internal
            )
    )
}

fn canonical_index(text: &str) -> bool {
    text == "0"
        || text
            .as_bytes()
            .first()
            .is_some_and(|b| matches!(b, b'1'..=b'9'))
            && text.bytes().all(|b| b.is_ascii_digit())
}
