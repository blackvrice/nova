//! Static documentation from the checked, unspecialized public API.
use super::{frontend, render, source_failure, Failure};
use nova_diagnostics::RenderFormat;
use nova_hir::{HirId, HirKind as H, Module, Visibility};
use nova_source::{SourceDatabase, Span};
use nova_syntax::{Symbol, Token, TokenKind as T};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub(super) struct Api(Vec<Item>);

struct Item {
    path: String,
    signature: String,
    span: Span,
    comments: Vec<Span>,
}

fn internal(e: impl std::fmt::Display) -> Failure {
    (101, e.to_string())
}

pub(super) fn collect(sources: &SourceDatabase, hir: &Module) -> Result<Api, Failure> {
    let mut items = vec![];
    let nodes = hir.nodes();
    let resolved = nova_resolve::resolve(hir);
    let type_positions: BTreeSet<_> = nodes
        .iter()
        .filter_map(|node| {
            matches!(
                node.kind,
                H::TypeName(_) | H::GenericType { .. } | H::InterfaceName(_)
            )
            .then_some((node.span.file(), node.span.start()))
        })
        .collect();
    for unit in hir
        .units()
        .iter()
        .filter(|u| u.package == hir.units()[0].package)
    {
        let text = sources.file(unit.file).map_err(internal)?.text();
        let lexed = nova_lexer::lex_v02(sources, unit.file).map_err(internal)?;
        let scope = resolved.node_scopes[unit.root.0].expect("module scope");
        let mut hidden = BTreeSet::new();
        for (name, def) in &resolved.scopes[scope.0].types {
            use nova_resolve::DefinitionKind as D;
            if let D::Struct(id) | D::Interface(id) | D::Enum(id) | D::TypeAlias(id) =
                resolved.definitions[def.0].kind
            {
                if hir.visibility(id) != Visibility::Public {
                    hidden.insert(name.as_str());
                }
            }
        }
        let file = Declarations {
            hidden,
            type_positions: &type_positions,
            text,
            tokens: &lexed.tokens,
            hir,
        };
        for &wrapper in &nodes[unit.root.0].children {
            let public = &nodes[wrapper.0];
            if !matches!(
                public.kind,
                H::Visible {
                    visibility: Visibility::Public,
                    ..
                }
            ) {
                continue;
            }
            let id = public.children[0];
            let node = &nodes[id.0];
            let parent = file.item(&unit.path, id, public.span);
            let container = matches!(
                node.kind,
                H::Struct { .. } | H::Interface { .. } | H::Enum { .. }
            );
            items.push(parent);
            if container {
                let owner = items.last().unwrap().path.clone();
                for &member in &node.children {
                    let child = &nodes[member.0];
                    match child.kind {
                        H::InterfaceMethod { .. } | H::Variant { .. } => (),
                        H::Field { .. } | H::Function { .. }
                            if hir.visibility(member) == Visibility::Public => {}
                        _ => continue,
                    }
                    items.push(file.item(&owner, member, child.span));
                }
            }
        }
    }
    Ok(Api(items))
}

struct Declarations<'a> {
    hidden: BTreeSet<&'a str>,
    type_positions: &'a BTreeSet<(nova_source::FileId, usize)>,
    text: &'a str,
    tokens: &'a [Token],
    hir: &'a Module,
}

impl Declarations<'_> {
    fn item(&self, owner: &str, id: HirId, span: Span) -> Item {
        let nodes = self.hir.nodes();
        let node = &nodes[id.0];
        let start = self
            .tokens
            .partition_point(|t| t.span.start() < span.start());
        let name = match node.kind {
            H::Function { name_span, .. }
            | H::Interface { name_span, .. }
            | H::Struct { name_span, .. }
            | H::Enum { name_span, .. }
            | H::Variant { name_span, .. }
            | H::Field { name_span, .. }
            | H::TypeAlias { name_span, .. }
            | H::Binding { name_span, .. }
            | H::InterfaceMethod { name_span, .. } => {
                &self.text[name_span.start()..name_span.end()]
            }
            H::DestructuringBinding { .. } => "const",
            _ => unreachable!("public definition"),
        };
        // Default expressions may refer to implementation-only names and literals.
        let mut defaults = node
            .children
            .iter()
            .map(|id| &nodes[id.0])
            .filter(|n| matches!(n.kind, H::Parameter { .. }))
            .flat_map(|n| n.children.iter())
            .map(|id| &nodes[id.0])
            .filter(|n| matches!(n.kind, H::DefaultValue { .. }))
            .map(|n| n.span)
            .peekable();
        let parameter_owner = self.hir.method_owner(id).unwrap_or(id);
        let parameters = self
            .hir
            .generic_parameters(parameter_owner)
            .unwrap_or_default();
        let mut signature = String::new();
        let mut space = false;
        let mut skip = 0;
        for t in &self.tokens[start..] {
            if t.span.start() >= span.end() {
                break;
            }
            if t.span.start() < skip {
                continue;
            }
            if let Some(&default) = defaults.peek() {
                if (t.span.start()..t.span.end()).contains(&default.start()) {
                    signature.push_str(&self.text[t.span.start()..default.start()]);
                    signature.push_str(" = …");
                    skip = default.end();
                    defaults.next();
                    space = false;
                    continue;
                }
            }
            match t.kind {
                T::LeftBrace
                    if matches!(
                        node.kind,
                        H::Function { .. }
                            | H::Struct { .. }
                            | H::Enum { .. }
                            | H::Interface { .. }
                    ) =>
                {
                    break
                }
                T::Symbol(Symbol::Equal | Symbol::GreaterEqual)
                    if matches!(
                        node.kind,
                        H::Binding { .. } | H::DestructuringBinding { .. }
                    ) =>
                {
                    if t.kind == T::Symbol(Symbol::GreaterEqual) {
                        signature.push('>');
                    }
                    break;
                }
                T::Whitespace | T::NewLine | T::Comment => {
                    space = true;
                    continue;
                }
                T::Semicolon | T::Eof => break,
                _ => (),
            }
            if space && !signature.is_empty() {
                signature.push(' ');
            }
            space = false;
            let spelling = &self.text[t.span.start()..t.span.end().min(span.end())];
            if self
                .type_positions
                .contains(&(t.span.file(), t.span.start()))
                && self.hidden.contains(spelling)
                && !parameters
                    .iter()
                    .any(|(name, _)| self.hir.symbol(*name) == Some(spelling))
            {
                signature.push('…');
            } else {
                signature.push_str(spelling);
            }
        }
        Item {
            path: format!("{owner}::{name}"),
            signature,
            span,
            comments: self.comments(start),
        }
    }

    // Only standalone, contiguous /// lines immediately above a declaration attach.
    fn comments(&self, start: usize) -> Vec<Span> {
        let mut comments = vec![];
        let mut before = self.tokens[..start]
            .iter()
            .rev()
            .filter(|t| t.kind != T::Whitespace)
            .peekable();
        while before.next().is_some_and(|t| t.kind == T::NewLine) {
            let Some(t) = before.next() else { break };
            if t.kind != T::Comment
                || !self.text[t.span.start()..].starts_with("///")
                || before.peek().is_some_and(|t| t.kind != T::NewLine)
            {
                break;
            }
            comments.push(t.span);
        }
        comments.reverse();
        comments
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

impl Api {
    pub(super) fn generate(
        &self,
        mut sources: SourceDatabase,
        hir: &Module,
        format: RenderFormat,
        json: bool,
    ) -> Result<String, Failure> {
        let mut links = BTreeMap::new();
        for (i, item) in self.0.iter().enumerate() {
            links
                .entry(item.path.as_str())
                .and_modify(|index| *index = None)
                .or_insert(Some(i));
        }
        if json {
            use nova_diagnostics::json_string;
            let mut index = String::from(r#"{"schema":1,"language":"0.1","items":["#);
            for (i, item) in self.0.iter().enumerate() {
                // Apply the same link and example checks as for the HTML page.
                item.documentation(&mut String::new(), &mut sources, hir, &links, format)?;
                if i != 0 {
                    index.push(',');
                }
                let docs = item
                    .comments
                    .iter()
                    .map(|&span| comment(&sources, span))
                    .collect::<Result<Vec<_>, _>>()?
                    .join("\n");
                write!(index, r#"{{"anchor":"item-{i}","path":{},"signature":{},"start":{},"end":{},"documentation":{}}}"#,
                    json_string(&item.path), json_string(&item.signature), item.span.start(), item.span.end(), json_string(&docs)).unwrap();
            }
            index.push_str("]}\n");
            return Ok(index);
        }
        let mut html = String::from(
            r#"<!doctype html>
<html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>Nova 0.1 API</title>
<style>body{font:1rem/1.6 system-ui;max-width:64rem;margin:auto;padding:2rem;color:#182434}a{color:#165a83}section{border-top:1px solid #cad6df;padding:1rem 0}pre{white-space:pre-wrap;overflow-wrap:anywhere}h2{font-size:1.2rem}pre:first-of-type{background:#eef5fa;padding:1rem}</style>
<h1>Nova 0.1 API</h1>
<nav><ul>
"#,
        );
        for (i, item) in self.0.iter().enumerate() {
            writeln!(
                html,
                "<li><a href=\"#item-{i}\">{}</a></li>",
                escape(&item.path)
            )
            .unwrap();
        }
        html.push_str("</ul></nav>\n<main>\n");
        for (i, item) in self.0.iter().enumerate() {
            let line = sources
                .file(item.span.file())
                .map_err(internal)?
                .location(item.span.start())
                .map_err(internal)?
                .line;
            writeln!(html, "<section id=\"item-{i}\" data-start=\"{}\" data-end=\"{}\"><h2>{}</h2><small>Line {line}</small>\n<pre><code>{}</code></pre>",
                item.span.start(), item.span.end(), escape(&item.path), escape(&item.signature)).unwrap();
            item.documentation(&mut html, &mut sources, hir, &links, format)?;
            html.push_str("</section>\n");
        }
        html.push_str("</main></html>\n");
        Ok(html)
    }
}

impl Item {
    fn documentation(
        &self,
        html: &mut String,
        sources: &mut SourceDatabase,
        hir: &Module,
        links: &BTreeMap<&str, Option<usize>>,
        format: RenderFormat,
    ) -> Result<(), Failure> {
        let mut comments = self.comments.iter().copied();
        while let Some(span) = comments.next() {
            let text = comment(sources, span)?;
            if let Some(language) = text.trim().strip_prefix("```") {
                let nova = language.trim() == "nova";
                let mut example = String::new();
                loop {
                    let Some(next) = comments.next() else {
                        return source_failure(
                            sources,
                            span,
                            8301,
                            "unclosed documentation code block".into(),
                            format,
                        );
                    };
                    let text = comment(sources, next)?;
                    if text.trim() == "```" {
                        break;
                    }
                    example.push_str(text);
                    example.push('\n');
                }
                if nova {
                    check_example(sources, hir, span, &example, format)?;
                    html.push_str("<small>Nova 0.1</small>\n");
                }
                writeln!(html, "<pre><code>{}</code></pre>", escape(&example)).unwrap();
            } else if !text.is_empty() {
                let mut remaining = text;
                html.push_str("<p>");
                while let Some((before, rest)) = remaining.split_once("[`") {
                    let Some((name, after)) = rest.split_once("`]") else {
                        return source_failure(
                            sources,
                            span,
                            8301,
                            "unclosed API reference".into(),
                            format,
                        );
                    };
                    let mut target = links.get(name);
                    let mut scope = self.path.as_str();
                    while target.is_none() {
                        let Some((prefix, _)) = scope.rsplit_once("::") else {
                            break;
                        };
                        target = links.get(format!("{prefix}::{name}").as_str());
                        scope = prefix;
                    }
                    let Some(Some(index)) = target else {
                        return source_failure(
                            sources,
                            span,
                            8301,
                            format!("unresolved or ambiguous API reference: {name}"),
                            format,
                        );
                    };
                    write!(
                        html,
                        "{}<a href=\"#item-{index}\"><code>{}</code></a>",
                        escape(before),
                        escape(name)
                    )
                    .unwrap();
                    remaining = after;
                }
                writeln!(html, "{}</p>", escape(remaining)).unwrap();
            }
        }
        Ok(())
    }
}

fn comment(sources: &SourceDatabase, span: Span) -> Result<&str, Failure> {
    let raw = &sources.slice(span).map_err(internal)?[3..];
    Ok(raw.strip_prefix(' ').unwrap_or(raw))
}

fn check_example(
    sources: &mut SourceDatabase,
    hir: &Module,
    span: Span,
    text: &str,
    format: RenderFormat,
) -> Result<(), Failure> {
    if text.trim().is_empty() {
        return source_failure(
            sources,
            span,
            8301,
            "empty Nova documentation example".into(),
            format,
        );
    }
    if hir.units().len() >= nova_driver::MAX_MODULES {
        return source_failure(
            sources,
            span,
            8901,
            "documentation example exceeds module limit".into(),
            format,
        );
    }
    let source = sources.file(span.file()).map_err(internal)?;
    let line = source.location(span.start()).map_err(internal)?.line;
    let path = format!("{}#example-L{line}.nova", source.path().display());
    let file = sources.add(path, text.into()).map_err(internal)?;
    let lexed = nova_lexer::lex_v02(sources, file).map_err(internal)?;
    if lexed.has_errors() {
        return Err((1, render(sources, &lexed.diagnostics, format)?));
    }
    let parsed = nova_parser::parse_v02(sources, file, &nova_lexer::normalize_ends(&lexed.tokens))
        .map_err(internal)?;
    if parsed.has_errors() {
        return Err((1, render(sources, &parsed.diagnostics, format)?));
    }
    let client = nova_hir::lower(sources, &parsed.arena, parsed.root).map_err(internal)?;
    let bundle = hir.with_external_client(client).map_err(internal)?;
    frontend(sources, bundle, false, format)?;
    Ok(())
}
