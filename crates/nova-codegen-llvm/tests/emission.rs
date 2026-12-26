use nova_codegen::*;
use nova_codegen_llvm::{
    emit_ir,
    toolchain::{parse_version, ClangTool},
    LlvmBackend,
};
use nova_source::SourceDatabase;

fn ir_without_comments(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with(';'))
        .collect()
}

#[test]
#[ignore = "requires Clang via NOVA_CLANG"]
fn c_abi_matches_clang_for_both_x64_targets() {
    use nova_codegen::c_abi::Extension;
    use nova_types::Type;
    let clang = ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG"));
    let source = include_bytes!("../../../tools/tests/fixtures/stage-e/c-abi.c");
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = clang
            .run_with_input(
                [
                    "-target",
                    target.triple(),
                    "-std=c11",
                    "-x",
                    "c",
                    "-S",
                    "-emit-llvm",
                    "-O0",
                    "-Werror",
                    "-",
                    "-o",
                    "-",
                ],
                source,
            )
            .unwrap()
            .stdout;
        let definition = |name: &str| {
            let key = format!("@{name}(");
            ir.lines()
                .find(|line| line.starts_with("define ") && line.contains(&key))
                .unwrap_or_else(|| panic!("{target:?}: missing {name}"))
        };
        let attr = |fragment: &str| {
            let mut attrs = fragment.split_whitespace().filter_map(|word| match word {
                "signext" => Some(Extension::Sign),
                "zeroext" => Some(Extension::Zero),
                _ => None,
            });
            let value = attrs.next().unwrap_or(Extension::None);
            assert_eq!(attrs.next(), None, "{fragment}");
            value
        };
        for (name, ty, llvm) in [
            ("i8", Type::Int8, "i8"),
            ("u8", Type::UInt8, "i8"),
            ("i16", Type::Int16, "i16"),
            ("u16", Type::UInt16, "i16"),
            ("i32", Type::Int32, "i32"),
            ("u32", Type::UInt32, "i32"),
            ("i64", Type::Int64, "i64"),
            ("u64", Type::UInt64, "i64"),
            ("f32", Type::Float32, "float"),
            ("f64", Type::Float64, "double"),
        ] {
            let signature = target.c_signature(&[ty], ty).unwrap();
            let line = definition(name);
            let (result, rest) = line.split_once('@').unwrap();
            let args = rest.split_once('(').unwrap().1.split_once(')').unwrap().0;
            assert_eq!(result.split_whitespace().last(), Some(llvm), "{line}");
            assert_eq!(args.split_whitespace().next(), Some(llvm), "{line}");
            assert_eq!(
                attr(result),
                signature.result.unwrap().extension,
                "{target:?}: {line}"
            );
            assert_eq!(
                attr(args),
                signature.parameters[0].extension,
                "{target:?}: {line}"
            );
        }
        assert!(definition("nothing").contains("void @nothing()"));
        let record = target
            .c_record_layout(&[Type::Int8, Type::UInt16, Type::Float64, Type::Int32])
            .unwrap();
        let expected = [record.size, record.align]
            .into_iter()
            .chain(record.offsets)
            .map(|n| format!("i32 {n}"))
            .collect::<Vec<_>>()
            .join(", ");
        let layout = ir
            .lines()
            .find(|line| line.starts_with("@layout ="))
            .unwrap();
        assert!(
            layout.contains(&format!("[{expected}]")),
            "{target:?}: {layout}"
        );
        let echo = definition("echo_mixed");
        assert!(
            echo.contains("void @echo_mixed(") && echo.contains("sret(%struct.Mixed) align 8"),
            "{echo}"
        );
        assert_eq!(
            echo.contains("byval(%struct.Mixed) align 8"),
            target == TargetSpec::LinuxX64Gnu,
            "{echo}"
        );
    }
}

#[test]
fn foreign_callbacks_bind_each_site_to_its_own_c_entry_point() {
    let program = unit(
        r#"
        foreign c Host {
            library "bridge"
            func apply(first:func()->void, n:uint16, second:func()->void)
        }
        @symbol("cb_first") public func first(){}
        @symbol("cb_last") public func last(){}
        func run(){ unsafe{ Host::apply(first, 11, last); Host::apply(last, 22, first) } }
    "#,
    );
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&program, target, false).unwrap().text;
        let arg = if target == TargetSpec::LinuxX64Gnu {
            "i16 zeroext"
        } else {
            "i16"
        };
        assert_eq!(ir.matches("declare void @apply(").count(), 1);
        assert!(ir.contains(&format!("declare void @apply(ptr, {arg}, ptr)")));
        assert!(ir.contains(&format!(
            "call void @apply(ptr @cb_first, {arg} 11, ptr @cb_last)"
        )));
        assert!(ir.contains(&format!(
            "call void @apply(ptr @cb_last, {arg} 22, ptr @cb_first)"
        )));
    }
}

#[test]
fn foreign_exports_bridge_c_and_private_calling_conventions() {
    let program = unit(include_str!(
        "../../../tools/tests/fixtures/stage-e/bridge.nova"
    ));
    for target in [TargetSpec::LinuxX64Gnu, TargetSpec::WindowsX64Msvc] {
        let ir = emit_ir(&program, target, false).unwrap().text;
        let expected = if target == TargetSpec::LinuxX64Gnu {
            [
                "define signext i8 @bridge_i8(i8 signext %arg0)",
                "define zeroext i16 @bridge_u16(i16 zeroext %arg0)",
            ]
        } else {
            [
                "define i8 @bridge_i8(i8 %arg0)",
                "define i16 @bridge_u16(i16 %arg0)",
            ]
        };
        for fragment in expected {
            assert!(ir.contains(fragment), "{fragment}");
        }
        assert!(ir.contains("define void @bridge_notify(i32 %arg0)"));
        assert!(ir.contains("define ptr @bridge_address(ptr %arg0)"));
        assert!(ir.contains("declare ptr @host_acquire(i32)"));
        assert!(ir.contains("declare void @host_release(ptr)"));
        assert!(ir.contains("ptr @bridge_visit, ptr "));
        assert!(ir.contains("icmp eq ptr "));
        assert!(!ir.contains("inttoptr"));
        assert!(ir.contains("call fastcc i8 @nova_fn_"));
        assert!(ir.contains("call void @host_observe(i32"));
        assert!(!ir.contains("define void @nova_stage_a_entry"));
    }
}

#[test]
fn foreign_calls_use_c_extensions_on_declarations_and_calls() {
    let program = unit(
        r#"foreign c Api {
        library "sample"
        @symbol("signed_byte") func first(n:int8)->int8
        @symbol("signed_byte") func alias(n:int8)->int8
        func wide(n:uint16)->uint16
        func done()
        func unused()
    }
    func main(){
        unsafe {
            let n = Api::first(-128)
            let m = Api::alias(n)
            let k = Api::wide(65535)
            Api::done()
        }
    }"#,
    );
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&program, target, true).unwrap().text;
        let (signed, unsigned) = if target == TargetSpec::LinuxX64Gnu {
            (
                "signext i8 @signed_byte(i8 signext",
                "zeroext i16 @wide(i16 zeroext",
            )
        } else {
            ("i8 @signed_byte(i8", "i16 @wide(i16")
        };
        assert_eq!(ir.matches(&format!("declare {signed})")).count(), 1);
        assert_eq!(ir.matches(&format!("call {signed} ")).count(), 2);
        assert!(ir.contains(&format!("declare {unsigned})")));
        assert!(ir.contains(&format!("call {unsigned} 65535)")));
        assert!(ir.contains("declare void @done()"));
        assert!(ir.contains("call void @done()"));
        assert!(!ir.contains("@unused("));
    }
}

#[test]
fn native_string_array_registers_its_element_ownership_operations() {
    let unit = unit("func main(){let a=[\"hello\"]}");
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap().text;
        assert!(ir.contains("call ptr @nova_array_new_owned("));
        assert!(ir.contains("ptr @nova_string_element_retain, ptr @nova_string_element_release"));
    }
}

#[test]
fn array_native_ir_checks_bounds_before_loading_and_tracks_local_references() {
    let program = unit(include_str!("../../../examples/arrays.nova"));
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&program, target, true).unwrap().text;
        assert!(ir.contains("%Array = type { ptr, i64, i64 }"));
        assert!(ir.contains("call ptr @nova_array_new(i64 2, i64 ptrtoint"));
        assert!(ir.contains("call void @nova_array_retain("));
        assert!(ir.contains("call void @nova_array_release("));
        assert!(ir.contains("ret %Array"));
        let check = ir.find("icmp uge i64").unwrap();
        let tail = &ir[check..];
        let trap = tail.find("call void @nova_panic(i32 5").unwrap();
        let data = tail.find("call ptr @nova_array_data(").unwrap();
        assert!(trap < data);
    }
}

#[test]
fn nested_array_literal_transfers_the_element_without_retaining_it() {
    let program = unit("func wrap(take row:Array<int>)->Array<Array<int>>{return [row]}");
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&program, target, false).unwrap().text;
        assert!(ir.contains("call ptr @nova_array_new_nested"));
        assert!(!ir.contains("call void @nova_array_retain("));
    }
}
#[test]
fn integer_range_patterns_emit_signed_and_unsigned_inclusive_comparisons() {
    let signed = unit(include_str!(
        "../../../examples/integer_range_patterns.nova"
    ));
    let unsigned = unit("func f(n:uint64){match n{0 through 18446744073709551615=>{}}}");
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let signed = emit_ir(&signed, target, true).unwrap().text;
        assert!(signed.contains("icmp sge i8") && signed.contains("icmp sle i8"));
        let unsigned = emit_ir(&unsigned, target, false).unwrap().text;
        assert!(unsigned.contains("icmp uge i64") && unsigned.contains("icmp ule i64"));
    }
}

#[test]
fn grouped_patterns_emit_for_const_binding_and_guarded_match() {
    let unit = unit(include_str!("../../../examples/grouped_patterns.nova"));
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert!(ir.text.contains("define void @nova_stage_a_entry()"));
        assert!(ir.text.contains("icmp eq i32"));
    }
}

#[test]
fn unit_rest_pattern_emits_the_same_instructions_as_unit_pattern() {
    let source = include_str!("../../../examples/unit_rest_patterns.nova");
    let explicit = source.replace("(..,)", "()   ").replace("(..)", "()  ");
    let rest = unit(source);
    let explicit = unit(&explicit);
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let rest_ir = emit_ir(&rest, target, true).unwrap();
        let explicit_ir = emit_ir(&explicit, target, true).unwrap();
        // The entry calls main, and main calls the initializer.
        assert_eq!(
            rest_ir.text.matches("call fastcc void @nova_fn_").count(),
            2
        );
        assert_eq!(
            ir_without_comments(&rest_ir.text),
            ir_without_comments(&explicit_ir.text)
        );
    }
}

#[test]
fn nullary_variant_patterns_emit_for_flat_and_nested_matches() {
    let source = include_str!("../../../examples/nullary_variant_patterns.nova");
    // Preserve downstream byte offsets used in emitted runtime diagnostics.
    let bare = source
        .replace("Event::Idle() =>", "Event::Idle   =>")
        .replace("Option::None(..),true", "Option::None    ,true")
        .replace("Marker::Ready() =", "Marker::Ready   =")
        .replace("Marker::Ready(..) =", "Marker::Ready     =");
    let parenthesized = unit(source);
    let bare = unit(&bare);
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let with_parens = emit_ir(&parenthesized, target, true).unwrap();
        let without_parens = emit_ir(&bare, target, true).unwrap();
        assert_eq!(
            ir_without_comments(&with_parens.text),
            ir_without_comments(&without_parens.text)
        );
    }
}

fn module_corpus() -> CodegenUnit {
    let mut sources = SourceDatabase::default();
    let mut inputs = vec![];
    for (path,source) in [
        ("main", "use math::sum as plus;use math::main as helper;func twice(n:int)->int{return n+n};func main(){let v=plus(20,2);print(\"{v} {helper(1)}\")}"),
        ("math", "use main::twice;private const C=1;public func sum(a:int,b:int)->int{return twice(a)+b};func main(n:int)->int{return n+C}"),
    ] {
        let file=sources.add(format!("{path}.nova"),source.into()).unwrap();let lexed=nova_lexer::lex(&sources,file).unwrap();let parsed=nova_parser::parse(&sources,file,&nova_lexer::normalize_ends(&lexed.tokens)).unwrap();assert!(!lexed.has_errors()&&!parsed.has_errors());inputs.push((path.into(),nova_hir::lower(&sources,&parsed.arena,parsed.root).unwrap()));
    }
    let hir = nova_hir::Module::bundle(inputs).unwrap();
    let resolved = nova_resolve::resolve(&hir);
    let checked = nova_typecheck::check(&hir, &resolved).unwrap();
    assert!(!checked.has_errors(), "{:?}", checked.diagnostics);
    CodegenUnit::new(nova_mir::lower(&hir, &resolved, &checked, false).unwrap()).unwrap()
}

#[test]
fn p11_module_callees_have_distinct_private_symbols_and_entry_file_identity() {
    let unit = module_corpus();
    let entry = unit.executable_entry().unwrap();
    assert_eq!(
        unit.mir()
            .bodies
            .iter()
            .find(|b| b.callee == entry)
            .unwrap()
            .source
            .span
            .file()
            .as_u32(),
        0
    );
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert_eq!(ir.text.matches("define internal fastcc ").count(), 4);
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p11_real_llvm_bundle_coff_elf_o0_o2() {
    let unit = module_corpus();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p11-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86");
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF");
            }
        }
    }
}
fn unit(source: &str) -> CodegenUnit {
    let mut sources = SourceDatabase::default();
    let file = sources.add("test.nova", source.into()).unwrap();
    let lexed = nova_lexer::lex(&sources, file).unwrap();
    let parsed =
        nova_parser::parse(&sources, file, &nova_lexer::normalize_ends(&lexed.tokens)).unwrap();
    assert!(!lexed.has_errors() && !parsed.has_errors());
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = nova_resolve::resolve(&hir);
    let checked = nova_typecheck::check(&hir, &resolved).unwrap();
    assert!(!checked.has_errors(), "{:?}", checked.diagnostics);
    CodegenUnit::new(nova_mir::lower(&hir, &resolved, &checked, false).unwrap()).unwrap()
}

fn integer_corpus() -> String {
    let mut source = include_str!("../../../examples/integers.nova").to_owned();
    for (i, ty) in [
        "int8", "uint8", "int16", "uint16", "int32", "uint32", "int64", "uint64",
    ]
    .iter()
    .enumerate()
    {
        source.push_str(&format!(
            "func safe_div{i}(a:{ty},b:{ty})->Option<{ty}>{{return a.checkedDiv(b)}}"
        ));
        source.push_str(&format!("func sign_{i}(a:{ty})->{ty}{{return a.sign()}}"));
        source.push_str(&format!(
            "func bounds_{i}(x:{ty},a:{ty},b:{ty})->{ty}{{return x.min(a).max(b).clamp(a,b)}}"
        ));
        source.push_str(&format!("func parse_radix_{i}(text:string,base:uint64)->Result<{ty},ParseError>{{return {ty}::parseRadix(text,base)}} func format_radix_{i}(x:{ty},base:uint64)->Option<string>{{return x.toRadix(base)}}"));
        let unsigned = ty.trim_start_matches('u');
        source.push_str(&format!(
            "func abs_{i}(a:{ty})->u{unsigned}{{return a.abs()}}"
        ));
        for method in ["countOnes", "countZeros", "leadingZeros", "trailingZeros"] {
            source.push_str(&format!(
                "func {method}_{i}(a:{ty})->uint64{{return a.{method}()}}"
            ));
        }
        source.push_str(&format!("func bits{i}(a:{ty},n:uint64)->{ty}{{return a.rotateLeft(n).swapBytes().rotateRight(n)}}"));
        for op in ["Add", "Sub", "Mul"] {
            source.push_str(&format!(
                "func sat{op}{i}(a:{ty},b:{ty})->{ty}{{return a.saturating{op}(b)}}"
            ));
        }
        source.push_str(&format!("func calc{i}(a:{ty},b:{ty})->{ty}{{return a/b+a%b+a*b-a+b}} func compare{i}(a:{ty},b:{ty})->bool{{return a<b}}"));
    }
    source
}

fn char_corpus() -> String {
    let mut source = include_str!("../../../examples/characters.nova").to_owned();
    for (i, op) in ["==", "!=", "<", "<=", ">", ">="].iter().enumerate() {
        source.push_str(&format!(
            "func compare{i}(a:char,b:char)->bool{{return a{op}b}}"
        ));
    }
    source
}

fn float_corpus() -> String {
    let mut source = include_str!("../../../examples/floats.nova").to_owned();
    for ty in ["float", "double"] {
        source.push_str(&format!(
            "func parse_{ty}(s:string)->Result<{ty},ParseError>{{return {ty}::parse(s)}}"
        ));
        source.push_str(&format!(
            "func bounds_{ty}(x:{ty},a:{ty},b:{ty})->{ty}{{return x.min(a).max(b).clamp(a,b)}}"
        ));
        for (i, op) in ["+", "-", "*", "/", "==", "!=", "<", "<=", ">", ">="]
            .iter()
            .enumerate()
        {
            let result = if i < 4 { ty } else { "bool" };
            source.push_str(&format!(
                "func {ty}_{i}(a:{ty},b:{ty})->{result}{{return a{op}b}}"
            ));
        }
        for method in [
            "floor", "ceil", "round", "trunc", "fract", "sign", "isFinite",
        ] {
            let result = if method == "isFinite" { "bool" } else { ty };
            source.push_str(&format!(
                "func {method}_{ty}(a:{ty})->{result}{{return a.{method}()}}"
            ));
        }
        source.push_str(&format!("func negate_{ty}(a:{ty})->{ty}{{return -a}}"));
    }
    source.push_str("func signed(a:int16)->float{return a}func unsigned(a:uint32)->double{return a}func widen(a:float)->double{return a}");
    source
}

#[test]
fn p09_ir_exact_bits_predicates_scalar_abi_and_no_fast_math() {
    let corpus = unit(&float_corpus());
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&corpus, target, true).unwrap();
        assert_eq!(ir, emit_ir(&corpus, target, true).unwrap());
        for llvm in ["float", "double"] {
            let bits = if llvm == "float" { 32 } else { 64 };
            for name in ["floor", "ceil", "round", "trunc"] {
                assert!(ir
                    .text
                    .contains(&format!("call {llvm} @llvm.{name}.f{bits}(")));
            }
            for op in ["fadd", "fsub", "fmul", "fdiv", "fneg"] {
                assert!(ir.text.contains(&format!("{op} {llvm}")));
            }
            for predicate in ["oeq", "une", "olt", "ole", "ogt", "oge", "uno"] {
                assert!(ir.text.contains(&format!("fcmp {predicate} {llvm}")));
            }
            assert!(ir.text.contains(&format!("define internal fastcc {llvm}")));
        }
        for op in [
            "fpext float",
            "sitofp i16",
            "uitofp i32",
            "bitcast (i32 2147483648 to float)",
            "bitcast (i64 9221120237041090560 to double)",
        ] {
            assert!(ir.text.contains(op), "{op}");
        }
        for flag in [
            " fast ",
            " nnan ",
            " ninf ",
            " nsz ",
            " arcp ",
            " contract ",
            " reassoc ",
            " afn ",
            "llvm.fma",
            "fptrunc",
            "fptosi",
            "fptoui",
            "frem",
        ] {
            assert!(!ir.text.contains(flag), "{flag}");
        }
        assert_eq!(ir.sources, corpus.mir().sources);
        let global_only = unit("const A=0.1;const B:double=-0.0;func main(){print(\"{A} {B}\")}");
        let ir = emit_ir(&global_only, target, true).unwrap();
        assert!(ir
            .text
            .contains("declare void @nova_format_f32(ptr, i32, i32, i32, i32)"));
        assert!(ir
            .text
            .contains("declare void @nova_format_f64(ptr, i64, i32, i32, i32)"));
        assert!(ir.text.contains("bitcast (i32 1036831949 to float)"));
    }
}

#[test]
#[ignore = "requires real LLVM 21.1.8"]
fn p09_real_llvm_verifies_float_coff_elf_o0_o2() {
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let corpus = unit(&float_corpus());
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-float-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for (target, ext) in [
        (TargetSpec::WindowsX64Msvc, "obj"),
        (TargetSpec::LinuxX64Gnu, "o"),
    ] {
        for (optimization, name) in [
            (OptimizationLevel::None, "o0"),
            (OptimizationLevel::Default, "o2"),
        ] {
            let output = root.join(format!("{name}.{ext}"));
            backend
                .codegen_unit(
                    &corpus,
                    &target,
                    &CodegenOptions {
                        object_path: output.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(output).unwrap();
            assert!(bytes.len() > 100);
            if ext == "o" {
                assert_eq!(&bytes[..4], b"\x7fELF");
            } else {
                assert_eq!(&bytes[..2], b"\x64\x86");
            }
        }
    }
}

#[test]
fn p08_ir_uses_scalar_abi_unsigned_comparisons_and_char_formatter() {
    let corpus = unit(&char_corpus());
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&corpus, target, true).unwrap();
        assert_eq!(ir, emit_ir(&corpus, target, true).unwrap());
        assert!(ir
            .text
            .contains("define internal fastcc i32 @nova_fn_1(i32 %arg0)"));
        for predicate in ["eq", "ne", "ult", "ule", "ugt", "uge"] {
            assert!(ir.text.contains(&format!("icmp {predicate} i32")));
        }
        assert!(ir.text.contains("call void @nova_format_char"));
        assert!(ir.text.contains("i32 128578"));
        assert!(!ir.text.contains(" = sext ") && !ir.text.contains(" = sdiv "));
        assert_eq!(ir.sources, corpus.mir().sources);
        let global_only = unit("const C='🙂';func main(){print(\"{C}\")}");
        let ir = emit_ir(&global_only, target, true).unwrap();
        assert!(ir
            .text
            .contains("declare void @nova_format_char(ptr, i32, i32, i32, i32)"));
    }
}

#[test]
#[ignore = "requires real LLVM 21.1.8"]
fn p08_real_llvm_verifies_char_for_coff_elf_o0_o2() {
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let corpus = unit(&char_corpus());
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-char-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for (target, extension) in [
        (TargetSpec::WindowsX64Msvc, "obj"),
        (TargetSpec::LinuxX64Gnu, "o"),
    ] {
        for (optimization, name) in [
            (OptimizationLevel::None, "o0"),
            (OptimizationLevel::Default, "o2"),
        ] {
            let output = root.join(format!("{name}.{extension}"));
            backend
                .codegen_unit(
                    &corpus,
                    &target,
                    &CodegenOptions {
                        object_path: output.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(output).unwrap();
            assert!(bytes.len() > 100);
            if extension == "o" {
                assert_eq!(&bytes[..4], b"\x7fELF");
            } else {
                assert_eq!(&bytes[..2], &[0x64, 0x86]);
            }
        }
    }
}

#[test]
fn p07_ir_selects_width_sign_extension_guards_and_formatters() {
    let corpus = unit(&integer_corpus());
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&corpus, target, true).unwrap();
        assert_eq!(ir, emit_ir(&corpus, target, true).unwrap());
        for width in [8, 16, 32, 64] {
            for sign in ["s", "u"] {
                for op in ["add", "sub", "mul"] {
                    assert!(ir.text.contains(&format!(
                        "call {{ i{width}, i1 }} @llvm.{sign}{op}.with.overflow.i{width}"
                    )));
                }
                for op in ["div", "rem"] {
                    assert!(ir.text.contains(&format!(" = {sign}{op} i{width}")));
                }
                assert!(ir.text.contains(&format!("icmp {sign}lt i{width}")));
            }
            assert!(ir.text.contains(&format!("icmp eq i{width}")));
        }
        assert!(ir.text.contains("sext i8") && ir.text.contains("zext i8"));
        assert!(
            ir.text.contains("call void @nova_format_i64")
                && ir.text.contains("call void @nova_format_u64")
        );
        assert!(ir.text.contains("icmp eq i64") && ir.text.contains("-9223372036854775808"));
        assert!(!ir.text.contains("nsw") && !ir.text.contains("nuw"));
    }
    let unit = unit("const X:uint64=18446744073709551615;func main(){print(\"{X}\")}");
    assert!(emit_ir(&unit, TargetSpec::WindowsX64Msvc, true)
        .unwrap()
        .text
        .contains("declare void @nova_format_u64"));
}

#[test]
#[ignore = "requires real LLVM 21.1.8"]
fn p07_real_llvm_verifies_all_integer_widths_for_coff_elf_o0_o2() {
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let unit = unit(&integer_corpus());
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-integer-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for (target, extension) in [
        (TargetSpec::WindowsX64Msvc, "obj"),
        (TargetSpec::LinuxX64Gnu, "o"),
    ] {
        for (optimization, name) in [
            (OptimizationLevel::None, "o0"),
            (OptimizationLevel::Default, "o2"),
        ] {
            let output = root.join(format!("{name}.{extension}"));
            let options = CodegenOptions {
                object_path: output.clone(),
                optimization,
                executable: true,
            };
            backend.codegen_unit(&unit, &target, &options).unwrap();
            let bytes = std::fs::read(output).unwrap();
            assert!(bytes.len() > 100);
            if extension == "o" {
                assert_eq!(&bytes[..4], b"\x7fELF");
            } else {
                assert_eq!(&bytes[..2], &[0x64, 0x86]);
            }
        }
    }
}
#[test]
fn deterministic_ir_has_private_calls_and_source_origins() {
    let unit = unit("func f(x:int)->int{return x+1} func main(){print(\"한글 {f(2)}\")}");
    let ir = emit_ir(&unit, TargetSpec::WindowsX64Msvc, true).unwrap();
    assert_eq!(
        ir,
        emit_ir(&unit, TargetSpec::WindowsX64Msvc, true).unwrap()
    );
    assert!(ir
        .text
        .contains("define internal fastcc i32 @nova_fn_1(i32 %arg0)"));
    assert!(ir.text.contains("@nova_stage_a_entry"));
    assert!(ir.text.contains("hir "));
    assert_eq!(ir.sources, unit.mir().sources);
}

#[test]
fn global_constant_reads_emit_no_runtime_initialization_or_arithmetic() {
    let unit = unit("const A=B*2+1;func f()->int{return A} const B=3;const SAFE=false&&(1/0==0)");
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, false).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, false).unwrap());
        assert!(ir.text.contains("ret i32 7"));
        assert!(!ir.text.contains("call void @nova_panic"));
        assert!(!ir.text.contains("call { i32, i1 } @llvm"));
        assert!(!ir.text.contains(" = sdiv "));
        assert!(!ir.text.contains(" global ") && !ir.text.contains("@llvm.global_ctors"));
        assert_eq!(ir.sources, unit.mir().sources);
    }
}
#[test]
fn arithmetic_guards_precede_division_and_checked_intrinsics() {
    let unit =
        unit("func main(){let a=2147483647+1;let m=-2147483648;let b=m/-1;let c=m%-1;let n=-m}");
    let ir = emit_ir(&unit, TargetSpec::WindowsX64Msvc, true).unwrap();
    assert!(ir.text.contains("@llvm.sadd.with.overflow.i32"));
    assert!(ir.text.contains("@llvm.ssub.with.overflow.i32"));
    let div = ir.text.find(" = sdiv ").unwrap();
    let rem = ir.text.find(" = srem ").unwrap();
    assert!(ir.text[..div].contains("icmp eq i32 -1, 0"));
    assert!(ir.text[..rem].contains("call void @nova_panic(i32 1"));
    assert!(!ir.text.contains("nsw"));
    assert!(!ir.text.contains("add i32 2147483647, 1"));
}
#[test]
fn string_bytes_are_escaped_and_never_form_llvm_syntax() {
    let ir = emit_ir(
        &unit("func main(){print(\"\" );print(\"A\\0B\\\"한글\")}"),
        TargetSpec::WindowsX64Msvc,
        true,
    )
    .unwrap();
    assert!(ir.text.contains("[0 x i8] c\"\""));
    assert!(ir.text.contains("\\41\\00\\42\\22\\ED\\95\\9C\\EA\\B8\\80"));
    assert!(ir.text.contains("call void @nova_print(ptr"));
}
#[test]
fn executable_entry_is_checked_but_fragments_are_allowed() {
    for source in [
        "",
        "func f(){}",
        "func main(x:int){}",
        "func main()->int{return 0}",
    ] {
        let unit = unit(source);
        assert!(matches!(
            emit_ir(&unit, TargetSpec::WindowsX64Msvc, true),
            Err(CodegenError::InvalidEntry { .. })
        ));
        assert!(emit_ir(&unit, TargetSpec::WindowsX64Msvc, false).is_ok());
    }
    assert!(emit_ir(
        &unit("func main()->void{}"),
        TargetSpec::WindowsX64Msvc,
        true
    )
    .is_ok());
}
#[test]
fn unsupported_targets_and_missing_tools_are_explicit_errors() {
    let unit = unit("func main(){}");
    assert!(matches!(
        emit_ir(&unit, TargetSpec::LinuxArm64, true),
        Err(CodegenError::UnsupportedTarget(_))
    ));
    let options = CodegenOptions {
        object_path: "must-not-exist.obj".into(),
        optimization: OptimizationLevel::None,
        executable: true,
    };
    let backend = LlvmBackend {
        clang: ClangTool::new("a-nonexistent-nova-clang-executable"),
    };
    assert!(matches!(
        backend.codegen_unit(&unit, &TargetSpec::WindowsX64Msvc, &options),
        Err(CodegenError::MissingTool(_))
    ));
    assert!(!options.object_path.exists());
}
#[test]
fn clang_banner_parsing_rejects_unrelated_and_malformed_versions() {
    for text in [
        "clang version 21.1.8\nTarget: x86_64-pc-windows-msvc",
        "Ubuntu clang version 21.1.8",
        "Apple clang version 21.1.8 (build)",
    ] {
        let version = parse_version(text).unwrap();
        assert_eq!((version.major, version.minor, version.patch), (21, 1, 8));
    }
    for text in [
        "rustc 21.1.8",
        "clang version broken",
        "clang version 21.1",
        "clang version 21.1.8.2",
        "",
    ] {
        assert!(parse_version(text).is_none());
    }
}
#[test]
fn unit_boolean_parameters_and_return_lower_without_a_void_value() {
    let ir = emit_ir(
        &unit(
            "func u(x:()){} func b(x:bool)->bool{return !x} func main(){u(());let value=b(false)}",
        ),
        TargetSpec::WindowsX64Msvc,
        true,
    )
    .unwrap();
    assert!(ir.text.contains("fastcc void @nova_fn_1({} %arg0)"));
    assert!(ir.text.contains("fastcc i1 @nova_fn_2(i1 %arg0)"));
    assert!(!ir.text.contains("store void"));
}

#[test]
fn hello_ir_snapshot_is_stable() {
    let ir = emit_ir(
        &unit("func main(){print(\"Hello, Nova\")}"),
        TargetSpec::WindowsX64Msvc,
        true,
    )
    .unwrap();
    if std::env::var_os("NOVA_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots/hello.ll"),
            ir.text,
        )
        .unwrap();
    } else {
        assert_eq!(ir.text, include_str!("snapshots/hello.ll"));
    }
}

#[test]
fn const_ir_has_materialized_values_and_no_initializer_runtime_guards() {
    let source = "func f()->int{const x=1+2*3;const skipped=true||(1/0==0);return x}";
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit(source), target, false).unwrap();
        assert!(ir.text.contains("store i32 7"));
        assert!(!ir.text.contains("call void @nova_panic"));
        assert!(!ir.text.contains(" sdiv "));
        assert!(!ir.text.contains("call { i32, i1 } @llvm."));
        assert_eq!(ir, emit_ir(&unit(source), target, false).unwrap());
    }
}

#[test]
#[ignore = "requires real LLVM 21.1.8"]
fn real_llvm_verifies_both_x64_objects_and_preserves_existing_output() {
    let clang = ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG"));
    let backend = LlvmBackend { clang };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-object-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    let unit=unit("const VALUE=BASE*2+1;func u(x:()){} func b(x:bool)->bool{return !x} func main(){u(());print(\"한글 {b(false)} {-7%3} {VALUE}\")} const BASE=3");
    for (target, name) in [
        (TargetSpec::WindowsX64Msvc, "windows.obj"),
        (TargetSpec::LinuxX64Gnu, "linux.o"),
    ] {
        let output = root.join(name);
        if output.exists() {
            std::fs::remove_file(&output).unwrap();
        }
        let options = CodegenOptions {
            object_path: output.clone(),
            optimization: OptimizationLevel::Default,
            executable: true,
        };
        assert_eq!(
            backend
                .codegen_unit(&unit, &target, &options)
                .unwrap()
                .target,
            target
        );
        let before = std::fs::read(&output).unwrap();
        assert!(matches!(
            backend.codegen_unit(&unit, &target, &options),
            Err(CodegenError::ExistingOutput(_))
        ));
        assert_eq!(std::fs::read(output).unwrap(), before);
    }
}

#[test]
#[ignore = "requires real LLVM 21.1.8"]
fn real_llvm_rejects_invalid_ir() {
    let clang = ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG"));
    let result = clang.run_with_input(
        ["-x", "ir", "-c", "-emit-llvm", "-S", "-", "-o", "-"],
        b"define void @broken() { entry: ret i32 1 }",
    );
    assert!(matches!(result, Err(CodegenError::ToolFailure { .. })));
}

fn cast_corpus(exact: bool) -> String {
    let mut source = include_str!("../../../examples/casts.nova").to_owned();
    for (i, s) in [
        "int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64", "float", "double",
    ]
    .iter()
    .enumerate()
    {
        for (j, d) in [
            "int8", "int16", "int32", "int64", "uint8", "uint16", "uint32", "uint64", "float",
            "double",
        ]
        .iter()
        .enumerate()
        {
            source.push_str(&format!("func c{i}_{j}(v:{s})->{d}{{return v as {d}}}"));
            if exact {
                let name = [
                    "Int8", "Int16", "Int32", "Int64", "UInt8", "UInt16", "UInt32", "UInt64",
                    "Float32", "Float64",
                ][j];
                source.push_str(&format!(
                    "func exact{i}_{j}(v:{s})->Option<{d}>{{return Convert::to{name}(v)}}"
                ));
            }
        }
    }
    source
}
#[test]
fn p10_cast_ir_guards_fptoi_before_conversion_and_uses_direct_rounding() {
    let text = emit_ir(&unit(&cast_corpus(false)), TargetSpec::WindowsX64Msvc, true)
        .unwrap()
        .text;
    assert!(text.contains("sitofp i64") && text.contains("uitofp i64"));
    assert!(text.contains("fptrunc double") && text.contains("fpext float"));
    assert!(text.contains("call double @llvm.trunc.f64"));
    for op in ["fptosi", "fptoui"] {
        for (at, _) in text.match_indices(op) {
            let preceding = &text[..at];
            let start = preceding.rfind("define ").unwrap();
            let preceding = &preceding[start..];
            assert!(preceding.contains("fcmp oge") && preceding.contains("fcmp olt"));
            assert!(preceding.contains("call void @nova_panic(i32 4"));
            assert!(preceding.rfind("ok.").unwrap() > preceding.rfind("unreachable").unwrap());
        }
    }
    assert!(!text.contains(" fast ") && !text.contains(" nsw ") && !text.contains(" nuw "));
}
#[test]
#[ignore = "requires real LLVM 21.1.8"]
fn p10_real_llvm_verifies_all_cast_pairs_coff_elf_o0_o2() {
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let corpus = unit(&cast_corpus(true));
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-cast-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for (target, ext) in [
        (TargetSpec::WindowsX64Msvc, "obj"),
        (TargetSpec::LinuxX64Gnu, "o"),
    ] {
        for (optimization, name) in [
            (OptimizationLevel::None, "o0"),
            (OptimizationLevel::Default, "o2"),
        ] {
            let output = root.join(format!("{name}.{ext}"));
            backend
                .codegen_unit(
                    &corpus,
                    &target,
                    &CodegenOptions {
                        object_path: output.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(output).unwrap();
            assert!(bytes.len() > 100);
            if ext == "o" {
                assert_eq!(&bytes[..4], b"\x7fELF")
            } else {
                assert_eq!(&bytes[..2], b"\x64\x86")
            }
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p12_real_llvm_struct_coff_elf_o0_o2() {
    let corpus=include_str!("../../../examples/structs.nova").to_owned()+"struct Empty{} struct Z{let e:Empty;let u:();let flag:bool;let c:char;let d:double} func z(x:Z)->Z{return x} func zero()->Empty{return Empty()} func more(){let e=zero();let v=z(Z(e,(),true,'🙂',1.5));print(\"{v.flag} {v.c} {v.d}\")} ";
    let unit = unit(&corpus);
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap()),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p12-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p13_real_llvm_tuple_coff_elf_o0_o2() {
    let corpus=include_str!("../../../examples/tuples.nova").to_owned()+"struct Empty{} struct S{var t:((),Empty,bool,char,float,double,uint64)} func echo(v:(S,(int8,)))->(S,(int8,)){return v} func more(){var t=echo((S(((),Empty(),true,'🙂',0.5,-0.0,18446744073709551615)),(-128,)));t.0.t.5=1.5;print(\"{t.0.t.3} {t.0.t.5} {t.0.t.6} {t.1.0}\")} ";
    let unit = unit(&corpus);
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap()),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p13-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p14_real_llvm_enum_coff_elf_o0_o2() {
    let corpus=include_str!("../../../examples/enums.nova").to_owned()+"struct Empty{} enum Z{Nothing; Data(Empty,(),bool,char,float,double,uint64);}func echo(e:Z)->Z{return e}func more(){let e=echo(Z::Data(Empty(),(),true,'🙂',0.5,-0.0,18446744073709551615));match e{Z::Nothing=>{},Z::Data(_,_,b,c,f,d,u)=>{print(\"{b} {c} {f} {d} {u}\")}}}";
    let unit = unit(&corpus);
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap()),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p14-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p15_real_llvm_option_result_coff_elf_o0_o2() {
    let corpus=include_str!("../../../examples/option_result.nova").to_owned()+"func echo(v:Result<Option<(int8,char,bool,double,uint64)>,()>)->Result<Option<(int8,char,bool,double,uint64)>,()>{return v} func more(){let x=echo(Result::Success(Option::Some((1,'🙂',true,-0.0,18446744073709551615))));match x{Result::Success(v)=>{match v{Option::Some(t)=>{print(\"{t.0} {t.1} {t.2} {t.3} {t.4}\")},none=>{}}},Result::Error(_)=>{}}}";
    let unit = unit(&corpus);
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap()),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p15-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

fn p16_corpus() -> CodegenUnit {
    unit(
        r#"func leaf(r:Result<(int8,char,bool,double,uint64),()>)->Result<(int8,char,bool,double,uint64),()>{return r}
func peel(r:Result<(int8,char,bool,double,uint64),()>)->Result<int16,()>{let t=try leaf(r);print("{t.0} {t.1} {t.2} {t.3} {t.4}");return Result::Success(t.0)}
func ping(r:Result<(),bool>)->Result<(),bool>{try r;return Result::Success(())}
func nested(r:Result<Result<int8,bool>,bool>)->Result<int8,bool>{let n=try try r;return Result::Success(n)}
func main(){match peel(Result::Success((7,'🙂',true,-0.0,18446744073709551615))){Result::Success(n)=>{print("{n}")},Result::Error(_)=>{}}}"#,
    )
}
#[test]
fn p16_llvm_tag_dispatch_and_private_return_are_deterministic() {
    let unit = p16_corpus();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("try.invalid."));
        assert!(!ir.text.contains("invoke "));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p16_real_llvm_try_coff_elf_o0_o2() {
    let unit = p16_corpus();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap()),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p16-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

fn p17_corpus() -> CodegenUnit {
    unit(
        r#"struct S{let n:int8;}func get(ok:bool)->Result<S,bool>{if ok{return Result::Success(S(7))}else{return Result::Error(false)}}
func join(left:S,right:(char,double),marker:(),text:string)->int8{print("{text} {right.0} {right.1}");return left.n}
func relay(ok:bool)->Result<int8,bool>{let n=join(right:('🙂',-0.0),left:try get(ok:ok),text:"value",marker:());return Result::Success(n)}
func main(){match relay(ok:true){Result::Success(n)=>{print("{n}")},Result::Error(_)=>{}}}"#,
    )
}
#[test]
fn p17_llvm_named_calls_reuse_private_abi_and_are_deterministic() {
    let unit = p17_corpus();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("try.invalid."));
        assert!(!ir.text.contains("invoke "));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p17_real_llvm_named_calls_coff_elf_o0_o2() {
    let unit = p17_corpus();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap()),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p17-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

fn p18_corpus() -> CodegenUnit {
    unit(
        r#"struct S{let n:int8;}func leaf()->Result<S,bool>{return Result::Success(S(7))}
func join(left:S,right:(char,double)=('🙂',-0.0),marker:()=(),text:string="value")->int8{print("{text} {right.0} {right.1}");return left.n}
func relay()->Result<int8,bool>{let n=join(left:try leaf());return Result::Success(n)}
func main(){match relay(){Result::Success(n)=>{print("{n}")},Result::Error(_)=>{}}}"#,
    )
}
#[test]
fn p18_llvm_default_calls_reuse_private_abi_and_are_deterministic() {
    let unit = p18_corpus();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("try.invalid."));
        assert!(!ir.text.contains("invoke "));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p18_real_llvm_default_calls_coff_elf_o0_o2() {
    let unit = p18_corpus();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap()),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p18-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

fn p19_corpus() -> CodegenUnit {
    unit("func leaf(n:int=1)->Result<int,bool>{return Result::Success(n)}func f()->Result<int,bool>{var sum=0;for i in try leaf() until 3 {sum=sum+i;continue}for i in (255 as uint8) through (255 as uint8){continue}loop{break}return Result::Success(sum)}func main(){match f(){Result::Success(n)=>{print(\"{n}\")},Result::Error(_)=>{}}}")
}
#[test]
fn p19_range_loop_llvm_cfg_is_deterministic_and_signedness_is_explicit() {
    let u = p19_corpus();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&u, target, true).unwrap();
        assert_eq!(ir, emit_ir(&u, target, true).unwrap());
        assert!(
            ir.text.contains("icmp slt i32")
                && ir.text.contains("icmp ule i8")
                && ir.text.contains("icmp eq i8")
        );
        assert!(ir.text.contains("try.invalid."));
        assert!(!ir.text.contains("invoke "));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p19_real_llvm_range_loop_cfg_coff_elf_o0_o2() {
    let u = p19_corpus();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap_or_else(|| "clang".into())),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p19-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &u,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

fn p20_corpus() -> CodegenUnit {
    unit("func leaf()->Result<int?,bool>{return Result::Success(Option::Some(0))}func f(x:int?)->Result<bool,bool>{let b=x exists;let c=(try leaf()) exists;return Result::Success(b&&c)}func main(){let x:int?=none;match f(x){Result::Success(b)=>{print(\"{b}\")},Result::Error(_)=>{}}}")
}
#[test]
fn p20_exists_llvm_tag_cfg_determinism_and_no_payload_truthiness() {
    let unit = p20_corpus();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("switch i32"));
        assert!(ir.text.contains("store i1 true") && ir.text.contains("store i1 false"));
        assert!(!ir.text.contains("invoke "));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p20_real_llvm_exists_cfg_coff_elf_o0_o2() {
    let unit = p20_corpus();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").unwrap_or_else(|| "clang".into())),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p20-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

fn p21_corpus() -> CodegenUnit {
    unit("type Small=int8;type Text=string;type S=Pair;type T=(Small,bool);type R=Result<T,Small>;struct Pair{let n:Small}func leaf(n:Small=7)->R{return Result::Success((n,true))}func relay()->R{let t:T=try leaf();let s:S=Pair(t.0);print(\"{s.n}\");return Result::Success(t)}func main(){match relay(){Result::Success(t)=>{let x:Text=\"{t.0}/{t.1}\";print(x)},Result::Error(_)=>{}}}")
}
#[test]
fn p21_alias_llvm_canonical_private_abi_determinism() {
    let unit = p21_corpus();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("try.invalid."));
        assert!(ir.text.contains("i8"));
        assert!(!ir.text.contains("invoke "));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p21_real_llvm_alias_coff_elf_o0_o2() {
    let unit = p21_corpus();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p21-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert!(if target == TargetSpec::WindowsX64Msvc {
                bytes.starts_with(b"\x64\x86")
            } else {
                bytes.starts_with(b"\x7fELF")
            });
        }
    }
}

fn p22_method_unit() -> CodegenUnit {
    unit("struct P{let x:int;func main(self)->int{return self.x}func f(self,a:int=1)->int{return self.x+a}func text(self)->string{return \"{self.x}\"}}struct Q{func f(self)->int{return 7}}func main(){let p=P(2);let q=Q();print(\"{p.f(a:3)}/{q.f()}/{p.text()}\")}")
}
#[test]
fn p22_method_private_symbols_struct_receiver_and_root_entry() {
    let unit = p22_method_unit();
    assert!(unit.mir().callees[unit.executable_entry().unwrap().0]
        .parameters
        .is_empty());
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert_eq!(ir.text.matches("define internal fastcc ").count(), 5);
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p22_real_llvm_methods_coff_elf_o0_o2() {
    let unit = p22_method_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p22-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p23_constructor_unit() -> CodegenUnit {
    unit(
        r#"struct P{let x:int8;let y:int16;func sum(self)->int16{return self.x+self.y}}const C=P(y:300,x:7);func f(p:P=P(y:4,x:3))->P{return p}func mark(n:int8)->int8{return n}func main(){let p=P(y:mark(2),x:mark(1));let q=f();print("{p.sum()}/{q.x}/{C.y}")}"#,
    )
}
#[test]
fn p23_constructor_llvm_private_aggregate_abi_and_deterministic_mapping() {
    let unit = p23_constructor_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("insertvalue"));
        assert!(ir.text.contains("i16"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p23_real_llvm_constructors_coff_elf_o0_o2() {
    let unit = p23_constructor_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p23-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p24_pattern_unit() -> CodegenUnit {
    unit("func f(v:(Option<(int8,bool)>,Result<int8,bool>))->int8{match v{(Option::Some((n,true)),_)=>{return n},(Option::Some((_,false)),Result::Success(n))=>{return n},(none,Result::Success(n))=>{return n},(_,Result::Error(_))=>{return -1}}}func main(){print(\"{f((Option::Some((7,true)),Result::Error(false)))}\")}")
}
#[test]
fn p24_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p24_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("switch i32"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p24_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p24_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p24-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p25_pattern_unit() -> CodegenUnit {
    unit("func g(v:bool)->bool{return v}func f(x:(Option<int8>,bool))->int8{match x{(Option::Some(n),flag) if g(flag)=>{return n},_=>{return -1}}}func main(){print(\"{f((Option::Some(7),true))}\")}")
}
#[test]
fn p25_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p25_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("switch i32"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p25_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p25_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p25-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p26_pattern_unit() -> CodegenUnit {
    unit("enum E{One((int8,bool))}func main(){let E::One((n,flag))=E::One((7,true));print(\"{n}/{flag}\")}")
}
#[test]
fn p26_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p26_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("switch i32"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p26_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p26_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p26-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

// A Windows PID can be reused while preserved object artifacts still exist.
fn test_run_directory() -> &'static str {
    static RUN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    RUN.get_or_init(|| {
        format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("system clock")
                .as_nanos()
        )
    })
    .as_str()
}

fn p27_pattern_unit() -> CodegenUnit {
    unit("enum E{One((int8,bool))}func main(){var E::One((n,flag))=E::One((7,true));n=n+1;flag=!flag;print(\"{n}/{flag}\")}")
}
#[test]
fn p27_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p27_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("switch i32"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p27_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p27_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p27-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p28_pattern_unit() -> CodegenUnit {
    unit("enum E{One((int8,bool))}func main(){const E::One((n,flag))=E::One((7+1,true));print(\"{n}/{flag}\")}")
}
#[test]
fn p28_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p28_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(!ir.text.contains("switch i32"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p28_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p28_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p28-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p29_pattern_unit() -> CodegenUnit {
    unit("enum E{One((int8,bool))}const E::One((n,flag))=E::One((NEXT,true));const NEXT:int8=8;func main(){print(\"{n}/{flag}\")}")
}
#[test]
fn p29_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p29_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(!ir.text.contains("switch i32"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p29_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p29_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p29-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p30_pattern_unit() -> CodegenUnit {
    unit("struct P{var n:int8}func main(){var x=P(3);match x{p if p.n>0=>{x.n=9;print(\"{p.n}/{x.n}\")},_=>{}}match 3 as uint64{n=>{print(\"{n}\")}}}")
}
#[test]
fn p30_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p30_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(!ir.text.contains("switch i32"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p30_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p30_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p30-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p31_pattern_unit() -> CodegenUnit {
    unit("func choose(ch:char){match Option::Some(ch){Option::Some('🙂')=>{print(\"emoji\")},_=>{}}}func main(){choose('🙂')}")
}
#[test]
fn p31_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p31_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i32"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p31_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p31_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p31-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p32_pattern_unit() -> CodegenUnit {
    unit("func choose(n:int8,u:uint64){match Option::Some(n){Option::Some(-128)=>{print(\"min\")},_=>{}}match u{18446744073709551615=>{print(\"max\")},_=>{}}}func main(){choose(-128,18446744073709551615)}")
}
#[test]
fn p32_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p32_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("icmp eq i64"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p32_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p32_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p32-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p33_pattern_unit() -> CodegenUnit {
    unit("struct S{let n:int8;let b:bool}func f(s:Option<S>){match s{Option::Some(S(-128,true))=>{print(\"min\")},_=>{}}}func main(){f(Option::Some(S(-128,true)))}")
}
#[test]
fn p33_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p33_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("extractvalue"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p33_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p33_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p33-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p34_pattern_unit() -> CodegenUnit {
    unit("struct S{let n:int8;let b:bool}func f(s:Option<S>){match s{Option::Some(S(b:true,n:-128))=>{print(\"min\")},_=>{}}}func main(){f(Option::Some(S(-128,true)))}")
}
#[test]
fn p34_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p34_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("extractvalue"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p34_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p34_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p34-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p35_pattern_unit() -> CodegenUnit {
    unit("struct S{let a:bool;let n:int8;let b:bool}func f(s:Option<S>){match s{Option::Some(S(b:true,n:-128,..))=>{print(\"min\")},_=>{}}}func main(){f(Option::Some(S(false,-128,true)))}")
}
#[test]
fn p35_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p35_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("extractvalue"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p35_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p35_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p35-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p36_pattern_unit() -> CodegenUnit {
    unit("func f(s:Option<(int8,bool,char)>){match s{Option::Some((-128,true,..))=>{print(\"min\")},_=>{}}}func main(){f(Option::Some((-128,true,'가')))}")
}
#[test]
fn p36_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p36_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("extractvalue"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p36_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p36_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p36-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p37_pattern_unit() -> CodegenUnit {
    unit("enum E{V(int8,bool,char);End}func f(s:Option<E>){match s{Option::Some(E::V(-128,true,..),..)=>{print(\"min\")},_=>{}}}func main(){f(Option::Some(E::V(-128,true,'가')))}")
}
#[test]
fn p37_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p37_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("extractvalue"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p37_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p37_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p37-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p38_pattern_unit() -> CodegenUnit {
    unit("func f(s:Option<(int8,bool,char)>){match s{Option::Some((-128,..,'가'),..)=>{print(\"min\")},_=>{}}}func main(){f(Option::Some((-128,true,'가')))}")
}
#[test]
fn p38_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p38_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("extractvalue"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p38_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p38_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p38-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p39_pattern_unit() -> CodegenUnit {
    unit("enum E{V(int8,bool,char);End}func f(s:Option<E>){match s{Option::Some(..,E::V(-128,..,'가'))=>{print(\"min\")},_=>{}}}func main(){f(Option::Some(E::V(-128,true,'가')))}")
}
#[test]
fn p39_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p39_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("extractvalue"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p39_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p39_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p39-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p40_pattern_unit() -> CodegenUnit {
    unit("struct S{let n:int8;let b:bool;let c:char}func f(s:Option<S>){match s{Option::Some(S(-128,..,'가'))=>{print(\"min\")},_=>{}}}func main(){f(Option::Some(S(-128,true,'가')))}")
}
#[test]
fn p40_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p40_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("icmp eq i8"));
        assert!(ir.text.contains("extractvalue"));
        assert!(ir.text.contains("i8"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p40_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p40_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p40-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

fn p41_pattern_unit() -> CodegenUnit {
    unit("func f(x:double)->bool{match x{-0.0=>{return true},1.5=>{return false},_=>{return false}}}func main(){let flag=f(0.0)}")
}
#[test]
fn p41_recursive_patterns_ir_deterministic_private_tagged_abi() {
    let unit = p41_pattern_unit();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&unit, target, true).unwrap();
        assert_eq!(ir, emit_ir(&unit, target, true).unwrap());
        assert!(ir.text.contains("fcmp oeq double"));
        assert!(!ir.text.contains("fcmp fast"));
        assert!(!ir.text.contains("fcmp ueq"));
    }
}
#[test]
#[ignore = "requires LLVM 21.1.8 via NOVA_CLANG"]
fn p41_real_llvm_nested_patterns_coff_elf_o0_o2() {
    let unit = p41_pattern_unit();
    let backend = LlvmBackend {
        clang: ClangTool::new(std::env::var_os("NOVA_CLANG").expect("NOVA_CLANG")),
    };
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/llvm-p41-tests")
        .join(test_run_directory());
    std::fs::create_dir_all(&root).unwrap();
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        for optimization in [OptimizationLevel::None, OptimizationLevel::Default] {
            let object_path = root.join(format!("{}-{optimization:?}.obj", target.triple()));
            backend
                .codegen_unit(
                    &unit,
                    &target,
                    &CodegenOptions {
                        object_path: object_path.clone(),
                        optimization,
                        executable: true,
                    },
                )
                .unwrap();
            let bytes = std::fs::read(object_path).unwrap();
            assert!(bytes.len() > 100);
            if target == TargetSpec::WindowsX64Msvc {
                assert_eq!(&bytes[..2], b"\x64\x86")
            } else {
                assert_eq!(&bytes[..4], b"\x7fELF")
            }
        }
    }
}

#[test]
fn collection_endpoints_guard_empty_views_before_offsetting() {
    let corpus=unit("func main(){let a=[42];let empty=a.isEmpty();match a.last(){Option::Some(v)=>{let n=v[0]},none=>{}}}");
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let ir = emit_ir(&corpus, target, true).unwrap().text;
        let (_, tail) = ir.split_once("sub i64 ").unwrap();
        let (_, tail) = tail.split_once("icmp ult i64").unwrap();
        let (_, tail) = tail.split_once("select i1").unwrap();
        assert!(tail.contains("getelementptr i32"));
    }
}

#[test]
fn runtime_declarations_are_unique_ordered_and_local_to_each_module() {
    let edits =
        "func edit(s:string,n:uint64)->string{return s.replace(s,s).replaceFirst(s,s).repeat(n)}";
    let search = "func hits(s:string,p:string)->uint64{return s.count(p)}";
    let first = unit(&format!("{edits}\n{search}"));
    let second = unit(&format!("{search}\n{edits}"));
    let empty = unit("func main(){}");
    for target in [TargetSpec::WindowsX64Msvc, TargetSpec::LinuxX64Gnu] {
        let declarations = |module: &CodegenUnit| {
            let ir = emit_ir(module, target, false).unwrap();
            ir.text
                .lines()
                .filter(|l| l.starts_with("declare "))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let text = declarations(&first);
        assert_eq!(text, declarations(&second));
        let unused = declarations(&empty);
        for symbol in [
            "@nova_string_match(",
            "@nova_string_repeat(",
            "@nova_string_replace(",
        ] {
            assert_eq!(text.matches(symbol).count(), 1, "{symbol}");
            assert!(!unused.contains(symbol));
        }
        assert!(!text.contains("@nova_string_split("));
    }
}
