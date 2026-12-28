use nova_syntax::{EndOrigin, Keyword, Symbol, Token, TokenKind};

#[derive(Clone, Copy, PartialEq)]
enum Delimiter {
    Paren,
    Bracket,
    Brace,
    Interpolation,
    TypeArguments,
}

// Keep 128 one-byte delimiters inline. Spill deeper inputs instead of
// imposing a lexer nesting limit before parser recovery.
const INLINE_DEPTH: usize = 128;

struct Delimiters {
    slots: [Delimiter; INLINE_DEPTH],
    depth: usize,
    spill: Vec<Delimiter>,
}

impl Delimiters {
    fn new() -> Self {
        Self {
            slots: [Delimiter::Paren; INLINE_DEPTH],
            depth: 0,
            spill: Vec::new(),
        }
    }

    fn len(&self) -> usize {
        self.depth
    }

    fn last(&self) -> Option<&Delimiter> {
        match self.depth {
            0 => None,
            n if n <= INLINE_DEPTH => Some(&self.slots[n - 1]),
            _ => self.spill.last(),
        }
    }

    fn push(&mut self, delimiter: Delimiter) {
        if self.depth < INLINE_DEPTH {
            self.slots[self.depth] = delimiter;
        } else {
            self.spill.push(delimiter);
        }
        self.depth += 1;
    }

    fn pop(&mut self) {
        if self.depth > INLINE_DEPTH {
            self.spill.pop();
        }
        self.depth -= 1;
    }

    fn truncate(&mut self, depth: usize) {
        self.spill.truncate(depth.saturating_sub(INLINE_DEPTH));
        self.depth = self.depth.min(depth);
    }
}

/// Produce parser-facing tokens; the raw stream remains available for source
/// reconstruction. END retains the original newline/semicolon byte span.
pub fn normalize_ends(tokens: &[Token]) -> Vec<Token> {
    // Only newlines need lookahead. Share one monotonic cursor across
    // consecutive blank and comment lines so even long runs stay linear.
    let mut lookahead = 0;
    let mut output = Vec::with_capacity(tokens.len().min(16384));
    let mut delimiters = Delimiters::new();
    let mut previous = None;
    let mut previous_type_close = false;
    let mut header = false;
    let mut function_header = false;
    let mut binding = false;
    let mut type_context = false;
    let mut expecting_decl_name = false;
    let mut generic_candidate = false;
    // P21 tracks only the new alias declaration; raw tokens remain lossless.
    let mut alias_base = None;
    let mut alias_rhs = false;
    for (index, token) in tokens.iter().enumerate() {
        let kind = token.kind;
        if kind.is_trivia() {
            continue;
        }
        if kind == TokenKind::NewLine {
            lookahead = lookahead.max(index + 1);
            while tokens
                .get(lookahead)
                .is_some_and(|t| t.kind.is_trivia() || t.kind == TokenKind::NewLine)
            {
                lookahead += 1;
            }
            let next = tokens.get(lookahead).map(|t| t.kind);
            let nested_expression = matches!(
                delimiters.last(),
                Some(
                    Delimiter::Paren
                        | Delimiter::Bracket
                        | Delimiter::Interpolation
                        | Delimiter::TypeArguments
                )
            );
            let bare_jump = matches!(
                previous,
                Some(TokenKind::Keyword(
                    Keyword::Return | Keyword::Break | Keyword::Continue
                ))
            );
            let continuation = (!previous_type_close && previous.is_some_and(continues_after))
                || next.is_some_and(continues_before)
                || (header && next == Some(TokenKind::LeftBrace));
            if !nested_expression
                && (previous_type_close || previous.is_some_and(can_finish))
                && (bare_jump || !continuation)
            {
                output.push(Token {
                    kind: TokenKind::End(EndOrigin::NewLine),
                    span: token.span,
                });
                previous = Some(TokenKind::End(EndOrigin::NewLine));
                previous_type_close = false;
                header = false;
                function_header = false;
                binding = false;
                type_context = false;
                expecting_decl_name = false;
                generic_candidate = false;
                if let Some(base) = alias_base.take() {
                    delimiters.truncate(base);
                }
                alias_rhs = false;
            }
            continue;
        }
        if kind == TokenKind::Semicolon {
            output.push(Token {
                kind: TokenKind::End(EndOrigin::Semicolon),
                span: token.span,
            });
            previous = Some(TokenKind::End(EndOrigin::Semicolon));
            previous_type_close = false;
            header = false;
            function_header = false;
            binding = false;
            type_context = false;
            expecting_decl_name = false;
            generic_candidate = false;
            if let Some(base) = alias_base.take() {
                delimiters.truncate(base);
            }
            alias_rhs = false;
            continue;
        }
        // A generic closing `>` can finish a type annotation. The same raw
        // token used as a comparison operator must still continue the expression.
        let closes_type = kind == TokenKind::Symbol(Symbol::Greater)
            && delimiters.last() == Some(&Delimiter::TypeArguments);
        if alias_base.is_some()
            && matches!(
                kind,
                TokenKind::Keyword(
                    Keyword::Func
                        | Keyword::Type
                        | Keyword::Struct
                        | Keyword::Enum
                        | Keyword::Use
                        | Keyword::Const
                        | Keyword::Public
                        | Keyword::Internal
                        | Keyword::Private
                ) | TokenKind::Eof
            )
        {
            delimiters.truncate(alias_base.take().expect("alias context"));
            alias_rhs = false;
            type_context = false;
            generic_candidate = false;
        }
        match kind {
            TokenKind::Keyword(Keyword::Type) => {
                alias_base = Some(delimiters.len());
                alias_rhs = false;
                header = false;
                function_header = false;
                expecting_decl_name = true;
            }
            TokenKind::Keyword(Keyword::Func) => {
                header = true;
                function_header = true;
                expecting_decl_name = true;
            }
            TokenKind::Keyword(
                Keyword::Struct | Keyword::Class | Keyword::Enum | Keyword::Interface,
            ) => {
                header = true;
                expecting_decl_name = true;
            }
            TokenKind::Keyword(
                Keyword::If
                | Keyword::Else
                | Keyword::While
                | Keyword::For
                | Keyword::Loop
                | Keyword::Match
                | Keyword::Foreign
                | Keyword::Init
                | Keyword::Drop
                | Keyword::Unsafe
                | Keyword::Lambda,
            ) => header = true,
            TokenKind::Keyword(Keyword::Let | Keyword::Var | Keyword::Const) => binding = true,
            TokenKind::Identifier if expecting_decl_name => {
                expecting_decl_name = false;
                generic_candidate = true;
            }
            TokenKind::Colon if binding || function_header => type_context = true,
            TokenKind::Symbol(Symbol::Arrow) if function_header => type_context = true,
            TokenKind::Symbol(Symbol::Less) if type_context || generic_candidate => {
                delimiters.push(Delimiter::TypeArguments);
                generic_candidate = false;
                type_context = true;
            }
            TokenKind::Symbol(Symbol::Greater)
                if delimiters.last() == Some(&Delimiter::TypeArguments) =>
            {
                delimiters.pop();
            }
            TokenKind::Symbol(Symbol::GreaterEqual)
                if delimiters.last() == Some(&Delimiter::TypeArguments) =>
            {
                delimiters.pop();
                binding = false;
                type_context = false;
                generic_candidate = false;
            }
            TokenKind::Symbol(Symbol::Equal) => {
                binding = false;
                alias_rhs = alias_base.is_some();
                type_context = alias_rhs;
                generic_candidate = false;
            }
            TokenKind::Comma if delimiters.last() != Some(&Delimiter::TypeArguments) => {
                type_context = alias_rhs
            }
            TokenKind::LeftParen => {
                delimiters.push(Delimiter::Paren);
                generic_candidate = false;
            }
            TokenKind::LeftBracket => delimiters.push(Delimiter::Bracket),
            TokenKind::LeftBrace => {
                delimiters.push(Delimiter::Brace);
                header = false;
                function_header = false;
                type_context = false;
                binding = false;
                expecting_decl_name = false;
                generic_candidate = false;
            }
            TokenKind::InterpolationStart => delimiters.push(Delimiter::Interpolation),
            TokenKind::RightParen => pop_matching(&mut delimiters, Delimiter::Paren),
            TokenKind::RightBracket => pop_matching(&mut delimiters, Delimiter::Bracket),
            TokenKind::RightBrace => pop_matching(&mut delimiters, Delimiter::Brace),
            TokenKind::InterpolationEnd => pop_matching(&mut delimiters, Delimiter::Interpolation),
            _ => {}
        }
        output.push(*token);
        previous = Some(kind);
        previous_type_close = closes_type;
    }
    output
}

fn pop_matching(delimiters: &mut Delimiters, expected: Delimiter) {
    // Malformed delimiter diagnostics/recovery belong to the parser. Avoid a
    // repeated search through the stack for adversarial unmatched closers.
    if delimiters.last() == Some(&expected) {
        delimiters.pop();
    }
}

fn can_finish(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Identifier
            | TokenKind::Integer
            | TokenKind::Float
            | TokenKind::String
            | TokenKind::RawString
            | TokenKind::Character
            | TokenKind::StringEnd
            | TokenKind::RightParen
            | TokenKind::RightBracket
            | TokenKind::RightBrace
            | TokenKind::Symbol(Symbol::Increment | Symbol::Decrement | Symbol::Question)
            | TokenKind::Keyword(
                Keyword::True
                    | Keyword::False
                    | Keyword::None
                    | Keyword::Exists
                    | Keyword::Return
                    | Keyword::Break
                    | Keyword::Continue
            )
    )
}

fn binary(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Symbol(
            Symbol::Plus
                | Symbol::Minus
                | Symbol::Star
                | Symbol::Slash
                | Symbol::Percent
                | Symbol::BitAnd
                | Symbol::BitXor
                | Symbol::BitOr
                | Symbol::AndAnd
                | Symbol::OrOr
                | Symbol::Equal
                | Symbol::EqualEqual
                | Symbol::BangEqual
                | Symbol::Less
                | Symbol::LessEqual
                | Symbol::Greater
                | Symbol::GreaterEqual
                | Symbol::Arrow
                | Symbol::FatArrow
        ) | TokenKind::Keyword(Keyword::Until | Keyword::Through | Keyword::As)
    )
}

fn continues_before(kind: TokenKind) -> bool {
    binary(kind)
        || matches!(
            kind,
            TokenKind::Dot
                | TokenKind::Comma
                | TokenKind::Symbol(Symbol::ColonColon)
                | TokenKind::Keyword(Keyword::Else)
        )
}

fn continues_after(kind: TokenKind) -> bool {
    binary(kind)
        || matches!(
            kind,
            TokenKind::Dot
                | TokenKind::Comma
                | TokenKind::Colon
                | TokenKind::Symbol(
                    Symbol::BitNot | Symbol::Bang | Symbol::ColonColon | Symbol::At
                )
                | TokenKind::Keyword(
                    Keyword::Else | Keyword::Try | Keyword::Take | Keyword::Change
                )
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_and_spilled_delimiters_preserve_recovery_depth() {
        let mut stack = Delimiters::new();
        for _ in 0..INLINE_DEPTH {
            stack.push(Delimiter::Brace);
        }
        assert_eq!(stack.spill.capacity(), 0);
        stack.push(Delimiter::Paren);
        stack.push(Delimiter::TypeArguments);
        pop_matching(&mut stack, Delimiter::Bracket);
        assert_eq!(stack.len(), INLINE_DEPTH + 2);
        stack.truncate(INLINE_DEPTH + 1);
        assert!(stack.last() == Some(&Delimiter::Paren));
        pop_matching(&mut stack, Delimiter::Paren);
        assert!(stack.last() == Some(&Delimiter::Brace));
        stack.push(Delimiter::Interpolation);
        stack.truncate(INLINE_DEPTH - 1);
        stack.truncate(INLINE_DEPTH + 1);
        assert_eq!(stack.len(), INLINE_DEPTH - 1);
        stack.truncate(0);
        pop_matching(&mut stack, Delimiter::Brace);
        assert!(stack.last().is_none());
        assert!(stack.spill.is_empty());
    }
}
