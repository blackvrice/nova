use nova_diagnostics::Diagnostic;
use nova_hir::{lower, HirKind, Module};
use nova_lexer::{lex, normalize_ends};
use nova_parser::parse;
use nova_resolve::{resolve, DefinitionKind, Resolution, Resolved};
use nova_source::SourceDatabase;
use nova_typecheck::{check, CheckError, Checked, ConstEvaluation, CONST_NODE_LIMIT};
use nova_types::{ConstValue, IntKind, ThreadSafety, Type};

const INTEGER_CASES: [(&str, Type, i128, i128); 8] = [
    ("int8", Type::Int8, -128, 127),
    ("uint8", Type::UInt8, 0, 255),
    ("int16", Type::Int16, -32768, 32767),
    ("uint16", Type::UInt16, 0, 65535),
    ("int32", Type::Int32, -2147483648, 2147483647),
    ("uint32", Type::UInt32, 0, 4294967295),
    (
        "int64",
        Type::Int64,
        -9223372036854775808,
        9223372036854775807,
    ),
    ("uint64", Type::UInt64, 0, 18446744073709551615),
];

#[test]
fn canonical_primitive_names_agree_across_lexer_resolver_and_type_checker() {
    let aliases_and_other_primitives = [
        ("int", Type::Int32),
        ("uint", Type::UInt32),
        ("byte", Type::UInt8),
        ("float32", Type::Float32),
        ("float64", Type::Float64),
        ("float", Type::Float32),
        ("double", Type::Float64),
        ("bool", Type::Bool),
        ("char", Type::Char),
        ("string", Type::String),
        ("void", Type::Unit),
    ];
    for (name, expected) in INTEGER_CASES
        .into_iter()
        .map(|(name, ty, _, _)| (name, ty))
        .chain(aliases_and_other_primitives)
    {
        assert!(nova_resolve::primitive_name(name), "{name}");
        let mut sources = SourceDatabase::default();
        let id = sources.add("primitive.nova", name.into()).unwrap();
        let lexed = lex(&sources, id).unwrap();
        assert_eq!(lexed.tokens[0].kind, nova_syntax::TokenKind::Identifier);
        let (_, resolved, checked) = pass(&format!("func probe(value:{name}){{}}"))
            .semantic
            .unwrap();
        let definition = resolved
            .definitions
            .iter()
            .position(|definition| definition.name == "probe")
            .unwrap();
        let signature = checked.signatures[definition].as_ref().unwrap();
        assert_eq!(
            checked.types.get(signature.parameters[0]),
            Some(expected),
            "{name}"
        );
    }
    assert!(nova_resolve::primitive_name("never"));
    assert_eq!(nova_syntax::Keyword::from_spelling("never"), None);
    assert_eq!(codes(&frontend("func probe(value:never){}")), ["N1102"]);
}

#[test]
fn p09_float_context_peer_precision_and_raw_operation_width() {
    pass(include_str!("../../../examples/floats.nova"));
    for (source, name, expected) in [
        ("func f(a:float){let b=a+1}", "b", Type::Float64),
        ("func f(a:float){let b=a+1.0}", "b", Type::Float32),
        ("func f(a:double){let b=(1.0+2.0)+a}", "b", Type::Float64),
        ("func f(a:int16){let b=a+1.0}", "b", Type::Float32),
        ("func f(a:int){let b=a+1.0}", "b", Type::Float64),
        ("func f(){let b=1.0+2.0}", "b", Type::Float32),
    ] {
        let (_, resolved, checked) = pass(source).semantic.unwrap();
        let index = resolved
            .definitions
            .iter()
            .position(|d| d.name == name)
            .unwrap();
        assert_eq!(
            checked.types.get(checked.definition_types[index]),
            Some(expected),
            "{source}"
        );
    }
    let (hir, _, checked) = pass("func f(a:float,b:float){let x:double=a+b;let y:double=a+1.0}")
        .semantic
        .unwrap();
    let expressions: Vec<_> = hir
        .nodes()
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n.kind, HirKind::Binary(_)))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        checked.types.get(checked.type_table[expressions[0]]),
        Some(Type::Float32)
    );
    assert_eq!(
        checked.coercions[expressions[0]].and_then(|ty| checked.types.get(ty)),
        Some(Type::Float64)
    );
    assert_eq!(
        checked.types.get(checked.type_table[expressions[1]]),
        Some(Type::Float64)
    );
    // Expected double reaches REAL leaves directly, even with a float peer.
    pass("func f(a:float)->double{return a+1e100}");
    let (hir, _, checked) = pass("func f(a:int8)->double{return a+1}").semantic.unwrap();
    let binary = hir
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::Binary(_)))
        .unwrap();
    assert_eq!(
        checked.types.get(checked.type_table[binary]),
        Some(Type::Int8)
    );
    assert_eq!(
        codes(&frontend("func f(){let a:float=1.0;let b=a+1e100}")),
        ["N2102"]
    );
}

#[test]
fn p09_all_conversion_sites_enforce_whole_type_precision() {
    for (name, ty, ..) in INTEGER_CASES {
        for (dest, p) in [("float", 24), ("double", 53)] {
            let kind = ty.integer().unwrap();
            let allowed = kind.bits() - u32::from(kind.signed()) <= p;
            for source in [
                format!("func f(x:{name}){{let a:{dest}=x}}"),
                format!("func f(x:{name}){{var a:{dest}=1.0;a=x}}"),
                format!("func f(x:{name})->{dest}{{return x}}"),
                format!("func f(x:{dest}){{}}func g(x:{name}){{f(x)}}"),
                format!("const A:{name}=1;const B:{dest}=A"),
            ] {
                if allowed {
                    pass(&source);
                } else {
                    assert_eq!(codes(&frontend(&source)), ["N2101"], "{source}");
                }
            }
        }
    }
    pass("func f(x:float)->double{var y:double=x;y=x;return y}const C:double=1");
    for source in [
        "func f(){let x:float=1}",
        "func f(a:float){let b:float=a+1}",
        "func f(x:double)->float{return x}",
        "const C:int=1.0",
        "const C:char=1.0",
        "const C:bool=1.0",
        "const C:string=1.0",
    ] {
        assert_eq!(codes(&frontend(source)), ["N2101"], "{source}");
    }
}

#[test]
fn p09_float_const_ieee_results_nan_zero_and_short_circuit() {
    use nova_types::{FloatKind, FloatValue};
    for (expr, kind, bits) in [
        ("1.0/0.0", FloatKind::F32, 0x7f800000),
        ("-1.0/0.0", FloatKind::F32, 0xff800000),
        ("0.0/0.0", FloatKind::F32, 0x7fc00000),
        ("-(0.0/0.0)", FloatKind::F32, 0x7fc00000),
        ("-0.0", FloatKind::F32, 0x80000000),
        ("-1e-1000", FloatKind::F32, 0x80000000),
        ("1e-45", FloatKind::F32, 1),
        ("3.4028235e38*2.0", FloatKind::F32, 0x7f800000),
    ] {
        let (value, _) = constant_value(&format!("const C={expr}"), "C");
        assert_eq!(
            value,
            ConstValue::Float(FloatValue::from_bits(kind, bits).unwrap()),
            "{expr}"
        );
    }
    for (expr, expected) in [
        ("N==N", false),
        ("N!=N", true),
        ("N<N", false),
        ("N<=N", false),
        ("N>N", false),
        ("N>=N", false),
        ("-0.0==0.0", true),
        ("false&&(1.0/0.0==0.0)", false),
    ] {
        assert_eq!(
            constant_value(&format!("const N:double=0.0/0.0;const C={expr}"), "C").0,
            ConstValue::Bool(expected)
        );
    }
    assert_eq!(constant_value("const C:double=1.0+2.0", "C").1, 3);
    assert_eq!(constant_value("const A:int16=2;const C:float=A", "C").1, 1);
}

#[test]
fn p09_negative_operators_conditions_literal_spans_and_const_permission() {
    for expr in [
        "1.0%2.0",
        "!1.0",
        "1.0&&true",
        "true||1.0",
        "1.0+'a'",
        "1.0==true",
    ] {
        assert_eq!(
            codes(&frontend(&format!("func f(){{let x={expr}}}"))),
            ["N2101"],
            "{expr}"
        );
    }
    for source in ["func f(){if 1.0{}}", "func f(){while 1.0{}}"] {
        assert_eq!(codes(&frontend(source)), ["N3001"]);
    }
    let result = frontend("func f(){let x:float=1e100}");
    assert_eq!(codes(&result), ["N2102"]);
    let diagnostic = &result.diagnostics()[0];
    assert_eq!(
        result.sources.slice(diagnostic.primary.span).unwrap(),
        "1e100"
    );
    assert_eq!(
        result.sources.slice(diagnostic.secondary[0].span).unwrap(),
        "float"
    );
    for source in [
        "func f(){var a:float=1.0;const C=a}",
        "func f()->float{return 1.0}const C=f()",
        "func f()->float{return 1.0}const C=false&&(f()==1.0)",
        "const C=\"{1.0}\"",
    ] {
        assert_eq!(codes(&frontend(source)), ["N3201"], "{source}");
    }
    assert_eq!(
        codes(&frontend("const A:float=B;const B:float=A")),
        ["N3202"]
    );
    assert_eq!(codes(&frontend("const A=false&&(A||1.0==0.0)")), ["N3202"]);
}

#[test]
fn p09_direct_float_literal_bits_match_rational_oracle_in_annotations() {
    for row in include_str!("../../../tools/tests/fixtures/float-literals.tsv").lines() {
        let row: Vec<_> = row.split('\t').collect();
        let ty = if row[0] == "32" { "float" } else { "double" };
        let source = format!("const C:{ty}={}", row[1]);
        let ConstValue::Float(value) = constant_value(&source, "C").0 else {
            panic!("float const")
        };
        assert_eq!(value.bits(), u64::from_str_radix(row[2], 16).unwrap());
    }
}

#[test]
fn p09_float_const_budget_counts_nodes_and_not_implicit_conversion() {
    let expression = std::iter::repeat("1.0")
        .take(5000)
        .collect::<Vec<_>>()
        .join("+");
    let (_, count) = constant_value(&format!("const C:double=({expression})"), "C");
    assert_eq!(count, CONST_NODE_LIMIT);
    assert_eq!(
        codes(&frontend(&format!("const C:double=(({expression}))"))),
        ["N3202"]
    );
}

#[test]
fn p08_char_binding_calls_returns_forward_const_and_scalar_comparisons() {
    pass(include_str!("../../../examples/characters.nova"));
    pass("func f(x:char)->char{var y:char=x;while y<'Z'{y='Z';continue};return (y)} func print(x:char)->char{return x} func g(){const print='a';let x=print}");
    for value in [
        0, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x10ffff, 0x378,
    ] {
        let source = format!(
            "const A:char=B;const B='\\u{{{value:X}}}';func f(){{const C:char=(A);let x:char=C}}"
        );
        assert_eq!(
            constant_value(&source, "A").0,
            ConstValue::Char(char::from_u32(value).unwrap())
        );
    }
    for (left, right) in [
        ('a', 'a'),
        ('a', 'b'),
        ('\u{d7ff}', '\u{e000}'),
        ('\u{10ffff}', '\0'),
    ] {
        for (op, expected) in [
            ("==", left == right),
            ("!=", left != right),
            ("<", left < right),
            ("<=", left <= right),
            (">", left > right),
            (">=", left >= right),
        ] {
            let source = format!("const A='\\u{{{:X}}}';const B='\\u{{{:X}}}';const C=A{op}B;func f(a:char,b:char)->bool{{return a{op}b}}", left as u32, right as u32);
            assert_eq!(constant_value(&source, "C").0, ConstValue::Bool(expected));
        }
    }
    assert_eq!(
        constant_value("const C=false&&('a'<'b'&&1/0==0)", "C").0,
        ConstValue::Bool(false)
    );
}

#[test]
fn p08_char_has_no_implicit_conversions_arithmetic_or_print_overload() {
    for (ty, value) in INTEGER_CASES.iter().map(|(name, ..)| (*name, "1")).chain([
        ("bool", "true"),
        ("string", "\"a\""),
        ("void", "()"),
    ]) {
        for source in [
            format!("func f(){{let x:{ty}='a'}}"),
            format!("func f(){{let x:char={value}}}"),
            format!("func f(x:char){{var y:{ty}={value};y=x}}"),
            format!("func f(x:{ty}){{var y:char='a';y=x}}"),
            format!("func f()->{ty}{{return 'a'}}"),
            format!("func f()->char{{return {value}}}"),
            format!("func f(x:{ty}){{}} func g(){{f('a')}}"),
            format!("func f(x:char){{}} func g(){{f({value})}}"),
            format!("const A:{ty}='a'"),
            format!("const A:char={value}"),
        ] {
            assert_eq!(codes(&frontend(&source)), ["N2101"], "{source}");
        }
        for op in ["==", "!=", "<", "<=", ">", ">="] {
            for expr in [format!("'a'{op}{value}"), format!("{value}{op}'a'")] {
                assert_eq!(
                    codes(&frontend(&format!("func f(){{let x={expr}}}"))),
                    ["N2101"],
                    "{expr}"
                );
            }
        }
    }
    for expr in [
        "'a'+'b'",
        "'a'-'b'",
        "'a'*'b'",
        "'a'/'b'",
        "'a'%'b'",
        "+'a'",
        "-'a'",
        "!'a'",
        "'a'&&'b'",
        "'a'||'b'",
        "print('a')",
    ] {
        assert_eq!(
            codes(&frontend(&format!("func f(){{{expr}}}"))),
            ["N2101"],
            "{expr}"
        );
    }
    assert_eq!(
        codes(&frontend("func f(){if 'a' {} while 'b' {}}")),
        ["N3001", "N3001"]
    );
    assert_eq!(codes(&frontend("func f(){let a='a';a='b'}")), ["N3004"]);
    assert_eq!(codes(&frontend("const print='a'")), ["N2002"]);
}

#[test]
fn p08_char_const_permission_cycles_and_budget_include_skipped_nodes() {
    for (source, code) in [
        ("func f(){let a='a';const b=a}", "N3201"),
        (
            "func f()->char{return 'a'} const C=false&&(f()=='a')",
            "N3201",
        ),
        ("const C=false&&('a'==1)", "N2101"),
        ("const C=true||(C&&'a'=='a')", "N3202"),
        ("const C=\"{'a'}\"", "N3201"),
    ] {
        assert_eq!(codes(&frontend(source)), [code], "{source}");
    }
    let chain = std::iter::repeat("'a'=='a'")
        .take(2500)
        .collect::<Vec<_>>()
        .join("&&");
    assert_eq!(
        constant_value(&format!("const C=({chain})"), "C"),
        (ConstValue::Bool(true), 10000)
    );
    assert_eq!(
        codes(&frontend(&format!("const C={chain}&&true"))),
        ["N3202"]
    );
    assert_eq!(
        codes(&frontend(&format!("const C=false&&({chain})"))),
        ["N3202"]
    );
}

#[test]
fn p07_all_integer_literal_boundaries_aliases_and_exact_range_spans() {
    for (name, ty, min, max) in INTEGER_CASES {
        let f = pass(&format!(
            "const MIN:{name}={min};const MAX:{name}={max};func f(x:{name})->{name}{{return x}}"
        ));
        let (_, resolved, checked) = f.semantic.unwrap();
        for (constant, expected) in [("MIN", min), ("MAX", max)] {
            let index = resolved
                .definitions
                .iter()
                .position(|d| d.name == constant)
                .unwrap();
            let ConstEvaluation::Value { value, .. } = &checked.const_values[index] else {
                panic!()
            };
            assert_eq!(value.ty(), ty);
            assert_eq!(value.integer().unwrap().value(), expected);
        }
        for value in [min - 1, max + 1] {
            let spelling = value.to_string();
            let f = frontend(&format!("const BAD:{name}={spelling}"));
            assert_eq!(codes(&f), ["N2102"], "{name}: {value}");
            assert_eq!(
                f.sources.slice(f.diagnostics()[0].primary.span).unwrap(),
                spelling
            );
            assert!(!f.diagnostics()[0].secondary.is_empty());
        }
        if min < 0 {
            assert_eq!(
                codes(&frontend(&format!("const BAD:{name}=-({})", -min))),
                ["N2102"]
            );
        } else {
            assert_eq!(codes(&frontend(&format!("const BAD:{name}=-0"))), ["N2102"]);
            assert_eq!(
                codes(&frontend(&format!("func f(x:{name}){{let y=-x}}"))),
                ["N2101"]
            );
        }
    }
    pass("const A:int=0x7fff_ffff;const B:uint=0xffff_ffff;const C:byte=0b1111_1111;const D:int64=-0x8000_0000_0000_0000;const E:uint64=0xffff_ffff_ffff_ffff;const F:uint16=0o177_777");
    assert_eq!(codes(&frontend("func f(){let x=2147483648}")), ["N2102"]);
    assert_eq!(
        codes(&frontend(&format!("const A:uint64={}", "9".repeat(10000)))),
        ["N2102"]
    );
}

#[test]
fn p07_all_typed_conversion_sites_and_binary_joins_follow_range_containment() {
    for (source, source_ty, min, max) in INTEGER_CASES {
        for (dest, dest_ty, dmin, dmax) in INTEGER_CASES {
            let allowed = min >= dmin && max <= dmax;
            for text in [
                format!("func f(x:{source}){{let y:{dest}=x}}"),
                format!("func f(x:{source})->{dest}{{return x}}"),
                format!("func g(x:{dest}){{}} func f(x:{source}){{g(x)}}"),
                format!("func f(x:{source}){{var y:{dest}=0;y=x}}"),
                format!("const A:{source}=1;const B:{dest}=A"),
            ] {
                let f = frontend(&text);
                assert_eq!(f.passed(), allowed, "{text}: {:?}", f.diagnostics());
                if !allowed {
                    assert_eq!(codes(&f), ["N2101"], "{text}");
                }
            }
            let common = [1, 0, 3, 2, 5, 4, 7, 6]
                .into_iter()
                .find(|&k| {
                    INTEGER_CASES[k].2 <= min.min(dmin) && INTEGER_CASES[k].3 >= max.max(dmax)
                })
                .map(|k| INTEGER_CASES[k].1);
            for op in ["+", "<", "=="] {
                let text = format!("func f(a:{source},b:{dest}){{let r=a{op}b}}");
                let f = frontend(&text);
                assert_eq!(f.passed(), common.is_some(), "{text}");
                if let Some(common) = common {
                    let (hir, _, checked) = f.semantic.unwrap();
                    let id = hir
                        .nodes()
                        .iter()
                        .position(|n| matches!(n.kind, HirKind::Binary(_)))
                        .unwrap();
                    assert_eq!(
                        checked.types.get(checked.type_table[id]),
                        Some(if op == "+" { common } else { Type::Bool })
                    );
                    for &child in &hir.nodes()[id].children {
                        let raw = checked.types.get(checked.type_table[child.0]).unwrap();
                        assert!(raw == source_ty || raw == dest_ty);
                        assert_eq!(
                            checked.types.get(
                                checked.coercions[child.0].unwrap_or(checked.type_table[child.0])
                            ),
                            Some(common)
                        );
                    }
                } else {
                    assert_eq!(codes(&f), ["N2101"]);
                }
            }
        }
    }
}

#[test]
fn p07_expected_peer_literal_subtrees_keep_typed_arithmetic_width() {
    pass(include_str!("../../../examples/integers.nova"));
    pass("func f(x:uint64)->uint64{return (1+(2*3))+x} func g(x:uint64)->bool{return (1+2)<x} func h(x:uint64)->bool{return x==(0+1)}");
    pass("func f(x:int8)->int64{return 2147483648+x} func g()->int64{return +(2147483648+1)}");
    let f = pass("func f(a:int8,b:int8){let x=a+1;let y:int64=a+1;let z:int64=(a+b)}");
    let (hir, _, checked) = f.semantic.unwrap();
    let binary: Vec<_> = hir
        .nodes()
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n.kind, HirKind::Binary(_)))
        .map(|(i, _)| checked.types.get(checked.type_table[i]).unwrap())
        .collect();
    assert_eq!(binary, [Type::Int8, Type::Int64, Type::Int8]);
    assert_eq!(codes(&frontend("func f(a:int8){let x=a+128}")), ["N2102"]);
    assert_eq!(
        codes(&frontend("func f(a:uint64){let x=a+(-1)}")),
        ["N2102"]
    );
    assert_eq!(
        codes(&frontend("func f(a:int8){let x:bool=a+1}")),
        ["N2101"]
    );
    assert_eq!(codes(&frontend("func f(){let x:int64=1+true}")), ["N2101"]);
}

#[test]
fn p07_const_checked_failures_normal_values_and_short_circuit() {
    for (name, _, min, max) in INTEGER_CASES {
        for expr in [
            format!("{max}+1"),
            format!("{max}*2"),
            format!("{min}-1"),
            "1/0".into(),
            "1%0".into(),
        ] {
            let f = frontend(&format!("const X:{name}={expr}"));
            assert_eq!(codes(&f), ["N3201"], "{name}:{expr}");
            assert_eq!(
                f.sources.slice(f.diagnostics()[0].primary.span).unwrap(),
                expr
            );
        }
        if min < 0 {
            for op in ["/", "%"] {
                assert_eq!(
                    codes(&frontend(&format!("const X:{name}=({min}){op}-1"))),
                    ["N3201"]
                );
            }
        }
        pass(&format!(
            "const X:{name}=7/3;const Y:{name}=7%3;const W:int64=0;const SAFE=true||(X/0==0)"
        ));
    }
    let f = pass(
        "const B:int16=A;const A:byte=255;const C:int64=B+1;const D:uint64=18446744073709551615/3",
    );
    let (_, resolved, checked) = f.semantic.unwrap();
    for (name, ty, expected) in [
        ("B", Type::Int16, 255),
        ("C", Type::Int64, 256),
        ("D", Type::UInt64, 6148914691236517205),
    ] {
        let i = resolved
            .definitions
            .iter()
            .position(|d| d.name == name)
            .unwrap();
        let ConstEvaluation::Value { value, .. } = &checked.const_values[i] else {
            panic!()
        };
        assert_eq!(value.ty(), ty);
        assert_eq!(value.integer().unwrap().value(), expected);
    }
    assert_eq!(
        codes(&frontend("const A:uint64=B;const B:uint64=A")),
        ["N3202"]
    );
    assert_eq!(
        codes(&frontend("const A:byte=1;const BAD=false&&(A+256==0)")),
        ["N2102"]
    );
    assert_eq!(
        codes(&frontend(
            "func f()->uint64{return 0} const BAD=true||(f()==0)"
        )),
        ["N3201"]
    );
}

#[test]
fn p07_coercions_do_not_charge_const_hir_budget() {
    let chain = (0..5000)
        .map(|i| if i % 2 == 0 { "A" } else { "B" })
        .collect::<Vec<_>>()
        .join("+");
    let source = format!("const A:int8=0;const B:uint8=0;const C:int64=({chain})");
    let (_, resolved, checked) = pass(&source).semantic.unwrap();
    let i = resolved
        .definitions
        .iter()
        .position(|d| d.name == "C")
        .unwrap();
    let ConstEvaluation::Value { value, nodes } = &checked.const_values[i] else {
        panic!()
    };
    assert_eq!(*nodes, 10000);
    assert_eq!(value.ty(), Type::Int64);
    assert!(checked.coercions.iter().flatten().count() > 2000);
    assert_eq!(
        codes(&frontend(&format!(
            "const A:int8=0;const B:uint8=0;const C:int64={chain}+A"
        ))),
        ["N3202"]
    );
}

struct Frontend {
    sources: SourceDatabase,
    upstream: Vec<Diagnostic>,
    semantic: Option<(Module, Resolved, Checked)>,
}
impl Frontend {
    fn diagnostics(&self) -> &[Diagnostic] {
        if let Some((_, _, checked)) = &self.semantic {
            &checked.diagnostics
        } else {
            &self.upstream
        }
    }
    fn passed(&self) -> bool {
        self.upstream.is_empty()
            && self
                .semantic
                .as_ref()
                .is_some_and(|(_, _, checked)| !checked.has_errors())
    }
}
fn frontend(source: &str) -> Frontend {
    let mut sources = SourceDatabase::default();
    let file = sources.add("test.nova", source.into()).unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let mut upstream = lexed.diagnostics;
    upstream.extend(parsed.diagnostics.iter().cloned());
    if !upstream.is_empty() || parsed.has_errors() {
        return Frontend {
            sources,
            upstream,
            semantic: None,
        };
    }
    let module = lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = resolve(&module);
    let checked = check(&module, &resolved).unwrap();
    for diagnostic in &checked.diagnostics {
        sources.slice(diagnostic.primary.span).unwrap();
        for label in &diagnostic.secondary {
            sources.slice(label.span).unwrap();
        }
    }
    Frontend {
        sources,
        upstream,
        semantic: Some((module, resolved, checked)),
    }
}
fn pass(source: &str) -> Frontend {
    let result = frontend(source);
    assert!(result.passed(), "{}\n{:?}", source, result.diagnostics());
    result
}
fn codes(result: &Frontend) -> Vec<String> {
    result
        .diagnostics()
        .iter()
        .map(|d| d.code.to_string())
        .collect()
}

#[test]
fn thread_safety_predicates_follow_fields_of_checked_types() {
    let (_, resolved, checked) = pass(
        r#"
struct Plain { var count: int }
struct Resource {
    let count: int
    drop { print("resource{self.count}") }
}
enum Mixed { Empty; Text(string) }
func f(scalar: bool, plain: Plain, tuple: (Plain, uint8), optional: Plain?,
       resource: Resource?, pair: (int, Resource?), choice: Mixed,
       result: Result<int, Resource>, text: string, array: Array<int>,
       reader: ReadOnlySpan<int>, writable: Span<int>) {}
"#,
    )
    .semantic
    .unwrap();
    for (name, sendable, shareable) in [
        ("scalar", true, true),
        ("plain", true, true),
        ("tuple", true, true),
        ("optional", true, true),
        ("resource", false, true),
        ("pair", false, true),
        ("choice", false, false),
        ("result", false, true),
        ("text", false, false),
        ("array", false, false),
        ("reader", false, false),
        ("writable", false, false),
    ] {
        let index = resolved
            .definitions
            .iter()
            .position(|definition| definition.name == name)
            .unwrap();
        assert_eq!(
            checked.thread_safety(checked.definition_types[index]),
            Some(ThreadSafety {
                sendable,
                shareable
            }),
            "{name}"
        );
    }
}

#[test]
fn thread_safety_predicates_preserve_type_recovery() {
    let (_, resolved, checked) = frontend("func f() { let value: Missing = 7 }")
        .semantic
        .unwrap();
    assert!(checked.has_errors());
    let index = resolved
        .definitions
        .iter()
        .position(|definition| definition.name == "value")
        .unwrap();
    assert_eq!(checked.thread_safety(checked.definition_types[index]), None);
}

#[test]
fn integer_range_patterns_preserve_arity_and_check_exact_coverage() {
    pass(include_str!(
        "../../../examples/integer_range_patterns.nova"
    ));
    pass("func f(n:uint64){match n{0 through 18446744073709551614=>{},18446744073709551615=>{}}}");
    pass("func f(n:int64){match n{-9223372036854775808 through 9223372036854775807=>{}}}");
    pass("func f(n:uint8){let (0 through 255)=n}");
    for (source, expected) in [
        (
            "func f(n:int8){match n{-128 through -1=>{},0 through 126=>{}}}",
            "N3101",
        ),
        (
            "func f(n:int8){match n{-128 through 0=>{},1 through 127=>{},-1 through 1=>{}}}",
            "N3102",
        ),
        (
            "func f(n:uint8){match n{0 through 255 if true=>{}}}",
            "N3101",
        ),
        ("func f(n:int8){let (0 through 1)=n}", "N3103"),
        ("func f(n:int8){match n{2 through 1=>{},_=>{}}}", "N2201"),
        ("func f(n:uint8){match n{0 through 256=>{},_=>{}}}", "N2102"),
        ("func f(n:bool){match n{0 through 1=>{},_=>{}}}", "N2101"),
    ] {
        assert_eq!(codes(&frontend(source)), [expected], "{source}");
    }
}

#[test]
fn integer_range_patterns_nested_coverage_matches_finite_oracle() {
    let patterns = [
        ("(0 through 120,true)", 0u8, 120u8, true),
        ("(120 through 255,true)", 120, 255, true),
        ("(0 through 200,false)", 0, 200, false),
        ("(201 through 255,false)", 201, 255, false),
        ("(120,false)", 120, 120, false),
    ];
    for mask in 0..1 << patterns.len() {
        let mut covered = [[false; 2]; 256];
        let mut unreachable = false;
        let mut arms = String::new();
        for (index, (pattern, low, high, flag)) in patterns.into_iter().enumerate() {
            if mask & (1 << index) == 0 {
                continue;
            }
            let region = &mut covered[usize::from(low)..=usize::from(high)];
            unreachable |= region.iter().all(|row| row[usize::from(flag)]);
            for row in region {
                row[usize::from(flag)] = true;
            }
            arms.push_str(&format!("{pattern}=>{{}},"));
        }
        let diagnostics = codes(&frontend(&format!(
            "func f(n:(uint8,bool)){{match n{{{arms}}}}}"
        )));
        assert_eq!(
            diagnostics.iter().any(|code| code == "N3102"),
            unreachable,
            "{mask}"
        );
        if !unreachable {
            let incomplete = covered.iter().flatten().any(|covered| !covered);
            assert_eq!(
                diagnostics.iter().any(|code| code == "N3101"),
                incomplete,
                "{mask}"
            );
        }
    }
}

#[test]
fn array_growth_methods_require_valid_arity_and_a_mutable_push_receiver() {
    pass(include_str!("../../../examples/array_pop.nova"));
    pass(include_str!("../../../examples/array_growth.nova"));
    pass(include_str!("../../../examples/array_reserve.nova"));
    pass("func f(n:uint8){var a=[1];a.reserve(n)}");
    pass("func f(a:Array<int>)->uint64{return a.length()+a.capacity()}");
    pass("func f(){var a:Array<uint8>=[];a.push(255)}");
    for (source, expected) in [
        ("func f(){let a=[1];a.push(2)}", "N3004"),
        ("func f(){[1].push(2)}", "N3004"),
        ("func f(){var a=[1];a.push()}", "N2201"),
        ("func f(){let a=[1];a.capacity(0)}", "N2201"),
        ("func f(){let a=[1];let n=a.length}", "N1102"),
        ("func f(){var a:Array<uint8>=[];a.push(256)}", "N2102"),
        ("func f(){var a=[1];a.push(value:2)}", "N1102"),
        ("func f(){var a=[1];a.push(false)}", "N2101"),
        ("func f(){let a=[1];a.reserve(7)}", "N3004"),
        ("func f(){let a=[1];a.pop()}", "N3004"),
        ("func f(){var a=[1];a.pop(7)}", "N2201"),
        ("func f(){var a=[1];a.reserve(-1)}", "N2102"),
    ] {
        assert_eq!(codes(&frontend(source)), [expected], "{source}");
    }
}

#[test]
fn array_update_requires_mutable_target_and_compatible_operands() {
    pass("func f(){var a:Array<uint8>=[1,2];a[[0][0]]=9}");
    pass("func f(){var a=[\"a\"];a[0]=\"b\"}");
    for (source, expected) in [
        ("func f(){let a=[1];a[0]=2}", "N3004"),
        ("func f(a:Array<int>){a[0]=2}", "N3004"),
        ("func f(){var a=[1];a[false]=2}", "N2101"),
        ("func f(){var a=[1];a[0]=false}", "N2101"),
        ("func f(){var a:Array<uint8>=[1];a[0]=256}", "N2102"),
    ] {
        assert_eq!(codes(&frontend(source)), [expected], "{source}");
    }
}

#[test]
fn array_types_contextualize_elements_and_check_read_indices() {
    let (_, resolved, checked) = pass(
        r#"
        type Bytes=Array<uint8>
        func first(values:Bytes)->uint8{return values[0]}
        func make()->Bytes{return []}
        func f(n:int16, s:int8, u:uint16, real:float32){
            let typed:Bytes=[1,255]
            let inferred=[n,2]
            let nested:Array<Bytes>=[[],typed]
            let fromRight=[[],typed]
            let fromLeft=[typed,Array::new()]
            let grouped=[([]),typed,[]]
            let value=first([7])
            let index=typed[0 as uint64]
            let floats=[s,u,real]
            let reordered=[u,real,s]
        }
        "#,
    )
    .semantic
    .unwrap();
    let definition_type = |name| {
        let index = resolved
            .definitions
            .iter()
            .position(|d| d.name == name)
            .unwrap();
        checked.types.get(checked.definition_types[index]).unwrap()
    };
    let Type::Array(byte) = definition_type("typed") else {
        panic!("typed array")
    };
    assert_eq!(checked.types.get(byte), Some(Type::UInt8));
    let Type::Array(inferred) = definition_type("inferred") else {
        panic!("inferred array")
    };
    assert_eq!(checked.types.get(inferred), Some(Type::Int32));
    let Type::Array(nested) = definition_type("nested") else {
        panic!("nested array")
    };
    assert_eq!(checked.types.get(nested), Some(Type::Array(byte)));
    for name in ["fromRight", "fromLeft", "grouped"] {
        assert_eq!(definition_type(name), Type::Array(nested), "{name}");
    }
    assert_eq!(definition_type("value"), Type::UInt8);
    assert_eq!(definition_type("index"), Type::UInt8);
    let Type::Array(float) = definition_type("floats") else {
        panic!("inferred float array")
    };
    assert_eq!(checked.types.get(float), Some(Type::Float32));
    assert_eq!(definition_type("reordered"), Type::Array(float));
    pass("func f(a:Array<string>)->string{let x=a[0];return x}");

    for (source, expected) in [
        ("func f(){let a=[]}", "N2103"),
        ("func f(){let a=[1,true]}", "N2101"),
        ("func f(){let a:Array<uint8>=[256]}", "N2102"),
        ("func f(){let a=[1];let x=a[false]}", "N2101"),
        ("func f(){let a=1;let x=a[0]}", "N2101"),
        ("func f(a:Array<int,bool>){}", "N2101"),
        ("func f(a:Array<Array<int>>){let x=a[0]}", "N1102"),
        ("struct Array{}func f(a:Array<int>){}", "N1102"),
    ] {
        assert_eq!(codes(&frontend(source)), [expected], "{source}");
    }
}

#[test]
fn grouped_patterns_preserve_type_coverage_and_binding_rules() {
    pass("func f(v:bool){match v{(true)=>{},((false))=>{}}}");
    for (source, expected) in [
        (
            "func f(v:bool){match v{true=>{},(true)=>{},false=>{}}}",
            "N3102",
        ),
        ("func f(v:bool){let ((true))=v}", "N3103"),
        ("func f(v:bool){match v{(true,)=>{},_=>{}}}", "N2101"),
        ("func f(){let ((x),x)=(true,false)}", "N2002"),
    ] {
        assert_eq!(codes(&frontend(source)), [expected], "{source}");
    }
}

#[test]
fn empty_variant_patterns_preserve_arity_refutability_and_coverage() {
    for (source, expected) in [
        ("enum E{A(int)}func f(e:E){match e{E::A()=>{}}}", "N2201"),
        (
            "enum E{A(int)}func f(e:(E,bool)){match e{(E::A(),_)=>{}}}",
            "N2201",
        ),
        ("enum E{A;B}func f(e:E){let E::A()=e}", "N3103"),
        (
            "enum E{A}func f(e:E){match e{E::A=>{},E::A()=>{}}}",
            "N3102",
        ),
    ] {
        assert!(
            codes(&frontend(source)).iter().any(|code| code == expected),
            "{source}"
        );
    }
}

#[test]
fn nullary_rest_patterns_match_one_tag_and_project_no_fields() {
    let (hir, _, checked) = pass(include_str!(
        "../../../examples/nullary_variant_patterns.nova"
    ))
    .semantic
    .unwrap();
    let mut rest_patterns = 0;
    for (index, node) in hir.nodes().iter().enumerate() {
        if matches!(node.kind, HirKind::PatternVariant { .. })
            && node.children.len() == 1
            && hir.nodes()[node.children[0].0].kind == HirKind::PatternRest
        {
            let pattern = checked.recursive_patterns[index].as_ref().unwrap();
            assert!(pattern.children.is_empty() && pattern.field_indices.is_empty());
            rest_patterns += 1;
        }
    }
    assert_eq!(rest_patterns, 2);
    for (source, expected) in [
        ("enum E{A;B}func f(e:E){match e{E::A(..)=>{}}}", "N3101"),
        (
            "enum E{A}func f(e:E){match e{E::A=>{},E::A(..)=>{}}}",
            "N3102",
        ),
        ("enum E{A;B}func f(e:E){let E::A(..)=e}", "N3103"),
        (
            "func f(o:int?){match o{Option::None(..,v)=>{},_=>{}}}",
            "N2201",
        ),
    ] {
        assert_eq!(codes(&frontend(source)), [expected], "{source}");
    }
}

#[test]
fn hello_and_forward_function_fixtures_pass_frontend() {
    let hello = pass(include_str!("fixtures/pass/hello.nova"));
    let (_, resolved, checked) = hello.semantic.unwrap();
    assert_eq!(resolved.dump(), include_str!("snapshots/hello.resolved"));
    assert_eq!(checked.dump(), include_str!("snapshots/hello.typed"));
    pass(include_str!("fixtures/pass/functions.nova"));
    pass("func recurse(x: int) -> int { if x==0 { return 0 } else { return recurse(x-1) } }");
    pass("func f(x: int) -> int { return g(x) } func g(x: int) -> int { return f(x) }");
}

#[test]
fn exact_diagnostic_fixture_codes_and_byte_spans() {
    for (source, code, excerpt) in [
        (
            include_str!("fixtures/fail/undefined.nova"),
            "N2001",
            "missing",
        ),
        (include_str!("fixtures/fail/condition.nova"), "N3001", "1"),
        (
            include_str!("fixtures/fail/mismatch.nova"),
            "N2101",
            "\"wrong\"",
        ),
        (
            include_str!("fixtures/fail/range.nova"),
            "N2102",
            "2147483648",
        ),
        (include_str!("fixtures/fail/arity.nova"), "N2201", "print()"),
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), [code]);
        assert_eq!(
            result
                .sources
                .slice(result.diagnostics()[0].primary.span)
                .unwrap(),
            excerpt
        );
    }
    let result = frontend(include_str!("fixtures/fail/return.nova"));
    assert_eq!(codes(&result), ["N3003"]);
    assert_eq!(
        result
            .sources
            .slice(result.diagnostics()[0].secondary[0].span)
            .unwrap(),
        "int"
    );
}

#[test]
fn integer_boundaries_bases_and_signed_magnitude() {
    for spelling in [
        "0",
        "2147483647",
        "-2147483648",
        "0x7fffffff",
        "-0x80000000",
        "0b11111111",
        "0o177",
        "2_147_483_647",
        "-2_147_483_648",
    ] {
        pass(&format!("func f() -> int {{ return {spelling} }}"));
    }
    for spelling in [
        "2147483648",
        "-2147483649",
        "0xffffffff",
        "-(2147483648)",
        "999999999999999999999999999999999999",
    ] {
        let result = frontend(&format!("func main() {{ let x={spelling} }}"));
        assert_eq!(codes(&result), ["N2102"], "{spelling}");
    }
    let result = pass("func main() { let min=-2147483648; let max=2147483647 }");
    let (_, _, checked) = result.semantic.unwrap();
    assert!(checked.integer_values.contains(&Some(i32::MIN)));
    assert!(checked.integer_values.contains(&Some(i32::MAX)));
}

#[test]
fn parameter_and_return_expected_types_flow_into_expressions() {
    pass("func f(x: bool) -> bool { let y: bool=(x && !false); return y } func main() { let z=f(true) }");
    for source in [
        "func f(x: int) {} func main() { f(\"bad\") }",
        "func f() -> string { return 1 }",
        "func main() { let x: bool=(1+2) }",
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), ["N2101"]);
        assert!(!result.diagnostics()[0].secondary.is_empty());
    }
}

#[test]
fn primitive_aliases_unknown_and_unsupported_types() {
    pass("func f(x: int32) -> int { return x } func main() -> void { let value: ()=(); return value }");
    assert_eq!(codes(&frontend("func f(x: Unknown) {}")), ["N2001"]);
    {
        let ty = "never";
        assert_eq!(
            codes(&frontend(&format!("func f(x: {ty}) {{}}"))),
            ["N1102"],
            "{ty}"
        );
    }
}

#[test]
fn lexical_scope_shadowing_and_initializer_visibility() {
    pass("func main() { let x=1; if true { let x=x+1; print(\"{x}\") } print(\"{x}\") }");
    assert_eq!(codes(&frontend("func main() { let x=x }")), ["N2001"]);
    assert_eq!(
        codes(&frontend("func main() { print(\"{later}\"); let later=1 }")),
        ["N2001"]
    );
    assert_eq!(
        codes(&frontend(
            "func main() { if true { let x=1 } print(\"{x}\") }"
        )),
        ["N2001"]
    );
    let result = pass("func f(x: int) { if true { let x=x+1 } }");
    let (module, resolved, _) = result.semantic.unwrap();
    let references = module
        .nodes()
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n.kind, HirKind::Name(_)))
        .map(|(i, _)| resolved.references[i])
        .collect::<Vec<_>>();
    assert!(references.iter().any(|r| matches!(r, Some(Resolution::Definition(id)) if matches!(resolved.definitions[id.0].kind, DefinitionKind::Parameter(_)))));
}

#[test]
fn overload_ties_are_independent_of_declaration_order_defaults_and_return_type() {
    for (left, right, args) in [
        (
            "func pick(x:int,y:int64)->int{return 1}",
            "func pick(x:int64,y:int)->bool{return true}",
            "1,2",
        ),
        (
            "func pick(x:int)->int{return 1}",
            "func pick(x:int,y:int=0)->int{return 2}",
            "1",
        ),
        (
            "func pick(x:int)->int{return 1}",
            "func pick<T>(x:T)->int{return 2}",
            "1",
        ),
        (
            "func pick(x:int,y:int64)->int{return 1}",
            "func pick(y:int,x:int64)->int{return 2}",
            "y:2,x:1",
        ),
    ] {
        for (a, b) in [(left, right), (right, left)] {
            let result = frontend(&format!(
                "{a} {b} func main(){{let answer:int=pick({args})}}"
            ));
            assert_eq!(codes(&result), ["N2201"], "{a} {b}");
            assert!(result.diagnostics()[0]
                .message
                .contains("ambiguous overload"));
        }
    }
    assert_eq!(
        codes(&frontend(
            "func f(x:int){} func f(x:bool){} func main(){f(unknown)}"
        )),
        ["N2001"]
    );
    assert_eq!(
        codes(&frontend(
            "func f(x:int){} func f(x:bool){} func main(){f('a')}"
        )),
        ["N2201"]
    );
}

#[test]
fn overload_pointer_requires_one_exact_visible_signature() {
    let declarations = "func pick(x:int64)->int{return 1} func pick(x:bool)->int{return 2}";
    for (binding, code) in [
        ("let f=pick", "N2201"),
        ("let f:func(int)->int=pick", "N2101"),
        ("let f:func(bool)->int64=pick", "N2101"),
        ("let f:func(change bool)->int=pick", "N2101"),
        ("let f:func(take bool)->int=pick", "N2101"),
    ] {
        let result = frontend(&format!("{declarations} func main(){{{binding}}}"));
        assert_eq!(codes(&result), [code], "{binding}");
    }
    for other in [
        "func pick<T>(x:T)->int{return 3}",
        "func pick(y:bool)->int{return 3}",
    ] {
        let result = frontend(&format!(
            "{declarations} {other} func main(){{let f:func(bool)->int=pick}}"
        ));
        assert_eq!(codes(&result), ["N2201"]);
    }
    let (_, resolved, checked) = p12_bundle(&[
        (
            "main",
            "use lib::pick\nfunc main(){let f:func(int)->int=pick}",
        ),
        (
            "lib",
            "private func pick(x:int)->int{return x} public func pick(x:int64)->int{return 1}",
        ),
    ]);
    assert!(resolved.diagnostics.is_empty());
    assert!(checked
        .diagnostics
        .iter()
        .any(|d| d.message.contains("no visible function")));
}

#[test]
fn concrete_function_arguments_disambiguate_peer_callbacks() {
    let functions = "func pick(x:int)->int{return 1} func pick(x:bool)->int{return 2}
        func fixed(x:bool)->int{return 42}";
    let a = "func run(cb:func(int)->int,peer:func(int)->int,n:int=0){}";
    let b = "func run(cb:func(bool)->int,peer:func(bool)->int,n:int=0){}";
    for (first, second) in [(a, b), (b, a)] {
        let source = format!("{functions} {first} {second}");
        pass(&format!(
            "{source} func main(){{run(pick,fixed);run(peer:(fixed),cb:(pick));run(fixed,pick,1)}}"
        ));
        let ambiguous = frontend(&format!("{source} func main(){{run(pick,pick)}}"));
        assert!(codes(&ambiguous).contains(&"N2201".to_string()));
    }
}

#[test]
fn overload_callback_context_filters_incompatible_peer_types() {
    let callbacks = "func pick(x:int)->int{return 1} func pick(x:bool)->int{return 2}";
    let a = "func run(cb:func(int)->int,n:int){}";
    let b = "func run(cb:func(bool)->int,n:bool){}";
    for (first, second) in [(a, b), (b, a)] {
        pass(&format!("{callbacks} {first} {second} func main(){{let flag=true;run(pick,flag);run(n:1,cb:(pick))}}"));
    }
    // An implicit widening is still viable, so it cannot be discarded merely
    // to give an otherwise ambiguous function value a context.
    let other = "func run(cb:func(bool)->int,n:int64){}";
    let result = frontend(&format!(
        "{callbacks} {a} {other} func main(){{run(pick,1)}}"
    ));
    assert!(codes(&result).contains(&"N2201".to_string()));
}

#[test]
fn overload_callback_context_uses_the_whole_call_shape() {
    let callbacks = "func pick(x:int)->int{return 1} func pick(x:bool)->int{return 2}";
    for (a, b, call) in [
        (
            "cb:func(int)->int,left:int",
            "cb:func(bool)->int,right:int",
            "run(pick,left:1)",
        ),
        (
            "cb:func(int)->int,n:int=1",
            "cb:func(bool)->int,n:int",
            "run(pick)",
        ),
        (
            "cb:func(int)->int,change n:int",
            "cb:func(bool)->int,n:int",
            "run(pick,change n)",
        ),
        (
            "left:int,cb:func(int)->int",
            "right:int,cb:func(bool)->int",
            "run(cb:pick,left:1)",
        ),
    ] {
        for (first, second) in [(a, b), (b, a)] {
            pass(&format!("{callbacks} func run({first}){{}} func run({second}){{}} func main(){{var n=1;{call}}}"));
        }
    }
    let result = frontend(&format!("{callbacks} func run(cb:func(int)->int){{}} func run(cb:func(bool)->int,n:int=1){{}} func main(){{run(pick)}}"));
    assert!(codes(&result).contains(&"N2201".to_string()));
}

#[test]
fn overload_labels_filter_otherwise_identical_parameters() {
    pass("func f(left:int)->int{return left} func f(right:int)->bool{return true} func main(){let a:int=f(left:1);let b:bool=f(right:1)}");
    assert_eq!(
        codes(&frontend(
            "func f(left:int){} func f(right:int){} func main(){f(1)}"
        )),
        ["N2201"]
    );
}

#[test]
fn overload_import_ignores_inaccessible_exact_match() {
    for lib in [
        "private func pick(x:int)->bool{return true} public func pick(x:int64)->int{return 2}",
        "public func pick(x:int64)->int{return 2} private func pick(x:int)->bool{return true}",
    ] {
        let (_, resolved, checked) = p12_bundle(&[
            (
                "main",
                "use lib::pick as run\nfunc main(){let a:int=run(1)}",
            ),
            ("lib", lib),
        ]);
        assert!(
            resolved.diagnostics.is_empty(),
            "{:?}",
            resolved.diagnostics
        );
        assert!(!checked.has_errors(), "{:?}", checked.diagnostics);
    }
}

#[test]
fn duplicate_functions_parameters_and_locals_have_secondary_labels() {
    for source in [
        "func f() {} func f() {}",
        "func f(x: int, x: int) {}",
        "func f(x: int) { let x=1 }",
        "func main() { let x=1; let x=2 }",
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), ["N2002"]);
        let diagnostic = &result.diagnostics()[0];
        assert_eq!(diagnostic.secondary.len(), 1);
        assert!(diagnostic.secondary[0].span.start() < diagnostic.primary.span.start());
    }
}

#[test]
fn builtin_print_is_string_only_and_can_be_shadowed() {
    assert_eq!(codes(&frontend("func main() { print(1) }")), ["N2101"]);
    pass("func print(x: int) {} func main() { print(1) }");
    assert_eq!(
        codes(&frontend("func main() { let print=1; print(\"x\") }")),
        ["N2101"]
    );
    pass("func main() { print(\"x {true} {1} {\"nested\"}\") }");
    assert_eq!(
        codes(&frontend("func main() { print(\"x {()}\") }")),
        ["N2101"]
    );
}

#[test]
fn function_values_are_callable_and_noncallable_results_are_rejected() {
    pass("func f() {} func main() { let x=f; x() }");
    pass("func f() {} func main() { (f)() }");
    assert_eq!(
        codes(&frontend(
            "func f() -> int { return 1 } func main() { f()() }"
        )),
        ["N2101"]
    );
}

#[test]
fn bool_conditions_logical_and_numeric_operator_types() {
    pass("func main() { let x=1+2*3/1%2-4; let c= x<3 && true || !false; if c { return } }");
    for expression in [
        "true+1",
        "\"x\"+\"y\"",
        "1&&2",
        "true<false",
        "!1",
        "-true",
        "() == ()",
        "\"x\"==\"x\"",
    ] {
        let result = frontend(&format!("func main() {{ let x={expression} }}"));
        assert_eq!(codes(&result), ["N2101"], "{expression}");
    }
    pass("func main() { if 1==1 { print(\"equal\") } if true!=false { return } }");
}

#[test]
fn all_return_paths_and_unreachable_errors() {
    pass("func f(x: bool) -> int { if x { return 1 } else if !x { return 2 } else { return 3 } }");
    pass("func f(x: bool) -> int { if x { return 1 } return 2 }");
    assert_eq!(codes(&frontend("func f() -> int { return }")), ["N3002"]);
    assert_eq!(codes(&frontend("func f() -> int {}")), ["N3003"]);
    assert_eq!(codes(&frontend("func main() { return 1 }")), ["N2101"]);
    assert_eq!(
        codes(&frontend("func main() { return; missing() }")),
        ["N2001"]
    );
}

#[test]
fn error_types_suppress_derived_errors() {
    assert_eq!(
        codes(&frontend(
            "func main() { let x=missing; print(x); if x { return } }"
        )),
        ["N2001"]
    );
    assert_eq!(
        codes(&frontend(
            "func main() { let x: int=\"bad\"; print(x); if x { return } }"
        )),
        ["N2101"]
    );
}

#[test]
fn syntax_errors_never_enter_successful_semantic_analysis() {
    for source in [
        "func main() { let x=🙂 }",
        "func main() { let x }",
        "func main() { print(\"x\")",
        "func main() { for x in xs {} }",
    ] {
        let result = frontend(source);
        assert!(!result.passed());
        assert!(result.semantic.is_none());
        assert!(!result.diagnostics().is_empty());
    }
}

#[test]
fn unicode_and_crlf_semantic_spans() {
    let result = frontend("func main()\r\n{\r\nlet 이름=없음\r\n}\r\n");
    assert_eq!(codes(&result), ["N2001"]);
    assert_eq!(
        result
            .sources
            .slice(result.diagnostics()[0].primary.span)
            .unwrap(),
        "없음"
    );
}

#[test]
fn repeated_results_and_large_flat_body_are_deterministic() {
    let source = include_str!("fixtures/pass/functions.nova");
    let first = pass(source).semantic.unwrap();
    let second = pass(source).semantic.unwrap();
    assert_eq!(first, second);
    assert_eq!(first.0.dump(), second.0.dump());
    assert_eq!(first.1.dump(), second.1.dump());
    assert_eq!(first.2.dump(), second.2.dump());
    let source = format!("func main() {{ {} }}", "print(\"x\");".repeat(10_000));
    pass(&source);
    pass(""); // Fragment checking does not require an entry function.
}

#[test]
fn mismatched_resolution_tables_are_api_errors() {
    let result = pass("func main() {}");
    let (module, mut resolved, _) = result.semantic.unwrap();
    resolved.references.clear();
    assert_eq!(
        check(&module, &resolved),
        Err(CheckError::InvalidResolution)
    );
}

#[test]
fn integer_literal_type_table_is_fixed_width() {
    let result = pass("func main() { let x=42 }");
    let (module, _, checked) = result.semantic.unwrap();
    for (index, node) in module.nodes().iter().enumerate() {
        if matches!(node.kind, HirKind::Integer(_)) {
            assert_eq!(
                checked.types.get(checked.type_table[index]),
                Some(Type::Int32)
            );
        }
    }
}

#[test]
fn mutable_locals_of_all_value_types_and_loop_scopes_pass() {
    pass(include_str!("../../../examples/loops.nova"));
    let result = pass("func f(x:int){var a=x;var b=true;var c=\"x\";var u:()=();a=a+1;b=false;c=\"y\";u=();while b {var a=a+1;a=2;break}}");
    let (_, resolved, _) = result.semantic.unwrap();
    assert_eq!(resolved.definitions.iter().filter(|d| d.mutable).count(), 5);
    assert!(resolved
        .definitions
        .iter()
        .filter(|d| matches!(d.kind, DefinitionKind::Parameter(_)))
        .all(|d| !d.mutable));
    pass("func f(){var x=1;while true {var x=x+1;x=2;break} x=3}");
}

#[test]
fn assignment_errors_have_exact_target_value_and_declaration_spans() {
    for (source, code, excerpt, secondary) in [
        ("func f(){let 한글=1;한글=2}", "N3004", "한글", true),
        ("func f(x:int){x=2}", "N3004", "x", true),
        ("func f(){f=2}", "N3004", "f", true),
        ("func f(){print=2}", "N3004", "print", false),
        ("func f(){missing=1}", "N2001", "missing", false),
        ("func f(){var x=1;x=true}", "N2101", "true", true),
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), [code], "{source}");
        let diagnostic = &result.diagnostics()[0];
        assert_eq!(
            result.sources.slice(diagnostic.primary.span).unwrap(),
            excerpt
        );
        assert_eq!(!diagnostic.secondary.is_empty(), secondary);
        if secondary {
            assert!(diagnostic.secondary[0].span.start() < diagnostic.primary.span.start());
        }
    }
}

#[test]
fn nearer_immutable_shadow_blocks_outer_mutable_assignment() {
    assert_eq!(
        codes(&frontend(
            "func f(){var x=1;while true {let x=x;x=2;break}}"
        )),
        ["N3004"]
    );
    assert_eq!(
        codes(&frontend("func f(){while false {var inner=1} inner=2}")),
        ["N2001"]
    );
    assert_eq!(codes(&frontend("func f(){var x=x}")), ["N2001"]);
    assert_eq!(codes(&frontend("func f(){var x=1;let x=2}")), ["N2002"]);
}

#[test]
fn while_conditions_and_jump_boundaries_use_control_diagnostics() {
    let result = frontend("func f(){while 1 {break}}");
    assert_eq!(codes(&result), ["N3001"]);
    assert_eq!(
        result
            .sources
            .slice(result.diagnostics()[0].primary.span)
            .unwrap(),
        "1"
    );
    for jump in ["break", "continue"] {
        let result = frontend(&format!("func f(){{if true {{{jump}}}}}"));
        assert_eq!(codes(&result), ["N3002"]);
        assert_eq!(
            result
                .sources
                .slice(result.diagnostics()[0].primary.span)
                .unwrap(),
            jump
        );
    }
    assert_eq!(
        codes(&frontend("func f(){while false {break} continue}")),
        ["N3002"]
    );
    pass("func f(){while true {if true {continue}else{break}}}");
}

#[test]
fn loop_returns_are_conservative_and_unreachable_source_is_checked() {
    for source in [
        "func f()->int{while true {return 1}}",
        "func f()->int{while true {break;return 1}}",
    ] {
        assert_eq!(codes(&frontend(source)), ["N3003"]);
    }
    pass("func f(x:bool)->int{while x {if x {return 1}else{break}} return 2}");
    assert_eq!(
        codes(&frontend("func f(){while true {break;missing()}}")),
        ["N2001"]
    );
    assert_eq!(
        codes(&frontend("func f(){while true {continue;let x:int=true}}")),
        ["N2101"]
    );
    let result = pass("func f(){while true {if true {break}else{continue};return}}");
    let (module, _, checked) = result.semantic.unwrap();
    for (index, node) in module.nodes().iter().enumerate() {
        if node.kind == HirKind::Block {
            assert!(
                !checked.always_returns[index],
                "unreachable return cannot prove return"
            );
        }
    }
}

#[test]
fn assignment_error_types_suppress_derived_type_diagnostics() {
    assert_eq!(
        codes(&frontend("func f(){var x=missing;x=true;while x {break}}")),
        ["N2001"]
    );
    assert_eq!(codes(&frontend("func f(){var x=1;x=missing}")), ["N2001"]);
}

#[test]
fn tampered_mutability_is_an_invalid_resolution_table() {
    let result = pass("func f(){let x=1}");
    let (module, mut resolved, _) = result.semantic.unwrap();
    resolved
        .definitions
        .iter_mut()
        .find(|d| matches!(d.kind, DefinitionKind::Local(_)))
        .unwrap()
        .mutable = true;
    assert_eq!(
        check(&module, &resolved),
        Err(CheckError::InvalidResolution)
    );
}

fn constant_value(source: &str, name: &str) -> (ConstValue, usize) {
    let result = pass(source);
    let (_, resolved, checked) = result.semantic.unwrap();
    let index = resolved
        .definitions
        .iter()
        .position(|d| d.name == name && d.constant)
        .unwrap();
    let ConstEvaluation::Value { value, nodes } = &checked.const_values[index] else {
        panic!("const value")
    };
    (value.clone(), *nodes)
}

#[test]
fn const_value_types_operations_and_integer_boundaries_are_exact() {
    for (expression, expected) in [
        ("1+2*3-4", ConstValue::Int32(3)),
        ("+7", ConstValue::Int32(7)),
        ("-2147483648", ConstValue::Int32(i32::MIN)),
        ("0x7fff_ffff", ConstValue::Int32(i32::MAX)),
        ("-7/3", ConstValue::Int32(-2)),
        ("-7%3", ConstValue::Int32(-1)),
        ("7/-3", ConstValue::Int32(-2)),
        ("7%-3", ConstValue::Int32(1)),
        ("!false", ConstValue::Bool(true)),
        ("true!=false", ConstValue::Bool(true)),
        ("true==false", ConstValue::Bool(false)),
        ("1==1", ConstValue::Bool(true)),
        ("1!=2", ConstValue::Bool(true)),
        ("1<2", ConstValue::Bool(true)),
        ("1<=1", ConstValue::Bool(true)),
        ("2>1", ConstValue::Bool(true)),
        ("2>=2", ConstValue::Bool(true)),
        ("true&&false||true", ConstValue::Bool(true)),
        ("false||true&&true", ConstValue::Bool(true)),
        ("()", ConstValue::Unit),
        ("\"한글\\0{{x}}\"", ConstValue::String("한글\0{x}".into())),
    ] {
        assert_eq!(
            constant_value(&format!("func f(){{const x={expression}}}"), "x").0,
            expected,
            "{expression}"
        );
    }
    pass(include_str!("../../../examples/constants.nova"));
}

#[test]
fn const_dependencies_shadowing_duplicate_forward_and_immutability() {
    assert_eq!(
        constant_value("func f(){const a=2;const b=a*3}", "b"),
        (ConstValue::Int32(6), 3)
    );
    let result = pass("func f(){const x=1;if true {const x=x+1;print(\"{x}\")}}");
    let (_, resolved, checked) = result.semantic.unwrap();
    let values = resolved
        .definitions
        .iter()
        .enumerate()
        .filter(|(_, d)| d.constant)
        .map(|(i, _)| checked.const_values[i].clone())
        .collect::<Vec<_>>();
    assert!(matches!(
        values[1],
        ConstEvaluation::Value {
            value: ConstValue::Int32(2),
            ..
        }
    ));
    for (source, code) in [
        ("func f(){const x=x}", "N2001"),
        ("func f(){const x=y;const y=1}", "N2001"),
        ("func f(){const x=1;const x=2}", "N2002"),
        ("func f(){const x=1;x=2}", "N3004"),
        ("func f(){const x:int=true}", "N2101"),
    ] {
        assert_eq!(codes(&frontend(source)), [code]);
    }
}

#[test]
fn const_arithmetic_failures_use_operation_and_declaration_spans() {
    for expression in [
        "2147483647+1",
        "-2147483648-1",
        "2147483647*2",
        "1/0",
        "1%0",
        "-2147483648/-1",
        "-2147483648%-1",
        "-(-2147483648)",
    ] {
        let result = frontend(&format!("func f(){{const BAD={expression}}}"));
        assert_eq!(codes(&result), ["N3201"], "{expression}");
        let diagnostic = &result.diagnostics()[0];
        assert_eq!(
            result.sources.slice(diagnostic.primary.span).unwrap(),
            expression
        );
        assert_eq!(
            result.sources.slice(diagnostic.secondary[0].span).unwrap(),
            "BAD"
        );
    }
}

#[test]
fn const_short_circuit_skips_arithmetic_but_checks_all_types_and_permissions() {
    for (expression, expected) in [("false&&(1/0==0)", false), ("true||(1/0==0)", true)] {
        assert_eq!(
            constant_value(&format!("func f(){{const x={expression}}}"), "x").0,
            ConstValue::Bool(expected)
        );
    }
    for expression in ["true&&(1/0==0)", "false||(1/0==0)"] {
        assert_eq!(
            codes(&frontend(&format!("func f(){{const x={expression}}}"))),
            ["N3201"]
        );
    }
    assert_eq!(
        codes(&frontend("func f(){const x=false&&(2147483648==0)}")),
        ["N2102"]
    );
    assert_eq!(codes(&frontend("func f(){const x=false&&1}")), ["N2101"]);
    assert_eq!(
        codes(&frontend(
            "func rhs()->bool{return true} func f(){const x=false&&rhs()}"
        )),
        ["N3201"]
    );
    assert_eq!(
        codes(&frontend("func f(){var y=true;const x=true||y}")),
        ["N3201"]
    );
}

#[test]
fn const_forbidden_names_calls_interpolation_have_exact_spans() {
    for (source, excerpt) in [
        ("func f(){let y=1;const x=y}", "y"),
        ("func f(){var y=1;const x=y}", "y"),
        ("func f(y:int){const x=y}", "y"),
        (
            "func value()->int{return 1} func f(){const x=value()}",
            "value()",
        ),
        ("func f(){const x=print(\"x\")}", "print(\"x\")"),
        ("func f(){const x=\"value {1}\"}", "\"value {1}\""),
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), ["N3201"]);
        assert_eq!(
            result
                .sources
                .slice(result.diagnostics()[0].primary.span)
                .unwrap(),
            excerpt
        );
    }
    assert_eq!(
        codes(&frontend("func value(){} func f(){const x=value}")),
        ["N1102"]
    );
}

#[test]
fn const_failed_and_unreachable_values_do_not_generate_cascades() {
    let result = frontend("func f(){const x=1/0;const y=x+1;print(\"{y}\")}");
    assert_eq!(codes(&result), ["N3201"]);
    let (_, resolved, checked) = result.semantic.unwrap();
    for (index, definition) in resolved.definitions.iter().enumerate() {
        match definition.name.as_str() {
            "x" => assert!(matches!(
                checked.const_values[index],
                ConstEvaluation::Failed { code: 3201, .. }
            )),
            "y" => assert_eq!(checked.const_values[index], ConstEvaluation::Invalid),
            _ => {}
        }
    }
    for source in [
        "func f(){return;const x=1/0}",
        "func f(){while false {const x=1/0}}",
    ] {
        assert_eq!(codes(&frontend(source)), ["N3201"]);
    }
    assert_eq!(
        codes(&frontend("func f(){const x=missing;const y=x+1}")),
        ["N2001"]
    );
    assert_eq!(
        codes(&frontend("func f(){const x=\"a\"==\"b\"}")),
        ["N2101"]
    );
}

#[test]
fn const_node_budget_boundary_skipped_subtree_and_cached_names_are_deterministic() {
    assert_eq!(CONST_NODE_LIMIT, 10_000);
    let chain = std::iter::repeat("1")
        .take(5000)
        .collect::<Vec<_>>()
        .join("+");
    let source = format!("func f(){{const x=({chain});const y=x;const z=({chain})}}");
    assert_eq!(
        constant_value(&source, "x"),
        (ConstValue::Int32(5000), 10_000)
    );
    assert_eq!(constant_value(&source, "y"), (ConstValue::Int32(5000), 1));
    let overflow = format!("func f(){{const x={chain}+1}}");
    let first = frontend(&overflow);
    let second = frontend(&overflow);
    assert_eq!(codes(&first), ["N3202"]);
    assert_eq!(first.diagnostics(), second.diagnostics());
    assert_eq!(
        first
            .sources
            .slice(first.diagnostics()[0].primary.span)
            .unwrap(),
        "1"
    );
    assert!(first.diagnostics()[0].notes[0].contains("10000"));
    assert_eq!(
        codes(&frontend(&format!(
            "func f(){{const x=false&&({chain}==0)}}"
        ))),
        ["N3202"]
    );
}

#[test]
fn const_resolution_flags_and_successful_dumps_are_stable() {
    let source = "func f(){const a=1+2;const text=\"x\";const empty=()}";
    let first = pass(source).semantic.unwrap();
    let second = pass(source).semantic.unwrap();
    assert_eq!(first, second);
    assert!(first.1.dump().contains("const def"));
    assert!(first.2.dump().contains("value: Int32(3), nodes: 3"));
    let (module, mut resolved, _) = first;
    resolved
        .definitions
        .iter_mut()
        .find(|d| d.constant)
        .unwrap()
        .constant = false;
    assert_eq!(
        check(&module, &resolved),
        Err(CheckError::InvalidResolution)
    );
}

#[test]
fn globals_infer_all_types_before_functions_and_independent_of_item_order() {
    pass(include_str!("../../../examples/global_constants.nova"));
    for source in [
        "const A:int=B*2;func f()->int{return A} const B=3",
        "func f()->int{return A} const B=3;const A:int=B*2",
    ] {
        assert_eq!(constant_value(source, "A"), (ConstValue::Int32(6), 3));
    }
    let source = "func f(){const local=T;print(local)} const T=TEXT;const TEXT=\"한글\\0🙂\";const B=!false;const U:()=()";
    assert_eq!(
        constant_value(source, "T").0,
        ConstValue::String("한글\0🙂".into())
    );
    assert_eq!(constant_value(source, "B").0, ConstValue::Bool(true));
    assert_eq!(constant_value(source, "U").0, ConstValue::Unit);
    let (hir, resolved, checked) = pass(source).semantic.unwrap();
    assert_eq!((hir, resolved, checked), pass(source).semantic.unwrap());
}

#[test]
fn global_scope_collisions_shadowing_and_readonly_assignment_have_exact_spans() {
    assert_eq!(
        constant_value("const X=2;func f(){const X=X+1}", "X").0,
        ConstValue::Int32(2)
    );
    pass("const X=2;func f(X:int){let Y=X;if true {var X=Y;X=3}}");
    for (source, code, excerpt) in [
        ("const A=1;const A=2", "N2002", "A"),
        ("func A(){} const A=2", "N2002", "A"),
        ("const A=2;func A(){}", "N2002", "A"),
        ("const print=2", "N2002", "print"),
        ("const A=missing", "N2001", "missing"),
        ("const A=x;func f(x:int){}", "N2001", "x"),
        ("const A=1;func f(){A=2}", "N3004", "A"),
        ("func f(){const A=B;const B=2}", "N2001", "B"),
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), [code], "{source}");
        assert_eq!(
            result
                .sources
                .slice(result.diagnostics()[0].primary.span)
                .unwrap(),
            excerpt
        );
        if code == "N3004" {
            assert_eq!(
                result
                    .sources
                    .slice(result.diagnostics()[0].secondary[0].span)
                    .unwrap(),
                "A"
            );
        }
    }
    let (_, resolved, checked) = pass("const X=2;func f(){const X=X+1;var Y=X;Y=Y+1}")
        .semantic
        .unwrap();
    let local = resolved
        .definitions
        .iter()
        .position(|d| d.name == "X" && matches!(d.kind, DefinitionKind::Local(_)))
        .unwrap();
    assert_eq!(
        checked.const_values[local],
        ConstEvaluation::Value {
            value: ConstValue::Int32(3),
            nodes: 3
        }
    );
}

#[test]
fn static_global_cycles_include_skipped_edges_and_annotated_dependencies() {
    for (source, chain) in [
        ("const A=A", "A -> A"),
        ("const A=false&&A", "A -> A"),
        ("const A=true||B;const B=A", "A -> B -> A"),
        ("const A:int=B;const B:int=A", "A -> B -> A"),
        ("const A=B;const B=C;const C=A", "A -> B -> C -> A"),
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), ["N3202"]);
        let diagnostic = &result.diagnostics()[0];
        assert_eq!(
            diagnostic.notes,
            [format!("const dependency cycle: {chain}")]
        );
        assert_eq!(result.sources.slice(diagnostic.primary.span).unwrap(), "A");
        assert_eq!(diagnostic.primary.span.start(), source.rfind('A').unwrap());
        assert_eq!(
            diagnostic.secondary.len(),
            chain.split(" -> ").count() * 2 - 3
        );
        assert_eq!(result.diagnostics(), frontend(source).diagnostics());
    }
}

#[test]
fn cycles_are_reported_once_per_scc_with_source_order_path_and_independent_errors() {
    let source = "const A=B+C;const B=A+A;const C=A;const D=E;const E=D;const F=A;const BAD=1/0";
    let result = frontend(source);
    assert_eq!(codes(&result), ["N3202", "N3202", "N3201"]);
    assert_eq!(
        result.diagnostics()[0].notes[0],
        "const dependency cycle: A -> B -> A"
    );
    assert_eq!(
        result.diagnostics()[1].notes[0],
        "const dependency cycle: D -> E -> D"
    );
    let (_, resolved, checked) = result.semantic.unwrap();
    for (id, def) in resolved.definitions.iter().enumerate() {
        if ["A", "B", "C", "D", "E"].contains(&def.name.as_str()) {
            assert_eq!(
                checked.const_values[id],
                ConstEvaluation::Failed {
                    code: 3202,
                    nodes: 0
                }
            );
        } else if def.name == "F" {
            assert_eq!(checked.const_values[id], ConstEvaluation::Invalid);
        }
    }
}

#[test]
fn failed_global_dependencies_and_unused_initializers_never_hide_errors_or_cascade() {
    for (source, code) in [
        (
            "const USE=BAD+1;func f(){const X=USE;print(\"{X}\")} const BAD=1/0",
            "N3201",
        ),
        ("const A=B;const B=missing", "N2001"),
        ("const A=B;const B=A+missing", "N2001"),
        ("const A=B;const B=\"a\"==\"b\"", "N2101"),
        ("func main(){} const UNUSED=1/0", "N3201"),
        ("const A=true||BAD;const BAD=1/0==0", "N3201"),
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), [code], "{source}");
        assert!(!result
            .semantic
            .unwrap()
            .2
            .const_values
            .contains(&ConstEvaluation::Pending));
    }
}

#[test]
fn long_global_chains_cycles_and_many_components_do_not_recurse() {
    let mut source = String::new();
    for i in 0..10_000 {
        source.push_str(&format!("const C{i}=C{}+1\n", i + 1));
    }
    source.push_str("const C10000=0");
    assert_eq!(
        constant_value(&source, "C0"),
        (ConstValue::Int32(10_000), 3)
    );
    let mut cycle = String::new();
    for i in 0..2048 {
        cycle.push_str(&format!("const C{i}=C{}\n", (i + 1) % 2048));
    }
    let result = frontend(&cycle);
    assert_eq!(codes(&result), ["N3202"]);
    assert_eq!(result.diagnostics()[0].secondary.len(), 4095);
    let source = (0..1024)
        .map(|i| format!("const C{i}=C{i}\n"))
        .collect::<String>();
    let result = frontend(&source);
    assert_eq!(result.diagnostics().len(), 1024);
    for (index, diagnostic) in result.diagnostics().iter().enumerate() {
        assert_eq!(
            diagnostic.notes[0],
            format!("const dependency cycle: C{index} -> C{index}")
        );
    }
}

#[test]
fn global_budget_counts_cached_names_once_and_resets_for_local_and_global_initializers() {
    let chain = std::iter::repeat("1")
        .take(5000)
        .collect::<Vec<_>>()
        .join("+");
    let source = format!("const A=({chain});const B=A;const C=({chain});func f(){{const X=B}} ");
    assert_eq!(
        constant_value(&source, "A"),
        (ConstValue::Int32(5000), 10_000)
    );
    assert_eq!(constant_value(&source, "B"), (ConstValue::Int32(5000), 1));
    assert_eq!(constant_value(&source, "X"), (ConstValue::Int32(5000), 1));
    for source in [
        format!("const A={chain}+1"),
        format!("const A=false&&({chain}==0)"),
    ] {
        let result = frontend(&source);
        assert_eq!(codes(&result), ["N3202"]);
        assert!(result.diagnostics()[0].notes[0].contains("10000"));
        assert_eq!(
            result
                .sources
                .slice(result.diagnostics()[0].primary.span)
                .unwrap(),
            "1"
        );
    }
}

#[test]
fn global_const_operations_permissions_and_type_failures_reuse_p05() {
    let fixture = frontend(include_str!(
        "../../../docs/development-v0.1/fixtures/const-divzero.nova"
    ));
    assert_eq!(codes(&fixture), ["N3201"]);
    assert_eq!(
        (
            fixture.diagnostics()[0].primary.span.start(),
            fixture.diagnostics()[0].primary.span.end()
        ),
        (17, 22)
    );
    for (expression, value) in [
        ("-2147483648", ConstValue::Int32(i32::MIN)),
        ("2147483647", ConstValue::Int32(i32::MAX)),
        ("7/-3", ConstValue::Int32(-2)),
        ("-7%3", ConstValue::Int32(-1)),
        ("1+2*3-4", ConstValue::Int32(3)),
        ("1<2&&2>=2", ConstValue::Bool(true)),
        ("false&&(1/0==0)", ConstValue::Bool(false)),
        ("true||(1/0==0)", ConstValue::Bool(true)),
    ] {
        assert_eq!(
            constant_value(&format!("const A={expression}"), "A").0,
            value
        );
    }
    for (source, code, excerpt) in [
        ("const A=2147483647+1", "N3201", "2147483647+1"),
        ("const A=-2147483648/-1", "N3201", "-2147483648/-1"),
        ("const A=-2147483648%-1", "N3201", "-2147483648%-1"),
        ("const A=1/0", "N3201", "1/0"),
        ("const A=1%0", "N3201", "1%0"),
        (
            "const A=false&&f();func f()->bool{return true}",
            "N3201",
            "f()",
        ),
        ("const A=print(\"x\")", "N3201", "print(\"x\")"),
        ("const A=\"{1}\"", "N3201", "\"{1}\""),
        ("const A=f;func f(){}", "N1102", "f"),
        ("const A:bool=1", "N2101", "1"),
        ("const A=false&&(2147483648==0)", "N2102", "2147483648"),
    ] {
        let result = frontend(source);
        assert_eq!(codes(&result), [code], "{source}");
        assert_eq!(
            result
                .sources
                .slice(result.diagnostics()[0].primary.span)
                .unwrap(),
            excerpt
        );
    }
}

#[test]
fn public_global_resolution_kind_scope_reference_and_flags_are_verified() {
    let source = "const A=B;const B=2;func f(){let X=A}";
    for mutation in 0..4 {
        let (hir, mut resolved, _) = pass(source).semantic.unwrap();
        let global = resolved
            .definitions
            .iter()
            .position(|d| d.name == "A")
            .unwrap();
        let DefinitionKind::GlobalConst(id) = resolved.definitions[global].kind else {
            panic!("global")
        };
        match mutation {
            0 => resolved.definitions[global].kind = DefinitionKind::Local(id),
            1 => resolved.definitions[global].scope = nova_resolve::ScopeId(0),
            2 => resolved.definitions[global].constant = false,
            _ => resolved
                .references
                .iter_mut()
                .find(|r| matches!(r, Some(Resolution::Definition(def)) if def.0 == global))
                .map(|r| *r = None)
                .unwrap(),
        }
        assert_eq!(check(&hir, &resolved), Err(CheckError::InvalidResolution));
    }
}

#[test]
fn every_three_node_dependency_graph_agrees_with_reachability_cycle_oracle() {
    for bits in 0..512 {
        let mut reach = [[false; 3]; 3];
        let mut source = String::new();
        for (i, row) in reach.iter_mut().enumerate() {
            let mut terms = vec!["0".to_owned()];
            for (j, edge) in row.iter_mut().enumerate() {
                *edge = bits & (1 << (i * 3 + j)) != 0;
                if *edge {
                    terms.push(format!("C{j}"));
                }
            }
            source.push_str(&format!("const C{i}={}\n", terms.join("+")));
        }
        // Independent transitive-closure oracle, not a second DFS/SCC implementation.
        for k in 0..3 {
            for i in 0..3 {
                for j in 0..3 {
                    reach[i][j] |= reach[i][k] && reach[k][j];
                }
            }
        }
        let count = (0..3)
            .filter(|&i| reach[i][i] && !(0..i).any(|j| reach[i][j] && reach[j][i]))
            .count();
        let result = frontend(&source);
        assert_eq!(result.diagnostics().len(), count, "{source}");
        assert!(result
            .diagnostics()
            .iter()
            .all(|d| d.code.to_string() == "N3202"));
        let (_, resolved, checked) = result.semantic.unwrap();
        for i in 0..3 {
            let id = resolved
                .definitions
                .iter()
                .position(|d| d.name == format!("C{i}"))
                .unwrap();
            let value = &checked.const_values[id];
            if reach[i][i] {
                assert_eq!(
                    *value,
                    ConstEvaluation::Failed {
                        code: 3202,
                        nodes: 0
                    }
                );
            } else if (0..3).any(|j| reach[i][j] && reach[j][j]) {
                assert_eq!(*value, ConstEvaluation::Invalid);
            } else {
                assert!(matches!(
                    value,
                    ConstEvaluation::Value {
                        value: ConstValue::Int32(0),
                        ..
                    }
                ));
            }
        }
    }
}

#[test]
fn p10_cast_isolation_numeric_pairs_and_diagnostics() {
    pass("func f(a:double,b:int)->bool{return a as int<b}");
    for source in [
        "func f(){let x=\"1\" as int}",
        "func f(){let x=() as int}",
        "func f(){let x=1 as void}",
        "func f(){let x=(f) as int}",
    ] {
        assert!(
            codes(&frontend(source)).contains(&"N2101".into()),
            "{source}"
        );
    }

    pass(include_str!("../../../examples/casts.nova"));
    for s in [
        "int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64", "float32",
        "float64",
    ] {
        for d in [
            "int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64", "float32",
            "float64",
        ] {
            pass(&format!("func f(v:{s})->{d}{{return v as {d}}}"));
        }
    }
    for (s, code) in [
        ("func f(){let x=2147483648 as int64}", "N2102"),
        ("func f(){let x=1e100 as double}", "N2102"),
        ("func f(){let x=-1 as uint8}", "N2101"),
        ("func f(){let x=true as int}", "N2101"),
        ("func f(){let x='a' as int}", "N2101"),
        ("func f(){let x=1 as bool}", "N2101"),
        ("func f(){let x=1 as char}", "N2101"),
        ("func f(){let x=1 as string}", "N2101"),
        ("func f(){let x=1 as ()}", "N2101"),
        ("func f(){let x=1 as Missing}", "N2001"),
        ("func f(){let x=1 as int()}", "N2101"),
        ("func f(){} func g(){let x=f as int}", "N2101"),
    ] {
        assert!(
            codes(&frontend(s)).contains(&code.into()),
            "{s}: {:?}",
            codes(&frontend(s))
        );
    }
    pass("func f(){let x=(-2147483648) as int64;let y:double=1.0 as float;let z=128 as int8}");
    let (v, n) = constant_value("const X:double=0.1 as double;func f(){}", "X");
    assert_eq!(
        v,
        ConstValue::Float(
            nova_types::FloatValue::from_bits(nova_types::FloatKind::F64, 0x3fb99999a0000000)
                .unwrap()
        )
    );
    assert_eq!(n, 2);
}
#[test]
fn p10_const_checks_skipped_rhs_and_cast_source_span() {
    assert_eq!(
        constant_value("const X=false&&((128 as int8)==0);func f(){}", "X").0,
        ConstValue::Bool(false)
    );
    for source in [
        "const X=128 as int8;func f(){}",
        "const X=(-1) as uint8;func f(){}",
        "const X=(0.0/0.0) as int;func f(){}",
        "const X:double=1e100;const Y=X as float;func f(){}",
    ] {
        assert!(
            codes(&frontend(source)).contains(&"N3201".into()),
            "{source}"
        );
    }
    assert!(codes(&frontend(
        "func f()->int{return 1}const X=false&&((f() as int)==0)"
    ))
    .contains(&"N3201".into()));
    assert!(codes(&frontend(
        "const A=false&&((B as int)==0);const B=C as int;const C=B as int;func f(){}"
    ))
    .contains(&"N3202".into()));
    let source = "const X=128 as int8;func f(){}";
    let result = frontend(source);
    let diag = result
        .diagnostics()
        .iter()
        .find(|d| d.code.to_string() == "N3201")
        .unwrap();
    assert_eq!(
        &source[diag.primary.span.start()..diag.primary.span.end()],
        "128 as int8"
    );
    assert!(!diag.secondary.is_empty());
}
#[test]
fn p10_const_budget_counts_casts_but_not_type_syntax() {
    let expression = "1".to_owned() + &" as int".repeat(CONST_NODE_LIMIT - 1);
    let source = format!("const X={expression};func f(){{}}");
    assert_eq!(constant_value(&source, "X").1, CONST_NODE_LIMIT);
    let source = format!("const X={expression} as int;func f(){{}}");
    assert!(codes(&frontend(&source)).contains(&"N3202".into()));
}

#[test]
fn p12_nominal_const_copy_fields_context_and_diagnostics() {
    let source="struct P{var x:int8;let c:char;let u:()} const V=P(1,'🙂',());const X=V.x;func make(p:P)->P{return p} func main(){var p=make(V);let old=p;p.x=p.x+1;const C=P(2,'x',());const Y=C.x;let f=P(3,'x',()).x}";
    let (_, resolved, checked) = pass(source).semantic.unwrap();
    for name in ["V", "C"] {
        let id = resolved
            .definitions
            .iter()
            .position(|d| d.name == name)
            .unwrap();
        assert!(matches!(
            checked.const_values[id],
            ConstEvaluation::Value {
                nodes: 4,
                value: ConstValue::Struct(_, _)
            }
        ));
    }
    for name in ["X", "Y"] {
        let id = resolved
            .definitions
            .iter()
            .position(|d| d.name == name)
            .unwrap();
        assert!(matches!(
            checked.const_values[id],
            ConstEvaluation::Value { nodes: 2, .. }
        ));
    }
    for (source, code) in [
        ("struct A{let x:A}", "N2101"),
        ("struct A{let b:B} struct B{let a:A}", "N2101"),
        ("struct A{let x:Span<int>}", "N1102"),
        ("struct A{let x:int;var x:int}", "N2002"),
        ("struct int{}", "N2002"),
        ("struct A{let x:Missing}", "N2001"),
        ("struct A{var x:int} func f(p:A){p.x=1}", "N3004"),
        ("struct A{var x:int} func f(){let p=A(1);p.x=2}", "N3004"),
        (
            "struct A{let x:int} struct B{let a:A} func f(){var b=B(A(1));b.a.x=2}",
            "N3004",
        ),
        ("struct A{let x:int} func f(){let a=A()}", "N2201"),
        (
            "struct A{let x:int} struct B{let x:int} func f(){let a:A=B(1)}",
            "N2101",
        ),
        ("struct A{let x:int} func f(){let A=1;let a=A(2)}", "N2101"),
        (
            "struct A{let x:int} func f(){let a=A(1);let b=a.y}",
            "N2001",
        ),
        ("struct A{let x:int} const V=A(1/0)", "N3201"),
        ("struct A{let x:int} const V=A(W.x);const W=V", "N3202"),
    ] {
        let result = frontend(source);
        assert!(
            codes(&result).contains(&code.into()),
            "{source}: {:?}",
            result.diagnostics()
        );
    }
}
#[test]
fn p12_const_budget_and_transitive_layout_resource_limits() {
    for (terms, ok) in [(5000, true), (5001, false)] {
        let source = format!(
            "struct P{{let x:int}} const V=P({})",
            vec!["0"; terms].join("+")
        );
        let result = frontend(&source);
        assert_eq!(result.passed(), ok, "{:?}", result.diagnostics());
        if !ok {
            assert!(codes(&result).contains(&"N3202".into()));
        }
    }
    for (depth, ok) in [(128, true), (129, false)] {
        let mut source = String::from("struct S0{} ");
        for i in 1..depth {
            source += &format!("struct S{i}{{let child:S{}}} ", i - 1);
        }
        let result = frontend(&source);
        assert_eq!(result.passed(), ok, "{:?}", result.diagnostics());
        if !ok {
            assert!(codes(&result).contains(&"N8901".into()));
        }
    }
    let mut source = String::from("struct S0{} ");
    for i in 1..17 {
        source += &format!("struct S{i}{{let left:S{};let right:S{}}} ", i - 1, i - 1);
    }
    assert!(codes(&frontend(&source)).contains(&"N8901".into()));
    let source = format!(
        "struct Huge{{{}}}",
        (0..1025)
            .map(|i| format!("let f{i}:int;"))
            .collect::<String>()
    );
    assert!(codes(&frontend(&source)).contains(&"N8901".into()));
}

fn p12_bundle(files: &[(&str, &str)]) -> (Module, Resolved, Checked) {
    let mut db = SourceDatabase::default();
    let mut modules = vec![];
    for &(name, source) in files {
        let file = db.add(format!("{name}.nova"), source.into()).unwrap();
        let l = lex(&db, file).unwrap();
        let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
        assert!(!l.has_errors() && !p.has_errors(), "{:?}", p.diagnostics);
        modules.push((name.into(), lower(&db, &p.arena, p.root).unwrap()));
    }
    let hir = Module::bundle(modules).unwrap();
    let resolved = resolve(&hir);
    let checked = check(&hir, &resolved).unwrap();
    for d in &checked.diagnostics {
        db.slice(d.primary.span).unwrap();
        for l in &d.secondary {
            db.slice(l.span).unwrap();
        }
    }
    (hir, resolved, checked)
}
#[test]
fn p12_type_import_alias_private_factories_and_dual_namespace_atomicity() {
    let (hir, resolved, checked) = p12_bundle(&[
        (
            "main",
            include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/main.nova"),
        ),
        (
            "geometry",
            include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/geometry.nova"),
        ),
    ]);
    assert!(!checked.has_errors(), "{:?}", checked.diagnostics);
    let scope = resolved.node_scopes[hir.units()[0].root.0].unwrap();
    assert_eq!(checked.structs.len(), 2);
    assert_eq!(
        resolved.scopes[scope.0].types["P"],
        resolved.scopes[resolved.node_scopes[hir.units()[1].root.0].unwrap().0].types["Pair"]
    );
    for (main, lib, code) in [
        (
            "use lib::P;func f(){let p=P(1)}",
            "public struct P{private let x:int}",
            Some("N2004"),
        ),
        (
            "use lib::make;func f(){let p=make();let x=p.x}",
            "private struct P{internal let x:int} public func make()->P{return P(1)}",
            None,
        ),
        (
            "use lib::make;func f(){let p=make();let x=p.x}",
            "public struct P{private let x:int} public func make()->P{return P(1)}",
            Some("N2004"),
        ),
        (
            "use lib::P as Q;func f(p:Q){let x=Q()}",
            "public struct P{} public func P()->int{return 42}",
            None,
        ),
        (
            "use lib::P as Q;func f(p:Q){}",
            "private struct P{} public func P(){}",
            Some("N2004"),
        ),
        (
            "use lib::P as Q;const Q=1;func f(){}",
            "public struct P{} public func P(){}",
            Some("N2002"),
        ),
        (
            "use lib::P as int;func f(){}",
            "public struct P{}",
            Some("N2002"),
        ),
    ] {
        let (hir, r, c) = p12_bundle(&[("main", main), ("lib", lib)]);
        if let Some(code) = code {
            assert!(
                c.diagnostics.iter().any(|d| d.code.to_string() == code),
                "{main}: {:?}",
                c.diagnostics
            );
        } else {
            assert!(!c.has_errors(), "{main}: {:?}", c.diagnostics);
        }
        if main.starts_with("use lib::P as Q") && code.is_some() {
            let scope = r.node_scopes[hir.units()[0].root.0].unwrap();
            assert!(!r.scopes[scope.0].types.contains_key("Q"));
            assert!(!r.scopes[scope.0]
                .definitions
                .get("Q")
                .is_some_and(|d| matches!(r.definitions[d.0].kind, DefinitionKind::Function(_))));
        }
    }
}
#[test]
fn p12_all_scalar_layouts_and_struct_count_boundary() {
    let (_,_,c)=pass("struct Empty{} struct Mixed{let empty:Empty;let unit:();let b:bool;let i:int16;let c:char;let f:float;let d:double;let n:uint64}").semantic.unwrap();
    let shape = c.structs.values().find(|s| s.name == "Mixed").unwrap();
    let l = shape.layout.as_ref().unwrap();
    assert_eq!(l.offsets, [0, 0, 0, 2, 4, 8, 16, 24]);
    assert_eq!((l.size, l.align, l.depth, l.occurrences), (32, 8, 2, 8));
    for (count, ok) in [(1024, true), (1025, false)] {
        let src = (0..count)
            .map(|i| format!("struct S{i}{{}} "))
            .collect::<String>();
        let result = frontend(&src);
        assert_eq!(result.passed(), ok, "{:?}", result.diagnostics());
        if !ok {
            assert!(codes(&result).contains(&"N8901".into()));
        }
    }
}

#[test]
fn p12_documented_negative_fixtures_have_exact_code_and_source_spans() {
    pass(include_str!(
        "../../../docs/development-v0.1/struct-proposal-fixtures/string-field.nova"
    ));
    pass(include_str!(
        "../../../docs/development-v0.1/struct-proposal-fixtures/user-init.nova"
    ));
    for (source,code,start,end) in [
        (include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/recursive-field.nova"),"N2101",24,28),
        (include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/immutable-root.nova"),"N3004",52,53),
        (include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/immutable-field.nova"),"N3004",54,55),
        (include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/constructor-arity.nova"),"N2201",46,49),
        (include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/missing-field.nova"),"N2001",62,63),
        (include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/nominal-mismatch.nova"),"N2101",73,77),
        (include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/shadowed-constructor.nova"),"N2101",57,61),
        (include_str!("../../../docs/development-v0.1/struct-proposal-fixtures/aggregate-interpolation.nova"),"N2101",60,61),
    ] {let result=frontend(source);assert!(result.diagnostics().iter().any(|d|d.code.to_string()==code && d.primary.span.start()==start && d.primary.span.end()==end),"{source}: {:?}",result.diagnostics());}
}

#[test]
fn p13_structural_identity_context_coercions_copy_and_excluded_operations() {
    pass(include_str!("../../../examples/tuples.nova"));
    pass("struct A{var x:int} func echo(t:(A,()))->(A,()){return t} func f(){var t=echo((A(1),()));let old=t;t.0.x=2}");
    pass("func echo(t:(int32,bool))->(int,bool){return t} func f(){let a:(int,bool)=echo((1,true));let b:(int32,bool)=a}");
    let (hir, _, checked) =
        pass("func f(a:int8,b:float){const C:(int8,)=(127,);let t:(int16,double)=(a,b)}")
            .semantic
            .unwrap();
    let tuple = hir
        .nodes()
        .iter()
        .find(|n| n.kind == HirKind::Tuple && n.children.len() == 2)
        .unwrap();
    assert_eq!(
        checked.coercions[tuple.children[0].0].and_then(|t| checked.types.get(t)),
        Some(Type::Int16)
    );
    assert_eq!(
        checked.coercions[tuple.children[1].0].and_then(|t| checked.types.get(t)),
        Some(Type::Float64)
    );
    for source in [
        "func f(){let a=(1,);let b:(int64,)=a}",
        "func f(){let a=(1,);let b:int=a}",
        "func f(){let a=(1,);let b=a==a}",
        "func f(){let a=(1,);let b=a as int}",
        "func f(){let a=(1,);let b=a.x}",
        "func f(){let a=1;let b=a.0}",
    ] {
        assert_eq!(codes(&frontend(source)), ["N2101"], "{source}");
    }
    assert_eq!(
        codes(&frontend(
            "func f(){let t=(1,);let x=t.999999999999999999999999999999999999999999}"
        )),
        ["N2001"]
    );
}
#[test]
fn p13_bundle_const_alias_private_factory_and_mixed_cycles() {
    let (_, _, checked) = p12_bundle(&[
        (
            "main",
            include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/main.nova"),
        ),
        (
            "tuples",
            include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/tuples.nova"),
        ),
    ]);
    assert!(!checked.has_errors(), "{:?}", checked.diagnostics);
    let (_, _, checked) = p12_bundle(&[
        (
            "main",
            "use lib::make;func f(){var t=(make(),);let old=t;t.0.x=2}",
        ),
        (
            "lib",
            "private struct Hidden{public var x:int} public func make()->Hidden{return Hidden(1)}",
        ),
    ]);
    assert!(!checked.has_errors(), "{:?}", checked.diagnostics);
    for source in [
        "struct A{let child:(A,)} func f(){}",
        "struct A{let child:(B,)} struct B{let child:(A,)} func f(){}",
    ] {
        assert!(codes(&frontend(source)).contains(&"N2101".into()));
    }
    assert_eq!(
        codes(&frontend("const A=(B,);const B=A.0;func f(){}")),
        ["N3202"]
    );
    assert_eq!(codes(&frontend("func f(){const x=(1/0,true)}")), ["N3201"]);
    assert_eq!(
        constant_value("func f(){const C=(3,true);const X=C.0}", "X"),
        (ConstValue::Int32(3), 2)
    );
}
#[test]
fn p13_const_and_mixed_aggregate_resource_boundaries() {
    let terms = vec!["1"; 5000].join("+");
    let source = format!("const C=({terms},);func f(){{}}");
    let (_, _, checked) = pass(&source).semantic.unwrap();
    assert!(checked
        .const_values
        .iter()
        .any(|c| matches!(c, ConstEvaluation::Value { nodes: 10000, .. })));
    let source = format!("const C=({terms}+1,);func f(){{}}");
    assert_eq!(codes(&frontend(&source)), ["N3202"]);
    pass(&format!(
        "func f(){{let t=({},)}}",
        vec!["()"; 1024].join(",")
    ));
    assert_eq!(
        codes(&frontend(&format!(
            "func f(){{let t=({},)}}",
            vec!["()"; 1025].join(",")
        ))),
        ["N8901"]
    );
    for (count, expected) in [(63, false), (64, true)] {
        let mut source = "struct S0{}".to_owned();
        for i in 1..=count {
            source += &format!("struct S{i}{{let next:(S{},)}}", i - 1);
        }
        source += "func f(){}";
        assert_eq!(
            codes(&frontend(&source)).contains(&"N8901".into()),
            expected
        );
    }
    let mut source = "struct S0{}".to_owned();
    for i in 1..=16 {
        source += &format!("struct S{i}{{let next:(S{p},S{p})}}", p = i - 1);
    }
    source += "func f(){}";
    assert!(codes(&frontend(&source)).contains(&"N8901".into()));
}
#[test]
fn p13_unique_shape_limit_reuse_and_source_order() {
    let mut source = String::new();
    for n in 0..4096 {
        let types = (0..13)
            .map(|bit| if n & (1 << bit) == 0 { "int" } else { "bool" })
            .collect::<Vec<_>>()
            .join(",");
        let values = (0..13)
            .map(|bit| if n & (1 << bit) == 0 { "1" } else { "true" })
            .collect::<Vec<_>>()
            .join(",");
        source += &format!("const C{n}:({types})=({values});");
    }
    let (_, _, checked) = pass(&(source.clone() + "func f(){let t=C0;let z=C4095}"))
        .semantic
        .unwrap();
    assert_eq!(checked.tuple_ids.len(), 4096);
    let types = (0..13)
        .map(|bit| {
            if 4096 & (1 << bit) == 0 {
                "int"
            } else {
                "bool"
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    let values = (0..13)
        .map(|bit| if 4096 & (1 << bit) == 0 { "1" } else { "true" })
        .collect::<Vec<_>>()
        .join(",");
    // A function body precedes annotations that are collected in an earlier pass.
    // The limit diagnostic must still name the first excess shape in source order.
    let earlier = format!("func earlier(){{let t=({values})}}{source}");
    let result = frontend(&earlier);
    assert_eq!(codes(&result), ["N8901"]);
    assert_eq!(
        result.diagnostics()[0].primary.span.start(),
        earlier.find("const C4095:").unwrap() + "const C4095:".len()
    );
    let annotation_start = source.len() + "const OVER:".len();
    source += &format!("const OVER:({types})=({values});func f(){{}}");
    let result = frontend(&source);
    assert_eq!(codes(&result), ["N8901"]);
    assert_eq!(
        result.diagnostics()[0].primary.span.start(),
        annotation_start
    );
}
#[test]
fn p13_tuple_layout_has_independent_padding_and_zero_size_oracle() {
    let (_,_,checked)=pass("struct Empty{} const C:((),Empty,uint8,uint16,char,float,double,(int8,uint64),bool)=((),Empty(),1,2,'🙂',0.5,-0.0,(-1,3),true);func f(){}").semantic.unwrap();
    let shape = checked
        .tuple_ids
        .iter()
        .map(|sid| &checked.structs[sid])
        .find(|s| s.fields.len() == 9)
        .unwrap();
    let l = shape.layout.as_ref().unwrap();
    assert_eq!(l.offsets, [0, 0, 0, 2, 4, 8, 16, 24, 40]);
    assert_eq!((l.size, l.align, l.depth, l.occurrences), (48, 8, 2, 11));
}

#[test]
fn p13_documented_negative_fixtures_have_exact_codes_and_byte_spans() {
    pass(include_str!(
        "../../../docs/development-v0.1/tuple-proposal-fixtures/string-element.nova"
    ));
    for (source,code,start,end) in [
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/immutable-root.nova"),"N3004",37,38),
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/immutable-field.nova"),"N3004",76,80),
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/index-range.nova"),"N2001",55,56),
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/arity-mismatch.nova"),"N2101",38,42),
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/element-mismatch.nova"),"N2101",43,44),
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/nominal-element.nova"),"N2101",81,85),
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/selector-exponent.nova"),"N1102",53,58),
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/aggregate-interpolation.nova"),"N2101",48,49),
(include_str!("../../../docs/development-v0.1/tuple-proposal-fixtures/recursive-tuple-field.nova"),"N2101",23,24),
    ] {
        let result=frontend(source);assert_eq!(codes(&result),[code],"{source}");
        let span=result.diagnostics()[0].primary.span;assert_eq!((span.start(),span.end()),(start,end),"{source}");
    }
}

#[test]
fn p14_documented_negative_fixtures_preserve_exact_code_and_byte_spans() {
    pass(include_str!(
        "../../../docs/development-v0.1/enum-proposal-fixtures/string_payload.nova"
    ));
    for (source, code, start, end) in [
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/missing_variant.nova"
            ),
            "N3101",
            66,
            71,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/duplicate_arm.nova"
            ),
            "N3102",
            91,
            95,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/after_wildcard.nova"
            ),
            "N3102",
            85,
            89,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/invalid_scrutinee.nova"
            ),
            "N2101",
            55,
            56,
        ),
        (
            include_str!("../../../docs/development-v0.1/enum-proposal-fixtures/wrong_enum.nova"),
            "N2101",
            90,
            94,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/unknown_variant.nova"
            ),
            "N2001",
            74,
            81,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/payload_arity.nova"
            ),
            "N2201",
            84,
            94,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/immutable_binder.nova"
            ),
            "N3004",
            97,
            98,
        ),
        (
            include_str!("../../../docs/development-v0.1/enum-proposal-fixtures/binder_scope.nova"),
            "N2001",
            109,
            110,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/recursive_value.nova"
            ),
            "N2101",
            46,
            47,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/duplicate_binder.nova"
            ),
            "N2002",
            100,
            101,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/duplicate_variant.nova"
            ),
            "N2002",
            47,
            48,
        ),
        (
            include_str!("../../../docs/development-v0.1/enum-proposal-fixtures/nullary_call.nova"),
            "N2201",
            71,
            77,
        ),
        (
            include_str!("../../../docs/development-v0.1/enum-proposal-fixtures/missing_bool.nova"),
            "N3101",
            49,
            54,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/guard_unsupported.nova"
            ),
            // P25 accepts guard syntax but guarded-only coverage is incomplete.
            "N3101",
            63,
            68,
        ),
    ] {
        // Validate current acceptance against the frozen rejection fixtures.
        if [
            include_str!(
                "../../../docs/development-v0.1/enum-proposal-fixtures/invalid_scrutinee.nova"
            ),
            include_str!("../../../docs/development-v0.1/enum-proposal-fixtures/nullary_call.nova"),
        ]
        .contains(&source)
        {
            pass(source);
            continue;
        }
        let result = frontend(source);
        assert!(
            result
                .diagnostics()
                .iter()
                .any(|d| d.code.to_string() == code
                    && (d.primary.span.start(), d.primary.span.end()) == (start, end)),
            "{source}\n{:?}",
            result.diagnostics()
        );
        assert!(!result.passed());
    }
}
#[test]
fn p14_copy_nominal_context_scope_flow_and_const_semantics() {
    pass("enum E{A(int8,(int,bool));B;} const C=E::A(7,(20,true));func f(e:E)->int{match e{E::A(x,t)=>{var y=x;y=y+1;return t.0},E::B=>{return 0}}}func main(){var e=C;let old=e;e=E::B;match old{E::A(x,_)=>{print(\"{x}\")},_=>{}}}");
    pass("func f(b:bool)->int{match b{false=>{return 1},true=>{return 2}}}func g(){var n=0;while n<3{n=n+1;match n==2{true=>{continue},false=>{if n==3{break}}}}}");
    pass("enum E{A(int);}func f(){let E=1;let x=E::A(2);let outer=3;match x{E::A(outer)=>{print(\"{outer}\")}}}");
    for (source, code) in [
        ("enum E{A;}enum F{A;}func f(){let x:E=F::A}", "N2101"),
        ("enum E{A;}func f(){let x=E::A==E::A}", "N2101"),
        ("enum E{A;}func f(){let x=E::A.0}", "N2101"),
        ("enum E{A;}func f(){print(\"{E::A}\")}", "N2101"),
        ("enum E{A(int8);}func f(){let x=E::A(128)}", "N2102"),
        (
            "enum E{A(int);}func f(){match E::A(1){E::A(x)=>{let x=2}}}",
            "N2002",
        ),
        (
            "func f(b:bool)->int{match b{true=>{return 1},false=>{}}}",
            "N3003",
        ),
        ("enum E{A(int);}const C=E::A(1/0);func f(){}", "N3201"),
        (
            "enum E{A(bool);}const C=E::A(false&&D);const D= C==C;func f(){}",
            "N3202",
        ),
        ("enum E{A((S,));}struct S{let e:E}func f(){}", "N2101"),
    ] {
        let result = frontend(source);
        assert!(
            codes(&result).contains(&code.into()),
            "{source}\n{:?}",
            result.diagnostics()
        );
    }
    let (value, nodes) = constant_value("enum E{A;}const X=E::A;func f(){}", "X");
    assert!(matches!(value,ConstValue::Enum(_,ref fields) if fields.is_empty()));
    assert_eq!(nodes, 1);
    let (value, nodes) =
        constant_value("enum E{A(int8,bool);}const X=E::A(7,true);func f(){}", "X");
    assert!(matches!(value,ConstValue::Enum(_,ref fields) if fields[0].ty()==Type::Int8));
    assert_eq!(nodes, 3);
}
#[test]
fn p14_enum_layout_has_independent_union_alignment_oracle() {
    let (_, _, c) =
        pass("struct Empty{}enum E{A;B(uint8,uint64,Empty,());C(char,bool);}func f(){}")
            .semantic
            .unwrap();
    let (eid, shape) = c.enums.iter().next().unwrap();
    let l = c.structs[&nova_types::StructId(eid.0)]
        .layout
        .as_ref()
        .unwrap();
    assert_eq!((l.size, l.align, l.depth, l.occurrences), (24, 8, 2, 6));
    assert_eq!(
        shape.variants[1].layout.as_ref().unwrap().offsets,
        [0, 8, 16, 16]
    );
    assert_eq!(shape.variants[2].layout.as_ref().unwrap().offsets, [0, 4]);
}

#[test]
fn p14_enum_resource_boundaries_and_const_node_budget() {
    let types = vec!["int"; 1024].join(",");
    let values = vec!["1"; 1024].join(",");
    pass(&format!(
        "enum E{{A({types});}}func f(){{let x=E::A({values})}}"
    ));
    let bad = frontend(&format!("enum E{{A({types},int);}}func f(){{}}"));
    assert!(codes(&bad).contains(&"N8901".into()));
    let diagnostic = bad
        .diagnostics()
        .iter()
        .find(|d| d.code.to_string() == "N8901")
        .unwrap();
    assert_eq!(
        diagnostic.primary.span.start(),
        format!("enum E{{A({types},").len()
    );
    assert!(diagnostic.notes.iter().any(|n| n.contains("1024")));

    let variants = (0..1024).map(|i| format!("V{i};")).collect::<String>();
    pass(&format!(
        "enum E{{{variants}}}func f(e:E){{match e{{_=>{{}}}}}}"
    ));
    assert!(
        codes(&frontend(&format!("enum E{{{variants}OVER;}}func f(){{}}")))
            .contains(&"N8901".into())
    );
    let declarations = (0..1024)
        .map(|i| format!("enum E{i}{{A;}}"))
        .collect::<String>();
    pass(&format!("{declarations}func f(){{}}"));
    assert!(codes(&frontend(&format!(
        "{declarations}enum OVER{{A;}}func f(){{}}"
    )))
    .contains(&"N8901".into()));
    let mut chain = "enum E0{A;}".to_string();
    for i in 1..128 {
        chain += &format!("enum E{i}{{A(E{});}}", i - 1);
    }
    pass(&format!("{chain}func f(){{}}"));
    assert!(codes(&frontend(&format!(
        "{chain}enum E128{{A(E127);}}func f(){{}}"
    )))
    .contains(&"N8901".into()));
    let mut tree = "enum E0{A;}".to_string();
    for i in 1..16 {
        tree += &format!("enum E{i}{{A(E{0},E{0});}}", i - 1);
    }
    pass(&format!("{tree}func f(){{}}"));
    assert!(codes(&frontend(&format!(
        "{tree}enum E16{{A(E15);B(E15);}}func f(){{}}"
    )))
    .contains(&"N8901".into()));
    // Enum constructor contributes one node and no separate qualified-path node.
    let sum = vec!["0"; 5000].join("+");
    let (_, n) = constant_value(
        &format!("enum E{{A(int);}}const C=E::A({sum});func f(){{}}"),
        "C",
    );
    assert_eq!(n, 10000);
    assert!(codes(&frontend(&format!(
        "enum E{{A(int);}}const C=E::A({sum}+0);func f(){{}}"
    )))
    .contains(&"N3202".into()));
    let arms = (0..1026).map(|_| "_=>{},").collect::<String>();
    let r = frontend(&format!("func f(){{match true{{{arms}}}}}"));
    assert!(codes(&r).contains(&"N8901".into()));
}

#[test]
fn p14_module_alias_identity_visibility_and_unused_cross_file_cycles() {
    let (_,_,c) = p12_bundle(&[
        ("main","use lib::Event as E;use lib::make;func f(){let E=1;let e:E=make();match e{E::A(x)=>{print(\"{x.value}\")},E::B=>{}}}"),
        ("lib","private struct Hidden{public let value:int}public enum Event{A(Hidden);B;}public func make()->Event{return Event::A(Hidden(1))}"),
    ]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    for (main, lib, code) in [
        (
            "use lib::f;func main(){lib::f()}",
            "public func f(){}",
            "N2001",
        ),
        (
            "use lib::Event;func f(){}",
            "private enum Event{A;}",
            "N2004",
        ),
        (
            "use lib::Event;func f(e:Event){match e{Event::A(x)=>{print(\"{x.value}\")}}}",
            "private struct Hidden{private let value:int}public enum Event{A(Hidden);}",
            "N2004",
        ),
        (
            "use lib::B;public enum A{V((B,));}func f(){}",
            "use main::A;public struct B{let next:A}",
            "N2101",
        ),
        (
            "use lib::Event;const A=Event::V(B);use lib::B;func f(){}",
            "use main::A;public enum Event{V(bool);}public const B=false && A==A",
            "N3202",
        ),
    ] {
        let (_, _, c) = p12_bundle(&[("main", main), ("lib", lib)]);
        assert!(
            c.diagnostics.iter().any(|d| d.code.to_string() == code),
            "{main} / {lib}: {:?}",
            c.diagnostics
        );
    }
}

#[test]
fn p15_proposal_failures_have_exact_utf8_byte_spans() {
    pass(include_str!(
        "../../../docs/development-v0.1/option-result-proposal-fixtures/string_payload.nova"
    ));
    for (source, code, start, end) in [
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/untyped_none.nova"), "N2103", 37, 41),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/untyped_result.nova"), "N2103", 37, 55),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/untyped_inner_none.nova"), "N2103", 50, 54),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/raw_wrapping.nova"), "N2101", 42, 43),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/payload_type.nova"), "N2101", 55, 59),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/existing_value_widen.nova"), "N2101", 73, 74),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/missing_option.nova"), "N3101", 34, 39),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/duplicate_none.nova"), "N3102", 71, 83),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/missing_result.nova"), "N3101", 46, 51),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/wrong_family.nova"), "N2101", 54, 66),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/wrong_error_type.nova"), "N2101", 68, 73),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/generic_arity.nova"), "N2101", 28, 44),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/unknown_variant.nova"), "N2001", 50, 57),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/immutable_binder.nova"), "N3004", 60, 61),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/binder_scope.nova"), "N2001", 79, 80),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/recursive_value.nova"), "N2101", 44, 45),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/user_generic.nova"), "N1102", 40, 43),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/try_unsupported.nova"), "N2103", 56, 74),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/nullary_call.nova"), "N2201", 42, 56),
        (include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/nullary_pattern_binder.nova"), "N2201", 62, 77),
    ] {
        if source == include_str!("../../../docs/development-v0.1/option-result-proposal-fixtures/nullary_call.nova") {
            pass(source);
            continue;
        }
        let r = frontend(source);
        assert!(!r.passed());
        assert!(r.diagnostics().iter().any(|d| d.code.to_string() == code && (d.primary.span.start(), d.primary.span.end()) == (start, end)), "{source}\n{:?}", r.diagnostics());
    }
}

#[test]
fn nullary_constructor_arity_and_expected_sum_type() {
    for (source, expected) in [
        ("enum E{A}func f(){let x=E::A(1)}", "N2201"),
        ("enum E{A(int)}func f(){let x=E::A()}", "N2201"),
        ("func f(){let x:int?=Option::None(1)}", "N2201"),
        ("func f(){let x=Option::None()}", "N2103"),
        ("func f(){let x:Result<int,bool>=Option::None()}", "N2101"),
    ] {
        assert_eq!(codes(&frontend(source)), [expected], "{source}");
    }
}
#[test]
fn p15_context_identity_shadow_const_and_match_flow() {
    pass("const X:int8?=Option::Some(7);const N:int8?=none;func f(v:int8?)->int8{match v{Option::Some(x)=>{return x},none=>{return 0}}}func g(){var x:Option<int8>=X;let old=x;x=N;let t:(int8?,)= (Option::Some(1),);let z:int??=Option::Some(none);let r:Result<(),int8>=Result::Success(());match r{Result::Success(_)=>{},Result::Error(e)=>{print(\"{e}\")}}}");
    pass("enum Option{Some(int8);None;}enum Result{Success(bool);Error;}func f(){let x=Option::Some(2);let y=Result::Success(true);let z:int?=none;match x{Option::Some(v)=>{},Option::None=>{}}match z{none=>{},_=>{}}}");
    pass("func Option()->int{return 2}func Some()->int{return 3}func f(){let Option=1;let x:Option<int8>=Option::Some(2);let y=Some();let z=Option::Some(4);let q:Option<int32>=z}");
    pass("struct S{var x:int8?}enum E{A(Result<int8,bool>);B;}func f(){var p=(S(none),);p.0.x=Option::Some(3);let e=E::A(Result::Success(1));match e{E::A(r)=>{match r{Result::Success(x)=>{},Result::Error(e)=>{}}},E::B=>{}}}");
    for (source, code) in [
        ("func f(){let x=Option}", "N2101"),
        ("func f(a:Option){}", "N2101"),
        ("func f(a:int<int>){}", "N1102"),
        ("func f(a:Option<int>){let x=a==a}", "N2101"),
        ("func f(a:int?){print(\"{a}\")}", "N2101"),
        ("func f(a:int?){let x=a.0}", "N2101"),
        ("func f(){let x:Result<int,bool>=Option::Some(1)}", "N2101"),
        ("func f(){let x:Option<int>=Result::Error(true)}", "N2101"),
        ("func f(){let x=Option::Some()}", "N2201"),
        ("func f(){let x=Result::Success}", "N2201"),
        ("const C:int8?=Option::Some(127+1);func f(){}", "N3201"),
        (
            "const C:int?=Option::Some(D);const D:int=C;func f(){}",
            "N3202",
        ),
        (
            "func f(x:int?)->int{match x{Option::Some(y)=>{return y},none=>{}}}",
            "N3003",
        ),
    ] {
        let r = frontend(source);
        assert!(
            codes(&r).contains(&code.into()),
            "{source}\n{:?}",
            r.diagnostics()
        );
    }
    let (_, _, c) =
        pass("func f(a:int?,b:Option<int32>,c:Result<int8,bool>,d:Result<int8,bool>,e:int??){}")
            .semantic
            .unwrap();
    assert_eq!(c.sums.len(), 3);
    assert_eq!(c.definition_types[2], c.definition_types[3]);
    let (v, n) = constant_value("const C:int??=Option::Some(none);func f(){}", "C");
    assert!(
        matches!(v,ConstValue::Enum(_,ref f) if matches!(f[0],ConstValue::Enum(_,ref f) if f.is_empty()))
    );
    assert_eq!(n, 2);
    let (_, n) = constant_value(
        "const C:Result<(),bool>=Result::Success(());func f(){}",
        "C",
    );
    assert_eq!(n, 2);
}
#[test]
fn p15_layout_oracles_and_unique_specialization_limits() {
    let (_,_,c)=pass("func f(a:()?,b:Option<(int8,uint64)>,c:Option<Option<(int8,uint64)>>,d:Result<(),uint64>){}").semantic.unwrap();
    let layouts = c
        .sums
        .iter()
        .map(|(id, key)| {
            (
                key.clone(),
                c.structs[&nova_types::StructId(id.0)]
                    .layout
                    .clone()
                    .unwrap(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(layouts.len(), 4);
    for (key, l) in &layouts {
        match (key.family, key.arguments.as_slice()) {
            (nova_types::SumFamily::Option, [Type::Unit]) => assert_eq!((l.size, l.align), (4, 4)),
            (nova_types::SumFamily::Option, [Type::Tuple(_)]) => {
                assert_eq!((l.size, l.align), (24, 8))
            }
            (nova_types::SumFamily::Option, [Type::Enum(_)]) => {
                assert_eq!((l.size, l.align), (32, 8))
            }
            (nova_types::SumFamily::Result, [Type::Unit, Type::UInt64]) => {
                assert_eq!((l.size, l.align), (16, 8))
            }
            _ => panic!("unexpected {key:?}"),
        }
    }
    let declarations = (0..512)
        .map(|i| format!("struct S{i}{{}}"))
        .collect::<String>();
    let payloads = [
        "int8", "uint8", "int16", "uint16", "int32", "uint32", "int64", "uint64",
    ];
    let types = (0..512)
        .flat_map(|i| payloads.map(move |p| format!("func f{i}_{p}(x:Result<S{i},{p}>){{}}")))
        .collect::<String>();
    pass(&format!("{declarations}{types}"));
    let source = format!("{declarations}{types}func over(x:Option<S0>){{}}");
    let r = frontend(&source);
    let diagnostics = r.diagnostics();
    let d = diagnostics
        .iter()
        .find(|d| d.code.to_string() == "N8901")
        .unwrap();
    assert_eq!(d.primary.span.start(), source.find("Option<S0>").unwrap());
    assert!(d.notes.iter().any(|n| n.contains("4096")));
    let sum = vec!["0"; 5000].join("+");
    let (_, n) = constant_value(
        &format!("const C:int?=Option::Some({sum});func f(){{}}"),
        "C",
    );
    assert_eq!(n, 10000);
    assert!(codes(&frontend(&format!(
        "const C:int?=Option::Some({sum}+0);func f(){{}}"
    )))
    .contains(&"N3202".into()));
}
#[test]
fn p15_module_alias_private_factory_and_failed_import_shadow() {
    let (_, _, c) = p12_bundle(&[
        (
            "main",
            include_str!(
                "../../../docs/development-v0.1/option-result-proposal-fixtures/main.nova"
            ),
        ),
        (
            "values",
            include_str!(
                "../../../docs/development-v0.1/option-result-proposal-fixtures/values.nova"
            ),
        ),
    ]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let (_, _, c) = p12_bundle(&[
        (
            "main",
            "use lib::Choice as Option;func f(){let x=Option::Some(1);let y:int?=none;}",
        ),
        ("lib", "public enum Choice{Some(int8);None;}"),
    ]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let (_, _, c) = p12_bundle(&[
        ("main", "use lib::Option;func f(x:Option<int>){}"),
        ("lib", "private enum Option{Some(int);None;}"),
    ]);
    assert!(c.diagnostics.iter().any(|d| d.code.to_string() == "N2004"));
    assert!(!c.diagnostics.iter().any(|d| d.code.to_string() == "N2001"));
    let (_,_,c)=p12_bundle(&[("main","use lib::make;func f(){match make(){Option::Some(x)=>{print(\"{x.value}\")},none=>{}}}"),("lib","private struct H{private let value:int}public func make()->H?{return Option::Some(H(1))}")]);
    assert!(c.diagnostics.iter().any(|d| d.code.to_string() == "N2004"));
}

#[test]
fn p15_mixed_cycles_depth_occurrence_and_first_origin_are_bounded() {
    pass("func f(a:Option /*a*/ <int /*b*/, /*c*/ > /*d*/ ?){let x:int /*e*/ ?=none}");
    let mut chain = "struct S0{}".to_string();
    for i in 1..64 {
        chain += &format!("struct S{i}{{let x:S{}?}}", i - 1);
    }
    pass(&format!("{chain}func f(x:S63?){{}}"));
    let r = frontend(&format!("{chain}struct S64{{let x:S63?}}func f(){{}}"));
    assert!(codes(&r).contains(&"N8901".into()));
    let mut tree = "struct S0{let x:int?}".to_string();
    for i in 1..14 {
        tree += &format!("struct S{i}{{let a:S{0}?;let b:S{0}?}}", i - 1);
    }
    pass(&format!("{tree}func f(){{}}"));
    assert!(codes(&frontend(&format!(
        "{tree}struct S14{{let a:S13?;let b:S13?}}func f(){{}}"
    )))
    .contains(&"N8901".into()));
    for source in [
        "struct S{let x:Result<(),S>}func f(){}",
        "struct S{let x:(S?,)}func f(){}",
        "enum E{A(Option<S>);}struct S{let x:Result<E,bool>}func f(){}",
    ] {
        assert!(
            codes(&frontend(source)).contains(&"N2101".into()),
            "{source}"
        );
    }
    let (hir, _, c) = pass("func early(){let x=Option::Some(1)}func later(x:int?){}")
        .semantic
        .unwrap();
    let eid = *c.sums.keys().next().unwrap();
    let at = c.sum_origins[&eid];
    assert!(matches!(hir.nodes()[at.0].kind, HirKind::Call));
    assert_eq!(hir.nodes()[at.0].span.start(), 19);
    for source in [
        "func f(x:Option<Span<int>>){}",
        "func f(x:Result<int,Span<int>>){}",
        "func f(){let x=Option<int>::Some(1)}",
    ] {
        assert!(
            codes(&frontend(source)).contains(&"N1102".into()),
            "{source}"
        );
    }
}

#[test]
fn p16_contract_diagnostics_exact_utf8_spans_and_cascade_suppression() {
    let cases: &[(&str, &str, usize, usize, &[&str])] = &[
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/non_result_operand.nova"
            ),
            "N2101",
            56,
            57,
            &[],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/option_operand.nova"
            ),
            "N2101",
            62,
            63,
            &[],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/nominal_lookalike.nova"
            ),
            "N2101",
            92,
            93,
            &[],
        ),
        (
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/unit_return.nova"),
            "N3002",
            52,
            55,
            &[],
        ),
        (
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/option_return.nova"),
            "N3002",
            58,
            61,
            &[],
        ),
        (
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/error_width.nova"),
            "N2101",
            71,
            74,
            &[],
        ),
        (
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/error_nominal.nova"),
            "N2101",
            88,
            91,
            &[],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/return_raw_success.nova"
            ),
            "N2101",
            71,
            76,
            &[],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/missing_return.nova"
            ),
            "N3003",
            63,
            76,
            &[],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/untyped_constructor.nova"
            ),
            "N2103",
            60,
            78,
            &[],
        ),
        (
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/global_const.nova"),
            "N3201",
            71,
            74,
            &["N3002"],
        ),
        (
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/local_const.nova"),
            "N3201",
            72,
            75,
            &["N3002"],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/skipped_const_rhs.nova"
            ),
            "N3201",
            82,
            85,
            &["N3002"],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/wrong_condition.nova"
            ),
            "N3001",
            67,
            72,
            &[],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/success_narrowing.nova"
            ),
            "N2101",
            78,
            83,
            &[],
        ),
        (
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/unit_value.nova"),
            "N2101",
            73,
            78,
            &[],
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/try-proposal-fixtures/nested_error_mismatch.nova"
            ),
            "N2101",
            83,
            86,
            &[],
        ),
        (
            include_str!("../../../docs/development-v0.1/try-proposal-fixtures/missing_name.nova"),
            "N2001",
            56,
            63,
            &["N2101", "N3002", "N2103"],
        ),
    ];
    for &(source, code, start, end, forbidden) in cases {
        let result = frontend(source);
        assert!(!result.passed(), "{source}");
        assert!(
            result
                .diagnostics()
                .iter()
                .any(|d| d.code.to_string() == code
                    && (d.primary.span.start(), d.primary.span.end()) == (start, end)),
            "{source}\n{:?}",
            result.diagnostics()
        );
        assert!(
            !result
                .diagnostics()
                .iter()
                .any(|d| forbidden.contains(&d.code.to_string().as_str())),
            "{source}\n{:?}",
            result.diagnostics()
        );
        if code == "N3201" {
            let d = result
                .diagnostics()
                .iter()
                .find(|d| d.code.to_string() == code)
                .unwrap();
            assert!(d.secondary.iter().any(|l| result
                .sources
                .slice(l.span)
                .unwrap()
                .starts_with("const")));
        }
    }
}
#[test]
fn p16_exact_normalized_error_context_nested_flow_and_aliases() {
    for source in [
        "func f(r:Result<int8,Option<int>>)->Result<int16,int?>{let n:int16=try r;return Result::Success(n)}",
        "func f(r:Result<Result<int8,bool>,bool>)->Result<int8,bool>{return try r}",
        "func f(r:Result<Result<int8,bool>,bool>)->Result<int16,bool>{let n:int16=try try r;return Result::Success(n)}",
        "func f(r:Result<(),()>)->Result<(),()>{try r;return Result::Success(())}",
        "func f(r:Result<int,bool>)->Result<int,bool>{let Result=3;let n=try r;return Result::Success(n)}",
        "const R:Result<int,bool>=Result::Error(true);func f()->Result<int,bool>{let n=try R;return Result::Success(n)}",
        "func f(r:Result<int,bool>,b:bool)->Result<int,bool>{match b{true=>{return Result::Success(try r)},false=>{return Result::Error(false)}}}",
    ] { pass(source); }
    let r=pass("func f(r:Result<int8,bool>)->Result<int16,bool>{let n:int16=try r;return Result::Success(n)}");
    let (hir, _, checked) = r.semantic.unwrap();
    let at = hir
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::Try { .. }))
        .unwrap();
    assert_eq!(checked.types.get(checked.type_table[at]), Some(Type::Int8));
    assert_eq!(
        checked.coercions[at].and_then(|t| checked.types.get(t)),
        Some(Type::Int16)
    );
    for source in [
        "func f(r:Result<int,int8>)->Result<int,int>{let n=try r;return Result::Success(n)}",
        "func f()->Result<int8,bool>{let n:int8=try Result::Error(true);return Result::Success(n)}",
        "func f(r:Result<int,bool>)->Result<int,bool>{let n=try r as int8;return Result::Success(n)}",
    ] { assert!(!frontend(source).passed(),"{source}"); }
    pass("func f(r:Result<int,bool>)->Result<int8,bool>{let n=(try r) as int8;return Result::Success(n)}");
}
#[test]
fn p16_const_cycles_and_normal_path_return_remain_required() {
    for source in [
        "const R:Result<bool,bool>=Result::Success(B);const B=false&&try R;func main(){}",
        "const R:Result<bool,bool>=Result::Error(B);const B=true||try R;func main(){}",
    ] {
        let r = frontend(source);
        assert!(codes(&r).contains(&"N3202".into()), "{:?}", r.diagnostics());
    }
    let r = frontend(
        "const R:Result<int,bool>=Result::Error(true);func f()->Result<int,bool>{let n=try R}",
    );
    assert!(codes(&r).contains(&"N3003".into()));
}

#[test]
fn p17_diagnostics_exact_spans_mapping_and_error_cascades() {
    for (source,code,start,end) in [
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/unknown_label.nova"), "N2201", 35, 40),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/duplicate_label.nova"), "N2201", 43, 48),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/positional_collision.nova"), "N2201", 37, 42),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/positional_after_named.nova"), "N2201", 42, 43),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/missing_argument.nova"), "N2201", 36, 42),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/excess_positional.nova"), "N2201", 33, 34),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/wrong_expected_type.nova"), "N2101", 42, 43),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/mapped_literal_range.nova"), "N2102", 47, 50),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/builtin_label.nova"), "N2201", 18, 23),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/enum_label.nova"), "N2201", 40, 45),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/sum_label.nova"), "N2201", 52, 57),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/unresolved_callee.nova"), "N2001", 12, 19),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/unicode_unknown.nova"), "N2201", 58, 67),
        (include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/const_call.nova"), "N3201", 47, 57),
    ] {
        let result=frontend(source);assert!(!result.passed(),"{source}");
        assert!(result.diagnostics().iter().any(|d|d.code.to_string()==code&&d.primary.span.start()==start&&d.primary.span.end()==end),"{source} {:?}",result.diagnostics());
    }
    for source in [
        "func main(){missing(value:1)}",
        "func f(a:int8){}func main(){f(unknown:1000)}",
    ] {
        let result = frontend(source);
        assert!(!codes(&result).iter().any(|c| c == "N2101" || c == "N2102"));
    }
    assert_eq!(codes(&frontend("func main(){missing(value:1)}")), ["N2001"]);
    assert_eq!(
        codes(&frontend(
            "func f(a:int8,b:int8){}func main(){f(unknown:1)}"
        )),
        ["N2201"]
    );
    assert_eq!(
        codes(&frontend("func f(a:int8){}func main(){let f=1;f(a:1)}")),
        ["N2101"]
    );
}
#[test]
fn p17_context_forward_shadow_alias_spelling_and_const_are_preserved() {
    // P23 supersedes the historical P17 positional-only struct rejection.
    pass(include_str!(
        "../../../docs/development-v0.1/named-arguments-proposal-fixtures/struct_label.nova"
    ));
    for source in [
        include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/function_print_shadow.nova"),
        include_str!("../../../docs/development-v0.1/named-arguments-proposal-fixtures/forward_recursive_grouped.nova"),
        "func f(a:int8?,b:(int8,bool),c:Result<char,()>){ }func main(){f(c:Result::Success('🙂'),b:(1,true),a:none)}",
        "func f(int:int8,int32:int16,float:float,double:double,_:bool){}func main(){f(int32:300,int:1,double:1e100,float:0.5,_:true)}",
    ] { pass(source); }
    for source in [
        "func f(a:int8)->int8{return a}func main(){const x=f(a:1)}",
        "func f(a:int8)->bool{return true}func main(){const x=false&&f(a:1)}",
    ] {
        assert_eq!(codes(&frontend(source)), ["N3201"]);
    }
    let (hir, _, checked) = pass("func f(a:int8,b:int16){}func main(){f(b:300,a:-128)}")
        .semantic
        .unwrap();
    let mapping = checked.named_calls.iter().flatten().next().unwrap();
    assert_eq!(mapping.parameters, [1, 0]);
    assert!(matches!(
        hir.nodes()[mapping.arguments[0].0].kind,
        HirKind::NamedArgument { .. }
    ));
}

#[test]
fn p18_diagnostics_exact_spans_and_default_error_cascades() {
    for (source,code,start,end,forbidden) in [
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/unknown_label.nova"), "N2201", 40, 45, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/duplicate_label.nova"), "N2201", 48, 53, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/positional_after_named.nova"), "N2201", 49, 50, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/missing_required.nova"), "N2201", 41, 44, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/excess_positional.nova"), "N2201", 38, 44, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/default_type.nova"), "N2101", 18, 19, &["N3201"]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/default_range.nova"), "N2102", 18, 21, &["N3201"]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/unused_overflow.nova"), "N3201", 18, 23, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/default_divide_zero.nova"), "N3201", 19, 22, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/parameter_reference.nova"), "N2001", 28, 32, &["N3201"]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/self_reference.nova"), "N2001", 18, 23, &["N3201"]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/caller_local_reference.nova"), "N2001", 18, 28, &["N3201"]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/default_function_call.nova"), "N3201", 46, 49, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/default_interpolation.nova"), "N3201", 20, 27, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/skipped_function_call.nova"), "N3201", 66, 77, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/default_try.nova"), "N3201", 79, 82, &["N3002"]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/undefined_default.nova"), "N2001", 18, 27, &["N3201"]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/const_function_call.nova"), "N3201", 56, 59, &[] as &[&str]),
        (include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/builtin_label.nova"), "N2201", 44, 49, &[] as &[&str]),
    ] {
        let r=frontend(source);assert!(!r.passed(),"{source}");
        assert!(r.diagnostics().iter().any(|d|d.code.to_string()==code&&d.primary.span.start()==start&&d.primary.span.end()==end),"{source} {:?}",r.diagnostics());
        assert!(!r.diagnostics().iter().any(|d|forbidden.contains(&d.code.to_string().as_str())),"{source} {:?}",r.diagnostics());
        if code=="N3201" && !source.contains("const VALUE") {
            let d=r.diagnostics().iter().find(|d|d.code.to_string()==code).unwrap();
            assert!(d.secondary.iter().any(|l|r.sources.slice(l.span).unwrap().starts_with("value:")));
        }
    }
    let r = frontend("func f(value:int8=127+1){}func main(){f(0);f(value:1)}");
    assert_eq!(codes(&r), ["N3201"]);
    assert_eq!(
        codes(&frontend(
            "func f(a:int8=1,b:int8=2){}func main(){f(other:1000)}"
        )),
        ["N2201"]
    );
}
#[test]
fn p18_declaration_scope_type_context_forward_aliases_and_const_rules() {
    for source in [
        include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/unicode_print_shadow.nova"),
        include_str!("../../../docs/development-v0.1/default-arguments-proposal-fixtures/forward_recursive_grouped.nova"),
        "func f(a:int8=BASE,b:bool=false&&(1/0==0)){}const BASE:int8=7;func main(){f()}",
        "struct S{let n:int8;}enum E{One(S)}func f(s:S=S(7),e:E=E::One(S(8)),r:Result<int8,bool>=Result::Success(9),o:int8?=none,u:()=(),text:string=\"a\\0🙂\"){}func main(){f()}",
        "func f(a:int8=-128,b:uint8=255,c:int16=-32768,d:uint16=65535,e:int32=-2147483648,f:uint32=4294967295,g:int64=-9223372036854775808,h:uint64=18446744073709551615,i:float=0.5,j:double=1e100,k:char='🙂',flag:bool=true){}func main(){f()}",
        "func f(value:int8=127 as int8)->int8{return value}func main(){let n=f()}",
    ] {pass(source);}
    let (hir,_,c)=p12_bundle(&[
        ("main","use lib::f as renamed;const VALUE:int8=99;func main(){let VALUE:int8=100;renamed()}"),
        ("lib","use other::VALUE as imported;private const VALUE:int8=7;public func f(VALUE:int8=VALUE,other:int8=imported){}"),
        ("other","public const VALUE:int8=8"),
    ]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let values = c
        .defaults
        .iter()
        .flatten()
        .map(|d| match &d.evaluation {
            ConstEvaluation::Value {
                value: ConstValue::Integer(v),
                ..
            } => v.value(),
            _ => panic!("unexpected {:?}", d.evaluation),
        })
        .collect::<Vec<_>>();
    assert_eq!(values, [7, 8]);
    for d in c.defaults.iter().flatten() {
        assert_eq!(
            hir.nodes()[d.argument.initializer.0].span.file().as_u32(),
            1
        );
    }
    for source in [
        "const A:int8=B;const B:int8=A;func f(v:int8=A){}",
        "const A:int8=127+1;func f(v:int8=A){}",
    ] {
        let r = frontend(source);
        assert_eq!(
            r.diagnostics()
                .iter()
                .filter(|d| d.code.to_string() == "N3201")
                .count(),
            usize::from(source.contains("127+1"))
        );
        assert!(!r.passed());
    }
}
#[test]
fn p18_default_budget_is_per_declaration_and_includes_skipped_rhs() {
    let terms = vec!["1"; 5000].join("+");
    let r = pass(&format!(
        "func f(a:int=({terms}),b:int=({terms})){{}}func main(){{f();f();f(0,0)}}"
    ));
    let (_, _, c) = r.semantic.unwrap();
    assert!(c
        .defaults
        .iter()
        .flatten()
        .all(|d| matches!(d.evaluation, ConstEvaluation::Value { nodes: 10000, .. })));
    let too_many = vec!["1"; 5001].join("+");
    for expr in [too_many, format!("false&&({terms}==0)")] {
        let ty = if expr.starts_with("false") {
            "bool"
        } else {
            "int"
        };
        let r = frontend(&format!("func f(value:{ty}={expr}){{}}func main(){{}}"));
        let d = r
            .diagnostics()
            .iter()
            .find(|d| d.code.to_string() == "N3202")
            .unwrap();
        assert!(d.notes.iter().any(|n| n.contains("10000")));
        assert!(!codes(&r).contains(&"N3201".into()));
    }
}

#[test]
fn p19_range_loop_fixture_diagnostics_exact_spans_and_error_cascades() {
    for (source,code,start,end,forbidden) in [
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/float_bound.nova"),"N2101",22,25,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/string_bound.nova"),"N2101",30,35,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/bool_bound.nova"),"N2101",22,26,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/char_bound.nova"),"N2101",22,25,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/unit_bound.nova"),"N2101",22,24,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/aggregate_bound.nova"),"N2101",22,27,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/no_common_integer.nova"),"N2101",55,66,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/peer_literal_range.nova"),"N2102",40,43,&["N2101"] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/undefined_bound.nova"),"N2001",22,29,&["N2101"] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/binder_not_in_bound_scope.nova"),"N2001",26,31,&["N2101"] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/binder_outside.nova"),"N2001",45,48,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/immutable_binder.nova"),"N3004",38,43,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/duplicate_binder.nova"),"N2002",42,47,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/chained_range.nova"),"N1103",32,39,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/range_value.nova"),"N1102",25,30,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/iterable_value.nova"),"N1102",22,27,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/wildcard_binder.nova"),"N1102",17,18,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/loop_missing_return.nova"),"N3003",14,35,&[] as &[&str])
    ] {
        let result=frontend(source);assert!(!result.passed(),"{source}");
        assert!(result.diagnostics().iter().any(|d|d.code.to_string()==code&&d.primary.span.start()==start&&d.primary.span.end()==end),"{source} {:?}",result.diagnostics());
        assert!(!result.diagnostics().iter().any(|d|forbidden.contains(&d.code.to_string().as_str())),"{source} {:?}",result.diagnostics());
    }
}
#[test]
fn p19_integer_peer_promotion_binder_scope_and_conservative_return() {
    for (name, ty, min, max) in INTEGER_CASES {
        let r=pass(&format!("func f(){{const LOW:{name}={min};const HIGH:{name}={max};for value in LOW until HIGH {{let n:{name}=value;break}}for value in HIGH through HIGH {{continue}}}}"));
        let (_, _, c) = r.semantic.unwrap();
        assert!(c
            .ranges
            .iter()
            .flatten()
            .all(|i| c.types.get(i.ty) == Some(ty)));
    }
    for source in [include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/unicode_scope_and_snapshots.nova"),include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/integer_edges_and_mixed_jumps.nova"),
        "func f()->int{loop{return 1}return 2}","func f()->int{for i in 0 through 1{return i}return 2}",
        "func f(){for i in 0 until 1 {break;let never=1}loop {break;continue}}",
        "func f(){let hi:int8=3;for i in (0+1) until hi {let v:int8=i}let lo:int8=-1;let end:uint8=2;for i in lo until end {let v:int16=i}}",
    ] {pass(source);}
    let (_, _, c) = p12_bundle(&[
        (
            "main",
            include_str!("../../../docs/development-v0.1/range-loop-proposal-fixtures/main.nova"),
        ),
        (
            "helpers",
            include_str!(
                "../../../docs/development-v0.1/range-loop-proposal-fixtures/helpers.nova"
            ),
        ),
    ]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    for source in [
        "func f()->int{for i in 0 through 1{return i}}",
        "func f()->int{loop{break}}",
    ] {
        assert!(codes(&frontend(source)).contains(&"N3003".into()));
    }
    let r = pass("func f(){var value=3;for value in value until 4 {if true {let value=99}}}");
    let (_, resolved, c) = r.semantic.unwrap();
    let binders = resolved
        .definitions
        .iter()
        .enumerate()
        .filter(|(_, d)| d.name == "value" && !d.mutable)
        .collect::<Vec<_>>();
    assert_eq!(binders.len(), 2);
    assert_eq!(c.ranges.iter().flatten().count(), 1);
    assert_eq!(
        codes(&frontend(
            "func f(){for i in 0 until 1 {break;let never=missing}}"
        )),
        ["N2001"]
    );
}

#[test]
fn p20_exists_fixture_diagnostics_exact_utf8_spans_and_cascades() {
    for (source,code,start,end,forbidden) in [
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/integer_operand.nova"),"N2101",55,56,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/float_operand.nova"),"N2101",55,58,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/bool_operand.nova"),"N2101",55,60,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/string_operand.nova"),"N2101",55,60,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/unit_operand.nova"),"N2101",69,74,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/tuple_operand.nova"),"N2101",55,63,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/user_enum.nova"),"N2101",85,98,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/result_operand.nova"),"N2101",101,106,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/shadowed_option.nova"),"N2101",87,102,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/none_without_context.nova"),"N2103",55,59,&["N2101","N3201"] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/nested_none_without_context.nova"),"N2103",68,72,&["N2101","N3201"] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/repeated_exists.nova"),"N2101",76,88,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/bool_numeric_cast.nova"),"N2101",76,95,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/try_precedence.nova"),"N2101",153,160,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/undefined_operand.nova"),"N2001",55,64,&["N2101","N3201"] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/const_runtime_call.nova"),"N3201",83,90,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/skipped_const_runtime_call.nova"),"N3201",92,99,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/default_runtime_call.nova"),"N3201",85,92,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/newline_before_exists.nova"),"N1102",93,99,&[] as &[&str]),
(include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/bool_not_callable.nova"),"N2101",76,88,&[] as &[&str]),
    ] {
        let r=frontend(source);assert!(!r.passed(),"{source}");
        assert!(r.diagnostics().iter().any(|d|d.code.to_string()==code&&d.primary.span.start()==start&&d.primary.span.end()==end),"{source} {:?}",r.diagnostics());
        assert!(!r.diagnostics().iter().any(|d|forbidden.contains(&d.code.to_string().as_str())),"{source} {:?}",r.diagnostics());
    }
}
#[test]
fn p20_exists_copy_families_context_isolation_truthiness_and_scopes() {
    let (_, _, checked) = p12_bundle(&[
        (
            "main",
            include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/main.nova"),
        ),
        (
            "helpers",
            include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/helpers.nova"),
        ),
    ]);
    assert!(!checked.has_errors(), "{:?}", checked.diagnostics);
    for source in [
        include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/newline_and_shadow.nova"),
        include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/skipped_abort.nova"),
        include_str!("../../../docs/development-v0.1/exists-proposal-fixtures/operand_abort.nova"),
        "func f(x:int?)->bool{return x exists}func g(x:int?){if x exists {}while x exists {break}loop{if x exists{break}break}for i in 0 until 1 {if x exists{continue}}match x exists {true=>{},false=>{}}}",
        "const ABSENT:int?=none;const A=Option::Some(0) exists;const B=Option::Some(false) exists;const C=Option::Some(()) exists;const D:int??=Option::Some(none);const E=D exists;const F=ABSENT exists;func f(x:bool=A){}",
    ]{pass(source);}
    for (ty, value) in [
        ("int8", "-128"),
        ("uint8", "255"),
        ("int16", "-32768"),
        ("uint16", "65535"),
        ("int", "0"),
        ("uint32", "0"),
        ("int64", "0"),
        ("uint64", "0"),
        ("float", "0.0"),
        ("double", "-0.0"),
        ("bool", "false"),
        ("char", "'🙂'"),
        ("()", "()"),
        ("(int,bool)", "(0,false)"),
    ] {
        let r=pass(&format!("const O:{ty}?=Option::Some({value});const PRESENT=O exists;func f(x:{ty}?)->bool{{return x exists}}"));
        let (_, res, c) = r.semantic.unwrap();
        let id = res
            .definitions
            .iter()
            .position(|d| d.name == "PRESENT")
            .unwrap();
        assert!(matches!(
            c.const_values[id],
            ConstEvaluation::Value {
                value: ConstValue::Bool(true),
                ..
            }
        ));
    }
    let r =
        pass("struct S{let n:int}enum E{V(S)}const O:E?=Option::Some(E::V(S(0)));const P=O exists");
    let (_, res, c) = r.semantic.unwrap();
    let id = res.definitions.iter().position(|d| d.name == "P").unwrap();
    assert!(matches!(
        c.const_values[id],
        ConstEvaluation::Value {
            value: ConstValue::Bool(true),
            ..
        }
    ));
    assert_eq!(
        codes(&frontend("func f(){let x:bool=none exists}")),
        ["N2103"]
    );
    assert_eq!(
        codes(&frontend("func f(){let x=Option::None exists}")),
        ["N2103"]
    );
    assert_eq!(
        codes(&frontend(
            "func f(){let x=Option::Some(1) exists exists exists}"
        )),
        ["N2101"]
    );
    assert_eq!(
        codes(&frontend("const O:int?=none;const P=O exists")),
        Vec::<String>::new()
    );
    let (_,_,c)=p12_bundle(&[
        ("main","use lib::Option as Custom;func main(){let a:int?=none;let b=a exists;let c=Custom::Some(1)}"),
        ("lib","public enum Option{Some(int);None}"),
    ]);
    assert!(!c.has_errors());
}
#[test]
fn p20_exists_const_cycles_checked_evaluation_defaults_and_exact_budget() {
    for expr in ["Option::Some(B) exists", "false && Option::Some(B) exists"] {
        let r = frontend(&format!(
            "const A:bool={expr};const B:bool=A;func main(){{}}"
        ));
        assert!(!r.passed());
        assert!(codes(&r).contains(&"N3202".into()));
    }
    let (_, _, c) = p12_bundle(&[
        (
            "main",
            "use lib::B;public const A:bool=Option::Some(B) exists;func main(){}",
        ),
        ("lib", "use main::A;public const B:bool=A"),
    ]);
    assert!(c.diagnostics.iter().any(|d| d.code.to_string() == "N3202"));
    for source in [
        "const P=Option::Some(1/0) exists;func main(){}",
        "func f(p:bool=Option::Some(1/0) exists){}",
    ] {
        let r = frontend(source);
        let d = r
            .diagnostics()
            .iter()
            .find(|d| d.code.to_string() == "N3201")
            .unwrap();
        assert_eq!(r.sources.slice(d.primary.span).unwrap(), "1/0");
    }
    pass("const P=false && Option::Some(1/0) exists;func f(p:bool=true || Option::Some(1/0) exists){}");
    let terms = vec!["0"; 4999].join("+");
    let expr = format!("(Option::Some({terms}) exists)");
    let r = pass(&format!(
        "const P={expr};func f(p:bool={expr},q:bool={expr}){{const LOCAL={expr}}}"
    ));
    let (_, res, c) = r.semantic.unwrap();
    for (i, d) in res
        .definitions
        .iter()
        .enumerate()
        .filter(|(_, d)| d.constant)
    {
        assert!(
            matches!(
                c.const_values[i],
                ConstEvaluation::Value {
                    value: ConstValue::Bool(true),
                    nodes: 10000
                }
            ),
            "{} {:?}",
            d.name,
            c.const_values[i]
        );
    }
    assert!(c
        .defaults
        .iter()
        .flatten()
        .all(|d| matches!(d.evaluation, ConstEvaluation::Value { nodes: 10000, .. })));
    for source in [
        format!("const P=({expr});func main(){{}}"),
        format!("func f(p:bool=({expr})){{}}"),
        format!("const P=false&&{expr};func main(){{}}"),
    ] {
        let r = frontend(&source);
        assert!(codes(&r).contains(&"N3202".into()));
        assert!(!codes(&r).contains(&"N3201".into()));
    }
}

#[test]
fn p21_alias_fixture_exact_diagnostics_and_cycle_cascade_suppression() {
    for (source, code, start, end) in [
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/unknown_target.nova"
            ),
            "N2001",
            38,
            45,
        ),
        (
            include_str!("../../../docs/development-v0.1/alias-proposal-fixtures/self_cycle.nova"),
            "N2103",
            38,
            39,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/nested_cycle.nova"
            ),
            "N2103",
            38,
            47,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/duplicate_alias.nova"
            ),
            "N2002",
            47,
            48,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/duplicate_struct.nova"
            ),
            "N2002",
            57,
            58,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/primitive_name.nova"
            ),
            "N2002",
            34,
            37,
        ),
        (
            include_str!("../../../docs/development-v0.1/alias-proposal-fixtures/local_alias.nova"),
            "N1102",
            43,
            47,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/generic_application.nova"
            ),
            "N1102",
            62,
            68,
        ),
        (
            include_str!("../../../docs/development-v0.1/alias-proposal-fixtures/bare_family.nova"),
            "N2101",
            38,
            44,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/constructor_head.nova"
            ),
            "N1102",
            83,
            87,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/variant_head.nova"
            ),
            "N1102",
            73,
            77,
        ),
        (
            include_str!("../../../docs/development-v0.1/alias-proposal-fixtures/alias_value.nova"),
            "N2001",
            62,
            63,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/layout_cycle.nova"
            ),
            "N2101",
            66,
            67,
        ),
        (
            include_str!(
                "../../../docs/development-v0.1/alias-proposal-fixtures/const_type_mismatch.nova"
            ),
            "N2101",
            53,
            54,
        ),
    ] {
        let f = frontend(source);
        assert!(!f.passed(), "{source}");
        assert!(
            f.diagnostics().iter().any(|d| d.code.to_string() == code
                && d.primary.span.start() == start
                && d.primary.span.end() == end),
            "{source} {:?}",
            f.diagnostics()
        );
    }
    let f = frontend("type A=B\ntype B=Option<A>\nfunc f(x:A)->B{return x}");
    assert_eq!(
        f.diagnostics()
            .iter()
            .filter(|d| d.code.to_string() == "N2103")
            .count(),
        2
    );
    assert!(!f
        .diagnostics()
        .iter()
        .any(|d| matches!(d.code.to_string().as_str(), "N2001" | "N2101")));
    for d in f.diagnostics() {
        assert_eq!(d.secondary.len(), 2);
        assert_eq!(d.secondary[0].message, "alias A in this cycle");
    }
}
#[test]
fn p21_alias_canonical_identity_all_primitives_sum_cache_const_and_defaults() {
    let (_, _, c) = p12_bundle(&[
        (
            "main",
            include_str!("../../../docs/development-v0.1/alias-proposal-fixtures/main.nova"),
        ),
        (
            "types",
            include_str!("../../../docs/development-v0.1/alias-proposal-fixtures/types.nova"),
        ),
    ]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    pass(include_str!(
        "../../../docs/development-v0.1/alias-proposal-fixtures/multiline.nova"
    ));
    for (ty, value) in [
        ("int8", "-128"),
        ("uint8", "255"),
        ("int16", "-32768"),
        ("uint16", "65535"),
        ("int64", "-9223372036854775808"),
        ("uint64", "18446744073709551615"),
        ("int", "1"),
        ("uint", "1"),
        ("float", "1.5"),
        ("double", "-0.0"),
        ("char", "'🙂'"),
        ("bool", "false"),
        ("()", "()"),
        ("string", "\"x\""),
    ] {
        let (_,r,c)=pass(&format!("type A=B\ntype B={ty}\nconst C:A={value}\nfunc f(x:A=C)->B{{return x}}func main(){{let a:A=f();let b:{ty}=a}}")).semantic.unwrap();
        let index = |name: &str| r.definitions.iter().position(|d| d.name == name).unwrap();
        assert_eq!(c.aliases[&index("A")], c.aliases[&index("B")]);
        assert_eq!(
            c.definition_types[index("a")],
            c.definition_types[index("b")]
        );
    }
    let (_,r,c)=pass("type A=int?\ntype B=Option<int32>\nconst X:A=Option::Some(0);func f(a:B=none)->A{return a}").semantic.unwrap();
    assert_eq!(c.sums.len(), 1);
    let ids = r
        .definitions
        .iter()
        .enumerate()
        .filter(|(_, d)| matches!(d.kind, DefinitionKind::TypeAlias(_)))
        .map(|(i, _)| c.aliases[&i])
        .collect::<Vec<_>>();
    assert_eq!(ids[0], ids[1]);
    pass("type Option=int;func f(x:Option)->int{return x}func g(x:int?)->bool{return x exists}");
    let f = frontend("type Option=int;type A=Option<int>");
    assert!(f
        .diagnostics()
        .iter()
        .any(|d| d.code.to_string() == "N1102"));
}
#[test]
fn p21_alias_declaration_scopes_visibility_dual_import_atomicity_and_cycles() {
    let (_,_,c)=p12_bundle(&[("main","use lib::A;use lib::factory;type T=bool;func f(x:A)->A{return x}func main(){let a:A=factory();let b=f(a)}"),("lib","type T=int8;private struct Hidden{private let n:T}public type A=Hidden;public func factory()->A{return Hidden(7)}")]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let (_, _, c) = p12_bundle(&[
        ("main", "use lib::A;func f(x:A){}"),
        ("lib", "private type A=int"),
    ]);
    assert!(c.diagnostics.iter().any(|d| d.code.to_string() == "N2004"));
    assert!(!c.diagnostics.iter().any(|d| d.code.to_string() == "N2001"));
    let (_, r, c) = p12_bundle(&[
        ("main", "use lib::A;func f(x:A){}"),
        ("lib", "public type A=int;private func A(){}"),
    ]);
    assert!(c.diagnostics.iter().any(|d| d.code.to_string() == "N2004"));
    assert!(r.scopes.iter().any(|s| s.failed_types.contains("A")
        && !s.types.contains_key("A")
        && s.failed_imports.contains("A")
        && !s.definitions.contains_key("A")));
    let (_, _, c) = p12_bundle(&[
        ("main", "use lib::B;public type A=B;func f(x:A){}"),
        ("lib", "use main::A;public type B=(A,)"),
    ]);
    assert_eq!(
        c.diagnostics
            .iter()
            .filter(|d| d.code.to_string() == "N2103")
            .count(),
        2
    );
    assert!(!c.diagnostics.iter().any(|d| d.code.to_string() == "N2101"));
    let (_, _, c) = p12_bundle(&[
        ("main", "use lib::A;func main(){let a:A=none}"),
        ("dep", "public type X=int?"),
        ("lib", "use dep::X;public type A=X"),
    ]);
    assert!(!c.has_errors());
    let f = frontend("type A=Node;struct Node{let n:A}");
    assert!(f
        .diagnostics()
        .iter()
        .any(|d| d.code.to_string() == "N2101"));
    assert!(!f
        .diagnostics()
        .iter()
        .any(|d| d.code.to_string() == "N2103"));
}
#[test]
fn p21_alias_1024_1025_small_stack_and_expansion_limits() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let mut s = String::new();
            for n in 0..1023 {
                s.push_str(&format!("type A{n}=A{}\n", n + 1));
            }
            s.push_str("type A1023=int8\nfunc main(){let a:A0=7}");
            pass(&s);
            s.push_str("type Excess=int\n");
            let f = frontend(&s);
            let d = f
                .diagnostics()
                .iter()
                .find(|d| d.code.to_string() == "N8901")
                .unwrap();
            assert_eq!(f.sources.slice(d.primary.span).unwrap(), "Excess");
            assert!(!d.notes.is_empty());
        })
        .unwrap()
        .join()
        .unwrap();
    let mut s = "type A0=int\n".to_string();
    for n in 1..25 {
        s.push_str(&format!("type A{n}=(A{},A{})\n", n - 1, n - 1));
    }
    let f = frontend(&s);
    assert!(
        f.diagnostics()
            .iter()
            .any(|d| d.code.to_string() == "N8901"),
        "{:?}",
        f.diagnostics()
    );
    pass("type Text=string;struct S{let s:Text}");
    pass(include_str!(
        "../../../docs/development-v0.1/alias-proposal-fixtures/string_payload.nova"
    ));
}

#[test]
fn method_overloads_check_visibility_mutability_and_ties() {
    let methods = "struct P{func pick(self,x:int,y:int64){} func pick(self,x:int64,y:int){}}";
    let result = frontend(&format!("{methods} func main(){{let p=P();p.pick(1,2)}}"));
    assert_eq!(codes(&result), ["N2201"]);
    assert!(result.diagnostics()[0]
        .message
        .contains("ambiguous overload"));
    assert_eq!(
        codes(&frontend(
            "struct P{func f(self,x:int){}func f(self,x:int){}}"
        )),
        ["N2002"]
    );
    let modes = "struct P{func f(change self,x:int){}func f(self,x:bool){}}";
    pass(&format!("{modes} func main(){{let p=P();p.f(true)}}"));
    assert_eq!(
        codes(&frontend(&format!(
            "{modes} func main(){{let p=P();p.f(1)}}"
        ))),
        ["N3004"]
    );
    let (_,resolved,checked)=p12_bundle(&[
        ("main","use lib::P\nfunc test(p:P)->int{return p.pick(1)}"),
        ("lib","public struct P{private func pick(self,x:int)->bool{return true} public func pick(self,x:int64)->int{return 1}}")
    ]);
    assert!(resolved.diagnostics.is_empty());
    assert!(!checked.has_errors(), "{:?}", checked.diagnostics);
}

#[test]
fn p22_methods_forward_mutual_recursion_self_shadow_and_member_namespaces() {
    pass("struct P{var x:int;func one(self,n:int)->int{if n==0{return self.x}else{return self.two(n-1)}}func two(self,n:int)->int{return self.one(n)}func copied(self)->P{var p=self;p.x=2;return p}func shadow(self)->int{if true{var self=3;self=4;return self}else{return 0}}}struct Q{func one(self)->int{return 7}}func one()->int{return 1}func main(){let p=P(1);let v=p.one(4);let q=Q();let n=q.one()}");
    assert_eq!(
        codes(&frontend("struct P{func f(self,self:int){}}")),
        ["N2002"]
    );
    assert_eq!(
        codes(&frontend("struct P{func f(self){self=P()}}")),
        ["N3004"]
    );
    assert_eq!(codes(&frontend("struct P{func f(self){f()}}")), ["N2001"]);
    assert_eq!(
        codes(&frontend(
            "struct P{func f(self){}}func main(){let p=P();let v=(p.f)()}"
        )),
        ["N1102"]
    );
    assert_eq!(
        codes(&frontend(
            "struct P{func f(self){}}func main(){let p=P();let v=p.f as int}"
        )),
        ["N1102"]
    );
}
#[test]
fn p22_receiver_slot_defaults_and_method_calls_cannot_be_forged() {
    let source="const self=3;struct P{let x:int;func f(self,n:int=self)->int{return self.x+n}}func main(){let p=P(1);let v=p.f(n:2);let d=p.f()}";
    let (hir, resolved, checked) = pass(source).semantic.unwrap();
    let method = resolved.method_owners.keys().copied().next().unwrap();
    assert_eq!(
        checked.signatures[method]
            .as_ref()
            .unwrap()
            .parameters
            .len(),
        2
    );
    for mapping in checked.named_calls.iter().flatten() {
        assert!(mapping.parameters.iter().all(|i| *i >= 1));
    }
    let projection = checked
        .method_callees
        .iter()
        .position(Option::is_some)
        .unwrap();
    assert_eq!(checked.method_callees[projection].unwrap().0, method);
    assert!(hir
        .method_owner(match resolved.definitions[method].kind {
            DefinitionKind::Function(id) => id,
            _ => panic!(),
        })
        .is_some());
}
#[test]
fn p22_method_and_field_limits_are_independent_and_const_permissions_are_static() {
    let mut source = String::from("struct P{let x:int;");
    for i in 0..1024 {
        source.push_str(&format!("func m{i}(self){{}}"));
    }
    source.push('}');
    pass(&source);
    source.pop();
    let at = source.len() + 5;
    source.push_str("func overflow(self){}}");
    let f = frontend(&source);
    assert_eq!(codes(&f), ["N8901"]);
    let d = &f.semantic.as_ref().unwrap().2.diagnostics;
    let r = &f.semantic.as_ref().unwrap().1.diagnostics;
    let diagnostic = r
        .iter()
        .chain(d)
        .find(|d| d.code.to_string() == "N8901")
        .unwrap();
    assert_eq!(diagnostic.primary.span.start(), at);
    assert!(!diagnostic.notes.is_empty());
    assert_eq!(
        codes(&frontend(
            "struct P{func yes(self)->bool{return true}}const C=false&&P().yes()"
        )),
        ["N3201"]
    );
}

#[test]
fn p23_named_fields_expected_types_const_order_and_value_namespace() {
    let source="struct P{let x:int8;func sum(self)->int16{return self.x+self.y};let y:int16}const C=P(y:300,x:7);func f(p:P=P(y:4,x:3))->P{return p}func main(){let p=P(1,y:2);let q=f()}";
    let (_, _, c) = pass(source).semantic.unwrap();
    let mappings = c.named_constructors.iter().flatten().collect::<Vec<_>>();
    assert_eq!(mappings.len(), 3);
    assert_eq!(
        mappings[0]
            .fields
            .iter()
            .map(|f| f.index)
            .collect::<Vec<_>>(),
        [1, 0]
    );
    assert!(c
        .named_calls
        .iter()
        .flatten()
        .all(|call| call.defaults.len() == 1));
    let value = constant_value(source, "C").0;
    let ConstValue::Struct(_, fields) = &value else {
        panic!("struct constant")
    };
    assert_eq!(fields[0].ty(), Type::Int8);
    assert_eq!(fields[1].ty(), Type::Int16);
    assert_eq!(constant_value(source, "C").1, 3);
    pass(include_str!("../../../docs/development-v0.1/struct-named-arguments-proposal-fixtures/value_namespace.nova"));
    pass(include_str!(
        "../../../docs/development-v0.1/struct-named-arguments-proposal-fixtures/multiline.nova"
    ));
    pass("struct P{let _:int;let 앞:int8;let self:bool}func main(){let p=P(self:true,앞:2,_:1)}");
    pass("struct P{let x:float32;let y:float64}const C=P(y:3.0,x:1.5);func main(){let p=P(y:2.0,x:1.0)}");
}
#[test]
fn p23_const_wrapper_budget_is_transparent_at_10000_and_10001() {
    let terms = vec!["1"; 5000].join("+");
    for argument in [terms.clone(), format!("x:{terms}")] {
        let source =
            format!("struct P{{let x:int}}const C=P({argument});func f(p:P=P({argument})){{}}");
        assert_eq!(constant_value(&source, "C").1, 10000);
        let (_, _, checked) = pass(&source).semantic.unwrap();
        assert!(checked
            .defaults
            .iter()
            .flatten()
            .all(|d| matches!(d.evaluation, ConstEvaluation::Value { nodes: 10000, .. })));
        let source = format!("struct P{{let x:int}}const C=P(({argument}));func main(){{}}");
        // Named syntax must put its label outside the value Group.
        let source = source.replace("P((x:", "P(x:(");
        let result = frontend(&source);
        assert_eq!(codes(&result), ["N3202"], "{argument}");
        assert_eq!(
            result
                .sources
                .slice(result.diagnostics()[0].primary.span)
                .unwrap(),
            "1"
        );
        let default =
            format!("struct P{{let x:int}}func f(p:P=P(({argument}))){{}}func main(){{}}")
                .replace("P((x:", "P(x:(");
        let result = frontend(&default);
        assert_eq!(codes(&result), ["N3202"]);
        assert_eq!(
            result
                .sources
                .slice(result.diagnostics()[0].primary.span)
                .unwrap(),
            "1"
        );
    }
}
#[test]
fn p23_const_label_is_not_dependency_and_first_failure_is_source_ordered() {
    assert_eq!(
        constant_value("struct P{let x:int}const x=P(x:1);func main(){}", "x").1,
        2
    );
    assert!(codes(&frontend(
        "struct P{let x:int}const A=P(x:B.x);const B=P(x:A.x);func main(){}"
    ))
    .contains(&"N3202".into()));
    let source = "struct P{let x:int8;let y:int8}const C=P(y:127+1,x:126+2);func main(){}";
    let result = frontend(source);
    assert_eq!(codes(&result), ["N3201"]);
    assert_eq!(
        result
            .sources
            .slice(result.diagnostics()[0].primary.span)
            .unwrap(),
        "127+1"
    );
    assert_eq!(codes(&frontend("struct P{let x:int}func runtime()->int{return 1}const F=false&&P(x:runtime()).x==1;func main(){}")),["N3201"]);
}
#[test]
fn p23_field_label_limit_and_known_label_note_are_bounded() {
    let fields = (0..1024)
        .map(|i| format!("let f{i}:()"))
        .collect::<Vec<_>>()
        .join(";");
    let arguments = (0..1024)
        .rev()
        .map(|i| format!("f{i}:()"))
        .collect::<Vec<_>>()
        .join(",");
    let (_, _, c) = pass(&format!(
        "struct P{{{fields}}}func main(){{let p=P({arguments})}}"
    ))
    .semantic
    .unwrap();
    let mapping = c.named_constructors.iter().flatten().next().unwrap();
    assert_eq!(mapping.fields.len(), 1024);
    assert_eq!(mapping.fields[0].index, 1023);
    assert_eq!(
        codes(&frontend(&format!(
            "struct P{{{fields};let f1024:()}}func main(){{}}"
        ))),
        ["N8901"]
    );
    let fields = (0..11)
        .map(|i| format!("let f{i}:int8"))
        .collect::<Vec<_>>()
        .join(";");
    let r = frontend(&format!(
        "struct P{{{fields}}}func main(){{let p=P(other:1000)}}"
    ));
    assert_eq!(codes(&r), ["N2201"]);
    let notes = &r.diagnostics()[0].notes;
    assert!(notes
        .iter()
        .any(|n| n.contains("f7") && n.contains("...") && !n.contains("f8")));
}

#[test]
fn p24_finite_product_sum_coverage_union_partial_overlap_and_witnesses() {
    for source in [
        "func f(x:(bool,bool)){match x{(true,_)=>{},(false,true)=>{},(false,false)=>{}}}",
        "func f(x:(bool,bool)){match x{(true,_)=>{},(_,true)=>{},(false,false)=>{}}}",
        "func f(x:Option<(bool,bool)>){match x{Option::Some((true,_))=>{},Option::Some((false,true))=>{},Option::Some((false,false))=>{},none=>{}}}",
        "func f(x:Result<Option<(int8,bool)>,int32>)->int8{match x{Result::Success(Option::Some((n,true)))=>{return n},Result::Success(Option::Some((_,false)))=>{return 0},Result::Success(none)=>{return 0},Result::Error(_)=>{return -1}}}",
        "type Pair=(int8,bool);func f(x:Pair){match x{(n,flag)=>{print(\"{n}/{flag}\")}}}",
    ] {let r=pass(source);let (_,_,c)=r.semantic.unwrap();assert!(!c.nested_matches.is_empty());assert!(c.nested_matches.iter().all(|id|c.exhaustive_matches.contains(id)));}
    let r=frontend("func f(x:(bool,bool)){match x{(true,true)=>{},(true,false)=>{},(true,_)=>{},(false,_)=>{}}}");
    assert_eq!(codes(&r), ["N3102"]);
    assert_eq!(r.diagnostics()[0].secondary.len(), 2);
    let r = frontend("func f(x:(bool,bool)){match x{(true,_)=>{}}}");
    assert_eq!(codes(&r), ["N3101"]);
    assert!(r.diagnostics()[0]
        .notes
        .iter()
        .any(|n| n.contains("(false, _)")));
    let r =
        frontend("func f(x:Option<(bool,bool)>){match x{none=>{},Option::Some((_,_))=>{},_=>{}}}");
    assert_eq!(codes(&r), ["N3102"]);
}

#[test]
fn p24_recursive_scopes_shadow_copy_and_independent_errors() {
    pass("struct P{var x:int8}const 値=99;func f(p:(P,())){match p{(値,())=>{var q=値;q.x=2;print(\"{値.x}/{q.x}\")}}}");
    for (source, code) in [
        ("func f(){match (1,true){(n,_)=>{n=2}}}", "N3004"),
        (
            "func f(){match (1,true){(n,_)=>{}};print(\"{n}\")}",
            "N2001",
        ),
        ("func f(){match (1,true){(n,n)=>{},_=>{}}}", "N2002"),
        (
            "func f(){match (1,true){(true,_)=>{print(missing)},_=>{}}}",
            "N2101",
        ),
        ("func f(){match (1,true){(n,_)=>{let n=2}}}", "N2002"),
    ] {
        let r = frontend(source);
        assert!(codes(&r).contains(&code.into()), "{:?}", r.diagnostics());
        assert!(!codes(&r)
            .iter()
            .any(|c| matches!(c.as_str(), "N3101" | "N3102")));
    }
    let r = frontend("func f(){match (1,true){(true,_)=>{print(missing)},_=>{}}}");
    assert!(codes(&r).contains(&"N2001".into()));
}

#[test]
fn p24_import_alias_identity_opaque_factory_and_private_access() {
    let (_,_,c)=p12_bundle(&[("main","use lib::Event as E;use lib::make;func f(){match (make(),()){(E::A(n),())=>{print(\"{n}\")},(E::B,())=>{}}}"),("lib","public enum Event{A(int8);B}public func make()->Event{return Event::A(7)}")]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let (_, _, c) = p12_bundle(&[
        (
            "main",
            "use lib::make;func f(){match (make(),()){(value,())=>{match value{_=>{}}}}}",
        ),
        (
            "lib",
            "private enum Hidden{A(int8);B}public func make()->Hidden{return Hidden::A(7)}",
        ),
    ]);
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let (_, _, c) = p12_bundle(&[
        (
            "main",
            "use lib::make;func f(){match (make(),()){(value,())=>{print(\"{value.x}\")}}}",
        ),
        (
            "lib",
            "private struct Hidden{private let x:int8}public func make()->Hidden{return Hidden(7)}",
        ),
    ]);
    assert_eq!(
        c.diagnostics
            .iter()
            .map(|d| d.code.to_string())
            .collect::<Vec<_>>(),
        ["N2004"]
    );
}

#[test]
fn p24_pattern_10000_node_boundary_and_flat_path_preserved() {
    fn source(extra: usize, nested: bool) -> String {
        let mut variants = vec![];
        let mut arms = vec![];
        for variant in 0..10 {
            let arity = if variant == 9 { 990 + extra } else { 1000 };
            variants.push(format!("V{variant}({})", vec!["()"; arity].join(",")));
            let mut fields = vec!["_"; arity];
            if variant == 0 && nested {
                fields[0] = "()";
            }
            arms.push(format!("E::V{variant}({})=>{{}}", fields.join(",")));
        }
        format!(
            "enum E{{{}}}func f(x:E){{match x{{{}}}}}",
            variants.join(";"),
            arms.join(",")
        )
    }
    let good = pass(&source(0, true));
    assert_eq!(
        good.semantic
            .unwrap()
            .2
            .recursive_patterns
            .iter()
            .flatten()
            .count(),
        10_000
    );
    let text = source(1, true);
    let r = frontend(&text);
    assert_eq!(codes(&r), ["N8901"]);
    assert_eq!(
        r.sources.slice(r.diagnostics()[0].primary.span).unwrap(),
        "_"
    );
    assert!(r.diagnostics()[0].notes.iter().any(|n| n.contains("10000")));
    let flat = pass(&source(1, false));
    assert!(flat.semantic.unwrap().2.nested_matches.is_empty());
}

#[test]
fn p24_tuple_unit_wildcards_and_finite_exhaustive_reference() {
    for source in [
        "func f(x:(bool,bool)){match x{_=>{}}}",
        "func f(x:()){match x{_=>{}}}",
        "func f(x:(bool,)){match x{pair=>{}}}",
    ] {
        assert!(!pass(source).semantic.unwrap().2.nested_matches.is_empty());
    }
    // Independent reference: enumerate the four actual values, rather than
    // specializing the compiler's constructor matrix.
    let patterns = ["_", "false", "true"];
    for first in 0..9 {
        for second in 0..9 {
            for third in 0..9 {
                let mut covered = [false; 4];
                let mut unreachable = 0;
                let mut arms = Vec::new();
                for pattern in [first, second, third] {
                    let (left, right) = (pattern / 3, pattern % 3);
                    let accepts = |slot: usize, value: bool| slot == 0 || (slot == 2) == value;
                    let matching: Vec<_> = (0..4)
                        .filter(|v| accepts(left, v & 2 != 0) && accepts(right, v & 1 != 0))
                        .collect();
                    if matching.iter().all(|&v| covered[v]) {
                        unreachable += 1;
                    }
                    for v in matching {
                        covered[v] = true;
                    }
                    arms.push(format!("({},{})=>{{}}", patterns[left], patterns[right]));
                }
                let source = format!("func f(x:(bool,bool)){{match x{{{}}}}}", arms.join(","));
                let result = frontend(&source);
                let actual = codes(&result);
                assert_eq!(
                    actual.iter().filter(|c| *c == "N3102").count(),
                    unreachable,
                    "{source}"
                );
                assert_eq!(
                    actual.iter().filter(|c| *c == "N3101").count(),
                    usize::from(covered.contains(&false)),
                    "{source}"
                );
                assert!(
                    actual
                        .iter()
                        .all(|c| matches!(c.as_str(), "N3101" | "N3102")),
                    "{source}: {actual:?}"
                );
            }
        }
    }
}

#[test]
fn p24_source_matrix_cell_limit_suppresses_derived_coverage() {
    fn source(width: usize) -> String {
        let types = vec!["bool"; width].join(",");
        let mut pattern = vec!["_"; width];
        pattern[width - 1] = "true";
        let first = pattern.join(",");
        pattern[width - 1] = "false";
        format!(
            "func f(x:({types})){{match x{{({first})=>{{}},({})=>{{}}}}}}",
            pattern.join(",")
        )
    }
    pass(&source(64));
    let result = frontend(&source(1024));
    assert_eq!(codes(&result), ["N8901"]);
    assert_eq!(
        result
            .sources
            .slice(result.diagnostics()[0].primary.span)
            .unwrap(),
        "match"
    );
    assert!(result.diagnostics()[0]
        .notes
        .iter()
        .any(|n| n.contains("1000000")));
}

#[test]
fn p24_missing_witnesses_bounded_and_in_constructor_order() {
    let variants = (0..10)
        .map(|i| format!("V{i}(bool)"))
        .collect::<Vec<_>>()
        .join(";");
    let result = frontend(&format!(
        "enum E{{{variants}}}func f(x:E){{match x{{E::V0(true)=>{{}}}}}}"
    ));
    assert_eq!(codes(&result), ["N3101"]);
    let notes = &result.diagnostics()[0].notes;
    let missing: Vec<_> = notes.iter().filter(|n| n.starts_with("missing:")).collect();
    assert_eq!(missing.len(), 8);
    assert_eq!(missing[0], "missing: E::V0(false)");
    assert_eq!(missing[1], "missing: E::V1(_)");
    assert_eq!(missing[7], "missing: E::V7(_)");
    assert!(notes
        .iter()
        .any(|n| n.contains("additional missing cases omitted")));
}

#[test]
fn p25_guard_scope_bool_context_try_methods_and_independent_errors() {
    for source in [
        "const n=99;func f(v:(int8,bool)){match v{(n,flag) if flag && n>0=>{print(\"{n}\")},_=>{}}}",
        "struct P{let x:int8;func ready(self,limit:int8=0)->bool{return self.x>limit}}func f(p:(P,())){match p{(point,()) if point.ready(limit:1)=>{},_=>{}}}",
        "func g()->Result<bool,int8>{return Result::Success(false)}func f()->Result<int8,int8>{match true{flag if try g()=>{return Result::Success(1)},_=>{return Result::Success(2)}}}",
        "func f(v:Option<int8>){match v{Option::Some(n) if n>0=>{const x=2;print(\"{x}\")},_=>{}}}",
    ] {let r=pass(source);let (_,_,c)=r.semantic.unwrap();assert!(c.guards.iter().any(Option::is_some));assert!(c.dump().contains("guard arm"));}
    let r = frontend("func f(){match true{flag if 1=>{print(missing)}}}");
    assert!(codes(&r).contains(&"N2101".into()));
    assert!(codes(&r).contains(&"N2001".into()));
    assert!(!codes(&r)
        .iter()
        .any(|c| matches!(c.as_str(), "N3101" | "N3102")));
    for source in [
        "func f(){match true{flag if flag=>{let flag=true},_=>{}}}",
        "func f(){match true{flag if flag=>{flag=false},_=>{}}}",
    ] {
        assert!(!frontend(source).diagnostics().is_empty());
    }
}

#[test]
fn p25_unguarded_union_coverage_matches_independent_finite_reference() {
    let atoms = ["_", "false", "true"];
    for a in 0..9 {
        for b in 0..9 {
            for c in 0..9 {
                for mask in [0, 1, 2, 4] {
                    let mut covered = [false; 4];
                    let mut unreachable = 0;
                    let mut arms = vec![];
                    for (arm, p) in [a, b, c].into_iter().enumerate() {
                        let (left, right) = (p / 3, p % 3);
                        let accepts = |slot: usize, value: bool| slot == 0 || (slot == 2) == value;
                        let matching = (0..4)
                            .filter(|v| accepts(left, v & 2 != 0) && accepts(right, v & 1 != 0))
                            .collect::<Vec<_>>();
                        if matching.iter().all(|&v| covered[v]) {
                            unreachable += 1;
                        }
                        let guarded = mask & (1 << arm) != 0;
                        if !guarded {
                            for v in matching {
                                covered[v] = true;
                            }
                        }
                        arms.push(format!(
                            "({},{}){}=>{{}}",
                            atoms[left],
                            atoms[right],
                            if guarded {
                                if arm % 2 == 0 {
                                    " if true"
                                } else {
                                    " if false"
                                }
                            } else {
                                ""
                            }
                        ));
                    }
                    let source = format!("func f(x:(bool,bool)){{match x{{{}}}}}", arms.join(","));
                    let result = frontend(&source);
                    let actual = codes(&result);
                    assert_eq!(
                        actual.iter().filter(|c| *c == "N3102").count(),
                        unreachable,
                        "{source}"
                    );
                    assert_eq!(
                        actual.iter().filter(|c| *c == "N3101").count(),
                        usize::from(covered.contains(&false)),
                        "{source}"
                    );
                    assert!(
                        actual
                            .iter()
                            .all(|c| matches!(c.as_str(), "N3101" | "N3102")),
                        "{source}: {actual:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn p25_guard_arm_resource_boundary_cache_hits_and_pattern_budget() {
    let source = |n: usize| {
        format!(
            "func f(x:bool){{match x{{{}_=>{{}}}}}}",
            vec!["_ if false=>{},"; n].join("")
        )
    };
    let c = pass(&source(1024)).semantic.unwrap().2;
    assert_eq!(c.guards.iter().flatten().count(), 1024);
    let r = frontend(&source(1025));
    assert_eq!(codes(&r), ["N8901"]);
    let source = |extra: usize| {
        let mut variants = vec![];
        let mut arms = vec![];
        for i in 0..10 {
            let n = if i == 9 { 989 + extra } else { 1000 };
            variants.push(format!("V{i}({})", vec!["()"; n].join(",")));
            arms.push(format!(
                "E::V{i}({}) if false=>{{}}",
                vec!["_"; n].join(",")
            ));
        }
        format!(
            "enum E{{{}}}func f(x:E){{match x{{{},_=>{{}}}}}}",
            variants.join(";"),
            arms.join(",")
        )
    };
    let c = pass(&source(0)).semantic.unwrap().2;
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    let r = frontend(&source(1));
    assert_eq!(codes(&r), ["N8901"]);
    assert_eq!(
        r.sources.slice(r.diagnostics()[0].primary.span).unwrap(),
        "_"
    );
}

#[test]
fn p25_guard_flow_and_coverage_notes_exclude_guarded_predecessors() {
    pass("func f(x:bool)->int{match x{true if false=>{return 1},true=>{return 2},false=>{return 3}}}");
    let r = frontend(
        "func f(x:bool)->int{match x{true if true=>{return 1},true=>{},false=>{return 2}}}",
    );
    assert_eq!(codes(&r), ["N3003"]);
    let r=frontend("func f(x:(bool,bool)){match x{(true,_) if true=>{},(true,true)=>{},(true,false)=>{},(true,_) if false=>{},(false,_)=>{}}}");
    assert_eq!(codes(&r), ["N3102"]);
    let d = &r.diagnostics()[0];
    assert_eq!(d.secondary.len(), 2);
    assert_eq!(r.sources.slice(d.primary.span).unwrap(), "(true,_)");
    assert!(d
        .secondary
        .iter()
        .all(|s| !r.sources.slice(s.span).unwrap().contains("if")));
}

#[test]
fn p26_initializer_scope_shadow_legacy_underscore_and_annotations() {
    let r=pass("func f(){let n=7;if true{let (n,flag):(int8,bool)=(n as int8,true);print(\"{n}/{flag}\")}let _=9;print(\"{_}\");let (u,c):(uint8,char)=(255,'🙂');print(\"{u}/{c}\")}");
    let (_, resolved, checked) = r.semantic.unwrap();
    let n = resolved
        .definitions
        .iter()
        .enumerate()
        .filter(|(_, d)| d.name == "n")
        .map(|(i, _)| checked.types.get(checked.definition_types[i]))
        .collect::<Vec<_>>();
    assert_eq!(n, [Some(Type::Int32), Some(Type::Int8)]);
    for (source, expected) in [
        ("func f(){let (n,_)= (n,0)}", "N2001"),
        ("func f(){let n=1;let(n,_)= (2,0)}", "N2002"),
        ("func f(){let(n,n)= (1,2)}", "N2002"),
        ("func f(){let(n,_)= (1,2);n=3}", "N3004"),
        ("func f(){if true{let(n,_)= (1,2)}print(\"{n}\")}", "N2001"),
    ] {
        assert_eq!(codes(&frontend(source)), [expected]);
    }
}
#[test]
fn p26_irrefutability_finite_full_type_domain_reference() {
    // Independent enumeration of the four Bool-pair values, including known initializers.
    let patterns = ["_", "false", "true"];
    for a in 0..3 {
        for b in 0..3 {
            let covered = (0..4)
                .filter(|v| {
                    (a == 0 || (a == 2) == (v & 2 != 0)) && (b == 0 || (b == 2) == (v & 1 != 0))
                })
                .count();
            for value in ["(true,true)", "(false,false)", "v"] {
                let source = format!(
                    "func f(v:(bool,bool)){{let ({},{})={value}}}",
                    patterns[a], patterns[b]
                );
                let result = frontend(&source);
                assert_eq!(
                    codes(&result),
                    if covered == 4 {
                        vec![]
                    } else {
                        vec!["N3103".to_string()]
                    },
                    "{source}"
                );
                if covered != 4 {
                    let d = &result.diagnostics()[0];
                    assert_eq!(
                        result.sources.slice(d.primary.span).unwrap(),
                        format!("({},{})", patterns[a], patterns[b])
                    );
                    assert_eq!(d.secondary.len(), 1);
                    assert!(!d.notes.is_empty());
                }
            }
        }
    }
    pass("enum E{One((bool,()))}func f(v:E){let E::One((flag,()))=v;print(\"{flag}\")}");
    for s in [
        "enum E{A;B}func f(){let E::A=E::A}",
        "func f(){let Option::Some(n):Option<int8>=Option::Some(1)}",
        "func f(){let Result::Success(n):Result<int8,bool>=Result::Success(1)}",
    ] {
        assert_eq!(codes(&frontend(s)), ["N3103"]);
    }
}
#[test]
fn p26_error_type_suppresses_dependent_pattern_and_irrefutability() {
    for source in [
        "func f(){let (true,n)=missing;print(\"{n}\")}",
        "func f(){let (true,n):(bool,int8)=(true,300)}",
    ] {
        let r = frontend(source);
        assert!(!r.passed());
        assert!(!codes(&r)
            .iter()
            .any(|c| matches!(c.as_str(), "N3103" | "N3101" | "N3102")));
    }
    assert_eq!(
        codes(&frontend("func f(){let (true,x,x)=(true,1,2)}")),
        ["N2002"]
    );
}
#[test]
fn p26_pattern_node_limit_exact_boundary_and_first_excess_span() {
    fn source(extra: usize) -> String {
        fn tree(leaves: usize) -> (String, String) {
            if leaves == 1 {
                return ("()".into(), "_".into());
            }
            let (a, p) = tree(leaves / 2);
            let (b, q) = tree(leaves - leaves / 2);
            (format!("({a},{b})"), format!("({p},{q})"))
        }
        let (mut ty, mut pattern) = tree(5000);
        for _ in 0..=extra {
            ty = format!("({ty},)");
            pattern = format!("({pattern},)");
        }
        format!("func f(v:{ty}){{let {pattern}=v}}")
    }
    let good = pass(&source(0));
    assert_eq!(
        good.semantic
            .unwrap()
            .2
            .recursive_patterns
            .iter()
            .flatten()
            .count(),
        10000
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        "_"
    );
}
#[test]
fn p26_single_enum_nested_tuple_opaque_copy_and_annotation_identity() {
    pass("struct P{private let n:int8;func value(self)->int8{return self.n}}enum E{One((P,bool),())}type Alias=E;func f(v:Alias){let E::One((p,flag),())=v;print(\"{p.value()}/{flag}\")}");
    assert_eq!(
        codes(&frontend(
            "type Pair=(int8,bool);func f(){let(a,b):Pair=(128,true)}"
        )),
        ["N2102"]
    );
    assert_eq!(
        codes(&frontend(
            "enum E{A(bool)}enum F{A(bool)}func f(v:F){let E::A(x)=v}"
        )),
        ["N2101"]
    );
}

#[test]
fn p26_matrix_resource_error_uses_let_keyword_and_suppresses_refutability() {
    let mut types = vec![];
    let mut patterns = vec![];
    for i in 0..10 {
        let n = if i == 9 { 989 } else { 1000 };
        types.push(format!("({})", vec!["()"; n].join(",")));
        patterns.push(format!("({})", vec!["_"; n].join(",")));
    }
    let source = format!(
        "func f(v:({})){{let ({})=v}}",
        types.join(","),
        patterns.join(",")
    );
    let result = frontend(&source);
    assert_eq!(codes(&result), ["N8901"]);
    assert_eq!(
        result
            .sources
            .slice(result.diagnostics()[0].primary.span)
            .unwrap(),
        "let"
    );
    assert!(result.diagnostics()[0]
        .notes
        .iter()
        .any(|n| n.contains("1000000")));
}

#[test]
fn p27_mutable_binder_identity_shadow_and_legacy_underscore() {
    let (_,resolved,checked)=pass("func f(){let n=7;if true{var(n,flag):(int8,bool)=(n as int8,true);n=n+1;flag=false}var((a,b),())=((1,true),());a=3;b=false;var _=9;_=10}").semantic.unwrap();
    pass("enum E{A(int8);B}func f(){var(e,flag):(E,bool)=(E::A(1),true);e=E::B;flag=false;var(unit,_):((),int)=((),1);unit=()}");
    let names = resolved
        .definitions
        .iter()
        .filter(|d| d.mutable)
        .map(|d| d.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["n", "flag", "a", "b", "_"]);
    assert!(checked
        .destructuring_bindings
        .iter()
        .flatten()
        .all(|p| p.mutable));
    assert_eq!(codes(&frontend("func f(){let(n,_)=(1,2);n=3}")), ["N3004"]);
    assert_eq!(
        codes(&frontend("func f(){match true{flag=>{flag=false}}}")),
        ["N3004"]
    );
    pass("struct P{var x:int8}func f(){let old=P(1);var(p,())=(old,());p.x=2}");
}
#[test]
fn p27_type_domain_irrefutability_independent_of_mutability_and_initializer() {
    for (pattern, code) in [
        ("(_,flag)", None),
        ("(true,flag)", Some("N3103")),
        ("(flag,false)", Some("N3103")),
    ] {
        for value in ["v", "(true,false)"] {
            let result = frontend(&format!("func f(v:(bool,bool)){{var {pattern}={value}}}"));
            assert_eq!(
                codes(&result),
                code.into_iter().map(str::to_string).collect::<Vec<_>>()
            );
        }
    }
    pass("enum E{Only((int8,bool))}func f(v:E){var E::Only((n,flag))=v;n=n+1;flag=!flag}");
    assert_eq!(
        codes(&frontend(
            "func f(){var Option::Some(n):Option<int8>=Option::Some(7)}"
        )),
        ["N3103"]
    );
}
#[test]
fn p27_var_error_cascade_scope_and_immutable_struct_paths() {
    for (s, code) in [
        ("func f(){var(n,n)=(1,2)}", "N2002"),
        ("func f(){let n=1;var(n,_)=(2,3)}", "N2002"),
        ("func f(){var(n,_)=(n,2)}", "N2001"),
        ("func f(){var(true,n)=missing}", "N2001"),
        ("func f(){var(n,_):(int8,int8)=(300,1)}", "N2102"),
        (
            "struct P{let pair:(int8,bool)}func f(){var(p,())=(P((1,true)),());p.pair.0=2}",
            "N3004",
        ),
        ("func f(){var(true,n,n)=(true,1,2)}", "N2002"),
    ] {
        assert_eq!(codes(&frontend(s)), [code], "{s}");
    }
}
#[test]
fn p27_var_pattern_and_matrix_budget_source_provenance() {
    fn tree(leaves: usize) -> (String, String) {
        if leaves == 1 {
            return ("()".into(), "_".into());
        }
        let (a, p) = tree(leaves / 2);
        let (b, q) = tree(leaves - leaves / 2);
        (format!("({a},{b})"), format!("({p},{q})"))
    }
    let (ty, p) = tree(5000);
    let source = format!("func f(v:({ty},)){{var({p},)=v}}");
    let good = pass(&source);
    assert_eq!(
        good.semantic
            .unwrap()
            .2
            .recursive_patterns
            .iter()
            .flatten()
            .count(),
        10000
    );
    let bad = frontend(&format!("func f(v:(({ty},),)){{var(({p},),)=v}}"));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        "_"
    );
    let mut types = vec![];
    let mut patterns = vec![];
    for i in 0..10 {
        let n = if i == 9 { 989 } else { 1000 };
        types.push(format!("({})", vec!["()"; n].join(",")));
        patterns.push(format!("({})", vec!["_"; n].join(",")));
    }
    let bad = frontend(&format!(
        "func f(v:({})){{var({})=v}}",
        types.join(","),
        patterns.join(",")
    ));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        "var"
    );
}

#[test]
fn p28_const_binder_cache_owner_dependency_shadow_and_single_evaluation_nodes() {
    let r=pass("const G:int8=7;func f(){const(a,b):(int8,bool)=(G+1,true);const C:int8=a+G;if true{const(a,_)=(a+1,());const D=a+1}const _=9;const E=_+1}");
    let (_, resolved, checked) = r.semantic.unwrap();
    let values = checked
        .const_destructuring_values
        .iter()
        .filter_map(|v| {
            if let ConstEvaluation::Value { nodes, .. } = v {
                Some(*nodes)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(values, [5, 5]);
    for d in resolved
        .definitions
        .iter()
        .filter(|d| matches!(d.name.as_str(), "a" | "b"))
    {
        assert!(d.constant && !d.mutable);
    }
    let d = resolved
        .definitions
        .iter()
        .position(|d| d.name == "C")
        .unwrap();
    assert!(
        matches!(checked.const_values[d],ConstEvaluation::Value{value:ConstValue::Integer(v),..}if v.value()==15)
    );
}
#[test]
fn p28_const_failure_propagates_all_binders_and_checks_dead_discard_unit() {
    for source in [
        "func f(){const x:int8=127;const(n,flag)=(x+1,true);const A=n+1;const B=flag&&true}",
        "func f(){return;const(_,_)= (1/0,())}",
        "func f(){while false{const ()=unit()}}func unit(){}",
    ] {
        let r = frontend(source);
        assert_eq!(codes(&r), ["N3201"], "{source}");
        if let Some((_, _, c)) = r.semantic {
            assert!(c.has_errors());
            assert!(!c
                .const_destructuring_values
                .iter()
                .any(|v| matches!(v, ConstEvaluation::Pending)));
        }
    }
    let r = frontend("func f(){const(true,n)=missing;const NEXT=n+1}");
    assert_eq!(codes(&r), ["N2001"]);
}
#[test]
fn p28_const_admissibility_includes_skipped_rhs_and_try_method_call() {
    pass("func f(){const(a,b)=(false&&(1/0==0),true||(1/0==0));const C=a||b}");
    for s in["func pred()->bool{return true}func f(){const(a,_)=(false&&pred(),())}","func f(v:int){const(n,_)=(v,())}","struct P{let n:int;func value(self)->int{return self.n}}func f(){const p=P(1);const(n,_)=(p.value(),())}","func fetch()->Result<(int8,bool),int8>{return Result::Success((1,true))}func f()->Result<int8,int8>{const(n,flag)=try fetch();return Result::Success(1)}"]{assert_eq!(codes(&frontend(s)),["N3201"],"{s}");}
}
#[test]
fn p28_known_const_initializer_never_refines_irrefutability() {
    for (pattern, expected) in [
        ("(_,flag)", None),
        ("(true,flag)", Some("N3103")),
        ("(flag,false)", Some("N3103")),
    ] {
        for value in ["(true,false)", "G"] {
            let r = frontend(&format!(
                "const G=(true,false);func f(){{const{pattern}={value}}}"
            ));
            assert_eq!(
                codes(&r),
                expected.into_iter().map(str::to_string).collect::<Vec<_>>()
            );
        }
    }
    assert_eq!(
        codes(&frontend(
            "func f(){const Option::Some(n):Option<int8>=Option::Some(7)}"
        )),
        ["N3103"]
    );
}
#[test]
fn p28_initializer_10000_10001_budget_is_shared_across_binders_and_discard() {
    let sum = vec!["0"; 4999].join("+");
    for pattern in ["(n,())", "(_,())"] {
        let r = pass(&format!("func f(){{const{pattern}=(({sum}),())}}"));
        assert!(r
            .semantic
            .unwrap()
            .2
            .const_destructuring_values
            .iter()
            .any(|v| matches!(v, ConstEvaluation::Value { nodes: 10000, .. })));
    }
    let r = frontend(&format!(
        "func f(){{const(n,())=((({sum})),());const NEXT=n+1}}"
    ));
    assert_eq!(codes(&r), ["N3202"]);
    let d = &r.diagnostics()[0];
    assert_eq!(r.sources.slice(d.primary.span).unwrap(), "()");
    assert_eq!(d.secondary.len(), 1);
    assert!(d.notes.iter().any(|n| n.contains("10000")));
}
#[test]
fn p28_pattern_budget_is_independent_of_cached_initializer_and_matrix_budget() {
    fn tree(leaves: usize) -> (String, String, String) {
        if leaves == 1 {
            return ("()".into(), "_".into(), "()".into());
        }
        let (a, p, x) = tree(leaves / 2);
        let (b, q, y) = tree(leaves - leaves / 2);
        (
            format!("({a},{b})"),
            format!("({p},{q})"),
            format!("({x},{y})"),
        )
    }
    let (ty, p, value) = tree(5000);
    let good = pass(&format!(
        "const ROOT=({value},);func f(){{const({p},)=ROOT}}"
    ));
    let c = good.semantic.unwrap().2;
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    assert!(c
        .const_destructuring_values
        .iter()
        .any(|v| matches!(v, ConstEvaluation::Value { nodes: 1, .. })));
    let bad = frontend(&format!("func f(v:(({ty},),)){{const(({p},),)=v}}"));
    assert_eq!(codes(&bad), ["N8901"]);
    let mut types = vec![];
    let mut patterns = vec![];
    for i in 0..10 {
        let n = if i == 9 { 989 } else { 1000 };
        types.push(format!("({})", vec!["()"; n].join(",")));
        patterns.push(format!("({})", vec!["_"; n].join(",")));
    }
    let r = frontend(&format!(
        "func f(v:({})){{const({})=v}}",
        types.join(","),
        patterns.join(",")
    ));
    assert_eq!(codes(&r), ["N8901"]);
    assert_eq!(
        r.sources.slice(r.diagnostics()[0].primary.span).unwrap(),
        "const"
    );
}
#[test]
fn p28_named_constructor_opaque_copy_projection_numeric_and_sum_cache() {
    let r=pass("struct P{let n:int8;let flag:bool}enum E{Only((P,char))}func f(){const E::Only((p,ch))=E::Only((P(flag:true,n:7),'🙂'));const(n,_)=(p.n,());const(one,):(uint8,)=(255,);const(opt,res):(Option<int8>,Result<int8,bool>)=(none,Result::Success(4));const(present,_)=(opt exists,())}");
    assert!(!r.semantic.unwrap().2.has_errors());
    assert_eq!(
        codes(&frontend("func f(){const(n,_):(uint8,bool)=(300,true)}")),
        ["N2102"]
    );
}

#[test]
fn p29_global_component_forward_defaults_cache_and_owner_certificate() {
    let r = pass(include_str!(
        "../../../examples/global_const_destructuring.nova"
    ));
    let (hir, mut resolved, checked) = r.semantic.unwrap();
    let n = resolved
        .definitions
        .iter()
        .position(|d| d.name == "n")
        .unwrap();
    let step = resolved
        .definitions
        .iter()
        .position(|d| d.name == "step")
        .unwrap();
    assert!(
        matches!(checked.const_values[n],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==7)
    );
    assert!(
        matches!(checked.const_values[step],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==8)
    );
    assert_ne!(
        resolved.global_const_owners[&n],
        resolved.global_const_owners[&step]
    );
    resolved
        .global_const_owners
        .insert(n, resolved.global_const_owners[&step]);
    assert_eq!(check(&hir, &resolved), Err(CheckError::InvalidResolution));
    pass("const(n,flag):(uint8,bool)=(255,true);func f(x:uint8=n){const(a,_)=(n,());let b=flag}");
}
#[test]
fn p29_static_group_cycles_and_skipped_rhs_fail_all_components_once() {
    for s in [
        "const(a,b)=(1,b);const NEXT=a+1",
        "const(a,b)=(NEXT,1);const NEXT=b+1",
        "const(a,b)=(false&&b,true)",
    ] {
        let r = frontend(s);
        assert_eq!(codes(&r), ["N3202"], "{s}");
        let (_, resolved, checked) = r.semantic.unwrap();
        for (i, d) in resolved
            .definitions
            .iter()
            .enumerate()
            .filter(|(_, d)| d.constant)
        {
            assert!(
                matches!(
                    checked.const_values[i],
                    ConstEvaluation::Failed {
                        code: 3202,
                        nodes: 0
                    } | ConstEvaluation::Invalid
                ),
                "{}",
                d.name
            );
        }
    }
}
#[test]
fn p29_unused_unit_discard_errors_duplicates_and_refutability() {
    pass("const()=();const(_,_)=(false&&(1/0==0),())");
    for (s, code) in [
        ("const(_,_)=(1/0,());func main(){}", "N3201"),
        ("const(a,a)=(1,2);const DEP=a+1", "N2002"),
        ("const(print,_)=(1,());const DEP=print+1", "N2002"),
        ("const(true,n)=(true,1)", "N3103"),
        ("const(n,_):(uint8,bool)=(300,true)", "N2102"),
        ("func f()->int{return 1}const(n,_)=(f(),())", "N3201"),
    ] {
        assert_eq!(codes(&frontend(s)), [code], "{s}");
    }
}
#[test]
fn p29_shared_global_initializer_budget_10000_10001() {
    let sum = vec!["0"; 4999].join("+");
    for p in ["(n,())", "(_,())"] {
        let r = pass(&format!("const{p}=(({sum}),())"));
        assert!(r
            .semantic
            .unwrap()
            .2
            .const_destructuring_values
            .iter()
            .any(|c| matches!(c, ConstEvaluation::Value { nodes: 10000, .. })));
    }
    assert_eq!(
        codes(&frontend(&format!(
            "const(n,())=((({sum})),());const NEXT=n+1"
        ))),
        ["N3202"]
    );
}

#[test]
fn p30_all_numeric_and_char_whole_binders_have_exact_types() {
    for ty in [
        "int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64", "float",
        "double", "char",
    ] {
        let r = pass(&format!(
            "func f(x:{ty}){{match x{{bound=>{{let copy=bound}}}}}}"
        ));
        let (_, resolved, checked) = r.semantic.unwrap();
        let arg = resolved
            .definitions
            .iter()
            .position(|d| d.name == "x")
            .unwrap();
        let bound = resolved
            .definitions
            .iter()
            .position(|d| d.name == "bound")
            .unwrap();
        assert_eq!(
            checked.definition_types[arg],
            checked.definition_types[bound]
        );
        assert!(!resolved.definitions[bound].mutable);
        assert!(!resolved.definitions[bound].constant);
    }
    pass("struct Empty{}func f(v:Empty){match v{copy=>{}}}");
    pass(include_str!("../../../examples/copy_value_match.nova"));
}
#[test]
fn p30_guard_union_is_conservative_for_all_new_domains() {
    for ty in ["int8", "uint64", "float", "double", "char", "P"] {
        let s = format!(
            "struct P{{let x:int}}func f(x:{ty}){{match x{{n if true=>{{}},_ if false=>{{}}}}}}"
        );
        let r = frontend(&s);
        assert_eq!(codes(&r), ["N3101"], "{ty}");
        assert!(r.diagnostics()[0].notes.iter().any(|n| n.contains('_')));
        assert_eq!(
            codes(&frontend(&format!(
                "struct P{{let x:int}}func f(x:{ty}){{match x{{n=>{{}},_=>{{}}}}}}"
            ))),
            ["N3102"]
        );
        pass(&format!(
            "struct P{{let x:int}}func f(x:{ty}){{match x{{n if true=>{{}},_=>{{}}}}}}"
        ));
    }
    assert_eq!(
        codes(&frontend("func f(){match 1{n if true=>{}}}")),
        ["N3101"]
    );
}
#[test]
fn p30_scope_immutable_guard_type_and_excluded_patterns() {
    for (s, code) in [
        ("func f(){match 1{n=>{n=2}}}", "N3004"),
        (
            "struct P{var x:int}func f(p:P){match p{q=>{q.x=2}}}",
            "N3004",
        ),
        ("func f(){match 1{n=>{}}let x=n}", "N2001"),
        ("func f(){match 1{n if n=>{},_=>{}}}", "N2101"),
        ("func f(){match 1{true=>{},_=>{}}}", "N2101"),
        ("func f(){match 1{(a,b)=>{},_=>{}}}", "N2101"),
        ("func f(){match \"s\"{_=>{}}}", "N2101"),
    ] {
        assert_eq!(codes(&frontend(s)), [code], "{s}");
    }
    pass("func f(){let n=3;match n{n if n>0=>{let copy=n},_=>{}}let after=n}");
    assert_eq!(
        codes(&frontend("func f(){match missing{n if n>0=>{},_=>{}}}")),
        ["N2001"]
    );
}
#[test]
fn p30_return_loop_try_and_read_method_use_existing_context() {
    pass("struct P{let x:int;func ok(self)->bool{return self.x>0}}func f(p:P)->int{match p{q if q.ok()=>{return q.x},_=>{return 0}}}");
    pass("func f(r:Result<int,bool>)->Result<int,bool>{for i in 0 until 3{match i{n if (try r)==n=>{continue},n if n>0=>{break},_=>{}}}return Result::Success(1)}");
    assert_eq!(
        codes(&frontend("func f(x:int)->int{match x{n=>{}}}")),
        ["N3003"]
    );
    assert_eq!(codes(&frontend("func f(){match 1{n=>{break}}}")), ["N3002"]);
}
#[test]
fn p30_existing_arm_budget_and_guard_false_remain_source_checks() {
    for count in [1024, 1025] {
        let s = format!(
            "func f(x:int){{match x{{{}_=>{{}}}}}}",
            "n if false=>{},".repeat(count)
        );
        let r = frontend(&s);
        assert_eq!(
            codes(&r),
            if count == 1024 {
                vec![]
            } else {
                vec!["N8901".to_string()]
            }
        );
    }
    assert_eq!(
        codes(&frontend(
            "func f(){match 1{n if false=>{let x=missing},_=>{}}}"
        )),
        ["N2001"]
    );
}

#[test]
fn p31_char_pattern_coverage_decoded_aliases_and_known_values() {
    pass(include_str!("../../../examples/char_patterns.nova"));
    for source in [
        "func f(ch:char){match ch{'A'=>{},'🙂'=>{},_=>{}}}",
        "func f(ch:char){match ch{'A' if false=>{},'A'=>{},_=>{}}}",
        "func f(){match Option::Some(('A',true)){Option::Some(('A',flag))=>{},_=>{}}}",
    ] {
        pass(source);
    }
    assert_eq!(codes(&frontend("func f(){match 'A'{'A'=>{}}}")), ["N3101"]);
    assert_eq!(
        codes(&frontend(
            r"func f(){match 'A'{'A'=>{},'\u{41}'=>{},_=>{}}}"
        )),
        ["N3102"]
    );
    let r = frontend("func f(ch:char){match ch{'\\0'=>{}}}");
    assert_eq!(codes(&r), ["N3101"]);
    assert!(
        r.diagnostics()[0]
            .notes
            .iter()
            .any(|n| n.contains("'\\u{1}'")),
        "{:?}",
        r.diagnostics()
    );
    let r = frontend("func f(ch:char){match ch{n if true=>{}}}");
    assert!(r.diagnostics()[0].notes.iter().any(|n| n.contains('_')));
}
#[test]
fn p31_nested_tuple_sum_guard_union_and_type_cascade() {
    pass("enum E{Only((char,bool))}func f(e:E){match e{E::Only(('A',true))=>{},E::Only(('A',false))=>{},E::Only((ch,_))=>{}}}");
    assert_eq!(
        codes(&frontend(
            "func f(ch:char){match(ch,true){('A',_)=>{},(_,false)=>{}}}"
        )),
        ["N3101"]
    );
    for source in [
        "func f(){match 1{'A'=>{},_=>{}}}",
        "func f(){match(true,1){('A',n)=>{},_=>{}}}",
    ] {
        assert_eq!(codes(&frontend(source)), ["N2101"]);
    }
    assert_eq!(
        codes(&frontend("func f(){match missing{'A'=>{},_=>{}}}")),
        ["N2001"]
    );
}
#[test]
fn p31_literal_bindings_remain_refutable_and_const_failure_is_suppressed() {
    for keyword in ["let", "var", "const"] {
        let r = frontend(&format!("func f(){{{keyword}('A',n)=('A',1/0)}}"));
        assert_eq!(codes(&r), ["N3103"]);
        let d = &r.diagnostics()[0];
        assert_eq!(r.sources.slice(d.secondary[0].span).unwrap(), "'A'");
    }
    assert_eq!(
        codes(&frontend(
            "const('A',n)=('A',1/0);const NEXT=n+1;func main(){}"
        )),
        ["N3103"]
    );
}
#[test]
fn p31_guard_context_immutable_binders_try_return_and_bounds() {
    pass("func f(r:Result<int,bool>)->Result<int,bool>{match 'A'{'A' if (try r)>0=>{},_=>{}}return Result::Success(1)}");
    pass("func f(ch:char)->int{match ch{'A'=>{return 1},_=>{return 2}}}");
    assert_eq!(
        codes(&frontend(
            "func f(ch:char)->int{match ch{'A'=>{return 1},_=>{}}}"
        )),
        ["N3003"]
    );
    assert_eq!(
        codes(&frontend("func f(){match ('A',1){('A',n)=>{n=2},_=>{}}}")),
        ["N3004"]
    );
    for count in [1024, 1025] {
        let s = format!(
            "func f(ch:char){{match ch{{{}_=>{{}}}}}}",
            "'A' if false=>{},".repeat(count)
        );
        assert_eq!(
            codes(&frontend(&s)),
            if count == 1024 {
                vec![]
            } else {
                vec!["N8901".to_string()]
            }
        );
    }
}

#[test]
fn p32_integer_pattern_context_range_radix_and_zero_aliases() {
    pass(include_str!("../../../examples/integer_patterns.nova"));
    for (kind, min, max) in IntKind::ALL.into_iter().map(|k| (k, k.min(), k.max())) {
        let ty = match kind {
            IntKind::I8 => "int8",
            IntKind::I16 => "int16",
            IntKind::I32 => "int32",
            IntKind::I64 => "int64",
            IntKind::U8 => "uint8",
            IntKind::U16 => "uint16",
            IntKind::U32 => "uint32",
            IntKind::U64 => "uint64",
        };
        pass(&format!(
            "func f(n:{ty}){{match n{{{min}=>{{}},{max}=>{{}},_=>{{}}}}}}"
        ));
        for value in [min - 1, max + 1] {
            assert_eq!(
                codes(&frontend(&format!(
                    "func f(n:{ty}){{match n{{{value}=>{{}},_=>{{}}}}}}"
                ))),
                ["N2102"]
            );
        }
    }
    for (source, code) in [
        ("func f(){match 1{1=>{},0x1=>{},_=>{}}}", "N3102"),
        ("func f(){match 0 as int8{0=>{},-0=>{},_=>{}}}", "N3102"),
        ("func f(){match 0 as uint8{-0=>{},_=>{}}}", "N2102"),
        ("func f(){match true{1=>{},_=>{}}}", "N2101"),
    ] {
        assert_eq!(codes(&frontend(source)), [code]);
    }
    pass("func f(n:int8){match n{- /* comment */ 0x80=>{},0b1 if false=>{},0o1=>{},_=>{}}}");
    assert_eq!(
        codes(&frontend("func f(){match missing{1=>{},_=>{}}}")),
        ["N2001"]
    );
}
#[test]
fn p32_full_small_domains_and_one_missing_have_exact_coverage() {
    for ty in ["int8", "uint8"] {
        let (min, max) = if ty == "int8" { (-128, 127) } else { (0, 255) };
        let arms = (min..=max)
            .map(|v| format!("{v}=>{{return 1}},"))
            .collect::<String>();
        pass(&format!("func f(n:{ty})->int{{match n{{{arms}}}}}"));
        let arms = (min..=max)
            .filter(|v| *v != 0)
            .map(|v| format!("{v}=>{{}},"))
            .collect::<String>();
        let r = frontend(&format!("func f(n:{ty}){{match n{{{arms}}}}}"));
        assert_eq!(codes(&r), ["N3101"]);
        assert!(r.diagnostics()[0].notes.iter().any(|n| n.contains("0")));
    }
    assert_eq!(codes(&frontend("func f(){match 1{1=>{}}}")), ["N3101"]);
    pass("func f(n:int8){match n{1 if true=>{},1=>{},_=>{}}}");
}
#[test]
fn p32_nested_union_refutable_const_and_guard_contexts() {
    pass("func f(r:Option<(int8,char)>){match r{Option::Some((-1,'A'))=>{},Option::Some((0,ch)) if ch=='A'=>{},_=>{}}}");
    for keyword in ["let", "var", "const"] {
        let r = frontend(&format!("func f(){{{keyword}(1,n)=(1,1/0)}}"));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "1"
        );
    }
    assert_eq!(
        codes(&frontend("const(1,n)=(1,1/0);const NEXT=n+1;func main(){}")),
        ["N3103"]
    );
    pass("func f(r:Result<int,bool>)->Result<int,bool>{match 1{1 if (try r)>0=>{},_=>{}}return Result::Success(1)}");
    assert_eq!(
        codes(&frontend(
            "func f(n:int)->int{match n{1=>{return 1},_=>{}}}"
        )),
        ["N3003"]
    );
}

#[test]
fn p33_struct_patterns_nominal_heads_arity_field_types_and_error_cascades() {
    pass(include_str!("../../../examples/struct_patterns.nova"));
    pass("struct S{private let n:int8;func value(self)->int8{return self.n}}type Alias=S;func f(){let S(n):Alias=S(2)}");
    for (text, code) in [
        (
            "struct S{let n:int}struct T{let n:int}func f(){match S(1){T(_)=>{},_=>{}}}",
            "N2101",
        ),
        (
            "struct S{let n:int}func f(){match S(1){S()=>{},_=>{}}}",
            "N2201",
        ),
        (
            "struct S{let n:int}type A=S;func f(){match S(1){A(_)=>{}}}",
            "N1102",
        ),
        (
            "struct S{let n:int}func f(){match S(1){S(true)=>{},_=>{}}}",
            "N2101",
        ),
        (
            "struct S{let n:int}func f(){match missing{S(1)=>{},_=>{}}}",
            "N2001",
        ),
        ("struct S{let n:int}func f(){let S(n)=S(n)}", "N2001"),
    ] {
        assert_eq!(codes(&frontend(text)), [code], "{text}");
    }
    // Type and value namespaces differ, but a bare pattern name remains a binder.
    pass("struct S{let n:int}func f(){let p=S(1);let S=9;let S(n)=p;match p{S=>{let v=S.n}}}");
}
#[test]
fn p33_struct_bool_product_coverage_matches_independent_four_value_oracle() {
    let values = [(false, false), (false, true), (true, false), (true, true)];
    for mask in 0..16 {
        let arms = values
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, (a, b))| format!("Pair({a},{b})=>{{}},"))
            .collect::<String>();
        let r = frontend(&format!(
            "struct Pair{{let a:bool;let b:bool}}func f(p:Pair){{match p{{{arms}}}}}"
        ));
        assert_eq!(
            codes(&r),
            if mask == 15 {
                vec![]
            } else {
                vec!["N3101".to_string()]
            },
            "mask {mask}"
        );
        if mask != 0 && mask != 15 {
            assert!(r.diagnostics()[0].notes.iter().any(|n| n.contains("Pair(")));
        }
    }
    assert_eq!(
        codes(&frontend(
            "struct S{let b:bool}func f(s:S){match s{S(true)=>{},S(false)=>{},S(_)=>{}}}"
        )),
        ["N3102"]
    );
    pass("struct S{let b:bool}func f(s:S){match s{S(_) if true=>{},S(true)=>{},S(false)=>{}}}");
    pass("struct Empty{}func f(e:Empty)->int{match e{Empty()=>{return 1}}}");
}
#[test]
fn p33_struct_nested_irrefutability_const_projection_and_failure_suppression() {
    let s="struct Inner{let n:int8;let ok:bool}struct Outer{let i:Inner;let pair:(char,())}enum One{Wrap(Outer)}const One::Wrap(Outer(Inner(N,FLAG),(CH,())))=One::Wrap(Outer(Inner(NEXT,true),('🙂',())));const NEXT:int8=7;func f(){const Outer(Inner(n,b),(ch,()))=Outer(Inner(N,FLAG),(CH,()));var Outer(Inner(v,_),(_,_))=Outer(Inner(n,b),(ch,()));v=8}";
    let r = pass(s);
    let (_, resolved, checked) = r.semantic.unwrap();
    for name in ["N", "n"] {
        let at = resolved
            .definitions
            .iter()
            .position(|d| d.name == name)
            .unwrap();
        assert!(
            matches!(&checked.const_values[at],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==7 && v.kind()==IntKind::I8)
        );
    }
    for kw in ["let", "var", "const"] {
        let r = frontend(&format!(
            "struct S{{let n:int;let b:bool}}func f(){{{kw} S(n,true)=S(1/0,true)}}"
        ));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "true"
        );
    }
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int;let b:bool}const S(n,true)=S(1/0,true);const NEXT=n+1;func f(){}"
        )),
        ["N3103"]
    );
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}const S(n)=S(1/0);const NEXT=n+1;func f(){}"
        )),
        ["N3201"]
    );
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}const S(n)=S(NEXT);const NEXT=n+1;func f(){}"
        )),
        ["N3202"]
    );
}
#[test]
fn p33_struct_pattern_node_budget_counts_heads_and_children_exactly() {
    fn source(extra: usize) -> String {
        let mut declarations = String::new();
        let mut variants = vec![];
        let mut arms = vec![];
        for i in 0..10 {
            let n = if i == 9 { 980 + extra } else { 1000 };
            declarations.push_str(&format!(
                "struct S{i}{{{}}}",
                (0..n).map(|j| format!("let f{j}:();")).collect::<String>()
            ));
            variants.push(format!("V{i}(S{i})"));
            arms.push(format!("E::V{i}(S{i}({}))=>{{}}", vec!["_"; n].join(",")));
        }
        format!(
            "{declarations}enum E{{{}}}func f(e:E){{match e{{{}}}}}",
            variants.join(";"),
            arms.join(",")
        )
    }
    let good = pass(&source(0));
    assert_eq!(
        good.semantic
            .unwrap()
            .2
            .recursive_patterns
            .iter()
            .flatten()
            .count(),
        10000
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        "_"
    );
}
#[test]
fn p33_struct_guard_try_return_and_binder_mutability() {
    pass("struct S{let n:int}func f(s:S,r:Result<int,bool>)->Result<int,bool>{match s{S(n) if (try r)>n=>{},_=>{}}return Result::Success(1)}");
    pass("struct S{let b:bool}func f(s:S)->int{match s{S(true)=>{return 1},S(false)=>{return 2}}}");
    assert_eq!(
        codes(&frontend(
            "struct S{let b:bool}func f(s:S)->int{match s{S(true)=>{return 1},S(false)=>{}}}"
        )),
        ["N3003"]
    );
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}func f(s:S){match s{S(n)=>{n=2}}}"
        )),
        ["N3004"]
    );
    assert_eq!(
        codes(&frontend("struct S{let n:int}func f(s:S){const S(n)=s}")),
        ["N3201"]
    );
}

#[test]
fn p34_named_struct_fields_canonical_mapping_source_order_and_component_types() {
    pass(include_str!("../../../examples/struct_named_patterns.nova"));
    let r=pass("struct S{let n:int8;let flag:bool}func f(s:S){let S(flag:b,n:n)=s;match s{S(n,flag:false)=>{},S(flag:true,n:_)=>{}}}");
    let (h, _, c) = r.semantic.unwrap();
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternStruct { .. }))
        .unwrap();
    let labels = |ids: &[nova_hir::HirId]| {
        ids.iter()
            .filter_map(|id| match h.nodes()[id.0].kind {
                HirKind::PatternField { name, .. } => h.symbol(name),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(&h.nodes()[id].children), ["flag", "n"]);
    assert_eq!(
        labels(&c.recursive_patterns[id].as_ref().unwrap().children),
        ["n", "flag"]
    );
    for id in &h.nodes()[id].children {
        let p = c.recursive_patterns[id.0].as_ref().unwrap();
        assert_eq!(p.kind, nova_typecheck::RecursivePatternKind::NamedField);
        assert_eq!(
            p.ty,
            c.recursive_patterns[p.children[0].0].as_ref().unwrap().ty
        );
    }
    for (source, code) in [
        (
            "struct S{let n:int8;let b:bool}func f(s:S){match s{S(b:1,n:_)=>{},_=>{}}}",
            "N2101",
        ),
        (
            "struct S{let n:int8;let b:bool}func f(s:S){match s{S(b:_,n:128)=>{},_=>{}}}",
            "N2102",
        ),
        (
            "struct S{let n:int}type A=S;func f(s:S){let A(n:n)=s}",
            "N1102",
        ),
    ] {
        assert_eq!(codes(&frontend(source)), [code]);
    }
    pass("struct S{let n:int}func f(s:S){let S=9;let S(n:n)=s;match s{S=>{let v=S.n}}}");
}
#[test]
fn p34_struct_label_errors_and_binder_names_are_separate_with_cascade_suppression() {
    for args in ["wrong:_", "n:_,n:_", "_,n:_", "b:_,_", "b:_", "_,_,n:_"] {
        let r = frontend(&format!(
            "struct S{{let n:int;let b:bool}}func f(s:S){{match s{{S({args})=>{{}}}}}}"
        ));
        assert_eq!(codes(&r), ["N2201"], "{args}");
    }
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int;let b:bool}func f(s:S){let S(b:x,n:x)=s}"
        )),
        ["N2002"]
    );
    assert_eq!(
        codes(&frontend("struct S{let n:int}func f(){let S(n:n)=S(n)}")),
        ["N2001"]
    );
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}const S(wrong:N)=S(1/0);const NEXT=N+1;func f(){}"
        )),
        ["N2201"]
    );
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}func f(){match missing{S(n:1)=>{},_=>{}}}"
        )),
        ["N2001"]
    );
}
#[test]
fn p34_named_and_positional_struct_product_coverage_matches_independent_oracle() {
    let values = [(false, false), (false, true), (true, false), (true, true)];
    for mask in 0..16 {
        let arms = values
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(i, (a, b))| {
                if i % 2 == 0 {
                    format!("S(b:{b},a:{a})=>{{}},")
                } else {
                    format!("S({a},b:{b})=>{{}},")
                }
            })
            .collect::<String>();
        let r = frontend(&format!(
            "struct S{{let a:bool;let b:bool}}func f(s:S){{match s{{{arms}}}}}"
        ));
        assert_eq!(
            codes(&r),
            if mask == 15 {
                vec![]
            } else {
                vec!["N3101".to_string()]
            },
            "mask {mask}"
        );
    }
    assert_eq!(codes(&frontend("struct S{let a:bool;let b:bool}func f(s:S){match s{S(true,false)=>{},S(b:false,a:true)=>{},_=>{}}}")),["N3102"]);
    pass("struct S{let b:bool}func f(s:S){match s{S(b:true) if true=>{},S(true)=>{},S(b:false)=>{}}}");
    assert_eq!(
        codes(&frontend(
            "struct S{let b:bool}func f(s:S){match s{S(b:_) if true=>{}}}"
        )),
        ["N3101"]
    );
}
#[test]
fn p34_named_struct_irrefutable_const_projection_refutable_source_order_and_float_copy() {
    let r=pass("struct S{let n:int8;let b:bool}struct Outer{let s:S;let pair:(char,())}const Outer(pair:(CH,()),s:S(b:FLAG,n:N))=Outer(S(NEXT,true),('🙂',()));const NEXT:int8=7;func f(){const S(b:b,n:n)=S(N,FLAG);var S(b:ok,n:v)=S(n,b);v=v+1;ok=false}");
    let (_, r, c) = r.semantic.unwrap();
    let n = r.definitions.iter().position(|d| d.name == "N").unwrap();
    assert!(
        matches!(&c.const_values[n],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==7 && v.kind()==IntKind::I8)
    );
    for keyword in ["let", "var", "const"] {
        let r = frontend(&format!(
            "struct S{{let n:int;let b:bool}}func f(){{{keyword} S(b:true,n:1)=S(1/0,true)}}"
        ));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "true"
        );
    }
    pass("struct S{let n:float;let b:bool}const S(b:B,n:N)=S(1.5,true);func f(){let S(b:b,n:n)=S(N,B)}");
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}const S(n:N)=S(NEXT);const NEXT=N+1;func f(){}"
        )),
        ["N3202"]
    );
}
#[test]
fn p34_named_field_wrappers_count_at_exact_pattern_node_budget() {
    fn source(extra: usize) -> String {
        let mut structs = String::new();
        let mut variants = vec![];
        let mut arms = vec![];
        for i in 0..5 {
            let count = if i == 4 { 1004 } else { 998 };
            structs.push_str(&format!(
                "struct S{i}{{{}}}",
                (0..count)
                    .map(|j| format!("let f{j}:();"))
                    .collect::<String>()
            ));
            variants.push(format!("V{i}(S{i})"));
            let fields = (0..count)
                .map(|j| {
                    if i == 4 && j < 2 - extra {
                        "_".into()
                    } else {
                        format!("f{j}:_")
                    }
                })
                .collect::<Vec<String>>();
            arms.push(format!("E::V{i}(S{i}({}))=>{{}}", fields.join(",")));
        }
        format!(
            "{structs}enum E{{{}}}func f(e:E){{match e{{{}}}}}",
            variants.join(";"),
            arms.join(",")
        )
    }
    let good = pass(&source(0));
    assert_eq!(
        good.semantic
            .unwrap()
            .2
            .recursive_patterns
            .iter()
            .flatten()
            .count(),
        10000
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        "_"
    );
}

#[test]
fn p35_rest_struct_sparse_indices_type_context_and_marker_bookkeeping() {
    pass(include_str!("../../../examples/struct_rest_patterns.nova"));
    let r=pass("struct S{let skip:char;let n:int8;let b:bool}func f(s:S){let S(b:b,n:n,..)=s;match s{S(b:true,..)=>{},S(..)=>{}}}");
    let (h, _, c) = r.semantic.unwrap();
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternStruct { .. }))
        .unwrap();
    let p = c.recursive_patterns[id].as_ref().unwrap();
    assert_eq!(p.field_indices, [1, 2]);
    assert_eq!(p.children.len(), 2);
    assert!(h.nodes()[id]
        .children
        .iter()
        .any(|r| h.nodes()[r.0].kind == HirKind::PatternRest));
    assert!(p
        .children
        .iter()
        .all(|r| h.nodes()[r.0].kind != HirKind::PatternRest));
    for source in [
        "struct E{}func f(){let E(..)=E();match E(){E(..,)=>{}}}",
        "struct S{let n:int}func f(s:S){let S(n,..)=s;let S(..)=s;let S(n:next,..)=s}",
    ] {
        pass(source);
    }
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int8}func f(s:S){match s{S(n:128,..)=>{},_=>{}}}"
        )),
        ["N2102"]
    );
}
#[test]
fn p35_sparse_struct_coverage_matches_independent_region_union_oracle() {
    let regions = [3u8, 5, 8, 15];
    let patterns = [
        "S(a:false,..)",
        "S(b:false,..)",
        "S(true,b:true,..)",
        "S(..)",
    ];
    for mask in 0..16 {
        let mut covered = 0;
        let mut unreachable = false;
        let mut arms = String::new();
        for i in 0..4 {
            if mask & (1 << i) != 0 {
                unreachable |= regions[i] & !covered == 0;
                covered |= regions[i];
                arms.push_str(&format!("{}=>{{}},", patterns[i]));
            }
        }
        let r = frontend(&format!(
            "struct S{{let a:bool;let b:bool}}func f(s:S){{match s{{{arms}}}}}"
        ));
        let expected = if unreachable {
            vec!["N3102".to_string()]
        } else if covered == 15 {
            vec![]
        } else {
            vec!["N3101".to_string()]
        };
        assert_eq!(codes(&r), expected, "mask {mask}");
    }
    pass("struct S{let b:bool}func f(s:S){match s{S(..) if false=>{},S(b:true,..)=>{},S(b:false,..)=>{}}}");
}
#[test]
fn p35_rest_const_sparse_projection_forward_cycles_and_omitted_failure() {
    let r=pass("struct S{let skip:char;let n:int8;let b:bool}const S(b:B,n:N,..)=S('🙂',NEXT,true);const NEXT:int8=7;func f(){const S(n:n,..)=S('가',N,B);var S(b:b,..)=S('가',n,B);b=false}");
    let (_, r, c) = r.semantic.unwrap();
    for name in ["N", "n"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(
            matches!(&c.const_values[at],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==7&&v.kind()==IntKind::I8)
        );
    }
    for kw in ["let", "var", "const"] {
        let r = frontend(&format!(
            "struct S{{let n:int;let b:bool}}func f(){{{kw} S(b:true,..)=S(1/0,true)}}"
        ));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "true"
        );
    }
    assert_eq!(
        codes(&frontend(
            "struct S{let b:bool;let n:int}const S(b:B,..)=S(true,1/0);const NEXT=B;func f(){}"
        )),
        ["N3201"]
    );
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}const S(n:N,..)=S(NEXT);const NEXT=N+1;func f(){}"
        )),
        ["N3202"]
    );
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}const S(..)=S(1/0);func f(){}"
        )),
        ["N3201"]
    );
}
#[test]
fn p35_rest_mapping_errors_scope_mutability_and_guard_try() {
    for args in ["wrong:_,..", "n:_,n:_,..", "_,n:_,..", "b:_,_,..", "b:_"] {
        assert_eq!(
            codes(&frontend(&format!(
                "struct S{{let n:int;let b:bool}}func f(s:S){{match s{{S({args})=>{{}}}}}}"
            ))),
            ["N2201"],
            "{args}"
        );
    }
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}func f(){match missing{S(..)=>{}}}"
        )),
        ["N2001"]
    );
    assert_eq!(
        codes(&frontend("struct S{let n:int}func f(){let S(n:n,..)=S(n)}")),
        ["N2001"]
    );
    assert_eq!(
        codes(&frontend(
            "struct S{let n:int}func f(s:S){match s{S(n:n,..)=>{n=2}}}"
        )),
        ["N3004"]
    );
    pass("struct S{let n:int}func f(s:S,r:Result<int,bool>)->Result<int,bool>{match s{S(..) if (try r)>0=>{},_=>{}}return Result::Success(1)}");
}
#[test]
fn p35_rest_marker_counts_at_10000_10001_without_synthetic_omitted_nodes() {
    fn source(extra: usize) -> String {
        let fields = (0..1024)
            .map(|i| format!("let f{i}:();"))
            .collect::<String>();
        let variants = (0..10)
            .map(|i| format!("V{i}(S)"))
            .collect::<Vec<_>>()
            .join(";");
        let arms = (0..10)
            .map(|i| {
                let n = if i == 9 { 979 + extra } else { 999 };
                format!("E::V{i}(S({},..))=>{{}}", vec!["_"; n].join(","))
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("struct S{{{fields}}}enum E{{{variants}}}func f(e:E){{match e{{{arms}}}}}")
    }
    let good = pass(&source(0));
    let (h, _, c) = good.semantic.unwrap();
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    assert_eq!(
        h.nodes()
            .iter()
            .filter(|n| n.kind == HirKind::PatternRest)
            .count(),
        10
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        ".."
    );
}

#[test]
fn p36_tuple_rest_prefix_indices_marker_and_unit_distinction() {
    pass(include_str!("../../../examples/tuple_rest_patterns.nova"));
    let r =
        pass("type T=(int8,bool,char);func f(t:T){let(n,..)=t;match t{(_,true,..)=>{},(..)=>{}}}");
    let (h, _, c) = r.semantic.unwrap();
    let id = h
        .nodes()
        .iter()
        .position(|n| n.kind == HirKind::PatternTuple)
        .unwrap();
    let p = c.recursive_patterns[id].as_ref().unwrap();
    assert_eq!(p.field_indices, [0]);
    assert_eq!(p.children.len(), 1);
    assert!(p
        .children
        .iter()
        .all(|id| h.nodes()[id.0].kind != HirKind::PatternRest));
    pass("func f(){let(n,..)=(1,);let(..,)=(true,1);const(..)=(true,1);match(){()=>{}}}");
    for source in [
        "func f(){match 1{(..)=>{}}}",
        "struct S{let n:int}func f(s:S){match s{(..)=>{}}}",
    ] {
        assert_eq!(codes(&frontend(source)), ["N2101"]);
    }
    for source in ["func f(){let(a,b,..)=(1,)}", "func f(){let(a,)=(1,true)}"] {
        assert_eq!(codes(&frontend(source)), ["N2201"]);
    }
}

#[test]
fn unit_rest_is_irrefutable_and_has_no_projections() {
    let (hir, _, checked) = pass(include_str!("../../../examples/unit_rest_patterns.nova"))
        .semantic
        .unwrap();
    let mut unit_patterns = 0;
    for (index, node) in hir.nodes().iter().enumerate() {
        if node.kind != HirKind::PatternTuple {
            continue;
        }
        let pattern = checked.recursive_patterns[index].as_ref().unwrap();
        if pattern.ty == Type::Unit {
            assert_eq!(pattern.kind, nova_typecheck::RecursivePatternKind::Unit);
            assert!(pattern.children.is_empty() && pattern.field_indices.is_empty());
            unit_patterns += 1;
        }
    }
    assert_eq!(unit_patterns, 3);
    assert_eq!(
        codes(&frontend("func f(){match (){()=>{},(..)=>{}}}")),
        ["N3102"]
    );
    assert_eq!(codes(&frontend("func f(){let(..,x)=()}")), ["N2101"]);
}
#[test]
fn p36_tuple_rest_coverage_matches_independent_bool_region_oracle() {
    let regions = [3u8, 5, 8, 15];
    let patterns = ["(false,..)", "(_,false,..)", "(true,true,..)", "(..)"];
    for mask in 0..16 {
        let mut covered = 0;
        let mut unreachable = false;
        let mut arms = String::new();
        for i in 0..4 {
            if mask & (1 << i) != 0 {
                unreachable |= regions[i] & !covered == 0;
                covered |= regions[i];
                arms.push_str(&format!("{}=>{{}},", patterns[i]));
            }
        }
        let r = frontend(&format!("func f(t:(bool,bool)){{match t{{{arms}}}}}"));
        let expected = if unreachable {
            vec!["N3102".to_string()]
        } else if covered == 15 {
            vec![]
        } else {
            vec!["N3101".to_string()]
        };
        assert_eq!(codes(&r), expected, "mask {mask}");
    }
    pass("func f(t:(bool,int)){match t{(..) if false=>{},(true,..)=>{},(false,..)=>{}}}");
}
#[test]
fn p36_tuple_rest_const_prefix_cache_forward_cycles_and_omitted_failure() {
    let r=pass("type T=(int8,bool,char);const(N,..):T=(NEXT,true,'🙂');const NEXT:int8=7;func f(){const(n,..):T=(N,false,'가');var(v,..)=(n,true);v=v+1}");
    let (_, r, c) = r.semantic.unwrap();
    for name in ["N", "n"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(
            matches!(&c.const_values[at],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==7&&v.kind()==IntKind::I8)
        );
    }
    for kw in ["let", "var", "const"] {
        let r = frontend(&format!("func f(){{{kw}(1,..)=(1/0,true)}}"));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "1"
        );
    }
    assert_eq!(
        codes(&frontend("const(B,..)=(true,1/0);const NEXT=B;func f(){}")),
        ["N3201"]
    );
    assert_eq!(
        codes(&frontend(
            "const(N,..)=(NEXT,true);const NEXT=N+1;func f(){}"
        )),
        ["N3202"]
    );
    assert_eq!(
        codes(&frontend("const(..)=(true,1/0);func f(){}")),
        ["N3201"]
    );
}
#[test]
fn p36_tuple_rest_type_range_scope_mutability_and_guard_try() {
    for (source, code) in [
        (
            "func f(){match(1 as int8,true){(128,..)=>{},_=>{}}}",
            "N2102",
        ),
        ("func f(){match(1,true){(true,..)=>{},_=>{}}}", "N2101"),
        ("func f(){let(n,n,..)=(1,2,true)}", "N2002"),
        ("func f(){let(n,..)=(n,true)}", "N2001"),
        ("func f(){let(n,..)=(1,true);n=2}", "N3004"),
        ("func f(){match missing{(..)=>{}}}", "N2001"),
    ] {
        assert_eq!(codes(&frontend(source)), [code]);
    }
    pass("func f(t:(int,bool),r:Result<int,bool>)->Result<int,bool>{match t{(n,..) if (try r)>n=>{},_=>{}}return Result::Success(1)}");
}
#[test]
fn p36_tuple_rest_10000_10001_source_node_budget_without_implicit_nodes() {
    fn source(extra: usize) -> String {
        let ty = format!("({})", vec!["()"; 1024].join(","));
        let variants = (0..10)
            .map(|i| format!("V{i}(T)"))
            .collect::<Vec<_>>()
            .join(";");
        let arms = (0..10)
            .map(|i| {
                let count = if i == 9 { 979 + extra } else { 999 };
                format!("E::V{i}(({},..))=>{{}}", vec!["_"; count].join(","))
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("type T={ty};enum E{{{variants}}}func f(e:E){{match e{{{arms}}}}}")
    }
    let good = pass(&source(0));
    let (h, _, c) = good.semantic.unwrap();
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    assert_eq!(
        h.nodes()
            .iter()
            .filter(|n| n.kind == HirKind::PatternRest)
            .count(),
        10
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        ".."
    );
}

#[test]
fn p37_payload_rest_prefix_plan_types_nullary_and_tag_identity() {
    pass(include_str!("../../../examples/payload_rest_patterns.nova"));
    let r = pass("enum E{V(int8,bool,char);End}func f(e:E){match e{E::V(n,..)=>{},E::End=>{}}}");
    let (h, _, c) = r.semantic.unwrap();
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternVariant { .. }) && !n.children.is_empty())
        .unwrap();
    let p = c.recursive_patterns[id].as_ref().unwrap();
    assert_eq!(p.children.len(), 1);
    // P39 records actual payload indices for Variant plans, including this prefix.
    assert_eq!(p.field_indices, [0]);
    assert!(p
        .children
        .iter()
        .all(|i| h.nodes()[i.0].kind != HirKind::PatternRest));
    pass("enum E{V(int,bool)}func f(){let E::V(..)=E::V(1,true);let E::V(n,b,..,)=E::V(1,true);match Option::Some(1){Option::Some(n,..)=>{},none=>{}}}");
    for source in [
        "enum E{V(int,bool)}func f(){let E::V(a,b,c,..)=E::V(1,true)}",
        "enum E{V(int,bool)}func f(){let E::V(a)=E::V(1,true)}",
    ] {
        assert_eq!(codes(&frontend(source)), ["N2201"], "{source}");
    }
    assert_eq!(
        codes(&frontend(
            "enum E{V(int);End}func f(e:E){match e{E::V(..)=>{}}}"
        )),
        ["N3101"]
    );
    pass("enum E{V(int);End}func f(e:E){match e{E::V(..)=>{},E::End=>{}}}");
    assert_eq!(
        codes(&frontend(
            "func f(o:int?){match o{Result::Success(..)=>{},_=>{}}}"
        )),
        ["N2101"]
    );
}
#[test]
fn p37_payload_rest_coverage_independent_bool_union_oracle() {
    let regions = [3u8, 5, 8, 15];
    let patterns = [
        "E::V(false,..)",
        "E::V(_,false,..)",
        "E::V(true,true,..)",
        "E::V(..)",
    ];
    for mask in 0..16 {
        let mut covered = 0;
        let mut unreachable = false;
        let mut arms = String::new();
        for i in 0..4 {
            if mask & (1 << i) != 0 {
                unreachable |= regions[i] & !covered == 0;
                covered |= regions[i];
                arms.push_str(&format!("{}=>{{}},", patterns[i]));
            }
        }
        let r = frontend(&format!(
            "enum E{{V(bool,bool);End}}func f(e:E){{match e{{{arms}E::End=>{{}}}}}}"
        ));
        let expected = if unreachable {
            vec!["N3102".to_string()]
        } else if covered == 15 {
            vec![]
        } else {
            vec!["N3101".to_string()]
        };
        assert_eq!(codes(&r), expected, "mask {mask}");
    }
    pass("func f(o:int?){match o{Option::Some(..) if false=>{},Option::Some(..)=>{},none=>{}}}");
}
#[test]
fn p37_payload_rest_const_cache_forward_cycles_omitted_failure_refutability() {
    let r=pass("enum E{V(int8,bool,char)}type T=E;const E::V(N,..):T=E::V(NEXT,true,'🙂');const NEXT:int8=7;func f(){const E::V(n,..):T=E::V(N,false,'가');var E::V(v,..)=E::V(n,true,'가');v=v+1}");
    let (_, r, c) = r.semantic.unwrap();
    for name in ["N", "n"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(
            matches!(&c.const_values[at],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==7&&v.kind()==IntKind::I8)
        );
    }
    for kw in ["let", "var", "const"] {
        let r = frontend(&format!(
            "enum E{{V(int,bool)}}func f(){{{kw} E::V(1,..)=E::V(1/0,true)}}"
        ));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "1"
        );
    }
    assert_eq!(
        codes(&frontend(
            "enum E{V(bool,int)}const E::V(B,..)=E::V(true,1/0);const NEXT=B;func f(){}"
        )),
        ["N3201"]
    );
    assert_eq!(
        codes(&frontend(
            "enum E{V(int,bool)}const E::V(N,..)=E::V(NEXT,true);const NEXT=N+1;func f(){}"
        )),
        ["N3202"]
    );
    assert_eq!(
        codes(&frontend(
            "enum E{V(bool,int)}const E::V(..)=E::V(true,1/0);func f(){}"
        )),
        ["N3201"]
    );
    for s in [
        "func f(){let Option::Some(..)=Option::Some(1)}",
        "enum E{V(int);End}func f(){const E::V(..)=E::V(1/0)}",
    ] {
        assert_eq!(codes(&frontend(s)), ["N3103"], "{s}");
    }
}
#[test]
fn p37_payload_rest_scope_types_range_alias_and_guard_try() {
    for (source, code) in [
        (
            "enum E{V(int8,bool)}func f(){match E::V(1,true){E::V(128,..)=>{},_=>{}}}",
            "N2102",
        ),
        (
            "enum E{V(int,bool)}func f(){match E::V(1,true){E::V(true,..)=>{},_=>{}}}",
            "N2101",
        ),
        (
            "enum E{V(int,int,bool)}func f(){let E::V(n,n,..)=E::V(1,2,true)}",
            "N2002",
        ),
        (
            "enum E{V(int,bool)}func f(){let E::V(n,..)=E::V(n,true)}",
            "N2001",
        ),
        (
            "enum E{V(int,bool)}func f(){let E::V(n,..)=E::V(1,true);n=2}",
            "N3004",
        ),
        (
            "enum E{V(int,bool)}type T=E;func f(e:T){match e{T::V(..)=>{},_=>{}}}",
            "N1102",
        ),
        (
            "enum E{V(int,bool)}func f(e:E){match e{E::Missing(..)=>{},_=>{}}}",
            "N2001",
        ),
        (
            "enum E{V(int,bool)}func f(){match missing{E::V(..)=>{}}}",
            "N2001",
        ),
    ] {
        assert_eq!(codes(&frontend(source)), [code], "{source}");
    }
    pass("enum E{V(int,bool)}func f(e:E,r:Result<int,bool>)->Result<int,bool>{match e{E::V(n,..) if (try r)>n=>{},_=>{}}return Result::Success(1)}");
}
#[test]
fn p37_payload_rest_10000_10001_source_nodes_without_synthetic_children() {
    fn source(extra: usize) -> String {
        let fields = vec!["()"; 1024].join(",");
        let variants = (0..10)
            .map(|i| format!("V{i}({fields})"))
            .collect::<Vec<_>>()
            .join(";");
        let arms = (0..10)
            .map(|i| {
                let count = if i == 9 { 989 + extra } else { 999 };
                format!("E::V{i}({},..)=>{{}}", vec!["_"; count].join(","))
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("enum E{{{variants}}}func f(e:E){{match e{{{arms}}}}}")
    }
    let good = pass(&source(0));
    let (h, _, c) = good.semantic.unwrap();
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    assert_eq!(
        h.nodes()
            .iter()
            .filter(|n| n.kind == HirKind::PatternRest)
            .count(),
        10
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        ".."
    );
}

#[test]
fn p38_tuple_middle_rest_indices_empty_omission_suffix_and_unit() {
    // Independently enumerate every prefix/suffix split for small Tuple arities.
    for arity in 1..=5 {
        for prefix in 0..=arity {
            for suffix in 0..=arity - prefix {
                let mut pieces = (0..prefix).map(|i| format!("p{i}")).collect::<Vec<_>>();
                pieces.push("..".into());
                pieces.extend((0..suffix).map(|i| format!("s{i}")));
                let ty = format!("({},)", vec!["int"; arity].join(","));
                let r = pass(&format!("func f(t:{ty}){{let({})=t}}", pieces.join(",")));
                let (h, _, c) = r.semantic.unwrap();
                let id = h
                    .nodes()
                    .iter()
                    .position(|n| n.kind == HirKind::PatternTuple)
                    .unwrap();
                let expected = (0..prefix).chain(arity - suffix..arity).collect::<Vec<_>>();
                assert_eq!(
                    c.recursive_patterns[id].as_ref().unwrap().field_indices,
                    expected,
                    "{arity}/{prefix}/{suffix}"
                );
            }
        }
    }

    pass(include_str!("../../../examples/tuple_middle_rest.nova"));
    let r =
        pass("type T=(int8,bool,char);func f(t:T){let(n,..,c)=t;match t{(..,'가')=>{},(..)=>{}}}");
    let (h, _, c) = r.semantic.unwrap();
    let id = h
        .nodes()
        .iter()
        .position(|n| n.kind == HirKind::PatternTuple)
        .unwrap();
    let p = c.recursive_patterns[id].as_ref().unwrap();
    assert_eq!(p.field_indices, [0, 2]);
    assert_eq!(p.children.len(), 2);
    assert!(p
        .children
        .iter()
        .all(|id| h.nodes()[id.0].kind != HirKind::PatternRest));
    pass("func f(){let(a,..,b)=(1,true);let(..,n)=(1,);let(m,..)=(1,);const(..,_)=(true,1);match(){()=>{}}}");
    for source in [
        "func f(){let(..,n)=()}",
        "func f(){match 1{(..,n)=>{}}}",
        "struct S{let n:int}func f(s:S){match s{(..,n)=>{}}}",
    ] {
        assert_eq!(codes(&frontend(source)), ["N2101"]);
    }
    for s in [
        "func f(){let(a,..,b)=(1,)}",
        "func f(){let(a,b)=(1,)}",
        "func f(){let(..,a,b)=(1,)}",
    ] {
        assert_eq!(codes(&frontend(s)), ["N2201"], "{s}");
    }
}
#[test]
fn p38_tuple_middle_rest_coverage_independent_endpoint_oracle() {
    let regions = [3u8, 5, 8, 15];
    let patterns = ["(false,..)", "(..,false)", "(true,..,true)", "(..)"];
    for mask in 0..16 {
        let mut covered = 0;
        let mut unreachable = false;
        let mut arms = String::new();
        for i in 0..4 {
            if mask & (1 << i) != 0 {
                unreachable |= regions[i] & !covered == 0;
                covered |= regions[i];
                arms.push_str(&format!("{}=>{{}},", patterns[i]));
            }
        }
        let r = frontend(&format!("func f(t:(bool,int,bool)){{match t{{{arms}}}}}"));
        let expected = if unreachable {
            vec!["N3102".to_string()]
        } else if covered == 15 {
            vec![]
        } else {
            vec!["N3101".to_string()]
        };
        assert_eq!(codes(&r), expected, "mask {mask}");
    }
    pass("func f(t:(bool,int,bool)){match t{(..,_) if false=>{},(..,true)=>{},(..,false)=>{}}}");
}
#[test]
fn p38_tuple_middle_rest_const_suffix_cache_forward_cycles_and_omitted_failure() {
    let r=pass("type T=(int8,bool,char);const(N,..,C):T=(NEXT,true,'🙂');const NEXT:int8=7;func f(){const(n,..,c):T=(N,false,C);var(..,v)=(true,'가',n);v=v+1}");
    let (_, r, c) = r.semantic.unwrap();
    for name in ["N", "n"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(
            matches!(&c.const_values[at],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==7&&v.kind()==IntKind::I8)
        );
    }
    for name in ["C", "c"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(matches!(
            &c.const_values[at],
            ConstEvaluation::Value {
                value: ConstValue::Char('🙂'),
                ..
            }
        ));
    }
    for kw in ["let", "var", "const"] {
        let r = frontend(&format!("func f(){{{kw}(..,1)=(1/0,1)}}"));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "1"
        );
    }
    assert_eq!(
        codes(&frontend(
            "const(B,..,C)=(true,1/0,3);const NEXT=C;func f(){}"
        )),
        ["N3201"]
    );
    assert_eq!(
        codes(&frontend(
            "const(..,N)=(true,NEXT);const NEXT=N+1;func f(){}"
        )),
        ["N3202"]
    );
    assert_eq!(
        codes(&frontend("const(..,_)=(1/0,true);func f(){}")),
        ["N3201"]
    );
}
#[test]
fn p38_tuple_middle_rest_suffix_type_range_annotation_scope_and_guard_try() {
    for (source, code) in [
        (
            "func f(){match(true,'가',1 as int8){(..,128)=>{},_=>{}}}",
            "N2102",
        ),
        ("func f(){match(true,1,false){(..,1)=>{},_=>{}}}", "N2101"),
        ("func f(){let(n,..,n)=(1,true,2)}", "N2002"),
        ("func f(){let(..,n)=(true,n)}", "N2001"),
        ("func f(){let(..,n)=(true,1);n=2}", "N3004"),
        ("func f(){match missing{(..,n)=>{}}}", "N2001"),
    ] {
        assert_eq!(codes(&frontend(source)), [code], "{source}");
    }
    let r = frontend("func f(t:(bool,char,int8)){match t{(..,128)=>{},_=>{}}}");
    assert_eq!(codes(&r), ["N2102"]);
    assert_eq!(
        r.sources
            .slice(r.diagnostics()[0].secondary[0].span)
            .unwrap(),
        "int8"
    );
    pass("func f(t:(bool,char,int),r:Result<int,bool>)->Result<int,bool>{match t{(true,..,n) if (try r)>n=>{},_=>{}}return Result::Success(1)}");
}
#[test]
fn p38_tuple_middle_rest_10000_10001_source_nodes_without_synthetic_slots() {
    fn source(extra: usize) -> String {
        let ty = format!("({})", vec!["()"; 1024].join(","));
        let variants = (0..10)
            .map(|i| format!("V{i}(T)"))
            .collect::<Vec<_>>()
            .join(";");
        let arms = (0..10)
            .map(|i| {
                let count = if i == 9 { 979 + extra } else { 999 };
                format!("E::V{i}(({},..,_))=>{{}}", vec!["_"; count - 1].join(","))
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("type T={ty};enum E{{{variants}}}func f(e:E){{match e{{{arms}}}}}")
    }
    let good = pass(&source(0));
    let (h, _, c) = good.semantic.unwrap();
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    assert_eq!(
        h.nodes()
            .iter()
            .filter(|n| n.kind == HirKind::PatternRest)
            .count(),
        10
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        "_"
    );
}

#[test]
fn p39_payload_middle_rest_indices_combinations_natural_plan_intrinsic_and_nullary() {
    for arity in 1..=5 {
        for prefix in 0..=arity {
            for suffix in 0..=arity - prefix {
                let mut pieces = (0..prefix).map(|i| format!("p{i}")).collect::<Vec<_>>();
                pieces.push("..".into());
                pieces.extend((0..suffix).map(|i| format!("s{i}")));
                let fields = vec!["int"; arity].join(",");
                let r = pass(&format!(
                    "enum E{{V({fields})}}func f(e:E){{let E::V({})=e}}",
                    pieces.join(",")
                ));
                let (h, _, c) = r.semantic.unwrap();
                let id = h
                    .nodes()
                    .iter()
                    .position(|n| matches!(n.kind, HirKind::PatternVariant { .. }))
                    .unwrap();
                let expected = (0..prefix).chain(arity - suffix..arity).collect::<Vec<_>>();
                assert_eq!(
                    c.recursive_patterns[id].as_ref().unwrap().field_indices,
                    expected,
                    "{arity}/{prefix}/{suffix}"
                );
            }
        }
    }
    pass(include_str!("../../../examples/payload_middle_rest.nova"));
    let r = pass("enum E{V(int8,bool,char);End}func f(e:E){match e{E::V(n,..,c)=>{},E::End=>{}}}");
    let (h, _, c) = r.semantic.unwrap();
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternVariant { .. }) && !n.children.is_empty())
        .unwrap();
    assert_eq!(
        c.recursive_patterns[id].as_ref().unwrap().field_indices,
        [0, 2]
    );
    let r = pass("enum E{V(int,bool)}func f(e:E){match e{E::V(n,b) if b=>{},_=>{}}}");
    let (h, _, c) = r.semantic.unwrap();
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternVariant { .. }))
        .unwrap();
    assert_eq!(
        c.recursive_patterns[id].as_ref().unwrap().field_indices,
        [0, 1]
    );
    pass("func f(o:int?,r:Result<int,bool>){match o{Option::Some(..,v)=>{},none=>{}}match r{Result::Success(..,v)=>{},Result::Error(..,e)=>{}}}");
    for s in [
        "enum E{End}func f(){let E::End(..,n)=E::End}",
        "enum E{V(int,bool)}func f(){let E::V(a,..,b,c)=E::V(1,true)}",
    ] {
        assert_eq!(codes(&frontend(s)), ["N2201"], "{s}");
    }
    assert_eq!(
        codes(&frontend(
            "enum E{V(int,bool);End}func f(e:E){match e{E::V(..,b)=>{}}}"
        )),
        ["N3101"]
    );
}
#[test]
fn p39_payload_middle_rest_coverage_independent_endpoint_oracle() {
    let regions = [3u8, 5, 8, 15];
    let patterns = [
        "E::V(false,..)",
        "E::V(..,false)",
        "E::V(true,..,true)",
        "E::V(..)",
    ];
    for mask in 0..16 {
        let mut covered = 0;
        let mut unreachable = false;
        let mut arms = String::new();
        for i in 0..4 {
            if mask & (1 << i) != 0 {
                unreachable |= regions[i] & !covered == 0;
                covered |= regions[i];
                arms.push_str(&format!("{}=>{{}},", patterns[i]));
            }
        }
        let r = frontend(&format!(
            "enum E{{V(bool,int,bool);End}}func f(e:E){{match e{{{arms}E::End=>{{}}}}}}"
        ));
        let expected = if unreachable {
            vec!["N3102".to_string()]
        } else if covered == 15 {
            vec![]
        } else {
            vec!["N3101".to_string()]
        };
        assert_eq!(codes(&r), expected, "mask {mask}");
    }
    pass(
        "func f(o:int?){match o{Option::Some(..,n) if false=>{},Option::Some(..,n)=>{},none=>{}}}",
    );
}
#[test]
fn p39_payload_middle_rest_const_actual_suffix_cache_forward_cycles_and_refutability() {
    let r=pass("enum E{V(int8,bool,char)}type T=E;const E::V(N,..,C):T=E::V(NEXT,true,'🙂');const NEXT:int8=7;func f(){const E::V(n,..,c):T=E::V(N,false,C);var E::V(v,..,ch)=E::V(n,true,c);v=v+1}");
    let (_, r, c) = r.semantic.unwrap();
    for name in ["N", "n"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(
            matches!(&c.const_values[at],ConstEvaluation::Value{value:ConstValue::Integer(v),..} if v.value()==7&&v.kind()==IntKind::I8)
        );
    }
    for name in ["C", "c"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(matches!(
            &c.const_values[at],
            ConstEvaluation::Value {
                value: ConstValue::Char('🙂'),
                ..
            }
        ));
    }
    for kw in ["let", "var", "const"] {
        let r = frontend(&format!(
            "enum E{{V(int,int)}}func f(){{{kw} E::V(..,1)=E::V(1/0,1)}}"
        ));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "1"
        );
    }
    assert_eq!(
        codes(&frontend(
            "enum E{V(bool,int,int)}const E::V(B,..,C)=E::V(true,1/0,3);const NEXT=C;func f(){}"
        )),
        ["N3201"]
    );
    assert_eq!(
        codes(&frontend(
            "enum E{V(bool,int)}const E::V(..,N)=E::V(true,NEXT);const NEXT=N+1;func f(){}"
        )),
        ["N3202"]
    );
    for s in [
        "func f(){let Option::Some(..,n)=Option::Some(1)}",
        "enum E{V(int,int);End}func f(){const E::V(..,n)=E::V(1/0,1)}",
    ] {
        assert_eq!(codes(&frontend(s)), ["N3103"], "{s}");
    }
}
#[test]
fn p39_payload_middle_rest_variant_suffix_annotation_range_scope_family_and_try() {
    for (source, code) in [
        (
            "enum E{V(bool,char,int8)}func f(){match E::V(true,'가',1){E::V(..,128)=>{},_=>{}}}",
            "N2102",
        ),
        (
            "enum E{V(bool,int,bool)}func f(){match E::V(true,1,false){E::V(..,1)=>{},_=>{}}}",
            "N2101",
        ),
        (
            "enum E{V(int,bool,int)}func f(){let E::V(n,..,n)=E::V(1,true,2)}",
            "N2002",
        ),
        (
            "enum E{V(bool,int)}func f(){let E::V(..,n)=E::V(true,n)}",
            "N2001",
        ),
        (
            "enum E{V(bool,int)}func f(){let E::V(..,n)=E::V(true,1);n=2}",
            "N3004",
        ),
        (
            "func f(o:int?){match o{Result::Success(..,n)=>{},_=>{}}}",
            "N2101",
        ),
        (
            "enum E{V(int,bool)}type T=E;func f(e:T){match e{T::V(..,n)=>{},_=>{}}}",
            "N1102",
        ),
        (
            "enum E{V(int,bool)}func f(e:E){match e{E::Missing(..,n)=>{},_=>{}}}",
            "N2001",
        ),
    ] {
        assert_eq!(codes(&frontend(source)), [code], "{source}");
    }
    let r =
        frontend("enum E{A(bool);V(bool,char,int8)}func f(e:E){match e{E::V(..,128)=>{},_=>{}}}");
    assert_eq!(codes(&r), ["N2102"]);
    assert_eq!(
        r.sources
            .slice(r.diagnostics()[0].secondary[0].span)
            .unwrap(),
        "int8"
    );
    pass("enum E{V(bool,char,int)}func f(e:E,r:Result<int,bool>)->Result<int,bool>{match e{E::V(true,..,n) if (try r)>n=>{},_=>{}}return Result::Success(1)}");
}
#[test]
fn p39_payload_middle_rest_10000_10001_source_nodes_without_synthetic_payloads() {
    fn source(extra: usize) -> String {
        let fields = vec!["()"; 1024].join(",");
        let variants = (0..10)
            .map(|i| format!("V{i}({fields})"))
            .collect::<Vec<_>>()
            .join(";");
        let arms = (0..10)
            .map(|i| {
                let count = if i == 9 { 989 + extra } else { 999 };
                format!("E::V{i}({},..,_)=>{{}}", vec!["_"; count - 1].join(","))
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("enum E{{{variants}}}func f(e:E){{match e{{{arms}}}}}")
    }
    let good = pass(&source(0));
    let (h, _, c) = good.semantic.unwrap();
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    assert_eq!(
        h.nodes()
            .iter()
            .filter(|n| n.kind == HirKind::PatternRest)
            .count(),
        10
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        "_"
    );
}

#[test]
fn p40_struct_middle_rest_all_splits_and_named_canonical_source_plan() {
    for arity in 0..=5 {
        for prefix in 0..=arity {
            for suffix in 0..=arity - prefix {
                let fields = (0..arity)
                    .map(|i| format!("let f{i}:int;"))
                    .collect::<String>();
                let mut pieces = (0..prefix).map(|i| format!("p{i}")).collect::<Vec<_>>();
                pieces.push("..".into());
                pieces.extend((0..suffix).map(|i| format!("s{i}")));
                let r = pass(&format!(
                    "struct S{{{fields}}}func f(s:S){{let S({})=s}}",
                    pieces.join(",")
                ));
                let (h, _, c) = r.semantic.unwrap();
                let id = h
                    .nodes()
                    .iter()
                    .position(|n| matches!(n.kind, HirKind::PatternStruct { .. }))
                    .unwrap();
                assert_eq!(
                    c.recursive_patterns[id].as_ref().unwrap().field_indices,
                    (0..prefix).chain(arity - suffix..arity).collect::<Vec<_>>(),
                    "{arity}/{prefix}/{suffix}"
                );
            }
        }
    }
    let r=pass("struct S{let a:int8;let b:bool;let c:char}func f(s:S){let S(c:ch,..,a:n)=s;let S(n2,..,ch2,b:b2)=s}");
    let (h, r, c) = r.semantic.unwrap();
    for n in ["n", "n2"] {
        let def = r.definitions.iter().position(|d| d.name == n).unwrap();
        assert_eq!(c.types.get(c.definition_types[def]), Some(Type::Int8));
    }
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternStruct { .. }))
        .unwrap();
    let plan = c.recursive_patterns[id].as_ref().unwrap();
    assert_eq!(plan.field_indices, [0, 2]);
    assert_eq!(
        plan.children,
        [h.nodes()[id].children[2], h.nodes()[id].children[0]]
    );
    pass(include_str!("../../../examples/struct_middle_rest.nova"));
}
#[test]
fn p40_struct_middle_rest_named_marker_positions_overlaps_and_real_annotations() {
    for pattern in [
        "S(..,b:y,a:x)",
        "S(b:y,..,a:x)",
        "S(b:y,a:x,..)",
        "S(x,..,b:y)",
        "S(..,y,a:x)",
    ] {
        pass(&format!(
            "struct S{{let a:int8;let b:bool}}func f(s:S){{let {pattern}=s}}"
        ));
    }
    for pattern in [
        "S(a:x,..,y)",
        "S(..,a:x,y)",
        "S(..,y,b:z)",
        "S(x,..,a:y)",
        "S(x,..,y,z)",
        "S(..,unknown:x)",
    ] {
        assert_eq!(
            codes(&frontend(&format!(
                "struct S{{let a:int8;let b:bool}}func f(s:S){{let {pattern}=s}}"
            ))),
            ["N2201"],
            "{pattern}"
        );
    }
    let r=frontend("struct S{let a:int8;let b:bool;let c:char}func f(s:S){match s{S(c:true,..,a:128)=>{},_=>{}}}");
    assert_eq!(codes(&r), ["N2101", "N2102"]);
    for (d, expected) in r.diagnostics().iter().zip(["let c:char", "let a:int8"]) {
        assert_eq!(r.sources.slice(d.secondary[0].span).unwrap(), expected);
    }
}
#[test]
fn p40_struct_middle_rest_coverage_independent_endpoint_oracle() {
    let regions = [3u8, 5, 8, 15];
    let patterns = ["S(false,..)", "S(..,false)", "S(true,..,true)", "S(..)"];
    for mask in 0..16 {
        let mut covered = 0;
        let mut unreachable = false;
        let mut arms = String::new();
        for i in 0..4 {
            if mask & (1 << i) != 0 {
                unreachable |= regions[i] & !covered == 0;
                covered |= regions[i];
                arms.push_str(&format!("{}=>{{}},", patterns[i]));
            }
        }
        let r = frontend(&format!(
            "struct S{{let a:bool;let opaque:int;let b:bool}}func f(s:S){{match s{{{arms}}}}}"
        ));
        let expected = if unreachable {
            vec!["N3102".to_string()]
        } else if covered == 15 {
            vec![]
        } else {
            vec!["N3101".to_string()]
        };
        assert_eq!(codes(&r), expected, "mask {mask}");
    }
}
#[test]
fn p40_struct_middle_rest_const_cache_source_refutability_forward_cycle_default() {
    let r=pass("struct S{let a:int8;let b:bool;let c:char}type T=S;const S(c:C,..,a:N):T=S(NEXT,true,'🙂');const NEXT:int8=7;func f(v:int8=N){const S(n,..,c):T=S(N,false,C);var S(a,..,ch)=S(n,true,c);a=a+1}");
    let (_, r, c) = r.semantic.unwrap();
    for name in ["N", "n"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(
            matches!(&c.const_values[at],ConstEvaluation::Value{value:ConstValue::Integer(v),..}if v.value()==7&&v.kind()==IntKind::I8)
        );
    }
    for name in ["C", "c"] {
        let at = r.definitions.iter().position(|d| d.name == name).unwrap();
        assert!(matches!(
            &c.const_values[at],
            ConstEvaluation::Value {
                value: ConstValue::Char('🙂'),
                ..
            }
        ));
    }
    for kw in ["let", "var", "const"] {
        let r=frontend(&format!("struct S{{let a:int;let b:bool;let c:int}}func f(){{{kw} S(c:2,..,a:1)=S(1/0,true,2)}}"));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "2"
        );
    }
    assert_eq!(codes(&frontend("struct S{let a:bool;let n:int;let b:bool}const S(A,..,B)=S(true,1/0,false);const NEXT=B;func f(){}")),["N3201"]);
    assert_eq!(
        codes(&frontend(
            "struct S{let a:bool;let b:int}const S(..,N)=S(true,NEXT);const NEXT=N+1;func f(){}"
        )),
        ["N3202"]
    );
}

#[test]
fn p40_middle_rest_marker_counts_at_10000_10001_without_synthetic_omitted_nodes() {
    fn source(extra: usize) -> String {
        let fields = (0..1024)
            .map(|i| format!("let f{i}:();"))
            .collect::<String>();
        let variants = (0..10)
            .map(|i| format!("V{i}(S)"))
            .collect::<Vec<_>>()
            .join(";");
        let arms = (0..10)
            .map(|i| {
                let n = if i == 9 { 979 + extra } else { 999 };
                format!("E::V{i}(S(..,{}))=>{{}}", vec!["_"; n].join(","))
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("struct S{{{fields}}}enum E{{{variants}}}func f(e:E){{match e{{{arms}}}}}")
    }
    let good = pass(&source(0));
    let (h, _, c) = good.semantic.unwrap();
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    assert_eq!(
        h.nodes()
            .iter()
            .filter(|n| n.kind == HirKind::PatternRest)
            .count(),
        10
    );
    let bad = frontend(&source(1));
    assert_eq!(codes(&bad), ["N8901"]);
    assert_eq!(
        bad.sources
            .slice(bad.diagnostics()[0].primary.span)
            .unwrap(),
        "_"
    );
}

#[test]
fn p41_float_pattern_direct_rounding_bits_sign_underflow_and_no_expression_cache() {
    for (ty, spelling, bits) in [
        ("float32", "0.1", 0x3dcccccdu64),
        ("float64", "0.1", 0x3fb999999999999a),
        ("float32", "16777217.0", 0x4b800000),
        ("float64", "16777217.0", 0x4170000010000000),
        ("float32", "1.000000059604644775390625", 0x3f800000),
        ("float32", "1.000000059604644775390626", 0x3f800001),
        ("float64", "1.000000059604644775390625", 0x3ff0000010000000),
        ("float32", "1e-45", 1),
        ("float64", "5e-324", 1),
        ("float32", "-0.0", 0x80000000),
        ("float64", "-0.0", 0x8000000000000000),
        ("float32", "-1e-100", 0x80000000),
        ("float64", "-1e-999", 0x8000000000000000),
        ("float32", "3.4028234663852886e38", 0x7f7fffff),
        ("float64", "1.7976931348623157e308", 0x7fefffffffffffff),
    ] {
        let r = pass(&format!(
            "func f(x:{ty}){{match x{{{spelling}=>{{}},_=>{{}}}}}}"
        ));
        let (h, _, c) = r.semantic.unwrap();
        let id = h
            .nodes()
            .iter()
            .position(|n| matches!(n.kind, HirKind::PatternFloat { .. }))
            .unwrap();
        let nova_typecheck::RecursivePatternKind::Float(v) =
            c.recursive_patterns[id].as_ref().unwrap().kind
        else {
            panic!()
        };
        assert_eq!(v.bits(), bits, "{ty}/{spelling}");
        assert_eq!(
            v.kind().ty(),
            if ty == "float32" {
                Type::Float32
            } else {
                Type::Float64
            }
        );
        assert!(c.float_literals[id].is_none());
    }
    pass(include_str!("../../../examples/float_patterns.nova"));
}
#[test]
fn p41_float_pattern_zero_rounding_alias_complement_and_guard_coverage() {
    for ty in ["float32", "float64"] {
        for (a, b) in [("0.0", "-0.0"), ("1.5", "1_5e-1"), ("0.0", "-1e-999")] {
            assert_eq!(
                codes(&frontend(&format!(
                    "func f(x:{ty}){{match x{{{a}=>{{}},{b}=>{{}},_=>{{}}}}}}"
                ))),
                ["N3102"]
            );
        }
        assert_eq!(
            codes(&frontend(&format!(
                "func f(x:{ty}){{match x{{0.0=>{{}},1.5=>{{}},-2.5=>{{}}}}}}"
            ))),
            ["N3101"]
        );
        assert_eq!(
            codes(&frontend(&format!(
                "func f(x:{ty}){{match x{{_ if true=>{{}}}}}}"
            ))),
            ["N3101"]
        );
        pass(&format!(
            "func f(x:{ty}){{match x{{1.5 if false=>{{}},1.5=>{{}},_=>{{}}}}}}"
        ));
    }
    assert_eq!(
        codes(&frontend(
            "func f(x:float32){match x{16777216.0=>{},16777217.0=>{},_=>{}}}"
        )),
        ["N3102"]
    );
    pass("func f(x:float64){match x{16777216.0=>{},16777217.0=>{},_=>{}}}");
}
#[test]
fn p41_float_pattern_product_coverage_independent_six_region_oracle() {
    let patterns = ["(1.5,_)", "(0.0,true)", "(_,false)", "(_,true)"];
    let regions = [3u8, 8, 21, 42];
    for mask in 0..16 {
        let mut covered = 0;
        let mut unreachable = false;
        let mut arms = String::new();
        for i in 0..4 {
            if mask & (1 << i) != 0 {
                unreachable |= regions[i] & !covered == 0;
                covered |= regions[i];
                arms.push_str(&format!("{}=>{{}},", patterns[i]));
            }
        }
        let r = frontend(&format!("func f(t:(double,bool)){{match t{{{arms}}}}}"));
        let expected = if unreachable {
            vec!["N3102".to_string()]
        } else if covered == 63 {
            vec![]
        } else {
            vec!["N3101".to_string()]
        };
        assert_eq!(codes(&r), expected, "mask={mask}");
    }
}
#[test]
fn p41_float_pattern_refutable_bindings_const_cascade_and_source_order() {
    for kw in ["let", "var", "const"] {
        let r=frontend(&format!("struct S{{let a:double;let b:double}}func f(){{{kw} S(b:- /*🙂*/ 1.5,..,a:2.5)=S(1.0/0.0,2.5)}}"));
        assert_eq!(codes(&r), ["N3103"]);
        assert_eq!(
            r.sources
                .slice(r.diagnostics()[0].secondary[0].span)
                .unwrap(),
            "- /*🙂*/ 1.5"
        );
    }
    for source in [
        "func f(){const(1.5,n)=(1.5,1/0)}",
        "const(1.5,N)=(1.5,1/0);const NEXT=N;func f(){}",
    ] {
        let r = frontend(source);
        assert_eq!(codes(&r), ["N3103"]);
    }
}
#[test]
fn p41_float_pattern_type_range_real_field_secondary_and_error_suppression() {
    for (source, code) in [
        ("func f(){match 1{1.5=>{},_=>{}}}", "N2101"),
        ("func f(){match true{1.5=>{},_=>{}}}", "N2101"),
        ("func f(){match '가'{1.5=>{},_=>{}}}", "N2101"),
        ("func f(){match 1.5{1=>{},_=>{}}}", "N2101"),
        ("func f(){match 1.5{- /*🙂*/ 3.5e38=>{},_=>{}}}", "N2102"),
        ("func f(d:double){match d{1e309=>{},_=>{}}}", "N2102"),
        ("func f(){match missing{1.5=>{},_=>{}}}", "N2001"),
    ] {
        assert_eq!(codes(&frontend(source)), [code], "{source}");
    }
    let r=frontend("struct S{let n:float32;let b:bool}func f(s:S){match s{S(b:true,..,n:- /*🙂*/ 3.5e38)=>{},_=>{}}}");
    assert_eq!(codes(&r), ["N2102"]);
    let d = &r.diagnostics()[0];
    assert_eq!(r.sources.slice(d.primary.span).unwrap(), "3.5e38");
    assert_eq!(
        r.sources.slice(d.secondary[0].span).unwrap(),
        "let n:float32"
    );
    pass("enum E{V(double,bool)}func f(s:E,r:Result<int,bool>)->Result<int,bool>{match s{E::V(1.5,..) if (try r)>0=>{},_=>{}}return Result::Success(1)}");
}
#[test]
fn p41_float_pattern_10000_10001_source_nodes_and_float_complement_budget() {
    fn source(extra: usize, dense: bool) -> String {
        let fields = (0..1024)
            .map(|i| format!("let f{i}:float32;"))
            .collect::<String>();
        let variants = (0..10)
            .map(|i| format!("V{i}(S)"))
            .collect::<Vec<_>>()
            .join(";");
        let arms = (0..10)
            .map(|i| {
                let n = if i == 9 {
                    (if dense { 978 } else { 988 }) + extra
                } else {
                    999
                };
                let mut patterns = vec![if dense { "1.5" } else { "_" }; n];
                patterns[n - 1] = "1.5";
                if dense {
                    format!("E::V{i}(S({},..))=>{{}}", patterns.join(","))
                } else {
                    format!("S(..,{}) if false=>{{}}", patterns.join(","))
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        if dense {
            format!(
                "struct S{{{fields}}}enum E{{{variants}}}func f(e:E){{match e{{{arms},_=>{{}}}}}}"
            )
        } else {
            format!("struct S{{{fields}}}func f(s:S){{match s{{{arms},_=>{{}}}}}}")
        }
    }
    let good = pass(&source(0, false));
    let (_, _, c) = good.semantic.unwrap();
    assert_eq!(c.recursive_patterns.iter().flatten().count(), 10000);
    let bad = frontend(&source(1, false));
    assert_eq!(codes(&bad), ["N8901"]);
    let dense = frontend(&source(0, true));
    assert_eq!(codes(&dense), ["N8901"]);
    assert!(dense.diagnostics()[0].message.contains("matrix cell limit"));
}
