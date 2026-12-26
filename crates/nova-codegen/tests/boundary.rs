use nova_codegen::*;
use nova_source::SourceDatabase;

fn mir() -> nova_mir::Module {
    let mut sources = SourceDatabase::default();
    let file = sources.add("test.nova", "func f(){}".into()).unwrap();
    let lexed = nova_lexer::lex(&sources, file).unwrap();
    let parsed =
        nova_parser::parse(&sources, file, &nova_lexer::normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = nova_resolve::resolve(&hir);
    let checked = nova_typecheck::check(&hir, &resolved).unwrap();
    nova_mir::lower(&hir, &resolved, &checked, false).unwrap()
}
#[test]
fn unit_accepts_only_valid_mir_and_retains_immutable_provenance() {
    let input = mir();
    let unit = CodegenUnit::new(input.clone()).unwrap();
    assert_eq!(unit.mir(), &input);
    assert_eq!(unit, unit.clone());
    let mut bad = input;
    bad.bodies[0].blocks[0].terminator = None;
    assert!(matches!(
        CodegenUnit::new(bad),
        Err(CodegenError::InvalidMir(_))
    ));
}
#[test]
fn target_names_and_error_categories_are_backend_neutral() {
    assert_eq!(
        TargetSpec::WindowsX64Msvc.triple(),
        "x86_64-pc-windows-msvc"
    );
    assert_eq!(TargetSpec::LinuxX64Gnu.triple(), "x86_64-unknown-linux-gnu");
    assert_eq!(TargetSpec::LinuxArm64.triple(), "aarch64-unknown-linux-gnu");
    assert_eq!(TargetSpec::WindowsArm64.triple(), "aarch64-pc-windows-msvc");
    assert!(CodegenError::MissingTool("missing tool".into())
        .to_string()
        .contains("missing tool"));
}

#[test]
fn compiler_owned_analysis_matches_revalidated_tables_and_rejects_errors() {
    let analyze = |text: &str| {
        let mut sources = SourceDatabase::default();
        let file = sources.add("test.nova", text.into()).unwrap();
        let lexed = nova_lexer::lex_v02(&sources, file).unwrap();
        let parsed =
            nova_parser::parse_v02(&sources, file, &nova_lexer::normalize_ends(&lexed.tokens))
                .unwrap();
        assert!(!lexed.has_errors() && !parsed.has_errors());
        nova_typecheck::analyze(nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap())
            .unwrap()
    };
    let analysis = analyze(include_str!(
        "../../../tools/tests/fixtures/stage-d/generics.nova"
    ));
    assert!(matches!(
        nova_mir::lower_analysis(&analysis, true),
        Err(nova_mir::LoweringError::FrontendErrors)
    ));
    let unit = CodegenUnit::from_verified(nova_mir::lower_analysis(&analysis, false).unwrap());
    let mut parts = analysis.into_parts();
    let raw = nova_mir::lower(&parts.module, &parts.resolved, &parts.checked, false).unwrap();
    assert_eq!(unit, CodegenUnit::new(raw).unwrap());
    parts.checked.type_table.clear();
    assert!(matches!(
        nova_mir::lower(&parts.module, &parts.resolved, &parts.checked, false),
        Err(nova_mir::LoweringError::InvalidAnalysis)
    ));
    let invalid = analyze("func main(){let x:int=true}");
    assert!(matches!(
        nova_mir::lower_analysis(&invalid, false),
        Err(nova_mir::LoweringError::FrontendErrors)
    ));
}
