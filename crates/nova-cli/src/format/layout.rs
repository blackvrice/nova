use nova_ast::NodeKind as N;
use nova_syntax::{EndOrigin, Keyword as K, Symbol as S, Token, TokenKind as T};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Plain,
    Prefix,
    Binary,
    Open,
    Close,
}

#[derive(Clone, Copy)]
pub(super) struct Atom<'a> {
    kind: T,
    text: &'a str,
    role: Role,
    newline: bool,
    doc_gap: bool,
    end: bool,
    item: bool,
}

pub(super) struct Document<'a> {
    pub atoms: Vec<Atom<'a>>,
    shape: Vec<(std::mem::Discriminant<N>, Vec<usize>)>,
}

impl<'a> Document<'a> {
    pub fn equivalent(&self, other: &Document<'_>) -> bool {
        self.shape == other.shape
            && self.atoms.len() == other.atoms.len()
            && self.atoms.iter().zip(&other.atoms).all(|(a, b)| {
                a.kind == b.kind && a.text == b.text && a.role == b.role && a.doc_gap == b.doc_gap
            })
    }

    pub fn new(
        text: &'a str,
        raw: &[Token],
        normalized: &[Token],
        parsed: &nova_parser::Parsed,
    ) -> Self {
        let mut prefix = BTreeSet::new();
        let mut binary = BTreeSet::new();
        let mut joined = BTreeSet::new();
        let mut items = BTreeSet::new();
        let mut shape = vec![];
        for (_, node) in parsed.arena.iter() {
            shape.push((
                std::mem::discriminant(&node.kind),
                node.children.iter().map(|id| id.index()).collect(),
            ));
            match node.kind {
                N::Step { postfix: false, .. }
                | N::Prefix(_)
                | N::PointerType { .. }
                | N::PatternInteger { minus: Some(_), .. }
                | N::PatternFloat { minus: Some(_), .. } => {
                    prefix.insert(node.span.start());
                }
                N::Coalesce | N::FillNone => {
                    let left = parsed.arena.get(node.children[0]).unwrap().span.end();
                    let at = normalized.partition_point(|token| token.span.start() < left);
                    if let Some(token) = normalized.get(at) {
                        binary.insert(token.span.start());
                        joined.insert(token.span.start());
                    }
                }
                N::Conditional => {
                    for child in &node.children[..2] {
                        let left = parsed.arena.get(*child).unwrap().span.end();
                        let at = normalized.partition_point(|token| token.span.start() < left);
                        if let Some(token) = normalized.get(at) {
                            binary.insert(token.span.start());
                        }
                    }
                }
                N::Binary(op) | N::CompoundAssignment(op) => {
                    let left = parsed.arena.get(node.children[0]).unwrap().span.end();
                    let at = normalized.partition_point(|token| token.span.start() < left);
                    if matches!(node.kind, N::CompoundAssignment(_))
                        || matches!(op, S::Power | S::ShiftLeft | S::ShiftRight)
                    {
                        if let Some(token) = normalized.get(at) {
                            joined.insert(token.span.start());
                            binary.insert(token.span.start());
                        }
                    } else if let Some(token) = normalized
                        .get(at)
                        .filter(|token| token.kind == T::Symbol(op))
                    {
                        binary.insert(token.span.start());
                    }
                }
                N::Arm | N::Variant { .. } => {
                    items.insert(node.span.start());
                }
                N::Root => {
                    for &id in &node.children {
                        items.insert(parsed.arena.get(id).unwrap().span.start());
                    }
                }
                _ => (),
            }
        }
        let ends: BTreeSet<_> = normalized
            .iter()
            .filter(|t| t.kind == T::End(EndOrigin::NewLine))
            .map(|t| t.span.start())
            .collect();
        let mut atoms = vec![];
        let (mut newline, mut blank, mut end) = (false, false, false);
        let mut cursor = 0;
        while cursor < raw.len() {
            let token = raw[cursor];
            let start = token.span.start();
            let mut stop = token.span.end();
            cursor += 1;
            match token.kind {
                T::Whitespace | T::Eof => continue,
                T::NewLine => {
                    blank |= newline;
                    newline = true;
                    end |= ends.contains(&start);
                    continue;
                }
                T::StringStart => {
                    // Interpolation expressions are part of the literal's spelling.
                    let mut depth = 1;
                    while depth > 0 && cursor < raw.len() {
                        let next = raw[cursor];
                        cursor += 1;
                        stop = next.span.end();
                        match next.kind {
                            T::StringStart => depth += 1,
                            T::StringEnd => depth -= 1,
                            _ => (),
                        }
                    }
                }
                T::Comment if text[start..].starts_with("/*") => {
                    // The lexer splits multiline comments at physical line ends.
                    stop = comment_end(text.as_bytes(), start);
                    while cursor < raw.len() && raw[cursor].span.start() < stop {
                        cursor += 1;
                    }
                }
                _ => (),
            }
            if joined.contains(&start)
                && raw
                    .get(cursor)
                    .is_some_and(|next| next.span.start() == stop)
            {
                stop = raw[cursor].span.end();
                cursor += 1;
                if matches!(token.kind, T::Symbol(S::Star | S::Question))
                    && raw.get(cursor).is_some_and(|next| {
                        next.kind == T::Symbol(S::Equal) && next.span.start() == stop
                    })
                {
                    stop = raw[cursor].span.end();
                    cursor += 1;
                }
            }
            let role = if prefix.contains(&start) {
                Role::Prefix
            } else if binary.contains(&start) {
                Role::Binary
            } else {
                match token.kind {
                    T::Symbol(S::Less) => Role::Open,
                    T::Symbol(S::Greater | S::GreaterEqual) => Role::Close,
                    _ => Role::Plain,
                }
            };
            let mut atom = Atom {
                kind: token.kind,
                text: &text[start..stop],
                role,
                newline,
                doc_gap: blank
                    && atoms.last().is_some_and(|prev: &Atom<'_>| {
                        prev.text.starts_with("///") || text[start..stop].starts_with("///")
                    }),
                end,
                item: items.contains(&start),
            };
            // The parser splits >= when a generic annotation meets assignment.
            if atom.kind == T::Symbol(S::GreaterEqual) && role == Role::Close {
                atoms.push(Atom {
                    kind: T::Symbol(S::Greater),
                    text: ">",
                    ..atom
                });
                atom = Atom {
                    kind: T::Symbol(S::Equal),
                    text: "=",
                    role: Role::Plain,
                    newline: false,
                    doc_gap: false,
                    end: false,
                    item: false,
                };
            }
            atoms.push(atom);
            newline = false;
            blank = false;
            end = false;
        }
        Self { atoms, shape }
    }
}

fn comment_end(bytes: &[u8], start: usize) -> usize {
    let mut depth = 1;
    let mut at = start + 2;
    while at + 1 < bytes.len() {
        match &bytes[at..at + 2] {
            b"/*" => {
                depth += 1;
                at += 2;
            }
            b"*/" => {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    return at;
                }
            }
            _ => at += 1,
        }
    }
    bytes.len()
}

fn space(left: Atom<'_>, right: Atom<'_>) -> bool {
    if left.kind == T::Comment || right.kind == T::Comment {
        return true;
    }
    if right.kind == T::Dot && left.kind == T::Comma {
        return true;
    }
    if matches!(right.kind, T::Symbol(S::Increment | S::Decrement)) && right.role != Role::Prefix {
        return false;
    }
    if right.role == Role::Binary && matches!(right.kind, T::Colon | T::Symbol(S::Question)) {
        return true;
    }
    if matches!(left.role, Role::Prefix | Role::Open)
        || matches!(right.role, Role::Open | Role::Close)
    {
        return false;
    }
    if matches!(
        left.kind,
        T::LeftParen | T::LeftBracket | T::Dot | T::Symbol(S::ColonColon | S::At)
    ) || matches!(
        right.kind,
        T::Comma
            | T::Semicolon
            | T::Colon
            | T::Dot
            | T::RightParen
            | T::RightBracket
            | T::RightBrace
            | T::Symbol(S::ColonColon | S::Question)
    ) {
        return false;
    }
    if matches!(right.kind, T::LeftParen | T::LeftBracket)
        && (matches!(
            left.kind,
            T::Identifier
                | T::RightParen
                | T::RightBracket
                | T::Keyword(K::Lambda | K::Func | K::Init)
        ) || left.role == Role::Close)
    {
        return false;
    }
    true
}

fn hard_break(prev: Atom<'_>, current: Atom<'_>) -> bool {
    if current.kind == T::Comment {
        return current.newline || (prev.kind == T::LeftBrace && !current.text.starts_with("///"));
    }
    if prev.kind == T::Comment {
        return current.newline || current.kind == T::RightBrace;
    }
    if prev.kind == T::LeftBrace {
        return current.kind != T::RightBrace;
    }
    if current.kind == T::RightBrace || current.end || current.item || prev.kind == T::Semicolon {
        return true;
    }
    prev.kind == T::RightBrace
        && matches!(
            current.kind,
            T::Keyword(
                K::Func
                    | K::Pure
                    | K::Public
                    | K::Internal
                    | K::Private
                    | K::Drop
                    | K::Init
                    | K::Let
                    | K::Var
                    | K::Const
            )
        )
}

const WIDTH: usize = 100;

fn flush(out: &mut String, line: &[Atom<'_>], indent: usize) {
    if line.is_empty() {
        return;
    }
    let mut column = indent;
    out.extend(std::iter::repeat(' ').take(indent));
    let mut at = 0;
    while at < line.len() {
        let mut until = at;
        let mut length = 0;
        loop {
            let atom = line[until];
            length += atom.text.chars().count();
            if until > at && space(line[until - 1], atom) {
                length += 1;
            }
            until += 1;
            if until == line.len()
                || atom.kind == T::Comma
                || atom.role == Role::Binary
                || matches!(atom.kind, T::Symbol(S::Equal | S::Arrow | S::FatArrow))
            {
                break;
            }
        }
        if at > 0 {
            let gap = usize::from(space(line[at - 1], line[at]));
            if column + length + gap > WIDTH && line[at].kind != T::Comment {
                out.push('\n');
                column = indent + 4;
                out.extend(std::iter::repeat(' ').take(column));
            } else if gap != 0 {
                out.push(' ');
                column += 1;
            }
        }
        for i in at..until {
            if i > at && space(line[i - 1], line[i]) {
                out.push(' ');
            }
            out.push_str(line[i].text);
        }
        column += length;
        at = until;
    }
    out.push('\n');
}

pub(super) fn print(atoms: &[Atom<'_>]) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut start = 0;
    let mut indent = 0;
    for (i, &atom) in atoms.iter().enumerate() {
        if i != 0 && hard_break(atoms[i - 1], atom) {
            flush(&mut out, &atoms[start..i], indent);
            if atom.doc_gap {
                out.push('\n');
            }
            start = i;
        }
        if atom.kind == T::RightBrace {
            depth = depth.saturating_sub(1);
        }
        if i == start {
            indent = depth * 4;
        }
        if atom.kind == T::LeftBrace {
            depth += 1;
        }
    }
    flush(&mut out, &atoms[start..], indent);
    out
}
