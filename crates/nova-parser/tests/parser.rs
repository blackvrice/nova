use nova_ast::{AstNode, AstNodeId, NodeKind, Visitor};
use nova_lexer::{lex, normalize_ends, Lexed};
use nova_parser::{parse, parse_with_options, ParseInputError, Parsed, ParserOptions};
use nova_source::{FileId, SourceDatabase, SourceError};
use nova_syntax::{Symbol, TokenKind};

#[test]
fn p11_item_imports_aliases_visibility_and_existing_newline_rules() {
    let source="use\nhelpers::\nmath::add\nas\nplus\npublic func f(){}\ninternal const C=1\nprivate func hidden(){}";
    let (sources, lexed, parsed) = run(source);
    assert!(!lexed.has_errors());
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    let imports = parsed
        .arena
        .iter()
        .filter(|(_, n)| matches!(n.kind, NodeKind::Import { .. }))
        .collect::<Vec<_>>();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].1.children.len(), 3);
    let NodeKind::Import {
        alias: Some(alias),
        keyword,
    } = imports[0].1.kind
    else {
        panic!("import alias")
    };
    assert_eq!(sources.slice(alias).unwrap(), "plus");
    assert_eq!(sources.slice(keyword).unwrap(), "use");
    assert_eq!(
        parsed
            .arena
            .iter()
            .filter(|(_, n)| matches!(n.kind, NodeKind::Visible { .. }))
            .count(),
        3
    );
}

#[test]
fn p11_excluded_import_forms_and_missing_tokens_recover_later_function() {
    for prefix in [
        "use lib",
        "use lib::",
        "use lib::x as",
        "use lib::{x,y}",
        "use lib::*",
        "public use lib::x",
        "public private const X=1",
        "use lib::x as y ",
    ] {
        let source = format!("{prefix} func later(){{}}");
        let (sources, _, parsed) = run(&source);
        assert!(parsed.has_errors(), "{prefix}");
        assert!(parsed.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::Function {name,..} if sources.slice(name).unwrap()=="later")),"{prefix}");
    }
    for source in ["func main(){use lib::x}", "public use lib::x"] {
        let (_, _, parsed) = run(source);
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|d| d.code.to_string() == "N1102"),
            "{source}"
        );
    }
    // P14 admits IDENT::IDENT syntactically. Only an Enum type/variant
    // resolves successfully; module-qualified values remain a semantic error.
    let (_, _, parsed) = run("func main(){lib::f()}");
    assert!(!parsed.has_errors());
    assert!(parsed
        .arena
        .iter()
        .any(|(_, n)| matches!(n.kind, NodeKind::VariantPath { .. })));
}

#[test]
fn p11_all_utf8_truncations_preserve_valid_source_ranges_without_panics() {
    let source =
        "use 도구::계산::합 as 더하기\npublic func main(){let x=더하기(1)}\nprivate const C=2";
    for end in (0..=source.len()).filter(|&i| source.is_char_boundary(i)) {
        let (sources, _, parsed) = run(&source[..end]);
        for (_, node) in parsed.arena.iter() {
            sources.slice(node.span).unwrap();
        }
        for d in parsed.diagnostics {
            sources.slice(d.primary.span).unwrap();
        }
    }
}

fn run(source: &str) -> (SourceDatabase, Lexed, Parsed) {
    let mut sources = SourceDatabase::default();
    let file = sources.add("test.nova", source.into()).unwrap();
    let lexed = lex(&sources, file).unwrap();
    let result = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    assert_spans(&sources, &result);
    (sources, lexed, result)
}

#[test]
fn p09_float_leaves_spelling_spans_and_truncation_recovery() {
    let source = "const X:double=1_000.25e-3;func main(){let y=-0.0;print(\"{X+1e2}\")}";
    let (sources, lexed, parsed) = run(source);
    assert!(!lexed.has_errors() && !parsed.has_errors());
    let spellings: Vec<_> = parsed
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::Float)
        .map(|(_, n)| sources.slice(n.span).unwrap())
        .collect();
    assert_eq!(spellings, ["1_000.25e-3", "0.0", "1e2"]);
    for at in 0..source.len() {
        let (_, _, parsed) = run(&source[..at]);
        assert!(parsed.arena.iter().next().is_some());
    }
}

fn assert_spans(sources: &SourceDatabase, parsed: &Parsed) {
    for (id, node) in parsed.arena.iter() {
        sources.slice(node.span).unwrap();
        for &child in &node.children {
            assert!(child.index() < id.index());
            let span = parsed.arena.get(child).unwrap().span;
            assert!(node.span.start() <= span.start() && span.end() <= node.span.end());
        }
        match node.kind {
            NodeKind::Function { name, .. }
            | NodeKind::Parameter { name, .. }
            | NodeKind::Binding { name, .. } => {
                sources.slice(name).unwrap();
            }
            _ => {}
        }
    }
    for diagnostic in &parsed.diagnostics {
        sources.slice(diagnostic.primary.span).unwrap();
        for secondary in &diagnostic.secondary {
            sources.slice(secondary.span).unwrap();
        }
    }
    for token in &parsed.synthetic_tokens {
        assert_eq!(token.span.start(), token.span.end());
        sources.slice(token.span).unwrap();
    }
}

#[test]
fn p08_character_leaves_and_recovery_preserve_exact_spans() {
    let (sources, lexed, parsed) =
        run("func f(x:char)->char{let a='가';let b='{';return '\\u{1F642}'}");
    assert!(!lexed.has_errors() && !parsed.has_errors());
    let leaves = parsed
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::Character)
        .map(|(_, n)| {
            assert!(n.children.is_empty());
            sources.slice(n.span).unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(leaves, ["'가'", "'{'", "'\\u{1F642}'"]);
    for literal in ["''", "'ab'", "'\\u{D800}'"] {
        let (sources, lexed, parsed) =
            run(&format!("func f(){{let a={literal}}} func later(){{}}"));
        assert!(lexed.has_errors());
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        assert!(parsed.arena.iter().any(|(_, n)| matches!(n.kind, NodeKind::Function { name, .. } if sources.slice(name).unwrap() == "later")));
    }
    let source = "func f(){let x='🙂'} func later(){}";
    for end in (0..=source.len()).filter(|&i| source.is_char_boundary(i)) {
        run(&source[..end]);
    }
    assert_pass(include_str!("../../../examples/characters.nova"));
}

fn assert_pass(source: &str) -> Parsed {
    let (_, lexed, parsed) = run(source);
    assert!(!lexed.has_errors(), "{:?}", lexed.diagnostics);
    assert!(
        !parsed.has_errors(),
        "{:?}\n{}",
        parsed.diagnostics,
        parsed.arena.dump()
    );
    assert!(parsed.synthetic_tokens.is_empty());
    parsed
}

#[test]
fn hello_and_stage_a_function_fixtures() {
    let parsed = assert_pass(include_str!("fixtures/pass/hello.nova"));
    assert_eq!(parsed.arena.dump(), include_str!("snapshots/hello.ast"));
    assert_eq!(
        parsed.arena.iter().map(|(_, n)| n.kind).collect::<Vec<_>>(),
        [
            NodeKind::Name,
            NodeKind::String,
            NodeKind::Call,
            NodeKind::ExpressionStatement,
            NodeKind::Block,
            NodeKind::Function {
                pure: None,
                no_panic: None,
                name: nova_source::Span::new(FileId::from_raw(0), 5, 9).unwrap(),
                parameters: 0,
                has_return_type: false
            },
            NodeKind::Root
        ]
    );
    assert_pass(include_str!("fixtures/pass/functions.nova"));
}

#[test]
fn expression_precedence_associativity_and_call_binding() {
    let parsed = assert_pass(
        "func main() { let x=1+2*3-4; let y=-f(1)(2); if x<3 && true || false { return () } }",
    );
    let binding = parsed
        .arena
        .iter()
        .find(|(_, n)| matches!(n.kind, NodeKind::Binding { .. }))
        .unwrap()
        .1;
    let subtraction = parsed.arena.get(*binding.children.last().unwrap()).unwrap();
    assert_eq!(subtraction.kind, NodeKind::Binary(Symbol::Minus));
    let addition = parsed.arena.get(subtraction.children[0]).unwrap();
    assert_eq!(addition.kind, NodeKind::Binary(Symbol::Plus));
    assert_eq!(
        parsed.arena.get(addition.children[1]).unwrap().kind,
        NodeKind::Binary(Symbol::Star)
    );
    let prefix = parsed
        .arena
        .iter()
        .find(|(_, n)| n.kind == NodeKind::Prefix(Symbol::Minus))
        .unwrap()
        .1;
    let outer_call = parsed.arena.get(prefix.children[0]).unwrap();
    assert_eq!(outer_call.kind, NodeKind::Call);
    assert_eq!(
        parsed.arena.get(outer_call.children[0]).unwrap().kind,
        NodeKind::Call
    );
    let condition = parsed
        .arena
        .iter()
        .find(|(_, n)| n.kind == NodeKind::If)
        .unwrap()
        .1;
    let or = parsed.arena.get(condition.children[0]).unwrap();
    assert_eq!(or.kind, NodeKind::Binary(Symbol::OrOr));
    assert_eq!(
        parsed.arena.get(or.children[0]).unwrap().kind,
        NodeKind::Binary(Symbol::AndAnd)
    );
}

fn shape(parsed: &Parsed, sources: &SourceDatabase) -> String {
    let mut output = String::new();
    for (_, node) in parsed.arena.iter() {
        let kind = match node.kind {
            NodeKind::Function {
                name,
                parameters,
                has_return_type,
                ..
            } => format!(
                "Function {} {parameters} {has_return_type}",
                sources.slice(name).unwrap()
            ),
            NodeKind::Parameter { name, .. } => {
                format!("Parameter {}", sources.slice(name).unwrap())
            }
            NodeKind::Binding { name, has_type, .. } => {
                format!("Binding {} {has_type}", sources.slice(name).unwrap())
            }
            kind => format!("{kind:?}"),
        };
        output.push_str(&format!("{kind} {:?}\n", node.children));
    }
    output
}

#[test]
fn newline_semicolon_and_boundary_have_the_same_syntax_shape() {
    let (left_sources, _, left) = run("func main() {\n let x=1\n print(x)\n return\n}\n");
    let (right_sources, _, right) = run("func main() { let x=1; print(x); return }");
    assert!(!left.has_errors());
    assert!(!right.has_errors());
    assert_eq!(shape(&left, &left_sources), shape(&right, &right_sources));
    let parsed = assert_pass("func main() { return\nprint(1) }");
    assert!(parsed
        .arena
        .iter()
        .any(|(_, n)| n.kind == NodeKind::Return && n.children.is_empty()));
}

#[test]
fn grouping_unit_simple_types_and_unknown_type_spelling() {
    let parsed = assert_pass("func f(x: Unknown,) -> () { let y: void=(); let z=(1+2); return y }");
    assert!(parsed
        .arena
        .iter()
        .any(|(_, n)| n.kind == NodeKind::UnitType));
    assert!(parsed.arena.iter().any(|(_, n)| n.kind == NodeKind::Group));
    // Parser does not decide whether Unknown exists or whether void binding is well typed.
}

#[test]
fn if_else_and_nested_string_interpolation() {
    let parsed = assert_pass("func main() { if true { print(\"a {f(\"b {1+2}\")} z\") } else if false { return } else { print(1) } }");
    assert_eq!(
        parsed
            .arena
            .iter()
            .filter(|(_, n)| n.kind == NodeKind::If)
            .count(),
        2
    );
    assert_eq!(
        parsed
            .arena
            .iter()
            .filter(|(_, n)| n.kind == NodeKind::InterpolatedString)
            .count(),
        2
    );
    assert_eq!(
        parsed
            .arena
            .iter()
            .filter(|(_, n)| n.kind == NodeKind::Interpolation)
            .count(),
        2
    );
}

#[test]
fn unicode_crlf_spans_and_source_anchors() {
    let source = "func 이름(값: int)\r\n{\r\nlet 결과=값+1\r\nprint(\"🙂 {결과}\")\r\n}\r\n";
    let (sources, lexed, parsed) = run(source);
    assert!(!lexed.has_errors());
    assert!(!parsed.has_errors());
    let function = parsed
        .arena
        .iter()
        .find_map(|(_, n)| {
            if let NodeKind::Function { name, .. } = n.kind {
                Some(name)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(sources.slice(function).unwrap(), "이름");
    assert_eq!(function.start(), 5);
    let reconstructed = lexed
        .tokens
        .iter()
        .map(|t| sources.slice(t.span).unwrap())
        .collect::<String>();
    assert_eq!(reconstructed, source);
}

#[test]
fn malformed_fixture_codes_and_exact_comparison_span() {
    let source = include_str!("fixtures/fail/chained.nova");
    let (_, _, parsed) = run(source);
    let diagnostic = parsed
        .diagnostics
        .iter()
        .find(|d| d.code.to_string() == "N1103")
        .unwrap();
    assert_eq!(diagnostic.primary.span.start(), source.rfind('<').unwrap());
    assert_eq!(
        diagnostic.primary.span.end(),
        source.rfind('<').unwrap() + 1
    );
    assert_eq!(
        diagnostic.secondary[0].span.start(),
        source.find('<').unwrap()
    );
    let (_, _, parsed) = run(include_str!("fixtures/fail/initializer.nova"));
    assert!(parsed.has_errors());
    assert!(parsed
        .diagnostics
        .iter()
        .any(|d| d.code.to_string() == "N1101"));
    assert!(parsed.arena.iter().any(|(_, n)| n.kind == NodeKind::Call));
}

#[test]
fn incomplete_parameter_and_missing_delimiter_are_synthetic() {
    for source in [
        "func f(x) {}",
        "func main( { print(1) }",
        "func main() { print(1",
        "func main()",
    ] {
        let (_, _, parsed) = run(source);
        assert!(parsed.has_errors(), "{source}");
        assert!(!parsed.synthetic_tokens.is_empty(), "{source}");
        assert!(parsed
            .diagnostics
            .iter()
            .any(|d| d.code.to_string() == "N1101"));
    }
    let (_, _, parsed) = run("func main() { print(1");
    assert!(parsed.diagnostics.iter().any(|d| !d.secondary.is_empty()));
}

#[test]
fn missing_brace_preserves_the_next_function() {
    let (sources, _, parsed) = run("func broken() { let x=1\nfunc later() { print(2) }");
    let names = parsed
        .arena
        .iter()
        .filter_map(|(_, node)| match node.kind {
            NodeKind::Function { name, .. } => Some(sources.slice(name).unwrap()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(names, ["broken", "later"]);
    assert!(parsed
        .synthetic_tokens
        .iter()
        .any(|t| t.kind == TokenKind::RightBrace));
}

#[test]
fn lambda_function_types_preserve_parameter_modes_and_return_types() {
    let parsed = assert_pass(
        "func f(){let g:func(int,change int,take Array<int>,)->int=lambda(a,change b,take c)=>a}",
    );
    assert!(parsed
        .arena
        .iter()
        .any(|(_, n)| n.kind == NodeKind::FunctionType && n.children.len() == 4));
    assert_pass("func f(x:func(func(int)->bool)->func()->int){}");
    for ty in [
        "func(int)",
        "func(,)->bool",
        "func(change)->int",
        "func(take change int)->int",
        "func()->",
    ] {
        let (_, _, parsed) = run(&format!("func f(){{let g:{ty}=lambda()=>1}}"));
        assert!(parsed.has_errors(), "{ty}");
    }
}

#[test]
fn lambda_headers_preserve_capture_and_parameter_modes_and_recover() {
    let parsed =
        assert_pass("func f(){let g=lambda [x, change y, take z,](a:int,b,)=>{y=a;return b}}");
    assert!(parsed.arena.iter().any(|(_, n)| matches!(
        n.kind,
        NodeKind::Lambda {
            captures: 3,
            explicit: true,
            ..
        }
    ) && n.children.len() == 6));
    assert_pass("func f(){let g=lambda () => lambda (x:int) => x+1}");
    for body in [
        "lambda () -> 1",
        "lambda []()=>1",
        "lambda [take]()=>1",
        "lambda (x:)=>x",
        "lambda (x=1)=>x",
        "lambda (x)=>",
    ] {
        let source = format!("func f(){{let g={body}}} func later(){{}}");
        let (sources, _, parsed) = run(&source);
        assert!(parsed.has_errors(), "{body}");
        assert!(parsed.arena.iter().any(|(_, n)| matches!(n.kind, NodeKind::Function {name,..} if sources.slice(name).unwrap()=="later")), "{body}");
    }
}

#[test]
fn unsupported_stage_features_are_not_silently_accepted() {
    for body in [
        "struct X {}",
        // Named calls are accepted by P17 and covered below.
        "let x=f<int>(1)",
        "(x)=1",
        "for x in xs { print(1) }",
    ] {
        let source = format!("func main() {{ {body}; print(2) }}\nfunc later() {{ print(3) }}");
        let (sources, _, parsed) = run(&source);
        assert!(parsed.has_errors(), "{body}");
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|d| matches!(d.code.to_string().as_str(), "N1102" | "N1103")),
            "{body}"
        );
        assert!(parsed.arena.iter().any(|(_, n)| matches!(n.kind, NodeKind::Function { name, .. } if sources.slice(name).unwrap() == "later")), "{body}");
    }
    for source in ["use std::*", "let x=1", "func f(change take x: int) {}"] {
        let (_, _, parsed) = run(source);
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|d| d.code.to_string() == "N1102"),
            "{source}"
        );
    }
}

#[test]
fn generic_function_parameters_have_original_source_spans() {
    let (sources, _, parsed) =
        run("public func choose<T, 상대,>(first: T, second: 상대) -> T { return first }");
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    let node = parsed
        .arena
        .iter()
        .find_map(|(_, node)| {
            matches!(
                node.kind,
                NodeKind::GenericFunction {
                    type_parameters: 2,
                    parameters: 2,
                    has_return_type: true,
                    ..
                }
            )
            .then_some(node)
        })
        .unwrap();
    let names = node.children[..2]
        .iter()
        .map(|id| {
            let NodeKind::TypeParameter { name } = parsed.arena.get(*id).unwrap().kind else {
                panic!("type parameter")
            };
            sources.slice(name).unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(names, ["T", "상대"]);
    assert!(run("func invalid<>(){}").2.has_errors());
    assert!(run("func invalid<T(){}").2.has_errors());
}

#[test]
fn array_and_index_syntax_preserves_precedence_and_recovers() {
    let (sources, _, parsed) =
        run("func f(){let empty=[/* gap */];let n=1+[\n [1,2,],\n [3,4]\n][0][1]*2}");
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    let nodes = parsed
        .arena
        .iter()
        .map(|(_, node)| node)
        .collect::<Vec<_>>();
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.kind == NodeKind::Array)
            .count(),
        4
    );
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.kind == NodeKind::Index)
            .count(),
        2
    );
    let plus = nodes
        .iter()
        .find(|node| node.kind == NodeKind::Binary(Symbol::Plus))
        .unwrap();
    let times = parsed.arena.get(plus.children[1]).unwrap();
    assert_eq!(times.kind, NodeKind::Binary(Symbol::Star));
    let outer_index = parsed.arena.get(times.children[0]).unwrap();
    assert_eq!(outer_index.kind, NodeKind::Index);
    assert_eq!(
        sources
            .slice(parsed.arena.get(outer_index.children[1]).unwrap().span)
            .unwrap(),
        "1"
    );

    for source in [
        "func f(){let x=[1,2}\nfunc later(){}",
        "func f(){let x=a[]}\nfunc later(){}",
    ] {
        let (sources, _, parsed) = run(source);
        assert!(parsed.has_errors(), "{source}");
        assert!(
            parsed.arena.iter().any(|(_, node)| matches!(
                node.kind,
                NodeKind::Function { name, .. } if sources.slice(name).unwrap() == "later"
            )),
            "{source}"
        );
    }
}

#[test]
fn mutable_binding_assignment_and_nested_loops_have_source_order() {
    let (sources, lexed, parsed) = run(include_str!("../../../examples/loops.nova"));
    assert!(!lexed.has_errors() && !parsed.has_errors());
    let bindings = parsed
        .arena
        .iter()
        .filter(|(_, n)| matches!(n.kind, NodeKind::Binding { mutable: true, .. }))
        .count();
    assert_eq!(bindings, 2);
    let assignments = parsed
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::Assignment)
        .map(|(_, n)| {
            sources
                .slice(parsed.arena.get(n.children[0]).unwrap().span)
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(assignments, ["index", "sum"]);
    assert_pass("func f(){var x:()=();while true {while false {break} if true {continue} x=()}}");
}

#[test]
fn local_const_bindings_keep_declaration_spans_and_classification() {
    let parsed = assert_pass(include_str!("../../../examples/constants.nova"));
    assert_eq!(
        parsed
            .arena
            .iter()
            .filter(|(_, n)| matches!(
                n.kind,
                NodeKind::Binding {
                    constant: true,
                    mutable: false,
                    ..
                }
            ))
            .count(),
        3
    );
    assert_pass("func f(){const unit:()=();if true {const x=1} while false {const x=2}}");
    let (a_sources, _, a) = run("func f(){\nconst x=1\nconst y=x+1\n}");
    let (b_sources, _, b) = run("func f(){const x=1;const y=x+1}");
    assert!(!a.has_errors() && !b.has_errors());
    assert_eq!(shape(&a, &a_sources), shape(&b, &b_sources));
}

#[test]
fn const_initializers_are_required_and_global_var_is_unsupported() {
    for (source, code) in [
        ("var x=1\nfunc later(){}", "N1102"),
        ("func f(){const x}\nfunc later(){}", "N1101"),
    ] {
        let (sources, _, parsed) = run(source);
        assert!(parsed
            .diagnostics
            .iter()
            .any(|d| d.code.to_string() == code));
        assert!(parsed.arena.iter().any(|(_, n)| matches!(n.kind,
            NodeKind::Function { name, .. } if sources.slice(name).unwrap() == "later")));
    }
}

#[test]
fn global_const_root_items_end_forms_and_annotation_are_preserved() {
    let parsed = assert_pass(include_str!("../../../examples/global_constants.nova"));
    let root = parsed.arena.get(parsed.root).unwrap();
    assert_eq!(root.children.len(), 5);
    assert!(matches!(
        parsed.arena.get(root.children[0]).unwrap().kind,
        NodeKind::Binding {
            constant: true,
            mutable: false,
            has_type: true,
            ..
        }
    ));
    let (a_sources, _, a) = run("const A=1\nfunc f(){}\nconst B:()=()\n");
    let (b_sources, _, b) = run("const A=1;func f(){}const B:()=()");
    assert!(!a.has_errors() && !b.has_errors());
    assert_eq!(shape(&a, &a_sources), shape(&b, &b_sources));
}

#[test]
fn malformed_global_const_recovers_at_next_declaration() {
    for source in [
        "const A\nconst B=2\nfunc later(){}",
        "const A=\nconst B=2\nfunc later(){}",
        "const A=1 const B=2\nfunc later(){}",
    ] {
        let (sources, _, parsed) = run(source);
        assert!(parsed.has_errors());
        assert!(
            parsed.arena.iter().any(|(_, n)| matches!(n.kind,
            NodeKind::Binding { name, constant: true, .. } if sources.slice(name).unwrap() == "B"))
        );
        assert!(parsed.arena.iter().any(|(_, n)| matches!(n.kind,
            NodeKind::Function { name, .. } if sources.slice(name).unwrap() == "later")));
    }
}

#[test]
fn loop_end_forms_and_jump_newlines_preserve_statement_shapes() {
    let (a_sources, _, a) = run("func f(){\nvar x=0\nwhile true\n{\nx=x+1\nbreak\nprint(x)\n}\n}");
    let (b_sources, _, b) = run("func f(){var x=0;while true {x=x+1;break;print(x)}}");
    assert!(!a.has_errors() && !b.has_errors());
    assert_eq!(shape(&a, &a_sources), shape(&b, &b_sources));
    assert_pass("func f(){while true {continue\nprint(1)}}");
}

#[test]
fn unsupported_assignment_and_jump_forms_preserve_later_functions() {
    assert_pass("func f(){x[0]=1;x[0].field=2;x.rows[indices[0]].field[0]=3}");
    for body in [
        "(x)=1",
        "f()=1",
        "x[0].field()=1",
        "x= y=1",
        "x+=1",
        "f(x=1)",
        "break 1",
        "continue label",
        "var x",
    ] {
        let source = format!("func f(){{{body}}} func later(){{}}");
        let (sources, _, parsed) = run(&source);
        assert!(parsed.has_errors(), "{body}");
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|d| d.code.to_string() == if body == "var x" { "N1101" } else { "N1102" }),
            "{body}: {:?}",
            parsed.diagnostics
        );
        assert!(parsed.arena.iter().any(|(_, n)| matches!(n.kind,
            NodeKind::Function { name, .. } if sources.slice(name).unwrap() == "later")));
    }
}

#[test]
fn truncated_and_deep_loop_sources_recover_with_bounded_nesting() {
    let source = "func f(){var x=0;while x<2 {x=x+1;if x==1 {continue}else{break}}} func later(){}";
    for end in 0..=source.len() {
        let (_, _, first) = run(&source[..end]);
        let (_, _, second) = run(&source[..end]);
        assert_eq!(first, second);
    }
    let source = format!(
        "func f(){{{}break{}}} func later(){{}}",
        "while true {".repeat(200),
        "}".repeat(200)
    );
    let (sources, _, parsed) = run(&source);
    assert!(parsed
        .diagnostics
        .iter()
        .any(|d| d.code.to_string() == "N8901"));
    assert!(parsed.arena.iter().any(|(_, n)| matches!(n.kind,
        NodeKind::Function { name, .. } if sources.slice(name).unwrap() == "later")));
}

#[derive(Default)]
struct Counter {
    visited: usize,
    errors: usize,
}
impl Visitor for Counter {
    fn visit(&mut self, _: AstNodeId, node: &AstNode) {
        self.visited += 1;
        self.errors += usize::from(node.kind == NodeKind::Error);
    }
}

#[test]
fn lexer_errors_are_preserved_without_duplicate_parser_diagnostics() {
    let (_, lexed, parsed) = run("func main() { let x=🙂 }");
    assert_eq!(lexed.diagnostics.len(), 1);
    assert!(parsed.diagnostics.is_empty());
    assert!(parsed.has_errors());
    let mut counter = Counter::default();
    parsed.arena.walk(parsed.root, &mut counter).unwrap();
    assert_eq!(counter.visited, parsed.arena.iter().len());
    assert_eq!(counter.errors, 1);
}

#[test]
fn invalid_stream_and_options_return_errors() {
    let mut sources = SourceDatabase::default();
    let file = sources.add("empty.nova", "".into()).unwrap();
    assert_eq!(
        parse(&sources, file, &[]),
        Err(ParseInputError::InvalidTokenStream)
    );
    assert_eq!(
        parse(&sources, FileId::from_raw(99), &[]),
        Err(ParseInputError::Source(SourceError::UnknownFile))
    );
    let lexed = lex(&sources, file).unwrap();
    for max_nesting in [0, 129, usize::MAX] {
        assert_eq!(
            parse_with_options(&sources, file, &lexed.tokens, ParserOptions { max_nesting }),
            Err(ParseInputError::InvalidOptions)
        );
    }
    let file = sources.add("bad.nova", "func main() {}\n".into()).unwrap();
    let raw = lex(&sources, file).unwrap();
    assert_eq!(
        parse(&sources, file, &raw.tokens),
        Err(ParseInputError::InvalidTokenStream)
    );
    let mut tokens = normalize_ends(&raw.tokens);
    tokens.swap(0, 1);
    assert_eq!(
        parse(&sources, file, &tokens),
        Err(ParseInputError::InvalidTokenStream)
    );
}

#[test]
fn configured_limit_and_interpolation_depth_are_checked() {
    let source = "func main() { let x=-(1) }";
    let mut sources = SourceDatabase::default();
    let file = sources.add("limit.nova", source.into()).unwrap();
    let raw = lex(&sources, file).unwrap();
    let parsed = parse_with_options(
        &sources,
        file,
        &normalize_ends(&raw.tokens),
        ParserOptions { max_nesting: 2 },
    )
    .unwrap();
    assert!(parsed
        .diagnostics
        .iter()
        .any(|d| d.notes.iter().any(|n| n.contains("2"))));
    assert_spans(&sources, &parsed);
    let source = "func main() { print(".to_owned()
        + &"\"{".repeat(2_000)
        + "value"
        + &"}\"".repeat(2_000)
        + ") }";
    let (_, _, parsed) = run(&source);
    assert!(parsed
        .diagnostics
        .iter()
        .any(|d| d.message.contains("nesting limit")));
}

#[test]
fn empty_and_all_truncated_prefixes_are_deterministic() {
    assert_pass("");
    let source = include_str!("fixtures/pass/functions.nova");
    for end in 0..=source.len() {
        let (_, _, first) = run(&source[..end]);
        let (_, _, second) = run(&source[..end]);
        assert_eq!(first, second, "prefix {end}");
    }
}

#[test]
fn deep_nesting_limits_and_large_flat_input_do_not_overflow() {
    for source in [
        format!(
            "func main() {{ let x={}1{} }}",
            "(".repeat(10_000),
            ")".repeat(10_000)
        ),
        format!("func main() {{ let x={}1 }}", "-".repeat(10_000)),
        format!(
            "func main() {{ {}return{} }}",
            "if true {".repeat(2_000),
            "}".repeat(2_000)
        ),
    ] {
        let (_, _, parsed) = run(&source);
        assert!(parsed
            .diagnostics
            .iter()
            .any(|d| d.message.contains("nesting limit")));
    }
    let source = format!("func main() {{ {} }}", "print(1);".repeat(10_000));
    assert_pass(&source);
}

#[test]
fn adversarial_token_sequences_always_make_progress() {
    let alphabet = [
        "func",
        "let",
        "if",
        "else",
        "return",
        "x",
        "int",
        "0",
        "true",
        "{",
        "}",
        "(",
        ")",
        ",",
        ":",
        ";",
        "\n",
        "=",
        "+",
        "<",
        "->",
        "\"x {y}\"",
        "🙂",
        "while",
        "lambda",
    ];
    let mut seed = 0x9418_57abu32;
    for _ in 0..1_000 {
        let mut source = String::from("func main() { ");
        for _ in 0..60 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            source.push_str(alphabet[seed as usize % alphabet.len()]);
            source.push(' ');
        }
        source.push_str("}\nfunc later() {}\n");
        let (_, _, first) = run(&source);
        let (_, _, second) = run(&source);
        assert_eq!(first, second);
    }
}

#[test]
fn p10_postfix_cast_precedence_spans_and_recovery() {
    let (_, _, comparison) = run("func f(){let a=x as int < y;let b=x as int<y;return\n1 as int}");
    assert!(!comparison.has_errors(), "{:?}", comparison.diagnostics);
    assert_eq!(
        comparison
            .arena
            .iter()
            .filter(|(_, n)| n.kind == NodeKind::Binary(Symbol::Less))
            .count(),
        2
    );
    assert!(comparison
        .arena
        .iter()
        .any(|(_, n)| n.kind == NodeKind::Return && n.children.is_empty()));

    let source="func f(){let a=-x as double;let b=x+y as int8;let c=f() as int as double;let d=x as int();let e=x\nas\nint;}";
    let (sources, lexed, parsed) = run(source);
    assert!(
        !lexed.has_errors() && !parsed.has_errors(),
        "{:?}",
        parsed.diagnostics
    );
    let casts: Vec<_> = parsed
        .arena
        .iter()
        .filter(|(_, n)| matches!(n.kind, NodeKind::Cast { .. }))
        .map(|(_, n)| sources.slice(n.span).unwrap())
        .collect();
    assert_eq!(
        casts,
        [
            "x as double",
            "y as int8",
            "f() as int",
            "f() as int as double",
            "x as int",
            "x\nas\nint"
        ]
    );
    let prefix = parsed
        .arena
        .iter()
        .find(|(_, n)| n.kind == NodeKind::Prefix(Symbol::Minus))
        .unwrap()
        .1;
    assert!(matches!(
        parsed.arena.get(prefix.children[0]).unwrap().kind,
        NodeKind::Cast { .. }
    ));
    for at in 0..source.len() {
        run(&source[..at]);
    }
    for malformed in [
        "func f(){let x=1 as;let y=2}",
        "func f(){let x=1 as } func g(){}",
        "func f(){let x=1 as int as;return}",
    ] {
        let (_, _, parsed) = run(malformed);
        assert!(parsed.has_errors());
    }
}

#[test]
fn p12_struct_fields_projection_paths_and_all_utf8_truncations() {
    let source="public struct 쌍\n{ public var x:int\nprivate let mark:char\n} func make()->쌍{return 쌍(1,'🙂')} func main(){var p=make();p.x=p.x+1;let v=make().x}";
    let (_, lexed, parsed) = run(source);
    assert!(
        !lexed.has_errors() && !parsed.has_errors(),
        "{:?}",
        parsed.diagnostics
    );
    for end in (0..=source.len()).filter(|&i| source.is_char_boundary(i)) {
        let (db, _, parsed) = run(&source[..end]);
        for (_, node) in parsed.arena.iter() {
            db.slice(node.span).unwrap();
        }
        for d in &parsed.diagnostics {
            db.slice(d.primary.span).unwrap();
        }
    }
    for source in [
        "struct P{let x:int=1}",
        "func main(){make().x=1}",
        "func main(){(p).x=1}",
    ] {
        assert!(run(source).2.has_errors(), "{source}");
    }
}

#[test]
fn initializer_parameters_and_spans() {
    let (sources, _, parsed) = run("struct P { private init(value: int) -> Result<P, int> {} }");
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    let member = parsed
        .arena
        .iter()
        .find_map(|(_, node)| match node.kind {
            NodeKind::Initializer {
                keyword,
                left_paren,
                right_paren,
                visibility_keyword,
                parameters: 1,
                has_return_type: true,
                ..
            } => Some((
                keyword,
                left_paren,
                right_paren,
                visibility_keyword.unwrap(),
            )),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        [member.0, member.1, member.2, member.3].map(|span| sources.slice(span).unwrap()),
        ["init", "(", ")", "private"]
    );
}

#[test]
fn p12_missing_struct_close_recovers_later_top_level_items() {
    let (sources, _, p) = run("struct P{let x:int func later(){} struct Other{}");
    assert!(p.has_errors());
    assert!(p.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::Function{name,..} if sources.slice(name).unwrap()=="later")));
    assert!(p.arena.iter().any(
        |(_, n)| matches!(n.kind,NodeKind::Struct{name, ..} if sources.slice(name).unwrap()=="Other")
    ));
}

#[test]
fn p13_tuple_forms_selectors_preserve_numeric_tokens_and_exact_subspans() {
    let source="func f(p:((int,),bool))->(int,){var t=((1,),true);t.0.0=t.0.0+1;let x=(t.0).0;let r=0.1;print(\"🙂 {x}\");return (x,)}";
    let (db, lexed, parsed) = run(source);
    assert!(
        !lexed.has_errors() && !parsed.has_errors(),
        "{:?}",
        parsed.diagnostics
    );
    assert!(lexed
        .tokens
        .iter()
        .any(|t| t.kind == TokenKind::Float && db.slice(t.span).unwrap() == "0.0"));
    let selectors = parsed
        .arena
        .iter()
        .filter_map(|(_, n)| {
            if let NodeKind::TupleProjection { index } = n.kind {
                Some(index)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(selectors.len(), 6);
    for span in selectors {
        assert_eq!(db.slice(span).unwrap(), "0");
        assert_eq!(span.end() - span.start(), 1);
    }
    assert_eq!(
        parsed
            .arena
            .iter()
            .filter(|(_, n)| n.kind == NodeKind::Tuple)
            .count(),
        3
    );
    for end in 0..=source.len() {
        if source.is_char_boundary(end) {
            let _ = run(&source[..end]);
        }
    }
}
#[test]
fn p13_bad_selector_spellings_and_tuple_recovery_are_bounded() {
    for selector in ["01", "0_1", "0x1", "0b1", "0.1e2", "-1", "00.1"] {
        let source = format!("func f(){{let t=((1,),);let x=t.{selector}}} func later(){{}}");
        let (db, _, parsed) = run(&source);
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|d| d.code.to_string() == "N1102"),
            "{selector}: {:?}",
            parsed.diagnostics
        );
        assert!(parsed.arena.iter().any(|(_,n)| matches!(n.kind,NodeKind::Function{name,..} if db.slice(name).unwrap()=="later")));
    }
    for target in ["(t).0", "f().0"] {
        let (_, _, parsed) = run(&format!("func f(){{var t=(1,);{target}=2}}"));
        assert!(parsed.has_errors());
    }
    let deep = format!("func f(p:{}int{}){{}}", "(".repeat(140), ",)".repeat(140));
    let (_, _, parsed) = run(&deep);
    assert!(parsed.has_errors());
}

#[test]
fn p14_enum_match_syntax_utf8_truncation_and_recovery() {
    let source="enum E{Empty;Data(int8,(int,bool));}func f(){match E::Data(1,(2,true)){E::Empty=>{},E::Data(x,_)=>{print(\"🙂{x}\")}}}func later(){}";
    let (_, lexed, parsed) = run(source);
    assert!(!lexed.has_errors());
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    for at in (0..=source.len()).filter(|&at| source.is_char_boundary(at)) {
        let (_, _, p) = run(&source[..at]);
        assert!(p.arena.iter().count() <= source.len() * 2);
    }
    for bad in [
        "enum E{}",
        "enum E{A();}",
        "enum E{public A;}",
        "enum E{A=1;}",
        "func f(){let x=match true{true=>{}}}",
    ] {
        let (_, _, p) = run(&format!("{bad}func later(){{}}"));
        assert!(p.has_errors(), "{bad}");
        assert!(p.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::Function{name,..} if n.span.start()>=bad.len() && name.start()>bad.len())),"{bad}\n{:?}",p.diagnostics);
    }
    // P25 extends this former P14 unsupported syntax; raw fixtures remain historical.
    assert!(!run("func f(){match true{true if false=>{},false=>{}}}")
        .2
        .has_errors());
    let deep = format!(
        "func f(){{{}{} }}",
        "match true{_=>{".repeat(140),
        "}}".repeat(140)
    );
    assert!(run(&deep).2.has_errors());
}

#[test]
fn p15_type_arguments_nullable_end_adapter_and_utf8_recovery() {
    let source="// 🙂\nfunc f(x:Result<Option<(int8,bool)>,int,>)->int??{let y:Option<int>=none\nlet n=2>=1\nmatch y{none=>{},Option::Some(v)=>{}}\nreturn Option::Some(none)}";
    let (db, lexed, p) = run(source);
    assert!(
        !lexed.has_errors() && !p.has_errors(),
        "{:?}",
        p.diagnostics
    );
    assert_eq!(
        lexed
            .tokens
            .iter()
            .filter(|t| t.kind == TokenKind::Symbol(nova_syntax::Symbol::GreaterEqual))
            .count(),
        2
    );
    assert!(p.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::GenericType { name } if db.slice(name).unwrap()=="Result")));
    for at in (0..=source.len()).filter(|&at| source.is_char_boundary(at)) {
        let (_, _, p) = run(&source[..at]);
        assert!(p.arena.iter().count() < source.len() * 3);
    }
    for bad in [
        "func f(x:Option<>){}",
        "func f(x:Result<int,,bool>){}",
        "func f(){let x=Option<int>::Some(1)}",
    ] {
        assert!(run(bad).2.has_errors(), "{bad}");
    }
    let deep = format!(
        "func f(x:{}int{}){{}}",
        "Option<".repeat(140),
        ">".repeat(140)
    );
    assert!(run(&deep).2.has_errors());
}

#[test]
fn p16_prefix_precedence_keyword_spans_and_utf8_recovery() {
    let source="// 🙂\nfunc f(){let a=try leaf()+1;let b=try try nested();let c=try leaf() as int8;let d=(try leaf()) as int8;let e=(try leaf()).x;return\ntry leaf()}";
    let (db, lexed, p) = run(source);
    assert!(
        !lexed.has_errors() && !p.has_errors(),
        "{:?}",
        p.diagnostics
    );
    let tries = p
        .arena
        .iter()
        .filter(|(_, n)| matches!(n.kind, NodeKind::Try { .. }))
        .collect::<Vec<_>>();
    assert!(tries
        .iter()
        .any(|(_, n)| db.slice(n.span).unwrap() == "try leaf()"));
    let outer = tries
        .iter()
        .find(|(_, n)| db.slice(n.span).unwrap() == "try try nested()")
        .unwrap()
        .1;
    assert!(matches!(
        p.arena.get(outer.children[0]).unwrap().kind,
        NodeKind::Try { .. }
    ));
    let cast = tries
        .iter()
        .find(|(_, n)| db.slice(n.span).unwrap() == "try leaf() as int8")
        .unwrap()
        .1;
    assert!(matches!(
        p.arena.get(cast.children[0]).unwrap().kind,
        NodeKind::Cast { .. }
    ));
    for (_, n) in tries {
        let NodeKind::Try { keyword } = n.kind else {
            unreachable!()
        };
        assert_eq!(db.slice(keyword).unwrap(), "try");
    }
    assert!(p
        .arena
        .iter()
        .any(|(_, n)| n.kind == NodeKind::Return && n.children.is_empty()));
    for at in (0..=source.len()).filter(|&at| source.is_char_boundary(at)) {
        let (_, _, p) = run(&source[..at]);
        assert!(p.arena.iter().len() < source.len() * 4);
    }
    let deep = format!("func f(){{let x={}1}}", "try ".repeat(140));
    assert!(run(&deep)
        .2
        .diagnostics
        .iter()
        .any(|d| d.code.to_string() == "N1102" && d.message.contains("nesting limit")));
    assert!(run("func f(){let x=try }").2.has_errors());
}

#[test]
fn p17_named_argument_spans_order_recovery_and_nesting() {
    let source="// 🙂\nfunc f(){let x=g(2,뒤 /* nested /* x */ */ : h(value:3),앞:\n1,);print(\"{g(value:1)}\")}";
    let (db, lexed, parsed) = run(source);
    assert!(
        !lexed.has_errors() && !parsed.has_errors(),
        "{:?}",
        parsed.diagnostics
    );
    let names = parsed
        .arena
        .iter()
        .filter_map(|(_, n)| match n.kind {
            NodeKind::NamedArgument { name, colon } => {
                assert_eq!(db.slice(colon).unwrap(), ":");
                assert_eq!(n.children.len(), 1);
                Some(db.slice(name).unwrap())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(names, ["value", "뒤", "앞", "value"]);
    for at in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        run(&source[..at]);
    }
    for source in [
        "func f(){g(value:)} func later(){}",
        "func f(){g(value:1,,)} func later(){}",
        "func f(){g(return:1)} func later(){}",
    ] {
        let (db, _, p) = run(source);
        assert!(p.has_errors());
        assert!(p.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::Function {name,..} if db.slice(name).unwrap()=="later")));
    }
    let deep = format!(
        "func f(){{let x={}1{}}}",
        "g(value:".repeat(140),
        ")".repeat(140)
    );
    assert!(run(&deep).2.has_errors());
}

#[test]
fn p18_default_parameter_spans_split_tokens_and_utf8_recovery() {
    let source = "func f(a:int8=1,b:Result<int8,bool>=Result::Success(7),c:string=\"가\",) {}";
    let (db, lexed, parsed) = run(source);
    assert!(
        !lexed.has_errors() && !parsed.has_errors(),
        "{:?}",
        parsed.diagnostics
    );
    let defaults = parsed
        .arena
        .iter()
        .filter_map(|(_, n)| match n.kind {
            NodeKind::DefaultValue { equals } => Some((n, equals)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(defaults.len(), 3);
    for (node, equals) in defaults {
        assert_eq!(db.slice(equals).unwrap(), "=");
        assert_eq!(node.span.start(), equals.start());
        assert_eq!(node.children.len(), 1);
        assert_eq!(
            node.span.end(),
            parsed.arena.get(node.children[0]).unwrap().span.end()
        );
    }
    for at in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        let (db, _, p) = run(&source[..at]);
        for d in &p.diagnostics {
            db.slice(d.primary.span).unwrap();
        }
        assert_eq!(p.arena.dump(), run(&source[..at]).2.arena.dump());
    }
    assert!(run("func f(x:int=){}func later(){}")
        .2
        .diagnostics
        .iter()
        .any(|d| d.code.to_string() == "N1101"));
}

#[test]
fn p19_range_loop_source_order_spans_end_recovery_and_utf8_prefixes() {
    let source = "func f(){for 値 in 0\nuntil\n3 {loop {break};continue}}";
    let (db, _, p) = run(source);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let n = p
        .arena
        .iter()
        .find(|(_, n)| matches!(n.kind, NodeKind::For { .. }))
        .unwrap()
        .1;
    let NodeKind::For {
        keyword,
        in_keyword,
        operator,
        inclusive,
        range,
    } = n.kind
    else {
        unreachable!()
    };
    assert_eq!(db.slice(keyword).unwrap(), "for");
    assert_eq!(db.slice(in_keyword).unwrap(), "in");
    assert_eq!(db.slice(operator).unwrap(), "until");
    assert!(!inclusive);
    assert_eq!(db.slice(range).unwrap(), "0\nuntil\n3");
    assert_eq!(n.children.len(), 4);
    assert!(matches!(
        p.arena.get(n.children[0]).unwrap().kind,
        NodeKind::Binder { .. }
    ));
    for end in (0..=source.len()).filter(|&i| source.is_char_boundary(i)) {
        let (db, _, p) = run(&source[..end]);
        assert_spans(&db, &p);
    }
    for bad in [
        "for _ in 0 until 1 {}",
        "for i in (1,2) {}",
        "for i in 0 until 1 through 2 {}",
        "loop",
        "for i:int in 0 until 1 {}",
    ] {
        let (db, _, p) = run(&format!("func f(){{{bad}}}func later(){{}}"));
        assert!(p.has_errors(), "{bad}");
        assert!(p.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::Function {name,..} if db.slice(name).unwrap()=="later")),"{bad}");
    }
}
#[test]
fn p19_loop_nesting_limit_and_flat_parser_host_stack() {
    let (_, _, p) = run(&format!(
        "func f(){{{}break{} }}func later(){{}}",
        "loop {".repeat(129),
        "}".repeat(129)
    ));
    assert!(p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"));
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let (_, _, p) = run(&format!(
                "func f(){{{} }}",
                "for i in 0 until 1 {loop {break}}".repeat(1024)
            ));
            assert!(!p.has_errors(), "{:?}", p.diagnostics);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn p20_postfix_exists_precedence_spans_end_and_utf8_recovery() {
    let source="func f(){let 값=!maybe() exists==true;let ok=(try fetch()) exists;let bad=try fetch() exists;let field=box.value exists;let tuple=pair.0 exists}";
    let (db, _, p) = run(source);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let nodes = p
        .arena
        .iter()
        .filter(|(_, n)| matches!(n.kind, NodeKind::Exists { .. }))
        .collect::<Vec<_>>();
    assert_eq!(nodes.len(), 5);
    for (_, n) in &nodes {
        let NodeKind::Exists { keyword } = n.kind else {
            unreachable!()
        };
        assert_eq!(db.slice(keyword).unwrap(), "exists");
        assert_eq!(n.children.len(), 1);
        assert_eq!(
            p.arena.get(n.children[0]).unwrap().span.start(),
            n.span.start()
        );
        assert_eq!(keyword.end(), n.span.end());
    }
    assert!(p
        .arena
        .iter()
        .any(|(_, n)| matches!(n.kind, NodeKind::Prefix(Symbol::Bang))
            && matches!(
                p.arena.get(n.children[0]).unwrap().kind,
                NodeKind::Exists { .. }
            )));
    assert!(p
        .arena
        .iter()
        .any(|(_, n)| matches!(n.kind, NodeKind::Try { .. })
            && matches!(
                p.arena.get(n.children[0]).unwrap().kind,
                NodeKind::Exists { .. }
            )));
    let (_, _, p) = run("func f(){let b=(x\n exists)\nlet c=x exists\nlet d=1}");
    assert!(!p.has_errors());
    for bad in [
        "func f(){let b=x\nexists}\nfunc later(){}",
        "func f(){let b=exists x}\nfunc later(){}",
        "func f(){let b=x;exists}\nfunc later(){}",
    ] {
        let (db, _, p) = run(bad);
        assert!(p.has_errors());
        assert!(p.diagnostics.iter().any(|d| d.code.to_string() == "N1102"));
        assert!(p.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::Function{name,..} if db.slice(name).unwrap()=="later")));
    }
    for at in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        let (db, _, p) = run(&source[..at]);
        for (_, n) in p.arena.iter() {
            db.slice(n.span).unwrap();
        }
        for d in p.diagnostics {
            db.slice(d.primary.span).unwrap();
        }
    }
}
#[test]
fn p20_flat_exists_chain_small_host_stack_and_nesting_budget() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let (_, _, p) = run(&format!("func f(){{let b=x{}}}", " exists".repeat(8192)));
            assert!(!p.has_errors());
            assert_eq!(
                p.arena
                    .iter()
                    .filter(|(_, n)| matches!(n.kind, NodeKind::Exists { .. }))
                    .count(),
                8192
            );
        })
        .unwrap()
        .join()
        .unwrap();
    let source = format!(
        "func f(){{loop{{let b={}x{} exists;break}}}}",
        "(".repeat(129),
        ")".repeat(129)
    );
    let (_, _, p) = run(&source);
    assert!(p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"));
}

#[test]
fn p21_alias_tokens_target_visibility_recovery_and_utf8_prefixes() {
    let source="// 한글 🙂\npublic type 이름 /* nested /* comment */ */ = Result<(int8,bool),int>?\nfunc later(){}";
    let (db, _, p) = run(source);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let alias = p
        .arena
        .iter()
        .find(|(_, n)| matches!(n.kind, NodeKind::TypeAlias { .. }))
        .unwrap()
        .1;
    let NodeKind::TypeAlias {
        keyword,
        name,
        equals,
        ..
    } = alias.kind
    else {
        unreachable!()
    };
    assert_eq!(db.slice(keyword).unwrap(), "type");
    assert_eq!(db.slice(name).unwrap(), "이름");
    assert_eq!(db.slice(equals).unwrap(), "=");
    assert_eq!(alias.children.len(), 1);
    assert_eq!(
        alias.span.end(),
        p.arena.get(alias.children[0]).unwrap().span.end()
    );
    for bad in [
        "type A<>=int\n",
        "type A=\n",
        "type A=func(int)->\n",
        "type A int\n",
        "type =int\n",
        "type A=Option<\n",
    ] {
        let (db, _, p) = run(&format!("{bad}func later(){{}}"));
        assert!(p.has_errors());
        assert!(p.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::Function{name,..} if db.slice(name).unwrap()=="later")),"{bad}");
    }
    for at in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        let (db, _, p) = run(&source[..at]);
        for (_, node) in p.arena.iter() {
            db.slice(node.span).unwrap();
        }
        for d in &p.diagnostics {
            db.slice(d.primary.span).unwrap();
        }
    }
}
#[test]
fn p21_alias_chain_parsing_small_stack_and_original_depth_budget() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let mut source = String::new();
            for n in 0..1024 {
                source.push_str(&format!("type A{n}=int\n"));
            }
            let (_, _, p) = run(&source);
            assert!(!p.has_errors());
            assert_eq!(
                p.arena
                    .iter()
                    .filter(|(_, n)| matches!(n.kind, NodeKind::TypeAlias { .. }))
                    .count(),
                1024
            );
        })
        .unwrap()
        .join()
        .unwrap();
    let (_, _, p) = run(&format!(
        "type A={}int{}\nfunc later(){{}}",
        "Option<".repeat(129),
        ">".repeat(129)
    ));
    assert!(p.has_errors());
    assert!(p.diagnostics.iter().any(|d| d.code.to_string() == "N1102"));
}

#[test]
fn p22_method_receiver_spans_member_order_and_utf8_truncation() {
    let source="// 한글 🙂\nstruct P{public var x:int;private func 名(self,a:int=1)->int{return self.x+a};let y:bool;func empty(self,){}}func main(){let p=P(1,true);p\n.empty()}";
    let (db, _, p) = run(source);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let (_, structure) = p
        .arena
        .iter()
        .find(|(_, n)| matches!(n.kind, NodeKind::Struct { .. }))
        .unwrap();
    assert!(matches!(
        p.arena.get(structure.children[0]).unwrap().kind,
        NodeKind::Field { .. }
    ));
    assert!(matches!(
        p.arena.get(structure.children[1]).unwrap().kind,
        NodeKind::Method { .. }
    ));
    assert!(matches!(
        p.arena.get(structure.children[2]).unwrap().kind,
        NodeKind::Field { .. }
    ));
    for (_, m) in p
        .arena
        .iter()
        .filter(|(_, n)| matches!(n.kind, NodeKind::Method { .. }))
    {
        let NodeKind::Method {
            keyword,
            left_paren,
            right_paren,
            receiver_comma,
            ..
        } = m.kind
        else {
            unreachable!()
        };
        assert_eq!(db.slice(keyword).unwrap(), "func");
        assert_eq!(db.slice(left_paren).unwrap(), "(");
        assert_eq!(db.slice(right_paren).unwrap(), ")");
        assert_eq!(db.slice(receiver_comma.unwrap()).unwrap(), ",");
        let recv = p.arena.get(m.children[0]).unwrap();
        assert!(matches!(recv.kind, NodeKind::Receiver { .. }));
        assert_eq!(db.slice(recv.span).unwrap(), "self");
        assert!(recv.children.is_empty());
    }
    for end in (0..=source.len()).filter(|&i| source.is_char_boundary(i)) {
        let (db, _, p) = run(&source[..end]);
        for (_, n) in p.arena.iter() {
            db.slice(n.span).unwrap();
        }
    }
}

#[test]
fn p24_nested_pattern_trailing_commas_and_separate_pattern_depth() {
    let source="func f(x:Option<(bool,bool)>){match x{Option::Some((true,flag,),)=>{},none=>{}}}func later(){}";
    let mut db = SourceDatabase::default();
    let file = db.add("p24", source.into()).unwrap();
    let l = lex(&db, file).unwrap();
    let tokens = normalize_ends(&l.tokens);
    let p = parse(&db, file, &tokens).unwrap();
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    assert!(p
        .arena
        .iter()
        .any(|(_, n)| n.kind == NodeKind::PatternTuple));
    for depth in [127, 128, 129] {
        let source = format!(
            "func f(){{match true{{{}true{}=>{{}}}}}}",
            "E::A(".repeat(depth),
            ")".repeat(depth)
        );
        let mut db = SourceDatabase::default();
        let file = db.add("deep", source).unwrap();
        let l = lex(&db, file).unwrap();
        let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
        assert_eq!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"),
            depth == 129,
            "depth {depth}: {:?}",
            p.diagnostics
        );
    }
}

#[test]
fn p25_guard_ast_end_recovery_and_expression_shapes() {
    for source in [
        "func f(){match true{flag if\n flag &&\n true\n =>{},_=>{}}}",
        "func f(){match (true,()){(flag,()) if flag=>{},_=>{}}}",
    ] {
        let (_, l, p) = run(source);
        assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
        assert!(p
            .arena
            .iter()
            .any(|(_, n)| matches!(n.kind, NodeKind::MatchGuard { .. }) && n.children.len() == 1));
        assert!(p
            .arena
            .iter()
            .any(|(_, n)| n.kind == NodeKind::Arm && n.children.len() == 3));
    }
    for source in [
        "func f(){match true{flag\nif true=>{},_=>{}}}",
        "func f(){match true{flag if=>{},_=>{}}}",
        "func f(){match true{flag if true if false=>{},_=>{}}}",
    ] {
        let (_, _, p) = run(&format!("{source}func later(){{}}"));
        assert!(p.has_errors());
        assert!(p.arena.iter().any(|(_,n)|matches!(n.kind,NodeKind::Function{name,..} if n.span.start()>=source.len()&&name.start()>source.len())));
    }
}

#[test]
fn p26_destructuring_grammar_punctuation_end_recovery_and_depth() {
    for source in [
        "func f(){let(a,b):(int8,bool)=(1,true);let ()=();let E::One((x,),())=v;let _=1}",
        "func f(){let(\n a,\n b,\n)=\n(1,2)}",
        "func f(){let E::One(x):Option<int8>=v}",
    ] {
        let (db, l, p) = run(source);
        assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
        for (_, n) in p.arena.iter() {
            if let NodeKind::DestructuringBinding {
                keyword,
                colon,
                equals,
                ..
            } = n.kind
            {
                assert_eq!(db.slice(keyword).unwrap(), "let");
                assert_eq!(db.slice(equals).unwrap(), "=");
                if let Some(c) = colon {
                    assert_eq!(db.slice(c).unwrap(), ":");
                }
            }
        }
    }
    assert!(!run("func f(){let(x)=1}").2.has_errors());
    for source in [
        "func f(){let(x) if true=1}",
        "func f(){let(a,b) if true=(1,2)}",
    ] {
        let (_, _, p) = run(&format!("{source}func later(){{}}"));
        assert!(p.diagnostics.iter().any(|d| d.code.to_string() == "N1102"));
        assert!(p
            .arena
            .iter()
            .any(|(_, n)| matches!(n.kind, NodeKind::Function { .. })
                && n.span.start() >= source.len()));
    }
    for depth in [127, 128, 129] {
        let text = format!(
            "func f(){{let {}x{}=v}}",
            "E::A(".repeat(depth),
            ")".repeat(depth)
        );
        let (_, _, p) = run(&text);
        assert_eq!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"),
            depth == 129
        );
    }
}

#[test]
fn p26_excluded_parameter_for_assignment_global_and_let_else_are_rejected() {
    for source in [
        "func f((a,b):(int,int)){}",
        "func f(){for (a,b) in 0 until 2{}}",
        "func f(){(a,b)=(1,2)}",
        "let (a,b)=(1,2)",
        "var(a,b)=(1,2)", // P29 permits global const, keeps global var excluded.
        "func f(){let(a,b)=(1,2) else {}}",
    ] {
        let (_, _, p) = run(source);
        assert!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N1102"),
            "{source}: {:?}",
            p.diagnostics
        );
    }
}

#[test]
fn p27_var_ast_flags_annotation_end_prefix_and_const_recovery() {
    let source="func f(){var(値,flag):(int8,bool)=(7,true);var E::Only=E::Only;var ()=();let(n,_)=(1,2);var _=9}func later(){}";
    let (db, _, p) = run(source);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let flags = p
        .arena
        .iter()
        .filter_map(|(_, n)| {
            if let NodeKind::DestructuringBinding {
                mutable, keyword, ..
            } = n.kind
            {
                Some((mutable, db.slice(keyword).unwrap()))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        flags,
        [(true, "var"), (true, "var"), (true, "var"), (false, "let")]
    );
    for at in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        let (db, _, p) = run(&source[..at]);
        for (_, n) in p.arena.iter() {
            db.slice(n.span).unwrap();
        }
    }
    assert!(!run("func f(){var(x)=1}").2.has_errors());
    for s in [
        "func f(){var(a,b) if true=(1,2)}",
        "func f(){var(x) if true=1}",
    ] {
        let (_, _, p) = run(&format!("{s}func later(){{}}"));
        assert!(p.diagnostics.iter().any(|d| d.code.to_string() == "N1102"));
        assert!(
            p.arena
                .iter()
                .any(|(_, n)| matches!(n.kind, NodeKind::Function { .. })
                    && n.span.start() >= s.len())
        );
    }
    let (_, _, p) = run("func f(){var(\n a,b,\n):(int8,bool)=\n (1,true)}");
    assert!(!p.has_errors());
}

#[test]
fn p28_const_pattern_flags_prefix_and_local_grammar() {
    let source="func f(){const(値,flag):(int8,bool)=(7,true);const E::Only=E::Only;const ()=();var(n,_)=(1,2);const _=9}func later(){}";
    let (db, _, p) = run(source);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let flags = p
        .arena
        .iter()
        .filter_map(|(_, n)| {
            if let NodeKind::DestructuringBinding {
                constant,
                mutable,
                keyword,
                ..
            } = n.kind
            {
                Some((constant, mutable, db.slice(keyword).unwrap()))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        flags,
        [
            (true, false, "const"),
            (true, false, "const"),
            (true, false, "const"),
            (false, true, "var")
        ]
    );
    for at in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        let (db, _, p) = run(&source[..at]);
        for (_, n) in p.arena.iter() {
            db.slice(n.span).unwrap();
        }
    }
    let (_, _, p) = run("func f(){const(\n a,b,\n):(int8,bool)=\n(1,true)}");
    assert!(!p.has_errors());
    assert!(!run("func f(){const(x)=1}").2.has_errors());
    for s in [
        "func f(){const(a,b) if true=(1,2)}",
        "func f(){const(x) if true=1}",
    ] {
        let (_, _, p) = run(s);
        assert!(p.diagnostics.iter().any(|d| d.code.to_string() == "N1102"));
    }
}
#[test]
fn p29_overrides_p28_global_rejection_preserves_later_items() {
    for text in [
        "const(a,b)=(1,2)",
        "public const(a,b)=(1,2)",
        "private const E::Only=E::Only",
    ] {
        let (_, _, p) = run(&format!("{text}\nfunc later(){{}}"));
        assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
        assert!(p
            .arena
            .iter()
            .any(|(_, n)| matches!(n.kind, NodeKind::Function { .. })
                && n.span.start() >= text.len()));
    }
}

#[test]
fn p31_literal_pattern_nodes_preserve_original_spelling_and_are_not_values() {
    let source = r"func f(ch:char){match ch{'A'=>{},'\u{41}' if false=>{},'🙂'=>{},_=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors());
    let spans = p
        .arena
        .iter()
        .filter_map(|(_, n)| {
            (n.kind == NodeKind::PatternCharacter).then_some(db.slice(n.span).unwrap())
        })
        .collect::<Vec<_>>();
    assert_eq!(spans, vec!["'A'", r"'\u{41}'", "'🙂'"]);
    for (source, expected) in [
        ("func f(){let('A',n)=('A',1)}", true),
        ("func f(){var('A',n)=('A',1)}", true),
        ("const('A',n)=('A',1)", true),
        ("func f(){let 'A'='A'}", false),
        ("func f(){match 1{1=>{}}}", true),
    ] {
        let (_, _, p) = run(source);
        assert_eq!(!p.has_errors(), expected, "{source}");
    }
}
#[test]
fn p31_every_utf8_prefix_recovers_deterministically() {
    let source = "func f(){match '🙂'{('A',x)=>{},'🙂' if true=>{},_=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}

#[test]
fn p32_integer_pattern_sign_digits_source_and_prefix_recovery() {
    let source = "func f(n:int8){match n{- /* comment */ 0x80=>{},0b1=>{},_=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors());
    let literals = p
        .arena
        .iter()
        .filter_map(|(_, n)| {
            if let NodeKind::PatternInteger { digits, minus } = n.kind {
                Some((
                    db.slice(digits).unwrap(),
                    minus.map(|s| db.slice(s).unwrap()),
                ))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(literals, vec![("0x80", Some("-")), ("0b1", None)]);
    for end in (0..=source.len()).filter(|p| source.is_char_boundary(*p)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
    for source in [
        "func f(){match 1{-=>{}}}",
        "func f(){match 1{+1=>{}}}",
        "func f(){match 1{-name=>{}}}",
        "func f(){let 1=1}",
    ] {
        assert!(run(source).2.has_errors(), "{source}");
    }
}
#[test]
fn p32_negative_integer_nested_patterns_preserve_trivia_and_end() {
    let source =
        "func f(){match(-7,'🙂'){(-\n/* sign */7,ch) if ch=='🙂'=>{},_=>{}}}func later(){}";
    let (_, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    assert!(p
        .arena
        .iter()
        .any(|(_, n)| matches!(n.kind, NodeKind::PatternInteger { minus: Some(_), .. })));
}

#[test]
fn p33_struct_patterns_head_trivia_empty_children_and_binding_contexts() {
    let source="struct Empty{}func f(){let Empty /* note */ ()=Empty();var P(x,y)=P(1,true);const P(a,b)=P(1,true);match P(1,true){P(1,true,)=>{},Empty()=>{},_=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    let heads = p
        .arena
        .iter()
        .filter_map(|(_, n)| {
            if let NodeKind::PatternStruct { name } = n.kind {
                Some((db.slice(name).unwrap(), n.children.len()))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        heads,
        vec![("Empty", 0), ("P", 2), ("P", 2), ("P", 2), ("Empty", 0)]
    );
    assert!(!run("const P(n)=P(1)").2.has_errors());
    assert!(run("func f(){let P(n)=}").2.has_errors());
}
#[test]
fn p33_struct_pattern_every_utf8_prefix_recovers_deterministically() {
    let source = "func f(){match p{Outer /* 🙂 */ (Inner('가',n),(),)=>{},_=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}

#[test]
fn p34_struct_field_labels_preserve_name_colon_trivia_and_parent_context() {
    let source="const P(b:flag,a:n)=P(1,true);func f(){let P(/*🙂*/ b /*note*/ : flag,a:n)=P(1,true);var P(n,b:flag)=P(1,true);match P(1,true){P(b:true,a:_)=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    let fields = p
        .arena
        .iter()
        .filter_map(|(_, n)| {
            if let NodeKind::PatternField { name, colon } = n.kind {
                Some((
                    db.slice(name).unwrap(),
                    db.slice(colon).unwrap(),
                    n.children.len(),
                ))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        fields,
        [
            ("b", ":", 1),
            ("a", ":", 1),
            ("b", ":", 1),
            ("a", ":", 1),
            ("b", ":", 1),
            ("b", ":", 1),
            ("a", ":", 1)
        ]
    );
    // P34 accepts the source that P33 previously rejected.
    assert!(!run("func f(){match P(1){P(n:_)=>{}}}").2.has_errors());
    let (db, _, parsed) = run("func f(){let P(값 /* note */ :,)=P(1)}");
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    let (field, name, colon) = parsed
        .arena
        .iter()
        .find_map(|(_, node)| match node.kind {
            NodeKind::PatternField { name, colon } => Some((node, name, colon)),
            _ => None,
        })
        .unwrap();
    let binder = parsed.arena.get(field.children[0]).unwrap();
    assert_eq!(binder.kind, NodeKind::Binder { name });
    assert_eq!(binder.span, name);
    assert_eq!(db.slice(name).unwrap(), "값");
    assert_eq!(db.slice(colon).unwrap(), ":");
    for text in [
        "func f(){match x{(a:n,_)=>{}}}",
        "func f(){match x{E::V(a:n)=>{}}}",
        "func f(){match x{E::V(a:)=>{}}}",
        "func f(){let P(_:)=P(1)}",
    ] {
        assert!(run(text).2.has_errors(), "{text}");
    }
}
#[test]
fn p34_named_struct_every_utf8_prefix_recovers_deterministically() {
    let source="func f(){let Outer(ch:'🙂',inner:Inner(flag:b,n:n))=x;match x{Outer(inner:Inner(n:1,flag:true),ch:'가')=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|at| source.is_char_boundary(*at)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}

#[test]
fn p35_struct_rest_adjacent_tokens_trailing_comma_and_parent_context() {
    let source =
        "const P(..)=P();func f(){let P(x,..,)=p;var P(n:x,..)=p;match p{P(/*🙂*/..)=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    let rest = p
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::PatternRest)
        .collect::<Vec<_>>();
    assert_eq!(rest.len(), 4);
    for (_, n) in rest {
        assert_eq!(db.slice(n.span).unwrap(), "..");
        assert!(n.children.is_empty());
    }
    assert!(!run("func f(){match P(1){P(..)=>{}}}").2.has_errors());
    for source in [
        "func f(){let P(..,..)=p}",
        "func f(){let P(. .)=p}",
        "func f(){let P(x:..)=p}",
    ] {
        assert!(run(source).2.has_errors(), "{source}");
    }
}
#[test]
fn p35_rest_utf8_prefix_recovery_is_deterministic() {
    let source =
        "func f(){let Outer(inner:Inner(n:n,..),/*🙂*/..)=x;match x{Outer(..,)=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|i| source.is_char_boundary(*i)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}

#[test]
fn p36_tuple_rest_spelling_trailing_comma_parent_context_and_history() {
    let source = "const(..)=(1,true);func f(){let(n,..,)=x;var(a,b,..)=x;match x{(/*🙂*/..)=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    let rest = p
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::PatternRest)
        .collect::<Vec<_>>();
    assert_eq!(rest.len(), 4);
    for (_, n) in rest {
        assert_eq!(db.slice(n.span).unwrap(), "..");
        assert!(n.children.is_empty());
    }
    assert!(!run("func f(){let(x,..)=p}").2.has_errors());
    for s in [
        "func f(){let(..,..)=x}",
        "func f(){let(. .)=x}",
        "func f(){let(n:..)=x}",
    ] {
        assert!(run(s).2.has_errors(), "{s}");
    }
}
#[test]
fn p36_tuple_rest_utf8_prefix_recovery_deterministic() {
    let source = "func f(){let((n,..),..)=x;match x{(('🙂',..),..,)=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|i| source.is_char_boundary(*i)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}
#[test]
fn p36_struct_and_tuple_pattern_nesting_128_129_are_bounded() {
    for tuple in [false, true] {
        for depth in [128, 129] {
            let mut pattern = "n".to_string();
            for _ in 0..depth {
                pattern = if tuple {
                    format!("({pattern},)")
                } else {
                    format!("S({pattern})")
                };
            }
            let source = format!("func f(){{match x{{{pattern}=>{{}}}}}}");
            let (_, _, p) = run(&source);
            assert_eq!(
                p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"),
                depth == 129,
                "tuple={tuple},depth={depth}"
            );
            if depth == 128 {
                assert!(!p.has_errors(), "{:?}", p.diagnostics);
            }
        }
    }
}

#[test]
fn p37_payload_rest_spelling_comma_parent_and_history() {
    let source="const E::V(..)=x;func f(){let E::V(n,..,)=x;var E::V(a,b,..)=x;match x{Option::Some(/*🙂*/..)=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    let rest = p
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::PatternRest)
        .collect::<Vec<_>>();
    assert_eq!(rest.len(), 4);
    for (_, n) in rest {
        assert_eq!(db.slice(n.span).unwrap(), "..");
        assert!(n.children.is_empty());
    }
    for s in [
        "func f(){match p{E::V(..)=>{}}}",
        "func f(){match x{E::V(..)=>{}}}",
    ] {
        assert!(!run(s).2.has_errors());
    }
    for s in [
        "func f(){let E::V(..,..)=x}",
        "func f(){let E::V(. .)=x}",
        "func f(){let E::V(n:x,..)=x}",
        "func f(){let E::V(..n)=x}",
    ] {
        assert!(run(s).2.has_errors(), "{s}");
    }
}
#[test]
fn p37_payload_rest_utf8_prefix_recovery_deterministic() {
    let source="func f(){let E::V((n,..),..)=x;match x{Option::Some(E::V('🙂',..),..,)=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|i| source.is_char_boundary(*i)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}
#[test]
fn p37_payload_rest_nesting_128_129_is_bounded() {
    for depth in [128, 129] {
        let mut pattern = "n".to_string();
        for _ in 0..depth {
            pattern = format!("E::V({pattern},..)");
        }
        let source = format!("func f(){{match x{{{pattern}=>{{}}}}}}");
        let (_, _, p) = run(&source);
        assert_eq!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"),
            depth == 129
        );
        if depth == 128 {
            assert!(!p.has_errors(), "{:?}", p.diagnostics);
        }
    }
}

#[test]
fn p38_tuple_middle_rest_spelling_comma_context_history_and_trailing_only_others() {
    let source =
        "const(..,N)=x;func f(){let(n,..,c,)=x;var(..,a,b)=x;match x{(true,/*🙂*/..,false)=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    let rest = p
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::PatternRest)
        .collect::<Vec<_>>();
    assert_eq!(rest.len(), 4);
    for (_, n) in rest {
        assert_eq!(db.slice(n.span).unwrap(), "..");
        assert!(n.children.is_empty());
    }
    assert!(!run("func f(){let(a,..,b)=x}").2.has_errors());
    for s in [
        "func f(){let(..,n,..)=x}",
        "func f(){let(n,..,..)=x}",
        "func f(){let(. .,n)=x}",
        "func f(){let(..,n:x)=x}",
        "func f(){let(..n)=x}",
    ] {
        assert!(run(s).2.has_errors(), "{s}");
    }
}
#[test]
fn p38_tuple_middle_rest_utf8_prefix_recovery_deterministic() {
    let source="func f(){let(..,(n,..,'🙂'))=x;match x{(true,..,Option::Some((..,c),..),)=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|i| source.is_char_boundary(*i)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}
#[test]
fn p38_tuple_middle_rest_nesting_128_129_is_bounded() {
    for depth in [128, 129] {
        let mut pattern = "n".to_string();
        for _ in 0..depth {
            pattern = format!("(..,{pattern})");
        }
        let source = format!("func f(){{match x{{{pattern}=>{{}}}}}}");
        let (_, _, p) = run(&source);
        assert_eq!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"),
            depth == 129
        );
        if depth == 128 {
            assert!(!p.has_errors(), "{:?}", p.diagnostics);
        }
    }
}

#[test]
fn p39_payload_middle_rest_spelling_context_history_and_struct_trailing_policy() {
    let source="const E::V(..,N)=x;func f(){let E::V(n,..,c,)=x;var E::V(..,a,b)=x;match x{Option::Some(/*🙂*/..,v)=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    let rest = p
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::PatternRest)
        .collect::<Vec<_>>();
    assert_eq!(rest.len(), 4);
    for (_, n) in rest {
        assert_eq!(db.slice(n.span).unwrap(), "..");
        assert!(n.children.is_empty());
    }
    assert!(!run("func f(){let E::V(a,..,b)=x}").2.has_errors());
    for s in [
        "func f(){let E::V(..,n,..)=x}",
        "func f(){let E::V(n,..,..)=x}",
        "func f(){let E::V(. .,n)=x}",
        "func f(){let E::V(..,n:x)=x}",
        "func f(){let E::V(..n)=x}",
    ] {
        assert!(run(s).2.has_errors(), "{s}");
    }
}
#[test]
fn p39_payload_middle_rest_utf8_prefix_recovery_deterministic() {
    let source="func f(){let E::V(..,(n,..,'🙂'))=x;match x{Option::Some(..,E::V(true,..,c),)=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|i| source.is_char_boundary(*i)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}
#[test]
fn p39_payload_middle_rest_nesting_128_129_is_bounded() {
    for depth in [128, 129] {
        let mut pattern = "n".to_string();
        for _ in 0..depth {
            pattern = format!("E::V(..,{pattern})");
        }
        let source = format!("func f(){{match x{{{pattern}=>{{}}}}}}");
        let (_, _, p) = run(&source);
        assert_eq!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"),
            depth == 129
        );
        if depth == 128 {
            assert!(!p.has_errors(), "{:?}", p.diagnostics);
        }
    }
}

#[test]
fn p40_struct_middle_rest_spelling_context_and_history() {
    let source="const S(..,n:N)=x;func f(){let S(n,..,ch,)=x;var S(c:ch,..,n:n)=x;match x{S(/*🙂*/..,n:n)=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
    let rest = p
        .arena
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::PatternRest)
        .collect::<Vec<_>>();
    assert_eq!(rest.len(), 4);
    for (_, n) in rest {
        assert_eq!(db.slice(n.span).unwrap(), "..");
        assert!(n.children.is_empty());
    }
    for s in [
        "func f(){let P(..,x)=p}",
        "func f(){let P(a,..,b)=x}",
        "func f(){let S(a,..,b)=x}",
    ] {
        assert!(!run(s).2.has_errors());
    }
    for s in [
        "func f(){let S(..,n,..)=x}",
        "func f(){let S(. .,n)=x}",
        "func f(){let S(n:..)=x}",
        "func f(){let S(..n)=x}",
    ] {
        let p = run(s).2;
        assert!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N1102"),
            "{s}"
        );
    }
}
#[test]
fn p40_struct_middle_rest_utf8_prefix_recovery_deterministic() {
    let source="func f(){let S(..,(n,..,'🙂'))=x;match x{S(a:x,..,c:Option::Some(..,y),)=>{}}}func later(){}";
    for end in (0..=source.len()).filter(|i| source.is_char_boundary(*i)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
}
#[test]
fn p40_struct_middle_rest_nesting_128_129() {
    for depth in [128, 129] {
        let mut pattern = "n".to_string();
        for _ in 0..depth {
            pattern = format!("S(..,{pattern})");
        }
        let (_, _, p) = run(&format!("func f(){{match x{{{pattern}=>{{}}}}}}"));
        assert_eq!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"),
            depth == 129
        );
        if depth == 128 {
            assert!(!p.has_errors());
        }
    }
}

#[test]
fn p41_float_pattern_sign_digits_source_and_prefix_recovery() {
    let source = "func f(n:double){match n{- /* comment */ 1.5=>{},1e-3=>{},_=>{}}}";
    let (db, l, p) = run(source);
    assert!(!l.has_errors() && !p.has_errors());
    let literals = p
        .arena
        .iter()
        .filter_map(|(_, n)| {
            if let NodeKind::PatternFloat { digits, minus } = n.kind {
                Some((
                    db.slice(digits).unwrap(),
                    minus.map(|s| db.slice(s).unwrap()),
                ))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(literals, vec![("1.5", Some("-")), ("1e-3", None)]);
    for end in (0..=source.len()).filter(|p| source.is_char_boundary(*p)) {
        let (_, _, a) = run(&source[..end]);
        let (_, _, b) = run(&source[..end]);
        assert_eq!(a.arena.dump(), b.arena.dump());
        assert_eq!(a.diagnostics, b.diagnostics);
    }
    for source in [
        "func f(){match 1{-=>{}}}",
        "func f(){match 1{+1=>{}}}",
        "func f(){match 1{-name=>{}}}",
        "func f(){let 1=1}",
    ] {
        assert!(run(source).2.has_errors(), "{source}");
    }
}

#[test]
fn p41_float_pattern_nested_rest_nesting_128_129() {
    for depth in [128, 129] {
        let mut pattern = "-1.5".to_string();
        for _ in 0..depth {
            pattern = format!("S(..,{pattern})");
        }
        let (_, _, p) = run(&format!("func f(){{match x{{{pattern}=>{{}}}}}}"));
        assert_eq!(
            p.diagnostics.iter().any(|d| d.code.to_string() == "N8901"),
            depth == 129
        );
        if depth == 128 {
            assert!(!p.has_errors());
        }
    }
}
#[test]
fn p41_float_pattern_unsupported_forms_and_end_trivia() {
    let source = "func f(){match(1.5,true){(-\n/*🙂*/1.5,flag) if flag=>{},_=>{}}}func later(){}";
    assert!(!run(source).2.has_errors());
    for s in [
        "func f(){match x{+1.5=>{}}}",
        "func f(){match x{-(1.5)=>{}}}",
        "func f(){match x{1.5 as double=>{}}}",
        "func f(){let 1.5=1.5}",
    ] {
        assert!(run(s).2.has_errors(), "{s}");
    }
}

#[test]
fn explicit_integer_format_follows_the_complete_expression() {
    for (part, valid) in [
        ("n:01", true),
        ("f(n: 2):064", true),
        ("true ? 1 : 2:04", true),
        ("n:00", false),
        ("n:065", false),
        ("n:004", false),
        ("n:4", false),
        ("n: 04", false),
        ("n:04 ", false),
        ("n:0x4", false),
        ("n:width", false),
    ] {
        let mut sources = SourceDatabase::default();
        let text = format!(r#"func main(){{let s=$"{{{part}}} tail {{n}}"}}"#);
        let file = sources.add("width.nova", text).unwrap();
        let tokens = nova_lexer::lex_v02(&sources, file).unwrap();
        let parsed =
            nova_parser::parse_v02(&sources, file, &nova_lexer::normalize_ends(&tokens.tokens))
                .unwrap();
        assert_eq!(
            !parsed.has_errors(),
            valid,
            "{part}: {:?}",
            parsed.diagnostics
        );
        assert!(
            parsed
                .arena
                .iter()
                .any(|(_, node)| node.kind == NodeKind::Interpolation),
            "{part}"
        );
        assert_spans(&sources, &parsed);
    }
}

#[test]
fn explicit_interpolation_has_bounded_nesting_with_widths() {
    for depth in [3, 2000] {
        let mut db = SourceDatabase::default();
        let source = format!(
            "// nova: 0.2\nfunc main(){{let s={}1:04{}}}",
            "$\"{".repeat(depth),
            "}\"".repeat(depth)
        );
        let file = db.add("nested.nova", source).unwrap();
        let tokens = nova_lexer::lex_v02(&db, file).unwrap();
        let parsed =
            nova_parser::parse_v02(&db, file, &nova_lexer::normalize_ends(&tokens.tokens)).unwrap();
        if depth == 3 {
            assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        } else {
            assert!(parsed
                .diagnostics
                .iter()
                .any(|d| d.message.contains("nesting limit")));
        }
        assert_spans(&db, &parsed);
    }
}

#[test]
fn qualified_exists_and_postfix_exists_are_distinct() {
    let (db, _, p) = run(r#"func f(){let ok=File::exists("p");let present=maybe() exists}"#);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    assert!(p.arena.iter().any(|(_,n)| matches!(n.kind, NodeKind::VariantPath { name, .. } if db.slice(name).unwrap()=="exists")));
    assert!(p
        .arena
        .iter()
        .any(|(_, n)| matches!(n.kind, NodeKind::Exists { .. })));
    assert!(run("func f(){let exists=1}").2.has_errors());
}
