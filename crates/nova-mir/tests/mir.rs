use nova_hir::HirKind;
use nova_lexer::{lex, normalize_ends};
use nova_mir::*;
use nova_parser::parse;
use nova_resolve::resolve;
use nova_source::SourceDatabase;
use nova_syntax::Symbol;
use nova_typecheck::{check, ConstEvaluation};
use nova_types::Type;

fn compile(source: &str) -> Result<Module, LoweringError> {
    let mut sources = SourceDatabase::default();
    let file = sources.add("test.nova", source.into()).unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = resolve(&hir);
    let checked = check(&hir, &resolved).unwrap();
    let result = lower(
        &hir,
        &resolved,
        &checked,
        lexed.has_errors() || parsed.has_errors(),
    );
    if let Ok(module) = &result {
        for info in &module.sources {
            assert_eq!(info.span, hir.node(info.hir).unwrap().span);
            assert_eq!(info.origin, hir.node(info.hir).unwrap().origin);
            sources.slice(info.span).unwrap();
        }
        assert!(validate(module).is_empty());
    }
    result
}
fn pass(source: &str) -> Module {
    compile(source).unwrap()
}

#[test]
fn panic_risks_follow_owned_cleanup_but_skip_borrows_and_returns() {
    let module = pass(
        "
        struct Leaf { var n:int; drop { let x = self.n + 1 } }
        struct Parent { var leaf:Leaf }
        enum Wrapped { Nothing; Held(Leaf) }
        func branch(flag:bool)->Wrapped {
            let value = Wrapped::Held(Leaf(1))
            if flag { return value }
            return Wrapped::Nothing
        }
        func transfer()->Wrapped { return Wrapped::Held(Leaf(1)) }
        struct Safe { var n:int; drop { let x = self.n.wrappingAdd(1) } }
        func safe() { let value = Safe(2) }
        func read(value:Parent)->int { return value.leaf.n }
        func forward(take value:Parent)->Parent { return value }
        func release(take value:Parent) {}
        func local() { let value = Parent(Leaf(1)) }
        func caller() { local() }
    ",
    );
    let risks = module.panic_risks();
    for name in [
        "safe", "read", "forward", "release", "local", "caller", "branch", "transfer",
    ] {
        let id = module.callees.iter().position(|c| c.name == name).unwrap();
        let witness = risks.iter().find(|(callee, _)| callee.0 == id);
        assert_eq!(
            witness.is_some(),
            matches!(name, "release" | "local" | "caller" | "branch"),
            "{name}: {witness:?}"
        );
        if name == "local" {
            let body = module.bodies.iter().find(|b| b.callee.0 == id).unwrap();
            assert!(body
                .blocks
                .iter()
                .flat_map(|b| &b.statements)
                .any(|s| s.source == witness.unwrap().1
                    && matches!(s.kind, StatementKind::Assign(_, Rvalue::DropProduct(_)))));
        }
    }
}

#[test]
fn panic_risks_distinguish_heap_construction_and_mutating_search() {
    let source = "
        class Counter {var n:int}
        struct Value {var n:int}
        func make()->Counter{return Counter(1)}
        func wrap()->Counter{return make()}
        func plain()->Value{return Value(1)}
        func erase(change a:Array<int>)->bool{return a.remove(1)}
        func search(a:Array<int>)->bool{return a.contains(1)}
        func forward(change a:Array<int>)->bool{return erase(change a)}
        func reset(change n:int){n=0}
        func field(change v:Value){reset(change v.n)}
        func indexed(change a:Array<int>){reset(change a[0])}
    ";
    let module = pass(source);
    let mut risks = module
        .panic_risks()
        .into_iter()
        .map(|(id, witness)| {
            let span = witness.span;
            (
                module.callees[id.0].name.as_str(),
                &source[span.start()..span.end()],
            )
        })
        .collect::<Vec<_>>();
    risks.sort();
    assert_eq!(
        risks,
        [
            ("erase", "a.remove(1)"),
            ("forward", "erase(change a)"),
            ("indexed", "change a[0]"),
            ("make", "Counter(1)"),
            ("wrap", "make()")
        ]
    );
}

#[test]
fn panic_risks_propagate_through_cycles_and_preserve_call_site() {
    let module = pass(
        "
        func safe(x:int)->int { return other(x) }
        func other(x:int)->int { return safe(x) }
        func wrap(x:int)->int { return x.wrappingAdd(1) }
        pure func risky(x:int)->int { return back(x) + x }
        func back(x:int)->int { return risky(x) }
        func outer(x:int)->int { return back(x) }
        func index(a:Array<int>, i:int)->int { return a[i] }
        func callback(f:func()->int)->int { return f() }
    ",
    );
    let risks = module.panic_risks();
    let mut names = risks
        .iter()
        .map(|(id, _)| module.callees[id.0].name.as_str())
        .collect::<Vec<_>>();
    names.sort_unstable();
    assert_eq!(names, ["back", "callback", "index", "outer", "risky"]);
    for (id, source) in risks {
        if module.callees[id.0].name == "index" {
            let body = module.bodies.iter().find(|body| body.callee == id).unwrap();
            assert!(body
                .blocks
                .iter()
                .flat_map(|b| &b.statements)
                .any(|s| s.source == source
                    && matches!(s.kind, StatementKind::Assign(_, Rvalue::CheckedIndex(..)))));
        }
        if matches!(
            module.callees[id.0].name.as_str(),
            "back" | "outer" | "callback"
        ) {
            let body = module.bodies.iter().find(|body| body.callee == id).unwrap();
            let term = body.blocks[body.entry.0].terminator.as_ref().unwrap();
            assert!(matches!(term.kind, TerminatorKind::Call { .. }));
            assert_eq!(source, term.source);
        }
    }
}

#[test]
fn mir_text_and_graph_match_serial_and_parallel_compilation() {
    let source = include_str!("../../../tools/tests/fixtures/stage-c/drop-order.nova");
    let serial = pass(source);
    let expected = (serial.dump(), serial.dump_dot());
    std::thread::scope(|scope| {
        let workers = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let module = pass(source);
                    (module.dump(), module.dump_dot())
                })
            })
            .collect::<Vec<_>>();
        for worker in workers {
            assert_eq!(worker.join().unwrap(), expected);
        }
    });
}

fn body_named<'a>(module: &'a Module, name: &str) -> &'a Body {
    module
        .bodies
        .iter()
        .find(|body| module.callees[body.callee.0].name == name)
        .unwrap()
}

#[test]
fn worker_mir_cannot_retarget_another_unit_function() {
    let text = "func wrong(){} func main(){let job=lambda()=>{};let h=Thread::spawn(take job)}";
    let mut sources = SourceDatabase::default();
    let file = sources.add("worker.nova", text.into()).unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let analysis = nova_typecheck::specialize(hir).unwrap();
    let mut mir = lower(
        &analysis.module,
        &analysis.resolved,
        &analysis.checked,
        false,
    )
    .unwrap();
    assert!(validate(&mir).is_empty());
    let wrong = body_named(&mir, "wrong").callee;
    let entry = mir
        .bodies
        .iter_mut()
        .flat_map(|body| &mut body.blocks)
        .flat_map(|block| &mut block.statements)
        .find_map(|statement| match &mut statement.kind {
            StatementKind::Assign(_, Rvalue::ThreadSpawn(entry, _, _)) => Some(entry),
            _ => None,
        })
        .unwrap();
    *entry = wrong;
    assert!(validate(&mir)
        .iter()
        .any(|error| error.violation == Violation::InvalidCallee));
}

#[test]
fn dropping_a_guard_while_its_view_is_live_is_a_borrow_conflict() {
    let mut module = pass(
        "func f(take guard:Guard<int>)->int{let region=guard.asReadOnlySpan();return region[0]}",
    );
    let statements = &mut module.bodies[0].blocks[0].statements;
    let (borrow, owner) = statements
        .iter()
        .enumerate()
        .find_map(|(index, statement)| match statement.kind {
            StatementKind::Assign(_, Rvalue::BorrowGuard(owner, _, false)) => Some((index, owner)),
            _ => None,
        })
        .unwrap();
    let cleanup = statements
        .iter()
        .position(|statement| {
            matches!(
                statement.kind,
                StatementKind::Assign(_, Rvalue::DropEnum(source)) if source == owner
            )
        })
        .unwrap();
    assert!(cleanup > borrow);
    let drop = statements.remove(cleanup);
    statements.insert(borrow + 1, drop);
    assert!(validate(&module)
        .iter()
        .any(|error| error.violation == Violation::BorrowConflict));
}

#[test]
fn integer_intrinsics_require_matching_operands_and_an_arithmetic_operation() {
    for (source, invalid) in [
        (
            "func f(x:int8)->Option<int8>{return x.checkedDiv(1)}",
            Symbol::Percent,
        ),
        (
            "func f(x:int8)->int8{return x.wrappingMul(2)}",
            Symbol::Slash,
        ),
        (
            "func f(x:int8)->int8{return x.saturatingSub(2)}",
            Symbol::Slash,
        ),
    ] {
        for invalid_op in [true, false] {
            let mut module = pass(source);
            let (op, rhs) = module.bodies[0]
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find_map(|s| match &mut s.kind {
                    StatementKind::Assign(
                        _,
                        Rvalue::IntegerChecked(op, _, rhs, _)
                        | Rvalue::IntegerSaturating(op, _, rhs)
                        | Rvalue::IntegerWrapping(op, _, rhs),
                    ) => Some((op, rhs)),
                    _ => None,
                })
                .unwrap();
            if invalid_op {
                *op = invalid;
            } else {
                *rhs = Operand::Constant(Constant::Int32(1));
            }
            assert!(validate(&module)
                .iter()
                .any(|e| e.violation == Violation::InvalidType));
        }
    }
}

#[test]
fn borrowed_string_mir_requires_a_string_owner_and_byte_element_type() {
    for wrong_owner in [false, true] {
        let mut module = pass("func first(s:string)->uint8{let bytes=s.bytes();return bytes[0]}");
        let (owner, element) = module.bodies[0]
            .blocks
            .iter_mut()
            .flat_map(|b| &mut b.statements)
            .find_map(|stmt| match &mut stmt.kind {
                StatementKind::Assign(_, Rvalue::BorrowString(owner, element)) => {
                    Some((owner, element))
                }
                _ => None,
            })
            .unwrap();
        if wrong_owner {
            *owner = Place(LocalId(usize::MAX));
        } else {
            *element = nova_types::TypeInterner::default().intern(Type::Unit);
        }
        assert!(validate(&module)
            .iter()
            .any(|error| error.violation == Violation::InvalidType));
    }
}

#[test]
fn optional_view_checks_receiver_index_and_payload() {
    for invalid in 0..3 {
        let mut module = pass(
            "func f(){var a=[1];let r=a.get(0);match r{Option::Some(v)=>{let n=v[0]},none=>{}}}",
        );
        let (receiver, index, option) = module.bodies[0]
            .blocks
            .iter_mut()
            .flat_map(|b| &mut b.statements)
            .find_map(|s| match &mut s.kind {
                StatementKind::Assign(_, Rvalue::SpanGet(s, SpanIndex::At(i), o)) => {
                    Some((s, i, o))
                }
                _ => None,
            })
            .unwrap();
        match invalid {
            0 => *receiver = Operand::Constant(Constant::Int32(0)),
            1 => *index = Operand::Constant(Constant::Bool(false)),
            _ => *option = nova_types::EnumId(usize::MAX),
        }
        assert!(validate(&module)
            .iter()
            .any(|error| error.violation == Violation::InvalidType));
    }
}

#[test]
fn scalar_lookup_requires_string_uint64_and_option_char() {
    for invalid in 0..3 {
        let mut module = pass("func f(s:string, n:uint64)->Option<char>{return s.scalarAt(n)}");
        let (string, index, option) = module.bodies[0]
            .blocks
            .iter_mut()
            .flat_map(|b| &mut b.statements)
            .find_map(|s| match &mut s.kind {
                StatementKind::Assign(_, Rvalue::StringScalarAt(s, i, o)) => Some((s, i, o)),
                _ => None,
            })
            .unwrap();
        match invalid {
            0 => *string = Operand::Constant(Constant::Int32(0)),
            1 => *index = Operand::Constant(Constant::Int32(0)),
            _ => *option = nova_types::EnumId(usize::MAX),
        }
        assert!(validate(&module)
            .iter()
            .any(|error| error.violation == Violation::InvalidType));
    }
}

#[test]
fn foreign_pointer_null_test_rejects_integer_operands() {
    let mut module = pass("func f(p:*void)->bool{return p.isNull()}");
    let operand = module.bodies[0]
        .blocks
        .iter_mut()
        .flat_map(|b| &mut b.statements)
        .find_map(|s| match &mut s.kind {
            StatementKind::Assign(_, Rvalue::PointerIsNull(op)) => Some(op),
            _ => None,
        })
        .unwrap();
    *operand = Operand::Constant(Constant::Int32(0));
    assert!(!validate(&module).is_empty());
}

#[test]
fn foreign_call_cannot_be_retargeted_to_another_checked_symbol() {
    let mut module=pass("foreign c M{library \"m\";func a(n:int)->int;func b(n:int)->int}func f(){unsafe{let x=M::a(1);let y=M::b(x)}}");
    let mut calls = module.bodies[0]
        .blocks
        .iter_mut()
        .flat_map(|b| &mut b.statements)
        .filter_map(|s| {
            let StatementKind::Assign(_, Rvalue::ForeignCall(site, _)) = &mut s.kind else {
                return None;
            };
            Some(site)
        });
    let first = *calls.next().unwrap();
    *calls.next().unwrap() = first;
    assert!(!validate(&module).is_empty());
}

#[test]
fn class_fields_require_indirection_and_cannot_be_forged_as_inline_values() {
    let mut module = pass("class Counter{var n:int}func f(){var c=Counter(1);c.n=2}");
    let mut changed = false;
    for block in &mut module.bodies[0].blocks {
        for statement in &mut block.statements {
            let StatementKind::Assign(_, value) = &mut statement.kind;
            if let Rvalue::UpdatePlace(root, steps, replacement) = value {
                let PlaceProjection::Field(field, _) = steps[0] else {
                    panic!("field")
                };
                *value = Rvalue::Update(Operand::Place(*root), vec![field], replacement.clone());
                changed = true;
            }
        }
    }
    assert!(changed);
    assert!(!validate(&module).is_empty());
}

#[test]
fn p09_float_mir_conversions_preserve_raw_width_and_reject_illegal_values() {
    let source="func f(a:float,b:float,i:int16,u:uint32)->double{let c:double=a+b;let d:float=a+i;let e:double=b+u;return c+d+e}";
    let module = pass(source);
    let statements: Vec<_> = body_named(&module, "f")
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .collect();
    assert!(statements.iter().any(|s| matches!(
        s.kind,
        StatementKind::Assign(_, Rvalue::NumericConvert(_, Type::Float64))
    )));
    assert!(statements.iter().any(|s| matches!(
        s.kind,
        StatementKind::Assign(_, Rvalue::NumericConvert(_, Type::Float32))
    )));
    for bad in [
        Rvalue::Widen(
            Operand::Constant(Constant::Float(nova_types::FloatValue::from_f32(1.0))),
            Type::Float64,
        ),
        Rvalue::NumericConvert(Operand::Constant(Constant::Int32(1)), Type::Float32),
        Rvalue::NumericConvert(
            Operand::Constant(Constant::Float(nova_types::FloatValue::from_f64(1.0))),
            Type::Float32,
        ),
        Rvalue::NumericConvert(Operand::Constant(Constant::Bool(true)), Type::Float64),
        Rvalue::Binary(
            Symbol::Percent,
            Operand::Constant(Constant::Float(nova_types::FloatValue::from_f32(1.0))),
            Operand::Constant(Constant::Float(nova_types::FloatValue::from_f32(1.0))),
        ),
    ] {
        let mut module = pass(source);
        let body = module
            .bodies
            .iter_mut()
            .find(|b| module.callees[b.callee.0].name == "f")
            .unwrap();
        let statement = body
            .blocks
            .iter_mut()
            .flat_map(|b| &mut b.statements)
            .next()
            .unwrap();
        let StatementKind::Assign(_, ref mut value) = statement.kind;
        *value = bad;
        assert!(!validate(&module).is_empty());
    }
}

#[test]
fn p09_float_analysis_bits_zero_nan_counts_and_tables_cannot_be_forged() {
    use nova_types::{ConstValue, FloatValue};
    let mut sources = SourceDatabase::default();
    let file = sources
        .add(
            "test.nova",
            "const C:double=-0.0;const N:double=0.0/0.0;func f()->double{return C+N}".into(),
        )
        .unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = resolve(&hir);
    let id = hir
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::Float(_)))
        .unwrap();
    let def = resolved
        .definitions
        .iter()
        .position(|d| d.name == "C")
        .unwrap();
    for mutation in 0..7 {
        let mut checked = check(&hir, &resolved).unwrap();
        match mutation {
            0 => checked.float_literals[id] = Some(FloatValue::from_f64(1.0)),
            1 => checked.float_literals.clear(),
            2 => checked.type_table[id] = checked.types.intern(Type::Float32),
            3 => checked.coercions[id] = Some(checked.types.intern(Type::Int32)),
            4 => {
                checked.const_values[def] = nova_typecheck::ConstEvaluation::Value {
                    value: ConstValue::Float(FloatValue::from_f64(0.0)),
                    nodes: 2,
                }
            }
            5 => {
                checked.const_values[def] = nova_typecheck::ConstEvaluation::Value {
                    value: ConstValue::Float(FloatValue::from_f64(-0.0)),
                    nodes: 3,
                }
            }
            _ => {
                checked.const_values[def] = nova_typecheck::ConstEvaluation::Value {
                    value: ConstValue::Float(FloatValue::from_f64(f64::NAN)),
                    nodes: 2,
                }
            }
        }
        assert_eq!(
            lower(&hir, &resolved, &checked, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}

#[test]
fn p08_char_constants_places_calls_and_sources_are_preserved() {
    let module = pass(include_str!("../../../examples/characters.nova"));
    assert!(module
        .callees
        .iter()
        .any(|c| c.name == "echo" && c.parameters == [Type::Char] && c.return_type == Type::Char));
    assert!(module
        .bodies
        .iter()
        .flat_map(|b| &b.locals)
        .any(|l| l.ty == Type::Char));
    assert!(module.bodies.iter().flat_map(|b| &b.blocks).flat_map(|b| &b.statements).any(|s| matches!(&s.kind, StatementKind::Assign(_, Rvalue::Interpolate(parts)) if parts.contains(&Operand::Constant(Constant::Char('🙂'))))));
    assert!(!module
        .bodies
        .iter()
        .flat_map(|b| &b.blocks)
        .flat_map(|b| &b.statements)
        .any(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Widen(_, _)))));
    for source in [
        "func f(){print('a')}",
        "func f(){let x='a'+1}",
        "func f(){const x='a'=='b';x=false}",
        "const C=true||(C&&'a'=='a')",
    ] {
        assert_eq!(compile(source), Err(LoweringError::FrontendErrors));
    }
}

#[test]
fn p08_mir_validator_rejects_char_arithmetic_mixed_types_and_widening() {
    for op in [
        Symbol::EqualEqual,
        Symbol::BangEqual,
        Symbol::Less,
        Symbol::LessEqual,
        Symbol::Greater,
        Symbol::GreaterEqual,
    ] {
        let mut module = pass("func f(a:char,b:char)->bool{return a<b}");
        let statement = &mut module.bodies[0].blocks[0].statements[0];
        let StatementKind::Assign(_, value) = &mut statement.kind;
        *value = Rvalue::Binary(
            op,
            Operand::Constant(Constant::Char('\u{d7ff}')),
            Operand::Constant(Constant::Char('\u{e000}')),
        );
        assert!(validate(&module).is_empty());
        let StatementKind::Assign(_, value) = &mut module.bodies[0].blocks[0].statements[0].kind;
        *value = Rvalue::Binary(
            op,
            Operand::Constant(Constant::Char('a')),
            Operand::Constant(Constant::Int32(97)),
        );
        error(&module, Violation::TypeMismatch);
    }
    for value in [
        Rvalue::Binary(
            Symbol::Plus,
            Operand::Constant(Constant::Char('a')),
            Operand::Constant(Constant::Char('b')),
        ),
        Rvalue::Unary(Symbol::Minus, Operand::Constant(Constant::Char('a'))),
        Rvalue::Widen(Operand::Constant(Constant::Char('a')), Type::Int64),
        Rvalue::Widen(Operand::Constant(Constant::Int32(97)), Type::Char),
    ] {
        let mut module = pass("func f(){let x='a'}");
        let StatementKind::Assign(_, original) = &mut module.bodies[0].blocks[0].statements[0].kind;
        *original = value;
        error(&module, Violation::TypeMismatch);
    }
}

#[test]
fn p08_char_analysis_tampering_cannot_reach_mir() {
    let mut sources = SourceDatabase::default();
    let file = sources
        .add("test.nova", "const C='a';func f()->char{return C}".into())
        .unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = resolve(&hir);
    let id = hir
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::Character(_)))
        .unwrap();
    let def = resolved
        .definitions
        .iter()
        .position(|d| d.name == "C")
        .unwrap();
    for mutation in 0..5 {
        let mut checked = check(&hir, &resolved).unwrap();
        match mutation {
            0 => checked.type_table[id] = checked.types.intern(Type::Int32),
            1 => checked.coercions[id] = Some(checked.types.intern(Type::Int64)),
            2 => {
                checked.const_values[def] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Char('b'),
                    nodes: 1,
                }
            }
            3 => {
                checked.const_values[def] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Int32(97),
                    nodes: 1,
                }
            }
            _ => {
                checked.const_values[def] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Char('a'),
                    nodes: 2,
                }
            }
        }
        assert_eq!(
            lower(&hir, &resolved, &checked, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
fn error(module: &Module, violation: Violation) {
    assert!(
        validate(module).iter().any(|e| e.violation == violation),
        "{}\n{:?}",
        module.dump(),
        validate(module)
    );
}

// A bounded test oracle for control flow. It intentionally supports no runtime
// formatting/overflow/ABI policy. Arithmetic fixtures only use in-range addition.
fn operand(op: &Operand, locals: &[Option<Constant>]) -> Constant {
    match op {
        Operand::Constant(value) => value.clone(),
        Operand::Place(Place(local)) => locals[local.0].clone().expect("initialized local"),
    }
}
fn execute(module: &Module, name: &str, args: Vec<Constant>) -> (Constant, Vec<String>) {
    execute_with_fuel(module, name, args, 1000)
}
fn execute_with_fuel(
    module: &Module,
    name: &str,
    args: Vec<Constant>,
    mut fuel: usize,
) -> (Constant, Vec<String>) {
    let mut calls = vec![];
    fn run(
        module: &Module,
        body: &Body,
        args: Vec<Constant>,
        calls: &mut Vec<String>,
        fuel: &mut usize,
    ) -> Constant {
        let mut locals = vec![None; body.locals.len()];
        for (parameter, arg) in body.parameters.iter().zip(args) {
            locals[parameter.0] = Some(arg);
        }
        let mut current = body.entry;
        loop {
            *fuel = fuel.checked_sub(1).expect("bounded oracle");
            let block = &body.blocks[current.0];
            for statement in &block.statements {
                let StatementKind::Assign(Place(local), value) = &statement.kind;
                let value = match value {
                    Rvalue::Enum(variant, fields) => Constant::Enum(
                        *variant,
                        fields.iter().map(|field| operand(field, &locals)).collect(),
                    ),
                    Rvalue::Use(op) => operand(op, &locals),
                    Rvalue::Take(Place(source)) => locals[source.0].take().expect("moved local"),
                    Rvalue::DropString(Place(source)) => {
                        assert_eq!(local, source);
                        locals[source.0] = None;
                        continue;
                    }
                    Rvalue::Unary(Symbol::Bang, op) => {
                        let Constant::Bool(value) = operand(op, &locals) else {
                            panic!("bool")
                        };
                        Constant::Bool(!value)
                    }
                    Rvalue::Binary(Symbol::Plus, left, right) => {
                        let (Constant::Int32(left), Constant::Int32(right)) =
                            (operand(left, &locals), operand(right, &locals))
                        else {
                            panic!("int")
                        };
                        Constant::Int32(left.checked_add(right).expect("in-range fixture"))
                    }
                    Rvalue::Binary(
                        op @ (Symbol::Less | Symbol::LessEqual | Symbol::EqualEqual),
                        left,
                        right,
                    ) => {
                        let (Constant::Int32(left), Constant::Int32(right)) =
                            (operand(left, &locals), operand(right, &locals))
                        else {
                            panic!("int")
                        };
                        Constant::Bool(if *op == Symbol::Less {
                            left < right
                        } else if *op == Symbol::LessEqual {
                            left <= right
                        } else {
                            left == right
                        })
                    }
                    _ => panic!("operation outside control-flow oracle"),
                };
                locals[local.0] = Some(value);
            }
            match &block.terminator.as_ref().unwrap().kind {
                TerminatorKind::Goto(target) => current = *target,
                TerminatorKind::Branch {
                    condition,
                    then_block,
                    else_block,
                } => {
                    let Constant::Bool(value) = operand(condition, &locals) else {
                        panic!("bool")
                    };
                    current = if value { *then_block } else { *else_block };
                }
                TerminatorKind::Return(op) => return operand(op, &locals),
                TerminatorKind::Call {
                    callee: CallTarget::Direct(callee),
                    arguments,
                    destination: Place(local),
                    target,
                } => {
                    let callee = &module.callees[callee.0];
                    let args = arguments.iter().map(|op| operand(op, &locals)).collect();
                    calls.push(callee.name.clone());
                    let result = if callee.builtin == Some(nova_mir::Builtin::Print) {
                        Constant::Unit
                    } else {
                        run(module, body_named(module, &callee.name), args, calls, fuel)
                    };
                    locals[local.0] = Some(result);
                    current = *target;
                }
                TerminatorKind::Call {
                    callee: CallTarget::Indirect { .. },
                    ..
                } => panic!("indirect calls require the native backend"),
                TerminatorKind::SumPanic { .. } => panic!("forced extraction failed"),
                TerminatorKind::Unreachable => panic!("reachable orphan join"),
                TerminatorKind::Match { scrutinee, arms } => {
                    let value = operand(scrutinee, &locals);
                    current = arms
                        .iter()
                        .find_map(|(pattern, target)| {
                            let matches = match (pattern, &value) {
                                (
                                    nova_typecheck::MatchPattern::Variant(expected),
                                    Constant::Enum(actual, _),
                                ) => expected == actual,
                                (
                                    nova_typecheck::MatchPattern::Bool(expected),
                                    Constant::Bool(actual),
                                ) => expected == actual,
                                (nova_typecheck::MatchPattern::Wildcard, _) => true,
                                _ => false,
                            };
                            matches.then_some(*target)
                        })
                        .expect("exhaustive independent tag oracle");
                }
                TerminatorKind::Try { .. } => {
                    panic!("tag dispatch is outside this arithmetic interpreter corpus")
                }
            }
        }
    }
    let result = run(
        module,
        body_named(module, name),
        args,
        &mut calls,
        &mut fuel,
    );
    (result, calls)
}

#[test]
fn hello_snapshot_and_deterministic_lowering() {
    let source = "func main() { print(\"Hello, Nova\") }";
    let module = pass(source);
    assert_eq!(module, pass(source));
    let dump = module.dump();
    if std::env::var_os("NOVA_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots/hello.mir"),
            &dump,
        )
        .unwrap();
    } else {
        assert_eq!(dump, include_str!("snapshots/hello.mir"));
    }
    let body = body_named(&module, "main");
    assert!(matches!(
        body.blocks[0].terminator.as_ref().unwrap().kind,
        TerminatorKind::Call { .. }
    ));
    assert_eq!(
        execute(&module, "main", vec![]),
        (Constant::Unit, vec!["print".into()])
    );
}

#[test]
fn loops_update_places_and_nearest_jump_targets_execute_correctly() {
    let source = "func f()->int{var i=0;var sum=0;while i<6 {i=i+1;if i==2 {continue} if i==5 {break} sum=sum+i} return sum}";
    let module = pass(source);
    assert_eq!(module, pass(source));
    assert_eq!(execute(&module, "f", vec![]).0, Constant::Int32(8));
    let module = pass("func f()->int{var i=0;var sum=0;while i<3 {i=i+1;var j=0;while j<4 {j=j+1;if j==2 {continue} if j==3 {break} sum=sum+1} sum=sum+10} return sum}");
    assert_eq!(execute(&module, "f", vec![]).0, Constant::Int32(33));
}

#[test]
fn zero_iteration_condition_calls_and_initializer_calls_have_exact_counts() {
    let module = pass("func condition(x:int)->bool{print(\"test\");return x<3} func make()->int{print(\"init\");return 0} func f()->int{var i=0;while condition(i) {let x=make();i=i+1;continue} while false {print(\"never\")} return i}");
    let (result, calls) = execute(&module, "f", vec![]);
    assert_eq!(result, Constant::Int32(3));
    assert_eq!(calls.iter().filter(|c| *c == "condition").count(), 4);
    assert_eq!(calls.iter().filter(|c| *c == "make").count(), 3);
    assert_eq!(calls.iter().filter(|c| *c == "print").count(), 7);
}

#[test]
fn loop_exits_skip_unreachable_code_and_preserve_function_returns() {
    let module =
        pass("func f()->int{while true {if true {return 7}else{break};print(\"never\")} return 9}");
    assert_eq!(execute(&module, "f", vec![]), (Constant::Int32(7), vec![]));
    let module = pass("func f()->int{var i=0;while i<2 {i=i+1;if i==1 {continue}else{break};print(\"never\")} return i}");
    assert_eq!(execute(&module, "f", vec![]), (Constant::Int32(2), vec![]));
}

#[test]
fn loop_validator_rejects_missing_initialization_on_zero_iteration_path() {
    let mut module = pass("func f(x:bool)->int{var value=0;while x {value=1;break} return value}");
    let body = &mut module.bodies[0];
    body.blocks[body.entry.0].statements.clear();
    error(&module, Violation::UninitializedRead);
}

#[test]
fn mutable_control_errors_are_blocked_before_mir() {
    for source in [
        "func f(){let x=1;x=2}",
        "func f(){break}",
        "func f(){while 1 {continue}}",
        "func f(){var x=1;x=true}",
    ] {
        assert_eq!(compile(source), Err(LoweringError::FrontendErrors));
    }
}

#[test]
fn const_materialization_removes_initializer_arithmetic_and_skipped_rhs() {
    let module = pass("func f()->int{const x=1+2*3;const skipped=false&&(1/0==0);return x}");
    assert_eq!(execute(&module, "f", vec![]).0, Constant::Int32(7));
    let body = body_named(&module, "f");
    assert_eq!(body.blocks.len(), 1);
    assert!(body.blocks[0].statements.iter().all(|s| matches!(
        s.kind,
        StatementKind::Assign(_, Rvalue::Use(Operand::Constant(_)))
    )));
    assert!(body.blocks[0].statements.iter().any(|s| matches!(
        s.kind,
        StatementKind::Assign(_, Rvalue::Use(Operand::Constant(Constant::Int32(7))))
    )));
    let runtime = pass("func f()->int{let x=1+2*3;return x}");
    assert!(body_named(&runtime, "f")
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .any(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Binary(_, _, _)))));
}

#[test]
fn const_in_loops_and_all_value_types_preserve_cfg_and_sources() {
    let module = pass("func f()->int{const limit=3;const text=\"x\";const unit=();var x=0;while x<limit {const one=1;x=x+one} return x}");
    assert_eq!(execute(&module, "f", vec![]).0, Constant::Int32(3));
    assert_eq!(module, pass("func f()->int{const limit=3;const text=\"x\";const unit=();var x=0;while x<limit {const one=1;x=x+one} return x}"));
    assert!(validate(&module).is_empty());
}

#[test]
fn const_evaluation_failures_block_mir_even_in_dead_source() {
    for source in [
        "func f(){const x=1/0}",
        "func f(){return;const x=1/0}",
        "func f(){let x=1;const y=x}",
        "func f(){const x=print(\"x\")}",
    ] {
        assert_eq!(compile(source), Err(LoweringError::FrontendErrors));
    }
}

#[test]
fn tampered_const_values_counts_and_missing_tables_cannot_reach_mir() {
    let mut sources = SourceDatabase::default();
    let file = sources
        .add("test.nova", "func f(){const x=1+2}".into())
        .unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = resolve(&hir);
    for mutation in 0..4 {
        let mut checked = check(&hir, &resolved).unwrap();
        let index = resolved
            .definitions
            .iter()
            .position(|d| d.constant)
            .unwrap();
        match mutation {
            0 => {
                checked.const_values[index] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Int32(4),
                    nodes: 3,
                }
            }
            1 => {
                checked.const_values[index] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Int32(3),
                    nodes: 2,
                }
            }
            2 => checked.const_values[index] = nova_typecheck::ConstEvaluation::NotConstant,
            _ => checked.const_values.clear(),
        }
        assert_eq!(
            lower(&hir, &resolved, &checked, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}

#[test]
fn global_reads_are_constants_with_sources_and_no_initializer_bodies() {
    let source = "const A=B*2+1;func f()->int{return A} const B=3;const S=\"한글\\0\";const U=();const T=true;func g(){const X=A;let Y=A+1;print(S)}";
    let module = pass(source);
    assert_eq!(module.bodies.len(), 2);
    assert_eq!(execute(&module, "f", vec![]).0, Constant::Int32(7));
    let f = body_named(&module, "f");
    assert!(f.locals.is_empty());
    assert!(f.blocks[0].statements.is_empty());
    assert!(matches!(
        &f.blocks[0].terminator.as_ref().unwrap().kind,
        TerminatorKind::Return(Operand::Constant(Constant::Int32(7)))
    ));
    let g = body_named(&module, "g");
    assert!(g
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .any(|s| matches!(
            s.kind,
            StatementKind::Assign(
                _,
                Rvalue::Binary(
                    Symbol::Plus,
                    Operand::Constant(Constant::Int32(7)),
                    Operand::Constant(Constant::Int32(1))
                )
            )
        )));
    let only = pass("const A=B+1;const B=2");
    assert!(only.bodies.is_empty() && only.callees.len() == 1);
    assert_eq!(module, pass(source));
}

#[test]
fn global_cycle_unused_failure_and_readonly_assignment_block_mir() {
    for source in [
        "const A=A;func f(){}",
        "const A=false&&B;const B=A;func f(){}",
        "const BAD=1/0;func f(){}",
        "const A=1;func f(){A=2}",
        "const A=missing;func f(){}",
    ] {
        assert_eq!(compile(source), Err(LoweringError::FrontendErrors));
    }
}

#[test]
fn global_value_type_count_and_resolution_tampering_cannot_reach_mir() {
    let mut sources = SourceDatabase::default();
    let file = sources
        .add(
            "test.nova",
            "const A=B+1;func f()->int{return A} const B=2".into(),
        )
        .unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    for mutation in 0..6 {
        let mut resolved = resolve(&hir);
        let mut checked = check(&hir, &resolved).unwrap();
        let index = resolved
            .definitions
            .iter()
            .position(|d| d.name == "A")
            .unwrap();
        match mutation {
            0 => {
                checked.const_values[index] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Int32(4),
                    nodes: 3,
                }
            }
            1 => {
                checked.const_values[index] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Int32(3),
                    nodes: 2,
                }
            }
            2 => checked.definition_types[index] = checked.types.intern(Type::Bool),
            3 => resolved.definitions[index].scope = nova_resolve::ScopeId(0),
            4 => {
                let nova_resolve::DefinitionKind::GlobalConst(id) =
                    resolved.definitions[index].kind
                else {
                    panic!("global")
                };
                resolved.definitions[index].kind = nova_resolve::DefinitionKind::Local(id);
            }
            _ => checked.const_values.clear(),
        }
        assert_eq!(
            lower(&hir, &resolved, &checked, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}

#[test]
fn argument_and_operand_calls_run_in_source_order() {
    let module = pass("func a() -> int { return 1 } func b() -> int { return 2 } func sum(x:int,y:int)->int { return x+y } func f()->int { return sum(a(), b()) + a() }");
    assert_eq!(
        execute(&module, "f", vec![]),
        (
            Constant::Int32(4),
            vec!["a".into(), "b".into(), "sum".into(), "a".into()]
        )
    );
}

#[test]
fn logical_rhs_is_only_evaluated_on_its_branch() {
    let module = pass("func rhs()->bool { return true } func f(x:bool)->bool { return x && rhs() } func g(x:bool)->bool { return x || rhs() } func nested(x:bool)->bool { return (x && rhs()) || rhs() }");
    for (name, input, value, calls) in [
        ("f", false, false, vec![]),
        ("f", true, true, vec!["rhs".into()]),
        ("g", true, true, vec![]),
        ("g", false, true, vec!["rhs".into()]),
        ("nested", false, true, vec!["rhs".into()]),
        ("nested", true, true, vec!["rhs".into()]),
    ] {
        assert_eq!(
            execute(&module, name, vec![Constant::Bool(input)]),
            (Constant::Bool(value), calls)
        );
    }
    for body in &module.bodies {
        for block in &body.blocks {
            for statement in &block.statements {
                assert!(!matches!(
                    statement.kind,
                    StatementKind::Assign(_, Rvalue::Binary(Symbol::AndAnd | Symbol::OrOr, _, _))
                ));
            }
        }
    }
}

#[test]
fn branch_returns_fallthrough_and_unreachable_source() {
    let module = pass("func f(x:bool)->int { if x { return 1 } else { return 2 } let ignored=99 } func g(x:bool)->int { if x { return 3 } return 4 } func h(x:bool) { if x { return } print(\"ok\") }");
    for (name, input, value) in [
        ("f", true, 1),
        ("f", false, 2),
        ("g", true, 3),
        ("g", false, 4),
    ] {
        assert_eq!(
            execute(&module, name, vec![Constant::Bool(input)]).0,
            Constant::Int32(value)
        );
    }
    assert_eq!(
        execute(&module, "h", vec![Constant::Bool(true)]).1,
        Vec::<String>::new()
    );
    assert_eq!(
        execute(&module, "h", vec![Constant::Bool(false)]).1,
        vec!["print"]
    );
    assert!(!body_named(&module, "f")
        .locals
        .iter()
        .any(|l| l.ty == Type::Int32));
}

#[test]
fn shadowing_uses_stable_definitions_and_initializer_sees_outer_value() {
    let module =
        pass("func f(x:int, b:bool)->int { let y=x; if b { let y=y+1; return y } return y }");
    assert_eq!(
        execute(&module, "f", vec![Constant::Int32(5), Constant::Bool(true)]).0,
        Constant::Int32(6)
    );
    assert_eq!(
        execute(
            &module,
            "f",
            vec![Constant::Int32(5), Constant::Bool(false)]
        )
        .0,
        Constant::Int32(5)
    );
}

#[test]
fn signed_minimum_is_one_valid_constant_and_runtime_operations_are_preserved() {
    let module = pass(
        "func f()->int { let m=-2147483648; let zero=1/0; let overflow=2147483647+1; return m/-1 }",
    );
    let body = body_named(&module, "f");
    assert!(body.blocks[0].statements.iter().any(|s| matches!(
        s.kind,
        StatementKind::Assign(_, Rvalue::Use(Operand::Constant(Constant::Int32(i32::MIN))))
    )));
    let ops = body.blocks[0]
        .statements
        .iter()
        .filter_map(|s| match s.kind {
            StatementKind::Assign(_, Rvalue::Binary(op, _, _)) => Some(op),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(ops, vec![Symbol::Slash, Symbol::Plus, Symbol::Slash]);
}

#[test]
fn interpolation_preserves_typed_components_and_call_order() {
    let module = pass("func a()->int { return 1 } func b()->bool { return true } func main() { print(\"value {a()} {b()} 한글\") }");
    let body = body_named(&module, "main");
    let calls = body
        .blocks
        .iter()
        .filter_map(|bb| match &bb.terminator.as_ref()?.kind {
            TerminatorKind::Call {
                callee: CallTarget::Direct(callee),
                ..
            } => Some(module.callees[callee.0].name.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(calls, ["a", "b", "print"]);
    let parts = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .find_map(|s| match &s.kind {
            StatementKind::Assign(_, Rvalue::Interpolate(parts)) => Some(parts),
            _ => None,
        })
        .unwrap();
    assert!(parts
        .iter()
        .any(|p| matches!(p, Operand::Constant(Constant::String(s)) if s.contains("한글"))));
    assert_eq!(
        parts
            .iter()
            .filter(|p| matches!(p, Operand::Place(_)))
            .count(),
        2
    );
}

#[test]
fn fragments_forward_recursive_and_grouped_calls_lower() {
    pass("");
    pass("func f(x:int)->int { return (g)(x) } func g(x:int)->int { if x==0 { return 0 } return f(x-1) }");
    pass("func print(x:int)->int { return x } func f()->int { return print(1) }");
    pass("func 한글(값: int)->int {\r\n return 값\r\n}");
}

#[test]
fn every_upstream_error_blocks_successful_mir() {
    for source in [
        "func main() { print(\"hi\")",
        "func main() { @ }",
        "func f()->int { return missing }",
        "func main(){if 1 {}}",
        "func main(){let x=2147483648}",
        "func main(){print(1)}",
        "func f()->int{}",
    ] {
        assert_eq!(
            compile(source),
            Err(LoweringError::FrontendErrors),
            "{source}"
        );
    }
}

#[test]
fn tampered_analysis_is_rejected_without_indexing_panics() {
    let mut sources = SourceDatabase::default();
    let file = sources
        .add("test.nova", "func f()->int{return 1}".into())
        .unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let mut resolved = resolve(&hir);
    let mut checked = check(&hir, &resolved).unwrap();
    assert!(lower(&hir, &resolved, &checked, false).is_ok());
    assert_eq!(
        lower(&hir, &resolved, &checked, true),
        Err(LoweringError::FrontendErrors)
    );
    checked.calls.clear();
    assert_eq!(
        lower(&hir, &resolved, &checked, false),
        Err(LoweringError::InvalidAnalysis)
    );
    checked = check(&hir, &resolved).unwrap();
    let literal = hir
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::Integer(_)))
        .unwrap();
    checked.integer_values[literal] = Some(99);
    assert_eq!(
        lower(&hir, &resolved, &checked, false),
        Err(LoweringError::InvalidAnalysis)
    );
    checked = check(&hir, &resolved).unwrap();
    resolved.declaration_ids.clear();
    assert_eq!(
        lower(&hir, &resolved, &checked, false),
        Err(LoweringError::InvalidAnalysis)
    );
}

#[test]
fn p07_widening_is_explicit_and_illegal_conversions_are_rejected() {
    pass("func f(x:int64)->int64{return x} func g(x:uint64)->uint64{return x} func main(){let a:byte=255;let s:int8=-128;var r:int64=0;r=s;print(\"{f(s)} {g(a)} {r}\")}");
    let base = pass("func f(a:int8,b:uint8)->int64{let x=a+b;return x}");
    let body = &base.bodies[0];
    let widens: Vec<_> = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter_map(|s| {
            if let StatementKind::Assign(_, Rvalue::Widen(operand, dest)) = &s.kind {
                Some((operand, *dest, s.source))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(widens.len(), 3);
    assert_eq!(
        widens.iter().map(|(_, ty, _)| *ty).collect::<Vec<_>>(),
        [Type::Int16, Type::Int16, Type::Int64]
    );
    for (_, _, source) in widens {
        assert_eq!(base.sources[source.hir.0], source);
    }
    for dest in [Type::Int8, Type::UInt64, Type::Bool, Type::Error] {
        let mut module = base.clone();
        let statement = module.bodies[0].blocks[0]
            .statements
            .iter_mut()
            .find(|s| {
                matches!(
                    s.kind,
                    StatementKind::Assign(_, Rvalue::Widen(_, Type::Int16))
                )
            })
            .unwrap();
        let StatementKind::Assign(place, value) = &mut statement.kind;
        *value = Rvalue::Widen(Operand::Constant(Constant::Int32(1)), dest);
        let local = place.0 .0;
        module.bodies[0].locals[local].ty = dest;
        error(&module, Violation::TypeMismatch);
    }
}

#[test]
fn p07_payload_source_types_and_coercion_tables_have_exact_provenance() {
    let mut sources = SourceDatabase::default();
    let file = sources
        .add(
            "test.nova",
            "func f(x:uint8)->int64{let n:uint64=18446744073709551615;return x}".into(),
        )
        .unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = resolve(&hir);
    for mutation in 0..4 {
        let mut checked = check(&hir, &resolved).unwrap();
        match mutation {
            0 => checked.coercions.clear(),
            1 => {
                let i = checked.coercions.iter().position(Option::is_some).unwrap();
                checked.coercions[i] = None;
            }
            2 => {
                let i = checked
                    .integer_literals
                    .iter()
                    .position(Option::is_some)
                    .unwrap();
                checked.integer_literals[i] =
                    nova_types::IntegerValue::new(nova_types::IntKind::U64, 1);
            }
            _ => {
                let i = checked.coercions.iter().position(Option::is_some).unwrap();
                checked.type_table[i] = checked.types.intern(Type::Int64);
            }
        }
        assert_eq!(
            lower(&hir, &resolved, &checked, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}

#[test]
fn validator_rejects_targets_terminators_sources_and_local_ids() {
    let base = pass("func f()->int { let x=1; return x }");
    let mut module = base.clone();
    module.bodies[0].blocks[0].terminator = None;
    error(&module, Violation::MissingTerminator);
    let mut module = base.clone();
    module.bodies[0].blocks[0].terminator.as_mut().unwrap().kind =
        TerminatorKind::Goto(BlockId(999));
    error(&module, Violation::InvalidTarget);
    let mut module = base.clone();
    module.bodies[0].blocks[0]
        .terminator
        .as_mut()
        .unwrap()
        .source
        .hir = nova_hir::HirId(999);
    error(&module, Violation::InvalidSource);
    let mut module = base.clone();
    module.bodies[0].blocks[0].terminator.as_mut().unwrap().kind =
        TerminatorKind::Return(Operand::Place(Place(LocalId(usize::MAX))));
    error(&module, Violation::InvalidLocal);
    let mut module = base;
    module.bodies[0].entry = BlockId(999);
    error(&module, Violation::InvalidBody);
}

#[test]
fn structured_mir_mutations_reject_invalid_control_flow_and_operands_deterministically() {
    let base = pass(
        r#"
func bump(change n:int) { n=n+1 }
func main() {
    var n=0
    while n<3 { bump(change n) }
    let values = [n,4]
    if values[0] == 3 { print("ok") } else { print("bad") }
}
"#,
    );
    let mut seed = 421031_u32;
    let mut next = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as usize % bound
    };
    for index in 0..256 {
        let mut candidate = base.clone();
        let body_index = next(candidate.bodies.len());
        let body = &mut candidate.bodies[body_index];
        let block_index = next(body.blocks.len());
        let absent_block = BlockId(body.blocks.len() + 1 + next(128));
        let absent_local = LocalId(body.locals.len() + 1 + next(128));
        let absent_callee = CalleeId(candidate.callees.len() + 1 + next(128));
        let block = &mut body.blocks[block_index];
        let terminator = block.terminator.as_mut().unwrap();
        let source = terminator.source;
        match index % 7 {
            0 => body.entry = absent_block,
            1 => terminator.kind = TerminatorKind::Goto(absent_block),
            2 => {
                terminator.kind = TerminatorKind::Branch {
                    condition: Operand::Place(Place(absent_local)),
                    then_block: BlockId(block_index),
                    else_block: BlockId(block_index),
                }
            }
            3 => block.statements.push(Statement {
                source,
                kind: StatementKind::Assign(
                    Place(absent_local),
                    Rvalue::Use(Operand::Constant(Constant::Unit)),
                ),
            }),
            4 => {
                terminator.kind = TerminatorKind::Call {
                    callee: CallTarget::Direct(absent_callee),
                    arguments: vec![],
                    destination: Place(absent_local),
                    target: BlockId(block_index),
                }
            }
            5 => block.terminator = None,
            _ => terminator.kind = TerminatorKind::Return(Operand::Constant(Constant::Bool(true))),
        }
        let errors = validate(&candidate);
        assert!(!errors.is_empty(), "seed 421031 mutation {index} accepted");
        assert_eq!(errors, validate(&candidate), "seed 421031 mutation {index}");
    }
}

#[test]
fn validator_rejects_call_arity_types_operators_and_error_type() {
    let base = pass("func main(){print(\"hi\")}");
    let mut module = base.clone();
    let TerminatorKind::Call { arguments, .. } =
        &mut module.bodies[0].blocks[0].terminator.as_mut().unwrap().kind
    else {
        panic!()
    };
    arguments.clear();
    error(&module, Violation::InvalidArguments);
    let mut module = base.clone();
    let TerminatorKind::Call { arguments, .. } =
        &mut module.bodies[0].blocks[0].terminator.as_mut().unwrap().kind
    else {
        panic!()
    };
    arguments[0] = Operand::Constant(Constant::Bool(true));
    error(&module, Violation::TypeMismatch);
    let mut module = base.clone();
    module.bodies[0].locals[0].ty = Type::Error;
    error(&module, Violation::InvalidType);
    let mut module = base;
    let source = module.bodies[0].source;
    module.bodies[0].blocks[0].statements.push(Statement {
        source,
        kind: StatementKind::Assign(
            Place(LocalId(0)),
            Rvalue::Binary(
                Symbol::AndAnd,
                Operand::Constant(Constant::Bool(true)),
                Operand::Constant(Constant::Bool(false)),
            ),
        ),
    });
    error(&module, Violation::InvalidOperator);
}

#[test]
fn validator_checks_definite_assignment_on_each_join_edge() {
    let mut module = pass("func f(x:bool)->bool {return x && true}");
    let body = &mut module.bodies[0];
    let short = body
        .blocks
        .iter_mut()
        .find(|b| {
            b.statements.iter().any(|s| {
                matches!(
                    s.kind,
                    StatementKind::Assign(_, Rvalue::Use(Operand::Constant(Constant::Bool(false))))
                )
            })
        })
        .unwrap();
    short.statements.clear();
    error(&module, Violation::UninitializedRead);
    let mut module = pass("func f()->int {let x=1;return x}");
    module.bodies[0].blocks[0].statements.clear();
    error(&module, Violation::UninitializedRead);
}

#[test]
fn validator_rejects_duplicate_definitions_and_missing_bodies() {
    let mut module = pass("func f(x:int)->int{return x}");
    module.bodies[0].parameters.push(LocalId(0));
    error(&module, Violation::InvalidLocal);
    let mut module = pass("func f(x:int)->int{return x}");
    module.bodies[0].locals[0].definition = Some(module.callees[0].definition);
    error(&module, Violation::DuplicateDefinition);
    let mut module = pass("func f(){}");
    module.bodies.clear();
    error(&module, Violation::InvalidBody);
    let mut module = pass("func f(){}");
    module.bodies[0].blocks[0].terminator.as_mut().unwrap().kind = TerminatorKind::Unreachable;
    error(&module, Violation::ReachableUnreachable);
}

#[test]
fn validator_handles_cycles_with_entry_boundary_and_call_edge_definitions() {
    let mut module = pass("func f(x:bool)->bool{return x}");
    let body = &mut module.bodies[0];
    let source = body.source;
    body.blocks[0].terminator = Some(Terminator {
        source,
        kind: TerminatorKind::Branch {
            condition: Operand::Place(Place(LocalId(0))),
            then_block: BlockId(0),
            else_block: BlockId(1),
        },
    });
    body.blocks.push(BasicBlockData {
        statements: vec![],
        terminator: Some(Terminator {
            source,
            kind: TerminatorKind::Return(Operand::Place(Place(LocalId(0)))),
        }),
    });
    assert!(validate(&module).is_empty());
    let mut module = pass("func value()->int{return 1} func f()->int{return value()}");
    let index = module
        .bodies
        .iter()
        .position(|b| module.callees[b.callee.0].name == "f")
        .unwrap();
    let body = &mut module.bodies[index];
    let source = body.source;
    let TerminatorKind::Call { destination, .. } = body.blocks[0].terminator.as_ref().unwrap().kind
    else {
        panic!()
    };
    body.blocks[0].statements.push(Statement {
        source,
        kind: StatementKind::Assign(destination, Rvalue::Use(Operand::Place(destination))),
    });
    error(&module, Violation::UninitializedRead);
}

#[test]
fn large_flat_expression_and_many_statements_use_iterative_lowering() {
    let chain = std::iter::repeat("1")
        .take(10000)
        .collect::<Vec<_>>()
        .join("+");
    let module = pass(&format!("func f()->int{{return {chain}}}"));
    assert_eq!(body_named(&module, "f").locals.len(), 9999);
    let mut source = String::from("func f(){");
    for i in 0..10000 {
        source.push_str(&format!("let x{i}={i};"));
    }
    source.push('}');
    let module = pass(&source);
    assert_eq!(body_named(&module, "f").locals.len(), 10000);
}

#[test]
fn all_stage_a_operator_types_and_invalid_return_condition_are_validated() {
    pass("func f(x:int,y:int,b:bool) { let p=+x;let n=-x;let neg=!b;let a=x+y;let s=x-y;let m=x*y;let d=x/y;let r=x%y;let lt=x<y;let le=x<=y;let gt=x>y;let ge=x>=y;let eq=x==y;let ne=x!=y;let be=b==true;let bn=b!=false; }");
    let mut module = pass("func f(x:bool)->int {if x{return 1}else{return 2}}");
    let TerminatorKind::Branch { condition, .. } =
        &mut module.bodies[0].blocks[0].terminator.as_mut().unwrap().kind
    else {
        panic!()
    };
    *condition = Operand::Constant(Constant::Int32(1));
    error(&module, Violation::TypeMismatch);
    let mut module = pass("func f()->int{return 1}");
    module.bodies[0].blocks[0].terminator.as_mut().unwrap().kind =
        TerminatorKind::Return(Operand::Constant(Constant::Bool(true)));
    error(&module, Violation::TypeMismatch);
    let mut module = pass("func main(){print(\"hi\")}");
    let TerminatorKind::Call {
        callee: CallTarget::Direct(callee),
        ..
    } = &mut module.bodies[0].blocks[0].terminator.as_mut().unwrap().kind
    else {
        panic!()
    };
    *callee = CalleeId(usize::MAX);
    error(&module, Violation::InvalidCallee);
}

#[test]
fn indirect_calls_require_exact_types_modes_and_source_provenance() {
    let mut module = pass(
        "func first() -> int { return 1 } \
         func second() -> int { return 2 } \
         func combine(f: func() -> int, g: func() -> int) -> int { return f() + g() } \
         func main() { print(\"{combine(first, second)}\") }",
    );
    let body = module
        .bodies
        .iter_mut()
        .find(|body| module.callees[body.callee.0].name == "combine")
        .unwrap();
    let other = Place(body.parameters[1]);
    let target = body
        .blocks
        .iter_mut()
        .filter_map(|block| block.terminator.as_mut())
        .find_map(|term| match &mut term.kind {
            TerminatorKind::Call {
                callee: CallTarget::Indirect { pointer, .. },
                ..
            } => Some(pointer),
            _ => None,
        })
        .unwrap();
    *target = other;
    error(&module, Violation::InvalidBody);

    for source in [
        "func op(value: bool) {} func main() { let f = op; f(3) }",
        "func op(value: int) {} func main() { let f = op; f(value: 3) }",
        "func op(change value: int) {} func main() { var x = 1; let f = op; f(x) }",
        "func op(take value: Array<int>) {} func main() { let x = [1]; let f = op; f(x) }",
        "func op(change a: int, b: int) {} func main() { var x = 1; let f = op; f(change x, x) }",
    ] {
        assert!(compile(source).is_err(), "{source}");
    }
    assert!(matches!(
        compile("func op() {} pure func run(f: func() -> void) { f() } func main() { run(op) }"),
        Err(LoweringError::Impure(_))
    ));
}

#[test]
fn truncated_sources_never_enter_successful_mir_with_recovery() {
    let source="func f(x:bool)->int{if x{return -2147483648}else{return 2}} func main(){print(\"한글 {f(true)}\")}";
    for end in source
        .char_indices()
        .map(|(end, _)| end)
        .chain(std::iter::once(source.len()))
    {
        // A prefix may itself be a valid fragment. Both outcomes must be safe.
        match compile(&source[..end]) {
            Ok(module) => assert!(validate(&module).is_empty()),
            Err(LoweringError::FrontendErrors) => {}
            Err(other) => panic!("prefix {end}: {other:?}"),
        }
    }
}

#[test]
fn p10_checked_cast_mir_is_separate_from_implicit_conversion_and_validated() {
    let source = "func f(a:double)->int64{return a as int8}func main(){let x=128 as int8}";
    let module = pass(source);
    let f = body_named(&module, "f");
    let casts: Vec<_> = f
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter(|s| {
            matches!(
                s.kind,
                StatementKind::Assign(_, Rvalue::CheckedCast(_, Type::Int8))
            )
        })
        .collect();
    assert_eq!(casts.len(), 1);
    assert_eq!(
        &source[casts[0].source.span.start()..casts[0].source.span.end()],
        "a as int8"
    );
    assert!(f
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .any(|s| matches!(
            s.kind,
            StatementKind::Assign(_, Rvalue::Widen(_, Type::Int64))
        )));
    assert!(body_named(&module, "main")
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .any(|s| matches!(
            s.kind,
            StatementKind::Assign(_, Rvalue::CheckedCast(_, Type::Int8))
        )));
    for bad in [
        Rvalue::CheckedCast(Operand::Constant(Constant::Bool(true)), Type::Int8),
        Rvalue::CheckedCast(Operand::Constant(Constant::Int32(1)), Type::Bool),
        Rvalue::CheckedCast(Operand::Constant(Constant::Int32(1)), Type::Int64),
    ] {
        let mut module = pass(source);
        module.bodies[0].blocks[0].statements[0].kind =
            StatementKind::Assign(Place(LocalId(1)), bad);
        error(&module, Violation::TypeMismatch);
    }
    let mut module = pass(source);
    module.bodies[0].blocks[0].statements[0].kind = StatementKind::Assign(
        Place(LocalId(1)),
        Rvalue::CheckedCast(Operand::Place(Place(LocalId(1))), Type::Int8),
    );
    error(&module, Violation::UninitializedRead);
}

#[test]
fn p10_analysis_cast_target_value_count_and_operand_context_cannot_be_forged() {
    let mut sources = SourceDatabase::default();
    let file = sources
        .add(
            "test.nova",
            "const C=1 as float;func f(a:double)->int64{return a as int8}".into(),
        )
        .unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let resolved = resolve(&hir);
    let cast = hir
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::Cast { .. }))
        .unwrap();
    let operand = hir.nodes()[cast].children[0].0;
    let target = hir.nodes()[cast].children[1].0;
    let def = resolved
        .definitions
        .iter()
        .position(|d| d.name == "C")
        .unwrap();
    for mutation in 0..6 {
        let mut checked = check(&hir, &resolved).unwrap();
        match mutation {
            0 => checked.type_table[cast] = checked.types.intern(Type::Float64),
            1 => checked.type_table[target] = checked.types.intern(Type::Float64),
            2 => checked.coercions[operand] = Some(checked.types.intern(Type::Float64)),
            3 => {
                checked.const_values[def] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Float(nova_types::FloatValue::from_f32(2.0)),
                    nodes: 2,
                }
            }
            4 => {
                checked.const_values[def] = nova_typecheck::ConstEvaluation::Value {
                    value: nova_types::ConstValue::Float(nova_types::FloatValue::from_f32(1.0)),
                    nodes: 3,
                }
            }
            _ => checked.type_table.clear(),
        }
        assert_eq!(
            lower(&hir, &resolved, &checked, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}

#[test]
fn p12_aggregate_projection_update_metadata_and_invalid_payloads_are_checked() {
    let source="struct P{var x:int;let y:bool} const C=P(1,true);func f(p:P)->P{return p} func main(){var p=f(C);let old=p;p.x=p.x+1;print(\"{old.x} {p.x}\")}";
    let original = pass(source);
    assert_eq!(original.structs.len(), 1);
    let mut bad = pass(source);
    bad.structs
        .values_mut()
        .next()
        .unwrap()
        .layout
        .as_mut()
        .unwrap()
        .size += 1;
    assert!(!validate(&bad).is_empty());
    let mut bad = pass(source);
    let arg = bad
        .bodies
        .iter_mut()
        .flat_map(|b| &mut b.blocks)
        .filter_map(|b| b.terminator.as_mut())
        .find_map(|t| {
            if let TerminatorKind::Call { arguments, .. } = &mut t.kind {
                arguments
                    .iter_mut()
                    .find(|a| matches!(a, Operand::Constant(Constant::Struct(..))))
            } else {
                None
            }
        })
        .unwrap();
    if let Operand::Constant(Constant::Struct(_, fields)) = arg {
        fields.clear();
    }
    assert!(!validate(&bad).is_empty());
}

#[test]
fn p12_deeply_malformed_aggregate_payload_is_rejected_and_dropped_iteratively() {
    let mut module = pass("struct P{let x:int} const C=P(1);func main(){let p=C}");
    let sid = *module.structs.keys().next().unwrap();
    let mut value = nova_types::ConstValue::Unit;
    for _ in 0..30_000 {
        value = nova_types::ConstValue::Struct(sid, vec![value]);
    }
    let constant = Constant::from_const(&value);
    let body = &mut module.bodies[0];
    body.blocks[0].statements[0].kind =
        StatementKind::Assign(Place(LocalId(0)), Rvalue::Use(Operand::Constant(constant)));
    assert!(!validate(&module).is_empty());
    drop(module);
    drop(value);
}

#[test]
fn p13_tuple_metadata_path_arity_and_kind_corruption_is_rejected() {
    let source="const C=((1,),true);func echo(t:((int,),bool))->((int,),bool){return t} func main(){var t=echo(C);t.0.0=t.0.0+1;print(\"{t.0.0}\")}";
    let original = pass(source);
    assert!(validate(&original).is_empty());
    let mut bad = original.clone();
    let rv = bad
        .bodies
        .iter_mut()
        .flat_map(|b| &mut b.blocks)
        .flat_map(|b| &mut b.statements)
        .find_map(|s| {
            if let StatementKind::Assign(_, Rvalue::Update(_, path, _)) = &mut s.kind {
                Some(path)
            } else {
                None
            }
        })
        .unwrap();
    rv[0].index = 1;
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    let arg = bad
        .bodies
        .iter_mut()
        .flat_map(|b| &mut b.blocks)
        .filter_map(|b| b.terminator.as_mut())
        .find_map(|t| {
            if let TerminatorKind::Call { arguments, .. } = &mut t.kind {
                arguments
                    .iter_mut()
                    .find(|a| matches!(a, Operand::Constant(Constant::Tuple(..))))
            } else {
                None
            }
        })
        .unwrap();
    if let Operand::Constant(Constant::Tuple(_, fields)) = arg {
        fields.clear();
    }
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    let local = bad
        .bodies
        .iter_mut()
        .flat_map(|b| &mut b.locals)
        .find(|l| matches!(l.ty, Type::Tuple(_)))
        .unwrap();
    if let Type::Tuple(sid) = local.ty {
        local.ty = Type::Struct(sid);
    }
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    bad.structs.values_mut().next().unwrap().fields[0].mutable = false;
    assert!(!validate(&bad).is_empty());
}
#[test]
fn p13_malformed_deep_tuple_constant_conversion_and_gate_are_iterative() {
    let mut module = pass("const C=(1,);func main(){let t=C}");
    let sid = *module.structs.keys().next().unwrap();
    let mut value = nova_types::ConstValue::Unit;
    for _ in 0..30000 {
        value = nova_types::ConstValue::Tuple(sid, vec![value]);
    }
    let constant = Constant::from_const(&value);
    module.bodies[0].blocks[0].statements[0].kind =
        StatementKind::Assign(Place(LocalId(0)), Rvalue::Use(Operand::Constant(constant)));
    assert!(!validate(&module).is_empty());
    drop(module);
    drop(value);
}

#[test]
fn p14_match_validation_rejects_inactive_stale_and_redirected_payload_reads() {
    let source =
        "enum E{A(int);B(int);}func f(v:E)->int{match v{E::A(x)=>{return x},E::B(y)=>{return y}}}";
    let module = pass(source);
    assert!(validate(&module).is_empty());
    for change in 0..4 {
        let mut m = pass(source);
        let body = &mut m.bodies[0];
        let bb = body
            .blocks
            .iter()
            .position(|b| {
                b.statements.iter().any(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(_, Rvalue::EnumPayload(_, _, _))
                    )
                })
            })
            .unwrap();
        let stmt = body.blocks[bb]
            .statements
            .iter()
            .position(|s| {
                matches!(
                    s.kind,
                    StatementKind::Assign(_, Rvalue::EnumPayload(_, _, _))
                )
            })
            .unwrap();
        let StatementKind::Assign(_, Rvalue::EnumPayload(Operand::Place(snapshot), v, _)) =
            body.blocks[bb].statements[stmt].kind.clone()
        else {
            panic!()
        };
        match change {
            0 => {
                if let StatementKind::Assign(_, Rvalue::EnumPayload(_, v, _)) =
                    &mut body.blocks[bb].statements[stmt].kind
                {
                    v.index = 1;
                }
            }
            1 => {
                let original = body.blocks[bb].statements[stmt].source;
                body.blocks[bb].statements.insert(
                    stmt,
                    Statement {
                        kind: StatementKind::Assign(
                            snapshot,
                            Rvalue::Use(Operand::Constant(Constant::Enum(
                                nova_types::VariantId {
                                    enumeration: v.enumeration,
                                    index: 1,
                                },
                                vec![Constant::Int32(2)],
                            ))),
                        ),
                        source: original,
                    },
                );
            }
            2 => {
                for block in &mut body.blocks {
                    if let Some(Terminator {
                        kind: TerminatorKind::Match { arms, .. },
                        ..
                    }) = &mut block.terminator
                    {
                        let a = arms[0].1;
                        arms[0].1 = arms[1].1;
                        arms[1].1 = a;
                    }
                }
            }
            _ => {
                if let StatementKind::Assign(_, Rvalue::EnumPayload(receiver, _, _)) =
                    &mut body.blocks[bb].statements[stmt].kind
                {
                    *receiver = Operand::Place(Place(body.parameters[0]));
                }
            }
        }
        assert!(
            validate(&m)
                .iter()
                .any(|e| e.violation == Violation::InactivePayload),
            "change {change}: {:?}",
            validate(&m)
        );
    }
    let mut bad = pass("enum E{A(int);}func f(){let e=E::A(1)}");
    let rv = bad.bodies[0]
        .blocks
        .iter_mut()
        .flat_map(|b| &mut b.statements)
        .find_map(|s| {
            let StatementKind::Assign(_, rv) = &mut s.kind;
            matches!(rv, Rvalue::Enum(..)).then_some(rv)
        })
        .unwrap();
    let Rvalue::Enum(variant, fields) = rv.clone() else {
        panic!()
    };
    *rv = Rvalue::Aggregate(nova_types::StructId(variant.enumeration.0), fields);
    assert!(validate(&bad)
        .iter()
        .any(|e| e.violation == Violation::InvalidType));
    let mut bad = pass(source);
    let rv = bad.bodies[0]
        .blocks
        .iter_mut()
        .flat_map(|b| &mut b.statements)
        .find_map(|s| {
            let StatementKind::Assign(_, rv) = &mut s.kind;
            matches!(rv, Rvalue::EnumPayload(..)).then_some(rv)
        })
        .unwrap();
    let Rvalue::EnumPayload(receiver, variant, at) = rv.clone() else {
        panic!()
    };
    *rv = Rvalue::Project(
        receiver,
        nova_types::FieldId {
            structure: nova_types::StructId(variant.enumeration.0),
            index: at,
        },
    );
    assert!(validate(&bad)
        .iter()
        .any(|e| e.violation == Violation::InvalidType));
    let mut m = pass(source);
    m.enums.values_mut().next().unwrap().variants[0].name = "bad".into();
    assert!(validate(&m)
        .iter()
        .any(|e| e.violation == Violation::InvalidType));
    let mut m = pass(source);
    for b in &mut m.bodies[0].blocks {
        if let Some(Terminator {
            kind: TerminatorKind::Match { arms, .. },
            ..
        }) = &mut b.terminator
        {
            arms.pop();
        }
    }
    assert!(!validate(&m).is_empty());
}
#[test]
fn p14_mixed_enum_constants_convert_validate_and_drop_without_host_recursion() {
    let mut malformed = pass("enum E{A(int);}func main(){let e=E::A(1)}");
    let enumeration = *malformed.enums.keys().next().unwrap();
    std::thread::Builder::new()
        .name(std::thread::current().name().unwrap_or("mir").to_owned())
        .stack_size(64 * 1024)
        .spawn(move || {
            let v = nova_types::VariantId {
                enumeration,
                index: 0,
            };
            let mut value = nova_types::ConstValue::Int32(1);
            for _ in 0..30000 {
                value = nova_types::ConstValue::Enum(v, vec![value]);
            }
            let converted = Constant::from_const(&value);
            drop(value);
            let target = malformed.bodies[0]
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find_map(|s| {
                    let StatementKind::Assign(_, rv) = &mut s.kind;
                    matches!(rv, Rvalue::Enum(..)).then_some(rv)
                })
                .unwrap();
            *target = Rvalue::Use(Operand::Constant(converted));
            assert!(!validate(&malformed).is_empty());
            drop(malformed);
        })
        .unwrap()
        .join()
        .unwrap();
    pass("enum E{A;B((int,bool));}struct P{var e:E}func f(){var p=P(E::A);p.e=E::B((1,true));let t=(p.e,);match t.0{E::A=>{},E::B(x)=>{print(\"{x.0}\")}}}");
}

#[test]
fn p15_sum_certificate_rejects_family_identity_schema_and_tag_forgery() {
    let source="enum User{Some(int);None;}const C:int?=Option::Some(1);func f(a:int?,b:Result<int,bool>)->int{match a{Option::Some(x)=>{return x},none=>{match b{Result::Success(x)=>{return x},Result::Error(_)=>{return 0}}}}}";
    let m = pass(source);
    assert_eq!(m.sums.len(), 2);
    for change in 0..6 {
        let mut m = pass(source);
        let ids = m.sums.keys().copied().collect::<Vec<_>>();
        match change {
            0 => m.sums.get_mut(&ids[0]).unwrap().family = nova_types::SumFamily::Result,
            1 => m.sums.get_mut(&ids[0]).unwrap().arguments[0] = Type::Bool,
            2 => {
                let key = m.sums[&ids[0]].clone();
                m.sums.insert(ids[1], key);
            }
            3 => {
                m.sums.clear();
            }
            4 => {
                let id = *m.enums.keys().find(|id| !m.sums.contains_key(id)).unwrap();
                let key = m.sums[&ids[0]].clone();
                m.sums.insert(id, key);
            }
            _ => {
                m.enums.get_mut(&ids[0]).unwrap().variants.swap(0, 1);
            }
        }
        assert!(
            validate(&m)
                .iter()
                .any(|e| e.violation == Violation::InvalidType),
            "{change}"
        );
    }
    let origin_source = "func f(x:Option<int>){}";
    let mut forged = pass(origin_source);
    let origin = forged
        .sources
        .iter_mut()
        .find(|s| s.span.start() == origin_source.find("Option<int>").unwrap())
        .unwrap();
    origin.span = nova_source::Span::new(
        origin.span.file(),
        origin.span.start() + 1,
        origin.span.end(),
    )
    .unwrap();
    assert!(validate(&forged)
        .iter()
        .any(|e| e.violation == Violation::InvalidType));
    let mut m = pass(source);
    for body in &mut m.bodies {
        for block in &mut body.blocks {
            if let Some(Terminator {
                kind: TerminatorKind::Match { arms, .. },
                ..
            }) = &mut block.terminator
            {
                let a = arms[0].1;
                arms[0].1 = arms[1].1;
                arms[1].1 = a;
            }
        }
    }
    assert!(!validate(&m).is_empty());
}
#[test]
fn p15_deep_sum_constant_gate_and_drop_are_iterative() {
    let mut m = pass("func main(){let x=Option::Some(1)}");
    let eid = *m.sums.keys().next().unwrap();
    std::thread::Builder::new()
        .name(std::thread::current().name().unwrap_or("mir").to_owned())
        .stack_size(64 * 1024)
        .spawn(move || {
            let v = nova_types::VariantId {
                enumeration: eid,
                index: 0,
            };
            let mut c = nova_types::ConstValue::Unit;
            for _ in 0..30000 {
                c = nova_types::ConstValue::Enum(v, vec![c]);
            }
            let value = Constant::from_const(&c);
            drop(c);
            let target = m.bodies[0]
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find_map(|s| {
                    let StatementKind::Assign(_, rv) = &mut s.kind;
                    matches!(rv, Rvalue::Enum(..)).then_some(rv)
                })
                .unwrap();
            *target = Rvalue::Use(Operand::Constant(value));
            assert!(!validate(&m).is_empty());
            drop(m);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn p16_try_snapshot_active_payload_and_error_return_certificates_reject_forgery() {
    let source="func leaf(v:Result<bool,bool>)->Result<bool,bool>{return v}func f(r:Result<bool,bool>)->Result<int,bool>{let x=try leaf(r);return Result::Success(1)}";
    let original = pass(source);
    let bi = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    let dispatch = original.bodies[bi]
        .blocks
        .iter()
        .position(|b| {
            matches!(
                b.terminator.as_ref().unwrap().kind,
                TerminatorKind::Try { .. }
            )
        })
        .unwrap();
    let TerminatorKind::Try {
        snapshot,
        success,
        error,
    } = original.bodies[bi].blocks[dispatch]
        .terminator
        .as_ref()
        .unwrap()
        .kind
    else {
        unreachable!()
    };
    assert!(matches!(
        original.bodies[bi].blocks[error.0]
            .terminator
            .as_ref()
            .unwrap()
            .kind,
        TerminatorKind::Return(_)
    ));
    for forgery in 0..13 {
        let mut m = original.clone();
        let b = &mut m.bodies[bi];
        match forgery {
            0 => {
                b.blocks[dispatch].terminator.as_mut().unwrap().kind = TerminatorKind::Try {
                    snapshot,
                    success: error,
                    error: success,
                };
            }
            1 => {
                b.blocks[dispatch].terminator.as_mut().unwrap().source = b.source;
            }
            2 => {
                b.blocks[error.0].terminator.as_mut().unwrap().kind = TerminatorKind::Goto(success);
            }
            3 => {
                let StatementKind::Assign(_, Rvalue::Enum(_, fields)) =
                    &mut b.blocks[error.0].statements[1].kind
                else {
                    unreachable!()
                };
                fields[0] = Operand::Constant(Constant::Bool(false));
            }
            4 => {
                let StatementKind::Assign(_, Rvalue::Enum(v, _)) =
                    &mut b.blocks[error.0].statements[1].kind
                else {
                    unreachable!()
                };
                v.index = 0;
            }
            5 => {
                let statement = b.blocks[dispatch].statements.last_mut().unwrap();
                let StatementKind::Assign(_, v) = &mut statement.kind;
                *v = Rvalue::Use(Operand::Constant(Constant::Enum(
                    nova_types::VariantId {
                        enumeration: match b.locals[snapshot.0 .0].ty {
                            Type::Enum(e) => e,
                            _ => unreachable!(),
                        },
                        index: 0,
                    },
                    vec![Constant::Bool(true)],
                )));
            }
            6 => {
                let copy = b.blocks[dispatch].statements.last().unwrap().clone();
                b.blocks[success.0].statements.insert(0, copy);
            }
            7 => {
                let StatementKind::Assign(_, Rvalue::EnumPayload(_, v, _)) =
                    &mut b.blocks[success.0].statements[0].kind
                else {
                    unreachable!()
                };
                v.index = 1;
            }
            8 => {
                let StatementKind::Assign(_, Rvalue::EnumPayload(op, _, _)) =
                    &mut b.blocks[error.0].statements[0].kind
                else {
                    unreachable!()
                };
                *op = Operand::Place(Place(b.parameters[0]));
            }
            9 => {
                let block = b
                    .blocks
                    .iter()
                    .find(|b| {
                        matches!(
                            b.terminator.as_ref().unwrap().kind,
                            TerminatorKind::Call { .. }
                        )
                    })
                    .unwrap()
                    .clone();
                b.blocks.push(block);
            }
            10 => b.entry = success,
            11 => {
                b.blocks[dispatch].terminator.as_mut().unwrap().kind =
                    TerminatorKind::Goto(success);
            }
            12 => {
                let StatementKind::Assign(value, _) = b.blocks[success.0].statements[0].kind;
                let source = b.blocks[success.0].statements[0].source;
                b.blocks[success.0].statements.insert(
                    1,
                    Statement {
                        kind: StatementKind::Assign(
                            value,
                            Rvalue::Use(Operand::Constant(Constant::Bool(false))),
                        ),
                        source,
                    },
                );
            }
            _ => unreachable!(),
        }
        assert!(!validate(&m).is_empty(), "accepted forgery {forgery}");
    }
}
#[test]
fn drop_payload_move_is_tied_to_the_checked_pattern_path() {
    let mut module = pass("struct D{let n:int;drop{}}enum E{Pair(D,D)}func main(){match E::Pair(D(1),D(2)){E::Pair(first,_)=>{let n=first.n}}}");
    let path = module
        .bodies
        .iter_mut()
        .flat_map(|body| &mut body.blocks)
        .flat_map(|block| &mut block.statements)
        .find_map(|statement| {
            let StatementKind::Assign(_, value) = &mut statement.kind;
            match value {
                Rvalue::TakePayload(_, path) => Some(path),
                _ => None,
            }
        })
        .expect("owned payload move");
    assert_eq!(path.len(), 1);
    assert_eq!(path[0].1, 0);
    path[0].1 = 1;
    assert!(validate(&module)
        .iter()
        .any(|error| error.violation == Violation::InvalidSource));
}

#[test]
fn p16_flat_try_cfg_is_iterative_and_nested_success_is_typed() {
    pass("func f(r:Result<Result<int8,()>,()>)->Result<int8,()>{let n=try try r;return Result::Success(n)}");
    pass("func f(r:Result<(),()>)->Result<(),()>{try r;return Result::Success(())}");
    std::thread::Builder::new()
        .name(std::thread::current().name().unwrap_or("mir").to_owned())
        .stack_size(256 * 1024)
        .spawn(|| {
            let mut source = String::from("func f(r:Result<int,bool>)->Result<int,bool>{");
            for i in 0..512 {
                source.push_str(&format!("let x{i}=try r;"));
            }
            source.push_str("return Result::Success(0)}");
            let m = pass(&source);
            assert_eq!(
                m.bodies[0]
                    .blocks
                    .iter()
                    .filter(|b| matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Try { .. }
                    ))
                    .count(),
                512
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn p17_public_typed_mapping_forgery_is_rejected_before_mir() {
    let source = "func f(a:int8,b:int8){}func main(){f(b:2,a:1)}";
    let mut db = SourceDatabase::default();
    let file = db.add("api", source.into()).unwrap();
    let l = lex(&db, file).unwrap();
    let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
    let hir = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let resolved = resolve(&hir);
    let mut checked = check(&hir, &resolved).unwrap();
    let id = checked
        .named_calls
        .iter()
        .position(Option::is_some)
        .unwrap();
    checked.named_calls[id]
        .as_mut()
        .unwrap()
        .parameters
        .swap(0, 1);
    assert_eq!(
        nova_mir::lower(&hir, &resolved, &checked, false),
        Err(nova_mir::LoweringError::InvalidAnalysis)
    );
}

#[test]
fn p17_named_call_order_snapshots_and_same_type_cfg_forgery_gate() {
    let source="func a()->int{ return 1 }func b()->int{ return 2 }func sum(left:int,right:int)->int{return left+left+right}func f()->int{return sum(right:b(),left:a())}";
    let original = pass(source);
    assert_eq!(
        execute(&original, "f", vec![]),
        (
            Constant::Int32(4),
            vec!["b".into(), "a".into(), "sum".into()]
        )
    );
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    let block=original.bodies[body].blocks.iter().position(|b|matches!(&b.terminator,Some(Terminator{kind:TerminatorKind::Call {callee: CallTarget::Direct(callee),..},..}) if original.callees[callee.0].name=="sum")).unwrap();
    let mut bad = original.clone();
    let TerminatorKind::Call { arguments, .. } = &mut bad.bodies[body].blocks[block]
        .terminator
        .as_mut()
        .unwrap()
        .kind
    else {
        unreachable!()
    };
    arguments.swap(0, 1);
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    let entry = bad.bodies[body].entry;
    bad.bodies[body].entry = BlockId(block);
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    let first = bad.bodies[body].blocks[entry.0].terminator.clone();
    bad.bodies[body].blocks[block].terminator = first;
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    let statement = bad.bodies[body].blocks[block]
        .statements
        .last()
        .unwrap()
        .clone();
    bad.bodies[body].blocks[block].statements.push(statement);
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    bad.bodies.remove(body);
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    let (target, at) = bad.bodies[body]
        .blocks
        .iter()
        .enumerate()
        .find_map(|(at, b)| b.statements.first().map(|_| (at, 0)))
        .unwrap();
    let StatementKind::Assign(_, value) = &mut bad.bodies[body].blocks[target].statements[at].kind;
    *value = Rvalue::Use(Operand::Constant(Constant::Int32(9)));
    assert!(!validate(&bad).is_empty());
}
#[test]
fn p17_flat_large_parameter_mapping_uses_bounded_host_stack() {
    std::thread::Builder::new()
        .name(std::thread::current().name().unwrap_or("mir").to_owned())
        .stack_size(256 * 1024)
        .spawn(|| {
            let params = (0..1024)
                .map(|i| format!("p{i}:int"))
                .collect::<Vec<_>>()
                .join(",");
            let args = (0..1024)
                .rev()
                .map(|i| format!("p{i}:{i}"))
                .collect::<Vec<_>>()
                .join(",");
            let source = format!(
                "func many({params})->int{{return p0+p1023}}func f()->int{{return many({args})}}"
            );
            let module = pass(&source);
            assert_eq!(execute(&module, "f", vec![]).0, Constant::Int32(1023));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn p18_public_default_values_and_omitted_mapping_forgery_are_rejected() {
    let source = "func sum(a:int=99,b:int=98)->int{return a+b}func main(){sum()}";
    for mutation in 0..3 {
        let mut db = SourceDatabase::default();
        let file = db.add("api", source.into()).unwrap();
        let l = lex(&db, file).unwrap();
        let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
        let hir = nova_hir::lower(&db, &p.arena, p.root).unwrap();
        let resolved = resolve(&hir);
        let mut checked = check(&hir, &resolved).unwrap();
        if mutation == 0 {
            let d = checked.defaults.iter_mut().flatten().next().unwrap();
            let nova_typecheck::ConstEvaluation::Value { value, .. } = &mut d.evaluation else {
                unreachable!()
            };
            *value = nova_types::ConstValue::Int32(97);
        } else {
            let c = checked.named_calls.iter_mut().flatten().next().unwrap();
            if mutation == 1 {
                c.defaults.swap(0, 1)
            } else {
                c.defaults[0].initializer = c.defaults[1].initializer;
            }
        }
        assert_eq!(
            lower(&hir, &resolved, &checked, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p18_defaults_snapshot_order_values_sources_and_cfg_are_certified() {
    let source="func side()->int{return 3}func sum(a:int=99,b:int,c:int=98)->int{return a+b+c}func f()->int{return sum(b:side())}";
    let original = pass(source);
    assert_eq!(
        execute(&original, "f", vec![]),
        (Constant::Int32(200), vec!["side".into(), "sum".into()])
    );
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    let block=original.bodies[body].blocks.iter().position(|b|matches!(&b.terminator,Some(Terminator{kind:TerminatorKind::Call{callee: CallTarget::Direct(callee),..},..})if original.callees[callee.0].name=="sum")).unwrap();
    let at = original.bodies[body].blocks[block]
        .statements
        .iter()
        .position(|s| {
            matches!(
                s.kind,
                StatementKind::Assign(_, Rvalue::Use(Operand::Constant(Constant::Int32(99))))
            )
        })
        .unwrap();
    assert!(
        original.bodies[body].blocks[block].statements[at]
            .source
            .span
            .start()
            < original.bodies[body].source.span.start()
    );
    for mutation in 0..9 {
        let mut bad = original.clone();
        let b = &mut bad.bodies[body];
        match mutation {
            0 => {
                let TerminatorKind::Call { arguments, .. } =
                    &mut b.blocks[block].terminator.as_mut().unwrap().kind
                else {
                    unreachable!()
                };
                arguments.swap(0, 2);
            }
            1 => {
                let StatementKind::Assign(_, v) = &mut b.blocks[block].statements[at].kind;
                *v = Rvalue::Use(Operand::Constant(Constant::Int32(97)));
            }
            2 => b.blocks[block].statements.swap(at, at + 1),
            3 => {
                b.blocks[block].statements[at].source =
                    b.blocks[block].terminator.as_ref().unwrap().source
            }
            4 => {
                b.blocks[block].statements.remove(at);
            }
            5 => {
                let s = b.blocks[block].statements[at].clone();
                b.blocks[block].statements.push(s);
            }
            6 => b.entry = BlockId(block),
            7 => {
                let StatementKind::Assign(place, _) = b.blocks[block].statements[at].kind;
                b.locals[place.0 .0].source = b.source;
            }
            _ => {
                let s = b.blocks[block].statements[at].clone();
                b.blocks[b.entry.0].statements.push(s);
            }
        }
        assert!(!validate(&bad).is_empty(), "mutation {mutation}");
    }
    let source="func leaf()->Result<int,bool>{return Result::Error(true)}func sum(a:int=99,b:int)->int{return a+b}func f()->Result<int,bool>{let x=sum(b:try leaf());return Result::Success(x)}";
    let mut bad = pass(source);
    let b = bad
        .bodies
        .iter_mut()
        .find(|b| b.source.span.start() == source.find("func f()").unwrap())
        .unwrap();
    let target = b
        .blocks
        .iter()
        .position(|b| {
            matches!(
                b.terminator,
                Some(Terminator {
                    kind: TerminatorKind::Call { .. },
                    ..
                })
            ) && b.statements.iter().any(|s| {
                matches!(
                    s.kind,
                    StatementKind::Assign(_, Rvalue::Use(Operand::Constant(Constant::Int32(99))))
                )
            })
        })
        .unwrap();
    let error = b
        .blocks
        .iter_mut()
        .find(|b| {
            matches!(
                b.terminator,
                Some(Terminator {
                    kind: TerminatorKind::Return(_),
                    ..
                })
            )
        })
        .unwrap();
    error.terminator.as_mut().unwrap().kind = TerminatorKind::Goto(BlockId(target));
    assert!(!validate(&bad).is_empty());
}
#[test]
fn p18_flat_defaults_and_omissions_use_bounded_host_stack() {
    std::thread::Builder::new()
        .name(std::thread::current().name().unwrap_or("mir").to_owned())
        .stack_size(256 * 1024)
        .spawn(|| {
            let params = (0..1024)
                .map(|i| format!("p{i}:int={i}"))
                .collect::<Vec<_>>()
                .join(",");
            let module = pass(&format!(
                "func many({params})->int{{return p0+p1023}}func f()->int{{return many()}}"
            ));
            assert_eq!(execute(&module, "f", vec![]).0, Constant::Int32(1023));
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn p19_range_loop_snapshots_advance_jump_and_mutation_certificates() {
    let source="func end()->int{return 4}func f()->int{var bound=1;var total=0;for i in bound until end(){bound=0;if i==2{continue}total=total+i}loop{total=total+1;break}return total}";
    let original = pass(source);
    assert_eq!(execute(&original, "f", vec![]).0, Constant::Int32(5));
    let b = body_named(&original, "f");
    assert!(b.locals.iter().any(|l| l.definition.is_none()
        && &source[l.source.span.start()..l.source.span.end()] == "bound"));
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    let guard = b
        .blocks
        .iter()
        .position(|b| {
            b.statements.iter().any(|s| {
                matches!(
                    s.kind,
                    StatementKind::Assign(_, Rvalue::Binary(Symbol::Less, _, _))
                )
            })
        })
        .unwrap();
    for mutation in 0..8 {
        let mut bad = original.clone();
        let b = &mut bad.bodies[body];
        match mutation {
            0 => b.entry = BlockId(guard),
            1 => {
                let TerminatorKind::Branch {
                    then_block,
                    else_block,
                    ..
                } = &mut b.blocks[guard].terminator.as_mut().unwrap().kind
                else {
                    unreachable!()
                };
                std::mem::swap(then_block, else_block);
            }
            2 => {
                let s = b.blocks[guard].statements.first_mut().unwrap();
                let StatementKind::Assign(_, v) = &mut s.kind;
                *v = Rvalue::Use(Operand::Constant(Constant::Bool(true)));
            }
            3 => {
                let s = b.blocks[guard].statements[0].clone();
                b.blocks[b.entry.0].statements.push(s);
            }
            4 => {
                b.blocks[guard].statements[0].source = b.source;
            }
            5 => {
                let t = b.blocks[guard].terminator.clone();
                b.blocks[b.entry.0].terminator = t;
            }
            6 => b.locals[0].source = b.source,
            _ => {
                let i = b
                    .blocks
                    .iter()
                    .position(|b| {
                        b.statements.iter().any(|s| {
                            matches!(
                                s.kind,
                                StatementKind::Assign(_, Rvalue::Binary(Symbol::Plus, _, _))
                            )
                        })
                    })
                    .unwrap();
                b.blocks[i].statements.clear();
            }
        }
        assert!(!validate(&bad).is_empty(), "mutation {mutation}");
    }
    let original = pass(
        "func f()->int{var n=0;for i in 2147483647 through 2147483647{n=n+1;continue}return n}",
    );
    assert_eq!(execute(&original, "f", vec![]).0, Constant::Int32(1));
    let b = body_named(&original, "f");
    let at = b
        .blocks
        .iter()
        .position(|b| {
            b.statements.iter().any(|s| {
                matches!(
                    s.kind,
                    StatementKind::Assign(_, Rvalue::Binary(Symbol::EqualEqual, _, _))
                )
            })
        })
        .unwrap();
    let mut bad = original.clone();
    let b = &mut bad.bodies[0];
    let TerminatorKind::Branch {
        then_block,
        else_block,
        ..
    } = &mut b.blocks[at].terminator.as_mut().unwrap().kind
    else {
        unreachable!()
    };
    std::mem::swap(then_block, else_block);
    assert!(!validate(&bad).is_empty());
}
#[test]
fn p19_public_range_metadata_and_try_bypass_are_rejected() {
    let mut sources = SourceDatabase::default();
    let file = sources
        .add("api", "func f(){for i in 0 until 3{}}".into())
        .unwrap();
    let lexed = lex(&sources, file).unwrap();
    let p = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &p.arena, p.root).unwrap();
    let res = resolve(&hir);
    for mutation in 0..3 {
        let mut bad = check(&hir, &res).unwrap();
        let range = bad.ranges.iter_mut().find(|r| r.is_some()).unwrap();
        match mutation {
            0 => *range = None,
            1 => range.as_mut().unwrap().binder = nova_resolve::DefId(0),
            _ => range.as_mut().unwrap().ty = bad.types.intern(Type::Bool),
        }
        assert_eq!(
            lower(&hir, &res, &bad, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
    let original=pass("func leaf()->Result<int,bool>{return Result::Error(true)}func f()->Result<int,bool>{for i in try leaf() until 3 {}return Result::Success(7)}");
    let mut bad = original.clone();
    let b = bad
        .bodies
        .iter_mut()
        .find(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    let header = b
        .blocks
        .iter()
        .position(|b| {
            b.statements.iter().any(|s| {
                matches!(
                    s.kind,
                    StatementKind::Assign(_, Rvalue::Binary(Symbol::Less, _, _))
                )
            })
        })
        .unwrap();
    let error = b
        .blocks
        .iter_mut()
        .find(|b| {
            matches!(
                b.terminator,
                Some(Terminator {
                    kind: TerminatorKind::Return(_),
                    ..
                })
            )
        })
        .unwrap();
    error.terminator.as_mut().unwrap().kind = TerminatorKind::Goto(BlockId(header));
    assert!(!validate(&bad).is_empty());
}
#[test]
fn p19_flat_loops_small_host_stack_and_cfg_fixed_point() {
    std::thread::Builder::new()
        .name(std::thread::current().name().unwrap_or("mir").to_owned())
        .stack_size(256 * 1024)
        .spawn(|| {
            let m = pass(&format!(
                "func f()->int{{var total=0;{}return total}}",
                "for i in 0 until 1 {total=total+i}loop{break}".repeat(256)
            ));
            assert_eq!(
                execute_with_fuel(&m, "f", vec![], 10000).0,
                Constant::Int32(0)
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn p20_exists_predicate_snapshot_direction_source_effect_and_cfg_gates() {
    let original = pass("func f(value:int?)->bool{print(\"once\");return value exists}");
    let b = body_named(&original, "f");
    let Type::Enum(enumeration) = original.callees[b.callee.0].parameters[0] else {
        panic!()
    };
    for (index, payload, expected) in [
        (0, vec![Constant::Int32(0)], true),
        (0, vec![Constant::Int32(-1)], true),
        (1, vec![], false),
    ] {
        let result = execute(
            &original,
            "f",
            vec![Constant::Enum(
                nova_types::VariantId { enumeration, index },
                payload,
            )],
        );
        assert_eq!(result, (Constant::Bool(expected), vec!["print".into()]));
    }
    assert!(!b
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .any(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::EnumPayload(..)))));
    let dispatch = b
        .blocks
        .iter()
        .position(|b| {
            matches!(
                b.terminator,
                Some(Terminator {
                    kind: TerminatorKind::Match { .. },
                    ..
                })
            )
        })
        .unwrap();
    let body_index = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    for mutation in 0..8 {
        let mut bad = original.clone();
        let b = &mut bad.bodies[body_index];
        match mutation {
            0 => {
                let TerminatorKind::Match { arms, .. } =
                    &mut b.blocks[dispatch].terminator.as_mut().unwrap().kind
                else {
                    panic!()
                };
                let target = arms[0].1;
                arms[0].1 = arms[1].1;
                arms[1].1 = target;
            }
            1 => {
                let statement = b
                    .blocks
                    .iter_mut()
                    .flat_map(|b| &mut b.statements)
                    .find(|s| {
                        matches!(
                            s.kind,
                            StatementKind::Assign(
                                _,
                                Rvalue::Use(Operand::Constant(Constant::Bool(true)))
                            )
                        )
                    })
                    .unwrap();
                let StatementKind::Assign(_, value) = &mut statement.kind;
                *value = Rvalue::Use(Operand::Constant(Constant::Bool(false)));
            }
            2 => {
                let TerminatorKind::Match { scrutinee, .. } =
                    &mut b.blocks[dispatch].terminator.as_mut().unwrap().kind
                else {
                    panic!()
                };
                *scrutinee = Operand::Constant(Constant::Enum(
                    nova_types::VariantId {
                        enumeration,
                        index: 1,
                    },
                    vec![],
                ));
            }
            3 => b.entry = BlockId(dispatch),
            4 => b.blocks[dispatch].terminator.as_mut().unwrap().source = b.source,
            5 => b.blocks[dispatch].statements.clear(),
            6 => {
                let source = b.source;
                b.locals
                    .iter_mut()
                    .find(|l| l.definition.is_none())
                    .unwrap()
                    .source = source;
            }
            _ => {
                let statement = b.blocks[dispatch].statements.last().unwrap().clone();
                b.blocks[dispatch].statements.push(statement);
            }
        }
        assert!(!validate(&bad).is_empty(), "mutation {mutation}");
    }
    let mut bad = original.clone();
    bad.sums.get_mut(&enumeration).unwrap().family = nova_types::SumFamily::Result;
    assert!(!validate(&bad).is_empty());
}
#[test]
fn p20_exists_public_typed_forgery_try_bypass_and_flat_stack() {
    let mut db = SourceDatabase::default();
    let file = db
        .add(
            "api",
            "func f(value:int?)->bool{return value exists}".into(),
        )
        .unwrap();
    let l = lex(&db, file).unwrap();
    let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let res = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, nova_hir::HirKind::Exists { .. }))
        .unwrap();
    for mutation in 0..2 {
        let mut c = check(&h, &res).unwrap();
        if mutation == 0 {
            c.type_table[id] = c.types.intern(Type::Int32)
        } else {
            c.sums.values_mut().next().unwrap().family = nova_types::SumFamily::Result
        }
        assert_eq!(
            lower(&h, &res, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
    let original=pass("func leaf()->Result<int?,bool>{return Result::Error(true)}func f()->Result<bool,bool>{let b=(try leaf()) exists;return Result::Success(b)}");
    let mut bad = original.clone();
    let b = bad
        .bodies
        .iter_mut()
        .find(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    let target = b
        .blocks
        .iter()
        .find_map(|b| {
            if let Some(Terminator {
                kind: TerminatorKind::Try { success, .. },
                ..
            }) = b.terminator
            {
                Some(success)
            } else {
                None
            }
        })
        .unwrap();
    let error = b
        .blocks
        .iter_mut()
        .find(|b| {
            matches!(
                b.terminator,
                Some(Terminator {
                    kind: TerminatorKind::Return(_),
                    ..
                })
            )
        })
        .unwrap();
    error.terminator.as_mut().unwrap().kind = TerminatorKind::Goto(target);
    assert!(!validate(&bad).is_empty());
    std::thread::Builder::new()
        .name(std::thread::current().name().unwrap_or("mir").to_owned())
        .stack_size(256 * 1024)
        .spawn(|| {
            let m = pass(&format!(
                "func f(value:int?){{{}}}",
                (0..512)
                    .map(|i| format!("let b{i}=value exists;"))
                    .collect::<String>()
            ));
            assert_eq!(
                body_named(&m, "f")
                    .blocks
                    .iter()
                    .filter(|b| matches!(
                        b.terminator,
                        Some(Terminator {
                            kind: TerminatorKind::Match { .. },
                            ..
                        })
                    ))
                    .count(),
                512
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn p21_alias_canonical_mir_has_no_runtime_alias_declaration_or_effect() {
    let m=pass("type A=int8;type Maybe=A?;type Reply=Result<Maybe,bool>;const C:A=7;func f(x:A=C)->Reply{return Result::Success(Option::Some(x))}func main(){let a:Maybe=none;let b=a exists;match f(){Result::Success(v)=>{print(\"{v exists}\")},Result::Error(_)=>{}}}");
    assert_eq!(m.bodies.len(), 2);
    assert_eq!(m.callees.len(), 3);
    assert_eq!(m.sums.len(), 2);
    for body in &m.bodies {
        assert!(body
            .locals
            .iter()
            .all(|l| !matches!(l.ty, Type::Error | Type::Function)));
    }
    assert!(validate(&m).is_empty());
}
#[test]
fn p21_alias_checked_and_resolution_metadata_forgeries_are_rejected() {
    let mut db = SourceDatabase::default();
    let f = db
        .add("a.nova", "type A=int8;func main(){let a:A=7}".into())
        .unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let c = check(&h, &r).unwrap();
    assert!(!c.has_errors());
    let def = *c.aliases.keys().next().unwrap();
    for kind in 0..3 {
        let mut c = check(&h, &r).unwrap();
        let wrong = c.types.intern(Type::Bool);
        match kind {
            0 => {
                c.aliases.insert(def, wrong);
            }
            1 => c.definition_types[def] = wrong,
            _ => {
                c.aliases.clear();
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
    let mut bad = resolve(&h);
    bad.definitions[def].kind = nova_resolve::DefinitionKind::Enum(h.items().next().unwrap());
    assert_eq!(
        check(&h, &bad),
        Err(nova_typecheck::CheckError::InvalidResolution)
    );
}

#[test]
fn p22_method_main_is_not_entry_and_receiver_snapshot_proof_survives_forgery() {
    let source="struct P{let x:int;func main(self)->int{return self.x};func f(self,n:int=2)->int{return self.x+n}}func main(){let p=P(3);let x=p.f()}";
    let module = pass(source);
    let entry = CalleeId(
        module
            .callees
            .iter()
            .position(|c| Some(c.definition) == module.entry_definition())
            .unwrap(),
    );
    assert!(module.callees[entry.0].parameters.is_empty());
    let main = body_named(&module, "main");
    // The method main has a receiver; the executable root has no parameters.
    assert_eq!(main.parameters.len(), 1);
    let index = module
        .bodies
        .iter()
        .position(|b| b.callee == entry)
        .unwrap();
    let mut bad = pass(source);
    let statement = bad.bodies[index]
        .blocks
        .iter_mut()
        .flat_map(|b| &mut b.statements)
        .find(|s| {
            matches!(
                s.kind,
                StatementKind::Assign(_, Rvalue::Use(Operand::Place(_)))
            )
        })
        .unwrap();
    let StatementKind::Assign(_, ref mut value) = statement.kind;
    *value = Rvalue::Use(Operand::Constant(Constant::Int32(3)));
    assert!(!validate(&bad).is_empty());
    let mut bad = pass(source);
    let call = bad.bodies[index]
        .blocks
        .iter_mut()
        .filter_map(|b| b.terminator.as_mut())
        .find(|t| matches!(t.kind, TerminatorKind::Call { .. }))
        .unwrap();
    if let TerminatorKind::Call { arguments, .. } = &mut call.kind {
        arguments.swap(0, 1);
    }
    assert!(!validate(&bad).is_empty());
}

#[test]
fn p22_method_owner_binding_and_static_callee_tables_cannot_be_forged() {
    let source =
        "struct P{let x:int;func f(self)->int{return self.x}}func main(){let p=P(2);let x=p.f()}";
    let mut db = SourceDatabase::default();
    let file = db.add("method.nova", source.into()).unwrap();
    let l = lex(&db, file).unwrap();
    let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
    let hir = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let mut resolved = resolve(&hir);
    let mut checked = check(&hir, &resolved).unwrap();
    let projection = checked
        .method_callees
        .iter()
        .position(Option::is_some)
        .unwrap();
    checked.method_callees[projection] = Some(nova_resolve::DefId(0));
    assert!(lower(&hir, &resolved, &checked, false).is_err());
    let method = *resolved.method_owners.keys().next().unwrap();
    resolved
        .method_owners
        .insert(method, nova_resolve::DefId(0));
    assert!(check(&hir, &resolved).is_err());
    let mut module = pass(source);
    let body = module
        .bodies
        .iter_mut()
        .find(|b| module.callees[b.callee.0].name == "f")
        .unwrap();
    let t = body
        .blocks
        .iter_mut()
        .filter_map(|b| b.terminator.as_mut())
        .find(|t| matches!(t.kind, TerminatorKind::Return(_)))
        .unwrap();
    t.kind = TerminatorKind::Return(Operand::Constant(Constant::Int32(7)));
    assert!(!validate(&module).is_empty());
}

#[test]
fn p23_typed_field_mapping_and_argument_identity_forgery_are_rejected() {
    let mut db = SourceDatabase::default();
    let file = db
        .add(
            "api",
            "struct P{let x:int;let y:int}func main(){let p=P(y:2,x:1)}".into(),
        )
        .unwrap();
    let l = lex(&db, file).unwrap();
    let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
    let hir = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let resolved = resolve(&hir);
    let original = check(&hir, &resolved).unwrap();
    let id = original
        .named_constructors
        .iter()
        .position(Option::is_some)
        .unwrap();
    for change in 0..5 {
        let mut c = check(&hir, &resolved).unwrap();
        let m = c.named_constructors[id].as_mut().unwrap();
        match change {
            0 => m.fields.swap(0, 1),
            1 => m.fields[0].index = usize::MAX,
            2 => m.fields[0].structure = nova_types::StructId(usize::MAX),
            3 => m.arguments.swap(0, 1),
            _ => m.structure = nova_types::StructId(usize::MAX),
        };
        assert_eq!(
            lower(&hir, &resolved, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
    let mut c = check(&hir, &resolved).unwrap();
    c.named_constructors[id] = None;
    assert_eq!(
        lower(&hir, &resolved, &c, false),
        Err(LoweringError::InvalidAnalysis)
    );
}
#[test]
fn p23_same_type_aggregate_operands_effect_snapshots_and_source_cannot_be_forged() {
    let source = r#"struct P{let x:int;let y:int}func a()->int{return 1}func b()->int{return 2}func main(){let p=P(y:b(),x:a());print("{p.x}/{p.y}")}"#;
    let original = pass(source);
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "main")
        .unwrap();
    let (block, at) = original.bodies[body]
        .blocks
        .iter()
        .enumerate()
        .find_map(|(b, block)| {
            block
                .statements
                .iter()
                .position(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Aggregate(_, _))))
                .map(|a| (b, a))
        })
        .unwrap();
    for change in 0..5 {
        let mut bad = original.clone();
        match change {
            0 => {
                let StatementKind::Assign(_, Rvalue::Aggregate(_, fields)) =
                    &mut bad.bodies[body].blocks[block].statements[at].kind
                else {
                    unreachable!()
                };
                fields.swap(0, 1)
            }
            1 => {
                let snapshot = bad.bodies[body].blocks[block].statements[at - 1].clone();
                bad.bodies[body].blocks[block]
                    .statements
                    .insert(at, snapshot)
            }
            2 => bad.bodies[body].blocks[block].statements[at].source = bad.bodies[body].source,
            3 => {
                let call = bad.bodies[body]
                    .blocks
                    .iter()
                    .position(|b| {
                        matches!(
                            b.terminator.as_ref().map(|t| &t.kind),
                            Some(TerminatorKind::Call { .. })
                        )
                    })
                    .unwrap();
                let first = bad.bodies[body].blocks[call].terminator.clone();
                bad.bodies[body].blocks[block].terminator = first
            }
            _ => {
                bad.bodies.remove(body);
            }
        };
        assert!(!validate(&bad).is_empty());
    }
}
#[test]
fn p23_constructor_try_error_cfg_and_named_values_have_independent_proof() {
    let original=pass("struct P{let x:int;let y:int}func fetch()->Result<int,int>{return Result::Error(1)}func later()->int{return 2}func relay()->Result<int,int>{let p=P(y:try fetch(),x:later());return Result::Success(p.x)}func main(){}");
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "relay")
        .unwrap();
    let mut bad = original.clone();
    let success = bad.bodies[body]
        .blocks
        .iter()
        .position(|b| {
            b.statements
                .iter()
                .any(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Aggregate(_, _))))
        })
        .unwrap();
    bad.bodies[body].entry = BlockId(success);
    assert!(!validate(&bad).is_empty());
}

#[test]
fn p23_1024_named_storage_fields_lower_with_complete_snapshot_proof() {
    let fields = (0..1024)
        .map(|i| format!("let f{i}:()"))
        .collect::<Vec<_>>()
        .join(";");
    let arguments = (0..1024)
        .rev()
        .map(|i| format!("f{i}:()"))
        .collect::<Vec<_>>()
        .join(",");
    let module = pass(&format!(
        "struct P{{{fields}}}func main(){{let p=P({arguments})}}"
    ));
    let body = body_named(&module, "main");
    let aggregate = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .find_map(|s| {
            if let StatementKind::Assign(_, Rvalue::Aggregate(_, operands)) = &s.kind {
                Some(operands)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(aggregate.len(), 1024);
}

#[test]
fn p24_recursive_checked_plan_kind_type_order_and_root_deletion_are_rejected() {
    let text = "func f(v:(bool,bool)){match v{(true,_)=>{},(false,_)=>{}}}func main(){}";
    for change in 0..4 {
        let mut db = SourceDatabase::default();
        let file = db.add("p24", text.into()).unwrap();
        let l = lex(&db, file).unwrap();
        let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
        let hir = nova_hir::lower(&db, &p.arena, p.root).unwrap();
        let resolved = resolve(&hir);
        let mut c = check(&hir, &resolved).unwrap();
        let tuple = c
            .recursive_patterns
            .iter()
            .position(|p| {
                p.as_ref().is_some_and(|p| {
                    matches!(p.kind, nova_typecheck::RecursivePatternKind::Tuple(_))
                })
            })
            .unwrap();
        match change {
            0 => c.recursive_patterns[tuple]
                .as_mut()
                .unwrap()
                .children
                .reverse(),
            1 => c.recursive_patterns[tuple].as_mut().unwrap().ty = Type::Bool,
            2 => c.recursive_patterns[tuple] = None,
            _ => c.nested_matches.clear(),
        }
        assert_eq!(
            lower(&hir, &resolved, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
fn p24_mir_program() -> Module {
    pass("func f(v:(Option<int>,Option<int>))->int{match v{(Option::Some(a),Option::Some(b))=>{return a-b},_=>{return 0}}}func main(){print(\"{f((Option::Some(7),Option::Some(2)))}\")}")
}
#[test]
fn p24_same_type_recursive_payload_path_and_tag_effect_forgery_rejected() {
    let original = p24_mir_program();
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    let payloads = original.bodies[body]
        .blocks
        .iter()
        .enumerate()
        .flat_map(|(b, block)| {
            block
                .statements
                .iter()
                .enumerate()
                .filter_map(move |(s, statement)| {
                    matches!(
                        statement.kind,
                        StatementKind::Assign(_, Rvalue::EnumPayload(..))
                    )
                    .then_some((b, s))
                })
        })
        .collect::<Vec<_>>();
    assert_eq!(payloads.len(), 2);
    let operand = match &original.bodies[body].blocks[payloads[1].0].statements[payloads[1].1].kind
    {
        StatementKind::Assign(_, Rvalue::EnumPayload(op, ..)) => op.clone(),
        _ => panic!(),
    };
    let mut bad = original.clone();
    if let StatementKind::Assign(_, Rvalue::EnumPayload(op, ..)) =
        &mut bad.bodies[body].blocks[payloads[0].0].statements[payloads[0].1].kind
    {
        *op = operand;
    }
    assert!(validate(&bad)
        .iter()
        .any(|e| e.violation == Violation::InvalidBody));
    let mut bad = original.clone();
    let block = bad.bodies[body]
        .blocks
        .iter_mut()
        .find(|b| {
            matches!(
                b.terminator.as_ref().map(|t| &t.kind),
                Some(TerminatorKind::Match { .. })
            )
        })
        .unwrap();
    if let TerminatorKind::Match { arms, .. } = &mut block.terminator.as_mut().unwrap().kind {
        let target = arms[0].1;
        arms[0].1 = arms[1].1;
        arms[1].1 = target;
    }
    assert!(!validate(&bad).is_empty());
    let mut bad = original.clone();
    bad.bodies[body].entry = BlockId(payloads[0].0);
    assert!(validate(&bad)
        .iter()
        .any(|e| e.violation == Violation::InactivePayload));
}
#[test]
fn p24_snapshot_source_same_type_projection_sink_and_body_proof() {
    let original = p24_mir_program();
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    for change in 0..5 {
        let mut bad = original.clone();
        match change {
            0 => {
                let statement = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .flat_map(|b| &mut b.statements)
                    .find(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Project(..))))
                    .unwrap();
                if let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut statement.kind {
                    field.index = 1 - field.index;
                }
            }
            1 => {
                let statement = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .flat_map(|b| &mut b.statements)
                    .find(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::EnumPayload(..))))
                    .unwrap();
                statement.source = original.bodies[body].source;
            }
            2 => {
                let entry = bad.bodies[body].entry;
                bad.bodies[body].blocks[entry.0]
                    .terminator
                    .as_mut()
                    .unwrap()
                    .kind = TerminatorKind::Unreachable;
            }
            3 => {
                bad.bodies.remove(body);
            }
            _ => {
                let entry = bad.bodies[body].entry;
                let snapshot = bad.bodies[body].blocks[entry.0]
                    .statements
                    .last()
                    .unwrap()
                    .clone();
                bad.bodies[body].blocks[entry.0].statements.push(snapshot);
            }
        }
        assert!(!validate(&bad).is_empty(), "change {change}");
    }
}

#[test]
fn p25_checked_guard_condition_arm_body_keyword_deletion_rejected() {
    let source =
        "func g(v:bool)->bool{return v}func main(){match (true,true){(a,b) if g(a)=>{},_=>{}}}";
    for change in 0..6 {
        let mut db = SourceDatabase::default();
        let file = db.add("p25", source.into()).unwrap();
        let l = lex(&db, file).unwrap();
        let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
        let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
        let r = resolve(&h);
        let mut c = check(&h, &r).unwrap();
        let arm = c.guards.iter().position(Option::is_some).unwrap();
        match change {
            0 => c.guards[arm] = None,
            1 => c.guards[arm].as_mut().unwrap().condition = c.guards[arm].unwrap().pattern,
            2 => c.guards[arm].as_mut().unwrap().body = c.guards[arm].unwrap().condition,
            3 => c.guards[arm].as_mut().unwrap().keyword = h.nodes()[0].span,
            4 => {
                let guard = c.guards[arm].take().unwrap();
                c.guards[arm - 1] = Some(guard)
            }
            _ => {
                let node = c.guards[arm].unwrap().node;
                c.type_table[node.0] = c.types.intern(Type::Int32)
            }
        };
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}

#[test]
fn p25_guard_cfg_effect_false_branch_snapshot_and_inactive_payload_forgery() {
    let original=pass("func g(v:bool)->bool{print(\"guard\");return v}func f(x:Option<bool>){match x{Option::Some(flag) if g(flag)=>{print(\"body\")},_=>{print(\"fallback\")}}}func main(){f(none)}");
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "f")
        .unwrap();
    for change in 0..5 {
        let mut bad = original.clone();
        let branch = bad.bodies[body]
            .blocks
            .iter()
            .position(|b| {
                matches!(
                    b.terminator.as_ref().map(|t| &t.kind),
                    Some(TerminatorKind::Branch { .. })
                )
            })
            .unwrap();
        match change {
            0 => {
                if let TerminatorKind::Branch {
                    then_block,
                    else_block,
                    ..
                } = &mut bad.bodies[body].blocks[branch]
                    .terminator
                    .as_mut()
                    .unwrap()
                    .kind
                {
                    std::mem::swap(then_block, else_block);
                }
            }
            1 => {
                let call = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .find(|b| {
                        matches!(
                            b.terminator.as_ref().map(|t| &t.kind),
                            Some(TerminatorKind::Call { .. })
                        )
                    })
                    .unwrap();
                if let TerminatorKind::Call { target, .. } =
                    &mut call.terminator.as_mut().unwrap().kind
                {
                    *target = BlockId(branch + 1)
                }
            }
            2 => {
                let entry = bad.bodies[body].entry;
                let snapshot = bad.bodies[body].blocks[entry.0]
                    .statements
                    .last()
                    .unwrap()
                    .clone();
                bad.bodies[body].blocks[entry.0].statements.push(snapshot);
            }
            3 => {
                let payload = bad.bodies[body]
                    .blocks
                    .iter()
                    .position(|b| {
                        b.statements.iter().any(|s| {
                            matches!(s.kind, StatementKind::Assign(_, Rvalue::EnumPayload(..)))
                        })
                    })
                    .unwrap();
                bad.bodies[body].entry = BlockId(payload);
            }
            _ => {
                bad.bodies.remove(body);
            }
        }
        assert!(!validate(&bad).is_empty(), "forgery {change}");
    }
}

#[test]
fn p26_checked_binding_plan_pattern_initializer_annotation_deletion_rejected() {
    let source = "func main(){let(a,b):(int8,bool)=(7,true);print(\"{a}/{b}\")}";
    for change in 0..6 {
        let mut db = SourceDatabase::default();
        let file = db.add("api", source.into()).unwrap();
        let l = lex(&db, file).unwrap();
        let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
        let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
        let r = resolve(&h);
        let mut c = check(&h, &r).unwrap();
        let id = c
            .destructuring_bindings
            .iter()
            .position(Option::is_some)
            .unwrap();
        let plan = c.destructuring_bindings[id].unwrap();
        match change {
            0 => c.destructuring_bindings[id] = None,
            1 => c.destructuring_bindings[id].as_mut().unwrap().initializer = plan.pattern,
            2 => c.destructuring_bindings[id].as_mut().unwrap().annotation = None,
            3 => c.destructuring_bindings[id].as_mut().unwrap().equals = plan.keyword,
            4 => c.recursive_patterns[plan.pattern.0]
                .as_mut()
                .unwrap()
                .children
                .reverse(),
            _ => c.destructuring_bindings[id].as_mut().unwrap().pattern = plan.initializer,
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p26_mir_snapshot_same_type_paths_tag_proof_and_body_forgery_rejected() {
    let original=pass("enum E{One((int8,int8))}func make()->E{print(\"init\");return E::One((1,2))}func main(){let E::One((a,b))=make();print(\"{a}/{b}\")}");
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "main")
        .unwrap();
    for change in 0..6 {
        let mut bad = original.clone();
        match change {
            0 => {
                let s = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .flat_map(|b| &mut b.statements)
                    .find(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Project(..))))
                    .unwrap();
                if let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut s.kind {
                    field.index = 1 - field.index;
                }
            }
            1 => {
                let entry = bad.bodies[body].entry;
                bad.bodies[body].blocks[entry.0]
                    .terminator
                    .as_mut()
                    .unwrap()
                    .kind = TerminatorKind::Unreachable;
            }
            2 => {
                let payload = bad.bodies[body]
                    .blocks
                    .iter()
                    .position(|b| {
                        b.statements.iter().any(|s| {
                            matches!(s.kind, StatementKind::Assign(_, Rvalue::EnumPayload(..)))
                        })
                    })
                    .unwrap();
                bad.bodies[body].entry = BlockId(payload);
            }
            3 => {
                let b = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .find(|b| !b.statements.is_empty())
                    .unwrap();
                b.statements.remove(0);
            }
            4 => {
                bad.bodies.remove(body);
            }
            _ => {
                let b = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .find(|b| !b.statements.is_empty())
                    .unwrap();
                b.statements.push(b.statements[0].clone());
            }
        }
        assert!(!validate(&bad).is_empty(), "forgery {change}");
    }
}
#[test]
fn p26_discard_has_no_local_and_unit_call_is_preserved() {
    let m=pass("func make()->(int8,bool){print(\"init\");return (7,true)}func unit(){print(\"unit\")}func main(){let(_,_)=make();let ()=unit()}");
    let b = m
        .bodies
        .iter()
        .find(|b| m.callees[b.callee.0].name == "main")
        .unwrap();
    assert_eq!(
        b.locals
            .iter()
            .filter(|l| matches!(l.ty, Type::Int8 | Type::Bool))
            .count(),
        0
    );
    assert_eq!(
        b.blocks
            .iter()
            .filter(|b| matches!(
                b.terminator.as_ref().map(|t| &t.kind),
                Some(TerminatorKind::Call { .. })
            ))
            .count(),
        2
    );
}

fn specialize_visitor(source: &str) -> Module {
    let mut sources = SourceDatabase::default();
    let file = sources.add("visitor.nova", source.into()).unwrap();
    let lexed = lex(&sources, file).unwrap();
    let parsed = parse(&sources, file, &normalize_ends(&lexed.tokens)).unwrap();
    let hir = nova_hir::lower(&sources, &parsed.arena, parsed.root).unwrap();
    let analysis = nova_typecheck::specialize(hir).unwrap();
    let mir = lower(
        &analysis.module,
        &analysis.resolved,
        &analysis.checked,
        false,
    )
    .unwrap();
    assert!(validate(&mir).is_empty());
    mir
}

fn direct_calls(body: &Body) -> Vec<CalleeId> {
    body.blocks
        .iter()
        .filter_map(|block| match block.terminator.as_ref()?.kind {
            TerminatorKind::Call {
                callee: CallTarget::Direct(callee),
                ..
            } => Some(callee),
            _ => None,
        })
        .collect::<Vec<_>>()
}

#[test]
fn recursive_visitor_calls_its_own_lifted_body() {
    let mir = specialize_visitor(
        "
        func apply(n:int, action:func(int)->void) {
            if n>0 { action(n); apply(n-1, action) }
        }
        func main() {
            var total=0
            let add=lambda[change total](x:int)=>{total=total+x}
            apply(100, add)
        }",
    );
    let entry_calls = direct_calls(body_named(&mir, "main"));
    let [target] = entry_calls.as_slice() else {
        panic!("unexpected calls: {entry_calls:?}")
    };
    let lifted = mir
        .bodies
        .iter()
        .find(|body| body.callee == *target)
        .unwrap();
    assert_eq!(direct_calls(lifted), [*target]);
}

#[test]
fn mutual_visitor_cycle_reuses_each_lifted_function() {
    let mir = specialize_visitor(
        "
        func a(n:int, op:func(int)->void) { if n>0 {op(n); b(op,n-1)} }
        func b(next:func(int)->void,n:int) { if n>0 {c(n-1,next)} }
        func c(n:int,cb:func(int)->void) {a(op:cb,n:n)}
        func main() {
            var total=0
            let add=lambda[change total](x:int)=>{total=total+x}
            a(100, add)
        }",
    );
    let mut body = body_named(&mir, "main");
    let mut chain = Vec::new();
    for _ in 0..4 {
        let calls = direct_calls(body);
        let [target] = calls.as_slice() else {
            panic!("unexpected calls: {calls:?}")
        };
        chain.push(*target);
        body = mir.bodies.iter().find(|b| b.callee == *target).unwrap();
    }
    assert_ne!(chain[0], chain[1]);
    assert_ne!(chain[1], chain[2]);
    assert_ne!(chain[0], chain[2]);
    assert_eq!(chain[0], chain[3]);
}

#[test]
fn map_iteration_rejects_reordered_capture_parameters() {
    let source = "func sum(m:Map<int,int>,n:int){var x=0;let cb=lambda[change x,n](k:int,v:int)=>{x=x+n+v};m.forEach(cb)}";
    let mut mir = specialize_visitor(source);
    let fields = mir
        .bodies
        .iter_mut()
        .flat_map(|body| &mut body.blocks)
        .flat_map(|block| &mut block.statements)
        .find_map(|stmt| match &mut stmt.kind {
            StatementKind::Assign(_, Rvalue::ForEach(_, _, fields)) if fields.len() == 2 => {
                Some(fields)
            }
            _ => None,
        })
        .unwrap();
    fields.swap(0, 1);
    assert!(validate(&mir)
        .iter()
        .any(|error| error.violation == Violation::InvalidType));
}

#[test]
fn map_iteration_checks_callback_signature_after_lowering() {
    let mut module=pass("func a(k:int,v:bool){} func b(k:int,v:int){} func main(){let x:Map<int,bool>=Map::new();let y:Map<int,int>=Map::new();x.forEach(a);y.forEach(b)}");
    let mut visitors = module
        .bodies
        .iter_mut()
        .flat_map(|body| &mut body.blocks)
        .flat_map(|block| &mut block.statements)
        .filter_map(|statement| match &mut statement.kind {
            StatementKind::Assign(_, Rvalue::ForEach(_, visitor, _)) => Some(visitor),
            _ => None,
        });
    let first = visitors.next().unwrap().clone();
    *visitors.next().unwrap() = first;
    assert!(validate(&module)
        .iter()
        .any(|error| error.violation == Violation::InvalidType));
}

#[test]
fn map_updates_reject_swapped_key_and_value_types() {
    let mut module=pass("func main(){var m:Map<int,bool>=Map::new();let previous=m.insert(4,true);let removed=m.remove(4)}");
    assert_eq!(module.dump().matches("MapUpdate(").count(), 2);
    let (key, value) = module
        .bodies
        .iter_mut()
        .flat_map(|body| &mut body.blocks)
        .flat_map(|block| &mut block.statements)
        .find_map(|statement| match &mut statement.kind {
            StatementKind::Assign(_, Rvalue::MapUpdate(_, key, Some(value), _)) => {
                Some((key, value))
            }
            _ => None,
        })
        .unwrap();
    std::mem::swap(key, value);
    assert!(validate(&module)
        .iter()
        .any(|error| error.violation == Violation::InvalidType));
}

#[test]
fn array_growth_mir_keeps_queries_and_push_distinct() {
    let module = pass(include_str!("../../../examples/array_growth.nova"));
    let dump = module.dump();
    assert!(dump.contains("ArrayLength(") && dump.contains("ArrayCapacity("));
    assert_eq!(dump.matches("ArrayPush(").count(), 6);
    let reserve = pass(include_str!("../../../examples/array_reserve.nova"));
    assert_eq!(reserve.dump().matches("ArrayReserve(").count(), 3);
    let pop = pass(include_str!("../../../examples/array_pop.nova"));
    assert_eq!(pop.dump().matches("ArrayPop(").count(), 2);
}

#[test]
fn indexed_removal_mir_distinguishes_order_and_validates_indices() {
    let mut module = pass("func main(){var a=[1,2];let x=a.removeAt(1);let y=a.swapRemove(0)}");
    let mut modes = vec![];
    for statement in module
        .bodies
        .iter_mut()
        .flat_map(|body| &mut body.blocks)
        .flat_map(|block| &mut block.statements)
    {
        if let StatementKind::Assign(_, Rvalue::ArrayRemove(_, index, swap, _)) =
            &mut statement.kind
        {
            modes.push(*swap);
            *index = Operand::Constant(Constant::Bool(true));
        }
    }
    assert_eq!(modes, [false, true]);
    assert_eq!(
        validate(&module)
            .iter()
            .filter(|e| e.violation == Violation::InvalidType)
            .count(),
        2
    );
}

#[test]
fn array_update_targets_the_mutable_root_and_cannot_be_retargeted() {
    let mut module =
        pass("func main(){var a=[1];let old=a.clone();a[0]=old[0]+1;print(\"{a[0]}\")}");
    let body = body_named(&module, "main");
    assert!(body.blocks.iter().flat_map(|b| &b.statements).any(|s| matches!(
        s.kind,
        StatementKind::Assign(destination, Rvalue::ArrayUpdate(root, _, _)) if destination == root
    )));
    let body = module
        .bodies
        .iter_mut()
        .find(|b| module.callees[b.callee.0].name == "main")
        .unwrap();
    let immutable = body
        .locals
        .iter()
        .enumerate()
        .filter(|(_, l)| l.definition.is_some() && matches!(l.ty, Type::Array(_)))
        .nth(1)
        .unwrap()
        .0;
    for statement in body
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.statements)
    {
        if let StatementKind::Assign(destination, Rvalue::ArrayUpdate(root, _, _)) =
            &mut statement.kind
        {
            *destination = Place(LocalId(immutable));
            *root = *destination;
        }
    }
    assert!(validate(&module)
        .iter()
        .any(|error| error.violation == Violation::InvalidLocal));
}

#[test]
fn array_mir_preserves_operand_order_and_validates_checked_reads() {
    let module = pass(
        "func first()->int{return 3}func second()->int{return 8}func offset()->int{return 1}func main(){let values=[first(),second()];print(\"{values[offset()]}\")}",
    );
    let body = body_named(&module, "main");
    let calls: Vec<_> = body
        .blocks
        .iter()
        .filter_map(|block| match &block.terminator.as_ref()?.kind {
            TerminatorKind::Call {
                callee: CallTarget::Direct(callee),
                destination,
                ..
            } => Some((module.callees[callee.0].name.as_str(), *destination)),
            _ => None,
        })
        .collect();
    assert_eq!(
        calls.iter().map(|&(name, _)| name).collect::<Vec<_>>(),
        ["first", "second", "offset", "print"]
    );
    let statements = body.blocks.iter().flat_map(|block| &block.statements);
    let Some(StatementKind::Assign(_, Rvalue::Array(element, operands))) =
        statements.clone().find_map(|statement| {
            matches!(statement.kind, StatementKind::Assign(_, Rvalue::Array(..)))
                .then_some(&statement.kind)
        })
    else {
        panic!("array construction")
    };
    assert_eq!(module.array_element(*element), Some(Type::Int32));
    assert_eq!(
        operands,
        &[Operand::Place(calls[0].1), Operand::Place(calls[1].1)]
    );
    assert!(statements.clone().any(|statement| matches!(
        statement.kind, StatementKind::Assign(_, Rvalue::CheckedIndex(_, Operand::Place(offset))) if offset == calls[2].1
    )));
    assert!(module.array_source().is_some());

    let mut forged = module.clone();
    let indexed = forged
        .bodies
        .iter_mut()
        .flat_map(|body| &mut body.blocks)
        .flat_map(|block| &mut block.statements)
        .find_map(|statement| match &mut statement.kind {
            StatementKind::Assign(_, Rvalue::CheckedIndex(_, index)) => Some(index),
            _ => None,
        })
        .unwrap();
    *indexed = Operand::Constant(Constant::Bool(false));
    assert!(validate(&forged)
        .iter()
        .any(|error| error.violation == Violation::InvalidType));

    let nested = pass("func make()->Array<Array<int>>{return [[],[1]]}");
    assert!(nested.dump().contains("element Array("));
}

#[test]
fn wrapped_discard_patterns_preserve_initializers_and_skip_projections() {
    let module = pass(
        r#"
        struct Data{let ignored:bool;let kept:int}
        func effect()->int{print("effect");return 4}
        func main(){
            let ((_)) = effect()
            let Data(kept:(value),ignored:(_)) = Data(true,effect())
            let ((_), other) = (false,effect())
            print("{value}/{other}")
        }
        "#,
    );
    let body = body_named(&module, "main");
    let projections: Vec<_> = body
        .blocks
        .iter()
        .flat_map(|block| &block.statements)
        .filter_map(|statement| match statement.kind {
            StatementKind::Assign(_, Rvalue::Project(_, field)) => Some(field.index),
            _ => None,
        })
        .collect();
    assert_eq!(projections, [1, 1]);
    let effect = body_named(&module, "effect").callee;
    assert_eq!(
        body.blocks
            .iter()
            .filter_map(|block| block.terminator.as_ref())
            .filter(|terminator| {
                matches!(terminator.kind, TerminatorKind::Call { callee: CallTarget::Direct(callee), .. } if callee == effect)
            })
            .count(),
        3
    );
    let root_only = pass("func effect()->int{return 4}func main(){let (_)=effect()}");
    let body = body_named(&root_only, "main");
    assert_eq!(
        body.locals
            .iter()
            .filter(|local| local.ty == Type::Int32)
            .count(),
        1
    );
    assert_eq!(body.blocks.len(), 2);
}

#[test]
fn p27_resolved_and_checked_mutability_owner_forgery_rejected() {
    let source = "func main(){var(n,flag):(int8,bool)=(7,true);n=n+1;flag=false}";
    let mut db = SourceDatabase::default();
    let file = db.add("api", source.into()).unwrap();
    let l = lex(&db, file).unwrap();
    let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let def = r.definitions.iter().position(|d| d.name == "n").unwrap();
    let mut bad = resolve(&h);
    bad.definitions[def].mutable = false;
    assert_eq!(
        check(&h, &bad).unwrap_err(),
        nova_typecheck::CheckError::InvalidResolution
    );
    let mut c = check(&h, &r).unwrap();
    let id = c
        .destructuring_bindings
        .iter()
        .position(Option::is_some)
        .unwrap();
    c.destructuring_bindings[id].as_mut().unwrap().mutable = false;
    assert_eq!(
        lower(&h, &r, &c, false),
        Err(LoweringError::InvalidAnalysis)
    );
}
#[test]
fn p27_mir_binder_mutation_same_type_target_and_snapshot_forgery_rejected() {
    let original=pass("func main(){var original=(1,2);var(a,b)=original;a=3;b=4;original.0=9;print(\"{a}/{b}/{original.0}\")}");
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "main")
        .unwrap();
    for change in 0..4 {
        let mut bad = original.clone();
        let locals = bad.bodies[body]
            .locals
            .iter()
            .enumerate()
            .filter(|(_, l)| l.definition.is_some())
            .map(|(i, _)| LocalId(i))
            .collect::<Vec<_>>();
        match change {
            0 => {
                let s = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .flat_map(|b| &mut b.statements)
                    .find(|s| {
                        matches!(
                            s.kind,
                            StatementKind::Assign(
                                _,
                                Rvalue::Use(Operand::Constant(Constant::Int32(3)))
                            )
                        )
                    })
                    .unwrap();
                let StatementKind::Assign(place, _) = &mut s.kind;
                *place = Place(*locals.last().unwrap());
            }
            1 => {
                let s = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .flat_map(|b| &mut b.statements)
                    .find(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Project(..))))
                    .unwrap();
                if let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut s.kind {
                    field.index = 1 - field.index;
                }
            }
            2 => {
                let b = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .find(|b| !b.statements.is_empty())
                    .unwrap();
                b.statements.remove(0);
            }
            _ => {
                bad.bodies.remove(body);
            }
        }
        assert!(!validate(&bad).is_empty(), "forgery {change}");
    }
}
#[test]
fn p27_var_discards_keep_calls_and_create_no_scalar_locals() {
    let m=pass("func make()->(int8,bool){print(\"init\");return(7,true)}func unit(){print(\"unit\")}func main(){var(_,_)=make();var()=unit()}");
    let b = m
        .bodies
        .iter()
        .find(|b| m.callees[b.callee.0].name == "main")
        .unwrap();
    assert_eq!(
        b.locals
            .iter()
            .filter(|l| matches!(l.ty, Type::Int8 | Type::Bool))
            .count(),
        0
    );
    assert_eq!(
        b.blocks
            .iter()
            .filter(|b| matches!(
                b.terminator.as_ref().map(|t| &t.kind),
                Some(TerminatorKind::Call { .. })
            ))
            .count(),
        2
    );
}

#[test]
fn p28_const_lowering_has_no_initializer_arithmetic_aggregate_projection_or_tag_branch() {
    let m=pass("enum E{Only((int8,bool))}func main(){const E::Only((n,flag))=E::Only((7+1,true));const(next,_)=(n+1,());print(\"{next}/{flag}\")}");
    let b = m
        .bodies
        .iter()
        .find(|b| m.callees[b.callee.0].name == "main")
        .unwrap();
    assert!(b
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .all(|s| matches!(
            s.kind,
            StatementKind::Assign(_, Rvalue::Use(Operand::Constant(_)))
                | StatementKind::Assign(_, Rvalue::Interpolate(_))
                | StatementKind::Assign(_, Rvalue::DropString(_))
        )));
    assert!(!b.blocks.iter().any(|b| matches!(
        b.terminator.as_ref().map(|t| &t.kind),
        Some(TerminatorKind::Match { .. })
    )));
}
#[test]
fn p28_const_owner_whole_value_binder_nodes_and_checked_cache_forgery_rejected() {
    let source = "func main(){const(n,flag):(int8,bool)=(7,true);print(\"{n}/{flag}\")}";
    let mut db = SourceDatabase::default();
    let file = db.add("api", source.into()).unwrap();
    let l = lex(&db, file).unwrap();
    let p = parse(&db, file, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let def = r.definitions.iter().position(|d| d.name == "n").unwrap();
    let mut bad = resolve(&h);
    bad.definitions[def].constant = false;
    assert_eq!(
        check(&h, &bad).unwrap_err(),
        nova_typecheck::CheckError::InvalidResolution
    );
    for change in 0..5 {
        let mut c = check(&h, &r).unwrap();
        let id = c
            .destructuring_bindings
            .iter()
            .position(Option::is_some)
            .unwrap();
        match change {
            0 => c.destructuring_bindings[id].as_mut().unwrap().constant = false,
            1 => c.const_destructuring_values[id] = ConstEvaluation::NotConstant,
            2 => {
                if let ConstEvaluation::Value { nodes, .. } = &mut c.const_values[def] {
                    *nodes += 1;
                }
            }
            3 => {
                c.const_values[def] = ConstEvaluation::Value {
                    value: nova_types::ConstValue::Int32(9),
                    nodes: 3,
                }
            }
            _ => {
                c.const_destructuring_values[id] = ConstEvaluation::Value {
                    value: nova_types::ConstValue::Unit,
                    nodes: 3,
                }
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p28_const_operand_source_body_forgery_and_discard_no_runtime_storage() {
    let original = pass("func main(){const(a,b)=(1,2);print(\"{a}/{b}\")}");
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "main")
        .unwrap();
    for change in 0..3 {
        let mut bad = original.clone();
        match change {
            0 => {
                let b = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .find(|b| !b.statements.is_empty())
                    .unwrap();
                let StatementKind::Assign(_, value) = &mut b.statements[0].kind;
                *value = Rvalue::Use(Operand::Constant(Constant::Int32(9)));
            }
            1 => {
                let b = bad.bodies[body]
                    .blocks
                    .iter_mut()
                    .find(|b| b.statements.len() > 1)
                    .unwrap();
                b.statements.swap(0, 1);
            }
            _ => {
                bad.bodies.remove(body);
            }
        }
        assert!(!validate(&bad).is_empty(), "forgery {change}");
    }
    let m = pass("func main(){const(_,_)= (1,());const ()=()}");
    let b = &m.bodies[0];
    assert!(b.locals.is_empty());
    assert!(b.blocks.iter().all(|b| b.statements.is_empty()));
}

#[test]
fn p29_global_cached_components_have_no_runtime_initializer_and_reject_cache_forgery() {
    let source = "const(a,b)=(1+2,4);const()=();const(_,_)=(1,());func main(){print(\"{a}/{b}\")}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let c = check(&h, &r).unwrap();
    let m = lower(&h, &r, &c, false).unwrap();
    assert_eq!(m.bodies.len(), 1);
    assert!(m.bodies[0]
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .all(|s| !matches!(s.kind, StatementKind::Assign(_, Rvalue::Binary(..)))));
    let mut bad = check(&h, &r).unwrap();
    let a = r.definitions.iter().position(|d| d.name == "a").unwrap();
    bad.const_values[a] = ConstEvaluation::Value {
        value: nova_types::ConstValue::Int32(9),
        nodes: 5,
    };
    assert_eq!(
        lower(&h, &r, &bad, false),
        Err(LoweringError::InvalidAnalysis)
    );
    let mut bad = check(&h, &r).unwrap();
    let id = *r.global_const_owners.get(&a).unwrap();
    bad.const_destructuring_values[id.0] = ConstEvaluation::NotConstant;
    assert_eq!(
        lower(&h, &r, &bad, false),
        Err(LoweringError::InvalidAnalysis)
    );
}

#[test]
fn p30_checked_copy_match_domains_guard_and_binder_plan_forgery_rejected() {
    let source =
        "struct P{var n:int8}func main(){match P(3){p if p.n>0=>{print(\"{p.n}\")},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let binder = r
        .definitions
        .iter()
        .find_map(|d| match d.kind {
            nova_resolve::DefinitionKind::Local(id) if d.name == "p" => Some(id),
            _ => None,
        })
        .unwrap();
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..3 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => c.recursive_patterns[binder.0].as_mut().unwrap().ty = Type::Int32,
            1 => c.nested_matches.clear(),
            _ => {
                let guard = c.guards.iter_mut().find(|g| g.is_some()).unwrap();
                *guard = None;
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p30_snapshot_copy_operand_source_and_guard_cfg_forgery_rejected() {
    let original=pass("func value()->uint64{return 3}func main(){match value(){n if n>0=>{print(\"{n}\")},_=>{}}}");
    let body = original
        .bodies
        .iter()
        .position(|b| original.callees[b.callee.0].name == "main")
        .unwrap();
    assert_eq!(
        original.bodies[body]
            .blocks
            .iter()
            .filter(|b| matches!(
                b.terminator.as_ref().unwrap().kind,
                TerminatorKind::Call { .. }
            ))
            .count(),
        2
    );
    for change in 0..2 {
        let mut bad = original.clone();
        let b = bad.bodies[body]
            .blocks
            .iter_mut()
            .find(|b| {
                matches!(
                    b.terminator.as_ref().unwrap().kind,
                    TerminatorKind::Branch { .. }
                )
            })
            .unwrap();
        if change == 0 {
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                unreachable!()
            };
            std::mem::swap(then_block, else_block);
        } else {
            let TerminatorKind::Branch { condition, .. } = &mut b.terminator.as_mut().unwrap().kind
            else {
                unreachable!()
            };
            *condition = Operand::Constant(Constant::Bool(false));
        }
        assert!(!validate(&bad).is_empty());
    }
}

#[test]
fn p31_char_pattern_plan_literal_value_type_and_kind_forgery_rejected() {
    let source = "func main(){match 'A'{'A'=>{print(\"A\")},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternCharacter(_)))
        .unwrap();
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..3 {
        let mut c = check(&h, &r).unwrap();
        let plan = c.recursive_patterns[id].as_mut().unwrap();
        match change {
            0 => plan.kind = nova_typecheck::RecursivePatternKind::Char('B'),
            1 => plan.ty = Type::Int32,
            _ => plan.kind = nova_typecheck::RecursivePatternKind::Wildcard,
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p31_char_equality_constant_source_and_failure_branch_forgery_rejected() {
    let m = pass("func main(){match Option::Some('A'){Option::Some('A')=>{print(\"A\")},_=>{}}}");
    assert!(m.bodies[0]
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .any(|s| matches!(
            s.kind,
            StatementKind::Assign(
                _,
                Rvalue::Binary(
                    Symbol::EqualEqual,
                    _,
                    Operand::Constant(Constant::Char('A'))
                )
            )
        )));
    for change in 0..2 {
        let mut bad = m.clone();
        if change == 0 {
            let s = bad.bodies[0]
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(
                            _,
                            Rvalue::Binary(
                                Symbol::EqualEqual,
                                _,
                                Operand::Constant(Constant::Char(_))
                            )
                        )
                    )
                })
                .unwrap();
            let StatementKind::Assign(_, Rvalue::Binary(_, _, right)) = &mut s.kind else {
                unreachable!()
            };
            *right = Operand::Constant(Constant::Char('B'));
        } else {
            let b = bad.bodies[0]
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Branch { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                unreachable!()
            };
            std::mem::swap(then_block, else_block);
        }
        assert!(!validate(&bad).is_empty());
    }
}

#[test]
fn p32_typed_integer_pattern_value_width_sign_and_cache_forgery_rejected() {
    let source = "func main(){match -128 as int8{-128=>{print(\"min\")},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternInteger { .. }))
        .unwrap();
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..3 {
        let mut c = check(&h, &r).unwrap();
        let pattern = c.recursive_patterns[id].as_mut().unwrap();
        match change {
            0 => {
                pattern.kind = nova_typecheck::RecursivePatternKind::Integer(
                    nova_types::IntegerValue::new(nova_types::IntKind::I8, -127).unwrap(),
                )
            }
            1 => {
                pattern.kind = nova_typecheck::RecursivePatternKind::Integer(
                    nova_types::IntegerValue::new(nova_types::IntKind::I16, -128).unwrap(),
                )
            }
            _ => pattern.ty = Type::Int16,
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p32_integer_comparison_constant_and_failure_branch_forgery_rejected() {
    let m = pass(
        "func main(){match Option::Some(-7 as int8){Option::Some(-7)=>{print(\"ok\")},_=>{}}}",
    );
    for change in 0..2 {
        let mut bad = m.clone();
        if change == 0 {
            let s = bad.bodies[0]
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(
                            _,
                            Rvalue::Binary(
                                Symbol::EqualEqual,
                                _,
                                Operand::Constant(Constant::Integer(_))
                            )
                        )
                    )
                })
                .unwrap();
            let StatementKind::Assign(_, Rvalue::Binary(_, _, right)) = &mut s.kind else {
                unreachable!()
            };
            *right = Operand::Constant(Constant::from_integer(
                nova_types::IntegerValue::new(nova_types::IntKind::I8, -6).unwrap(),
            ));
        } else {
            let b = bad.bodies[0]
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Branch { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                unreachable!()
            };
            std::mem::swap(then_block, else_block);
        }
        assert!(!validate(&bad).is_empty());
    }
}

#[test]
fn p33_struct_checked_nominal_kind_type_children_and_constant_cache_forgery() {
    let source="struct S{let n:int8;let b:bool}const S(N,B)=S(7,true);func main(){let S(n,b)=S(N,B);match S(n,b){S(7,true)=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternStruct { .. }))
        .unwrap();
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        let pattern = c.recursive_patterns[id].as_mut().unwrap();
        let nova_typecheck::RecursivePatternKind::Struct(sid) = pattern.kind else {
            panic!()
        };
        match change {
            0 => pattern.kind = nova_typecheck::RecursivePatternKind::Tuple(sid),
            1 => pattern.ty = Type::Tuple(sid),
            2 => pattern.children.reverse(),
            _ => {
                let n = r.definitions.iter().position(|d| d.name == "N").unwrap();
                let ConstEvaluation::Value { value, .. } = &mut c.const_values[n] else {
                    panic!()
                };
                *value = nova_types::ConstValue::Integer(
                    nova_types::IntegerValue::new(nova_types::IntKind::I8, 8).unwrap(),
                );
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p33_struct_mir_projection_index_source_and_guard_branch_forgery() {
    let m=pass("struct S{let a:bool;let b:bool}func main(){match Option::Some(S(true,false)){Option::Some(S(a,b)) if a=>{print(\"ok\")},_=>{}}}");
    for change in 0..3 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        if change < 2 {
            let s = body
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(
                            _,
                            Rvalue::Project(_, nova_types::FieldId { index: 0, .. })
                        )
                    )
                })
                .unwrap();
            if change == 0 {
                let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut s.kind else {
                    panic!()
                };
                field.index = 1;
            } else {
                s.source = body.source;
            }
        } else {
            let b = body
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Branch { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                panic!()
            };
            std::mem::swap(then_block, else_block);
        }
        assert!(!validate(&bad).is_empty(), "change {change}");
    }
}
#[test]
fn p33_struct_const_materialization_and_single_runtime_snapshot() {
    let m=pass("struct S{let n:int;let b:bool}func make()->S{return S(1,true)}const S(N,B)=S(7,true);func main(){const S(n,b)=S(N,B);let S(x,y)=make();match make(){S(v,_)=>{}}}");
    let body = body_named(&m, "main");
    let statements = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .collect::<Vec<_>>();
    assert_eq!(body.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call { callee: CallTarget::Direct(callee), .. } if m.callees[callee.0].name=="make")).count(),2);
    assert_eq!(
        statements
            .iter()
            .filter(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Aggregate(_, _))))
            .count(),
        0
    );
    assert!(validate(&m).is_empty());
}

#[test]
fn p34_named_struct_checked_mapping_wrapper_type_and_cache_forgery_rejected() {
    let source="struct S{let n:int8;let b:bool}const S(b:B,n:N)=S(7,true);func main(){let S(b:b,n:n)=S(N,B);match S(n,b){S(b:true,n:7)=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternStruct { .. }))
        .unwrap();
    let field = h.nodes()[id].children[0];
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .children
                .reverse(),
            1 => {
                c.recursive_patterns[field.0].as_mut().unwrap().kind =
                    nova_typecheck::RecursivePatternKind::Wildcard
            }
            2 => c.recursive_patterns[field.0].as_mut().unwrap().ty = Type::Int8,
            _ => {
                let n = r.definitions.iter().position(|d| d.name == "N").unwrap();
                let ConstEvaluation::Value { value, .. } = &mut c.const_values[n] else {
                    panic!()
                };
                *value = nova_types::ConstValue::Integer(
                    nova_types::IntegerValue::new(nova_types::IntKind::I8, 8).unwrap(),
                );
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p34_named_struct_mir_same_type_field_index_source_and_guard_branch_forgery() {
    let m=pass("struct S{let a:bool;let b:bool}func main(){match Option::Some(S(true,false)){Option::Some(S(b:b,a:a)) if a=>{print(\"ok\")},_=>{}}}");
    for change in 0..3 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        if change < 2 {
            let s = body
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(
                            _,
                            Rvalue::Project(_, nova_types::FieldId { index: 0, .. })
                        )
                    )
                })
                .unwrap();
            if change == 0 {
                let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut s.kind else {
                    panic!()
                };
                field.index = 1;
            } else {
                s.source = body.source;
            }
        } else {
            let b = body
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Branch { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                panic!()
            };
            std::mem::swap(then_block, else_block);
        }
        assert!(!validate(&bad).is_empty());
    }
}
#[test]
fn p34_named_const_materialization_and_single_scrutinee_initializer_evaluation() {
    let m=pass("struct S{let n:int;let b:bool}func make()->S{return S(1,true)}const S(b:B,n:N)=S(7,true);func main(){const S(b:b,n:n)=S(N,B);let S(b:y,n:x)=make();match make(){S(b:_,n:v)=>{}}}");
    let body = body_named(&m, "main");
    assert_eq!(body.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call{callee: CallTarget::Direct(callee),..} if m.callees[callee.0].name=="make")).count(),2);
    assert_eq!(
        body.blocks
            .iter()
            .flat_map(|b| &b.statements)
            .filter(|s| matches!(s.kind, StatementKind::Assign(_, Rvalue::Aggregate(_, _))))
            .count(),
        0
    );
    assert!(validate(&m).is_empty());
}

#[test]
fn p35_sparse_struct_checked_field_indices_marker_and_cache_forgery() {
    let source="struct S{let a:bool;let b:bool;let n:int8}const S(n:N,..)=S(true,false,7);func main(){match S(true,false,N){S(b:b,..) if b=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternStruct { .. }))
        .unwrap();
    let rest = *h.nodes()[id].children.last().unwrap();
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => c.recursive_patterns[id].as_mut().unwrap().field_indices[0] = 0,
            1 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .field_indices
                .clear(),
            2 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .children
                .push(rest),
            _ => {
                let n = r.definitions.iter().position(|d| d.name == "N").unwrap();
                let ConstEvaluation::Value { value, .. } = &mut c.const_values[n] else {
                    panic!()
                };
                *value = nova_types::ConstValue::Integer(
                    nova_types::IntegerValue::new(nova_types::IntKind::I8, 8).unwrap(),
                );
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p35_sparse_mir_projection_index_and_source_forgery() {
    let m = pass(
        "struct S{let a:bool;let b:bool}func main(){match S(true,false){S(b:b,..) if b=>{},_=>{}}}",
    );
    for change in 0..2 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        let s = body
            .blocks
            .iter_mut()
            .flat_map(|b| &mut b.statements)
            .find(|s| {
                matches!(
                    s.kind,
                    StatementKind::Assign(
                        _,
                        Rvalue::Project(_, nova_types::FieldId { index: 1, .. })
                    )
                )
            })
            .unwrap();
        if change == 0 {
            let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut s.kind else {
                panic!()
            };
            field.index = 0;
        } else {
            s.source = body.source;
        }
        assert!(!validate(&bad).is_empty());
    }
}
#[test]
fn p35_sparse_snapshot_calls_once_and_only_explicit_fields_projected() {
    let m=pass("struct S{let a:bool;let b:bool}func make()->S{return S(true,false)}func main(){let S(b:b,..)=make();match make(){S(..)=>{}}}");
    let body = body_named(&m, "main");
    assert_eq!(body.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call{callee: CallTarget::Direct(callee),..} if m.callees[callee.0].name=="make")).count(),2);
    let projections = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter_map(|s| match s.kind {
            StatementKind::Assign(_, Rvalue::Project(_, f)) => Some(f.index),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(projections, [1]);
    assert!(validate(&m).is_empty());
}

#[test]
fn p36_tuple_rest_checked_indices_children_cache_forgery() {
    let source =
        "const(N,..):(int8,bool)=(7,true);func main(){match(true,false,N){(b,..) if b=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| n.kind == HirKind::PatternTuple)
        .unwrap();
    let rest = *h.nodes()[id].children.last().unwrap();
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => c.recursive_patterns[id].as_mut().unwrap().field_indices[0] = 1,
            1 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .field_indices
                .clear(),
            2 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .children
                .push(rest),
            _ => {
                let n = r.definitions.iter().position(|d| d.name == "N").unwrap();
                let ConstEvaluation::Value { value, .. } = &mut c.const_values[n] else {
                    panic!()
                };
                *value = nova_types::ConstValue::Integer(
                    nova_types::IntegerValue::new(nova_types::IntKind::I8, 8).unwrap(),
                );
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p36_tuple_rest_mir_same_type_index_source_and_guard_forgery() {
    let m = pass("func main(){match(true,false){(b,..) if b=>{},_=>{}}}");
    for change in 0..3 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        if change < 2 {
            let s = body
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(
                            _,
                            Rvalue::Project(_, nova_types::FieldId { index: 0, .. })
                        )
                    )
                })
                .unwrap();
            if change == 0 {
                let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut s.kind else {
                    panic!()
                };
                field.index = 1;
            } else {
                s.source = body.source;
            }
        } else {
            let b = body
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Branch { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                panic!()
            };
            std::mem::swap(then_block, else_block);
        }
        assert!(!validate(&bad).is_empty());
    }
}
#[test]
fn p36_tuple_rest_single_snapshot_only_prefix_projection() {
    let m=pass("func make()->(bool,bool){return(true,false)}func main(){let(b,..)=make();match make(){(..)=>{}}}");
    let body = body_named(&m, "main");
    assert_eq!(body.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call{callee: CallTarget::Direct(callee),..} if m.callees[callee.0].name=="make")).count(),2);
    let projections = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter_map(|s| match s.kind {
            StatementKind::Assign(_, Rvalue::Project(_, f)) => Some(f.index),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(projections, [0]);
    assert!(validate(&m).is_empty());
}

#[test]
fn p37_payload_rest_checked_prefix_cache_and_tag_forgery() {
    let source="enum E{V(int8,bool)}const E::V(N,..)=E::V(7,true);func main(){match E::V(N,false){E::V(n,..) if n>0=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternVariant { .. }))
        .unwrap();
    let rest = *h.nodes()[id].children.last().unwrap();
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => c.recursive_patterns[id].as_mut().unwrap().children.clear(),
            1 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .field_indices
                .push(0),
            2 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .children
                .push(rest),
            _ => {
                let n = r.definitions.iter().position(|d| d.name == "N").unwrap();
                let ConstEvaluation::Value { value, .. } = &mut c.const_values[n] else {
                    panic!()
                };
                *value = nova_types::ConstValue::Integer(
                    nova_types::IntegerValue::new(nova_types::IntKind::I8, 8).unwrap(),
                );
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p37_payload_rest_mir_same_type_payload_source_and_tag_forgery() {
    let m = pass(
        "enum E{V(bool,bool);End}func main(){match E::V(true,false){E::V(b,..) if b=>{},_=>{}}}",
    );
    for change in 0..3 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        if change < 2 {
            let s = body
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(_, Rvalue::EnumPayload(_, _, 0))
                    )
                })
                .unwrap();
            if change == 0 {
                let StatementKind::Assign(_, Rvalue::EnumPayload(_, _, index)) = &mut s.kind else {
                    panic!()
                };
                *index = 1;
            } else {
                s.source = body.source;
            }
        } else {
            let b = body
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Match { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Match { arms, .. } = &mut b.terminator.as_mut().unwrap().kind
            else {
                panic!()
            };
            let first = arms[0].1;
            arms[0].1 = arms[1].1;
            arms[1].1 = first;
        }
        assert!(!validate(&bad).is_empty());
    }
}
#[test]
fn p37_payload_rest_single_snapshot_prefix_only_and_tag_without_payload() {
    let m=pass("enum E{V(bool,bool)}func make()->E{return E::V(true,false)}func main(){let E::V(b,..)=make();match make(){E::V(..)=>{}}}");
    let body = body_named(&m, "main");
    assert_eq!(body.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call{callee: CallTarget::Direct(callee),..} if m.callees[callee.0].name=="make")).count(),2);
    let payloads = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter_map(|s| match s.kind {
            StatementKind::Assign(_, Rvalue::EnumPayload(_, _, at)) => Some(at),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(payloads, [0]);
    assert!(validate(&m).is_empty());
    let only = pass(
        "enum E{V(bool,bool);End}func main(){match E::V(true,false){E::V(..)=>{},E::End=>{}}}",
    );
    let b = body_named(&only, "main");
    assert!(b.blocks.iter().all(|b| b
        .statements
        .iter()
        .all(|s| !matches!(s.kind, StatementKind::Assign(_, Rvalue::EnumPayload(..))))));
    assert!(b.blocks.iter().any(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Match{arms,..} if arms.len()==2)));
}

#[test]
fn p38_tuple_middle_rest_checked_indices_children_suffix_cache_forgery() {
    let source="const(N,..,C):(int8,bool,char)=(7,true,'🙂');func main(){match(true,1,false){(b,..,c) if b=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| n.kind == HirKind::PatternTuple)
        .unwrap();
    let rest = h.nodes()[id].children[1];
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => c.recursive_patterns[id].as_mut().unwrap().field_indices[1] = 1,
            1 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .field_indices
                .clear(),
            2 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .children
                .push(rest),
            _ => {
                let n = r.definitions.iter().position(|d| d.name == "C").unwrap();
                let ConstEvaluation::Value { value, .. } = &mut c.const_values[n] else {
                    panic!()
                };
                *value = nova_types::ConstValue::Char('가');
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p38_tuple_middle_rest_mir_same_type_suffix_index_source_guard_forgery() {
    let m = pass("func main(){match(true,false,false){(b,..,c) if b=>{},_=>{}}}");
    for change in 0..3 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        if change < 2 {
            let s = body
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(
                            _,
                            Rvalue::Project(_, nova_types::FieldId { index: 2, .. })
                        )
                    )
                })
                .unwrap();
            if change == 0 {
                let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut s.kind else {
                    panic!()
                };
                field.index = 1;
            } else {
                s.source = body.source;
            }
        } else {
            let b = body
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Branch { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                panic!()
            };
            std::mem::swap(then_block, else_block);
        }
        assert!(!validate(&bad).is_empty());
    }
}
#[test]
fn p38_tuple_middle_rest_single_snapshot_only_real_endpoint_projection() {
    let m=pass("func make()->(bool,bool,bool){return(true,false,true)}func main(){let(b,..,c)=make();match make(){(..,last)=>{}}}");
    let body = body_named(&m, "main");
    assert_eq!(body.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call{callee: CallTarget::Direct(callee),..} if m.callees[callee.0].name=="make")).count(),2);
    let projections = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter_map(|s| match s.kind {
            StatementKind::Assign(_, Rvalue::Project(_, f)) => Some(f.index),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(projections, [0, 2, 2]);
    assert!(validate(&m).is_empty());
}

#[test]
fn p39_payload_middle_rest_checked_indices_children_suffix_cache_forgery() {
    let source="enum E{V(int8,bool,char)}const E::V(N,..,C)=E::V(7,true,'🙂');func main(){match E::V(N,false,C){E::V(n,..,c) if n>0=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternVariant { .. }))
        .unwrap();
    let rest = h.nodes()[id].children[1];
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => c.recursive_patterns[id].as_mut().unwrap().field_indices[1] = 1,
            1 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .field_indices
                .clear(),
            2 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .children
                .push(rest),
            _ => {
                let n = r.definitions.iter().position(|d| d.name == "C").unwrap();
                let ConstEvaluation::Value { value, .. } = &mut c.const_values[n] else {
                    panic!()
                };
                *value = nova_types::ConstValue::Char('가');
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p39_payload_middle_rest_mir_same_type_suffix_index_source_and_tag_forgery() {
    let m=pass("enum E{V(bool,bool,bool);End}func main(){match E::V(true,false,false){E::V(b,..,c) if b=>{},_=>{}}}");
    for change in 0..3 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        if change < 2 {
            let s = body
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(_, Rvalue::EnumPayload(_, _, 2))
                    )
                })
                .unwrap();
            if change == 0 {
                let StatementKind::Assign(_, Rvalue::EnumPayload(_, _, index)) = &mut s.kind else {
                    panic!()
                };
                *index = 1;
            } else {
                s.source = body.source;
            }
        } else {
            let b = body
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Match { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Match { arms, .. } = &mut b.terminator.as_mut().unwrap().kind
            else {
                panic!()
            };
            let first = arms[0].1;
            arms[0].1 = arms[1].1;
            arms[1].1 = first;
        }
        assert!(!validate(&bad).is_empty());
    }
}
#[test]
fn p39_payload_middle_rest_single_snapshot_real_endpoint_reads_and_rest_only_tag() {
    let m=pass("enum E{V(bool,bool,bool)}func make()->E{return E::V(true,false,true)}func main(){let E::V(b,..,c)=make();match make(){E::V(..,last)=>{}}}");
    let body = body_named(&m, "main");
    assert_eq!(body.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call{callee: CallTarget::Direct(callee),..} if m.callees[callee.0].name=="make")).count(),2);
    let payloads = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter_map(|s| match s.kind {
            StatementKind::Assign(_, Rvalue::EnumPayload(_, _, at)) => Some(at),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(payloads, [0, 2, 2]);
    assert!(validate(&m).is_empty());
    let only=pass("enum E{V(bool,bool,bool);End}func main(){match E::V(true,false,false){E::V(..)=>{},E::End=>{}}}");
    let b = body_named(&only, "main");
    assert!(b.blocks.iter().all(|b| b
        .statements
        .iter()
        .all(|s| !matches!(s.kind, StatementKind::Assign(_, Rvalue::EnumPayload(..))))));
    assert!(b.blocks.iter().any(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Match{arms,..} if arms.len()==2)));
}

#[test]
fn p40_struct_middle_rest_checked_indices_children_suffix_cache_forgery() {
    let source="struct S{let a:int8;let b:bool;let c:char}const S(N,..,C)=S(7,true,'🙂');func main(){match S(N,false,C){S(n,..,c) if n>0=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternStruct { .. }))
        .unwrap();
    let rest = h.nodes()[id].children[1];
    lower(&h, &r, &check(&h, &r).unwrap(), false).unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => c.recursive_patterns[id].as_mut().unwrap().field_indices[1] = 1,
            1 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .field_indices
                .clear(),
            2 => c.recursive_patterns[id]
                .as_mut()
                .unwrap()
                .children
                .push(rest),
            _ => {
                let n = r.definitions.iter().position(|d| d.name == "C").unwrap();
                let ConstEvaluation::Value { value, .. } = &mut c.const_values[n] else {
                    panic!()
                };
                *value = nova_types::ConstValue::Char('가');
            }
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}

#[test]
fn p40_struct_middle_rest_mir_same_type_suffix_index_source_guard_forgery() {
    let m = pass("struct S{let a:bool;let b:bool;let c:bool}func main(){match S(true,false,false){S(b,..,c) if b=>{},_=>{}}}");
    for change in 0..3 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        if change < 2 {
            let s = body
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(
                            _,
                            Rvalue::Project(_, nova_types::FieldId { index: 2, .. })
                        )
                    )
                })
                .unwrap();
            if change == 0 {
                let StatementKind::Assign(_, Rvalue::Project(_, field)) = &mut s.kind else {
                    panic!()
                };
                field.index = 1;
            } else {
                s.source = body.source;
            }
        } else {
            let b = body
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Branch { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                panic!()
            };
            std::mem::swap(then_block, else_block);
        }
        assert!(!validate(&bad).is_empty());
    }
}

#[test]
fn p40_struct_middle_rest_single_snapshot_only_real_endpoint_projection() {
    let m=pass("struct S{let a:bool;let b:bool;let c:bool}func make()->S{return S(true,false,true)}func main(){let S(c:c,..,a:b)=make();match make(){S(..,last)=>{}}}");
    let body = body_named(&m, "main");
    assert_eq!(body.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call{callee: CallTarget::Direct(callee),..} if m.callees[callee.0].name=="make")).count(),2);
    let projections = body
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter_map(|s| match s.kind {
            StatementKind::Assign(_, Rvalue::Project(_, f)) => Some(f.index),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(projections, [0, 2, 2]);
    assert!(validate(&m).is_empty());
}

#[test]
fn p41_float_checked_bits_zero_sign_kind_type_and_expression_cache_forgery() {
    let source = "func main(){let d:double=-0.0;match d{-0.0=>{},_=>{}}}";
    let mut db = SourceDatabase::default();
    let f = db.add("api", source.into()).unwrap();
    let l = lex(&db, f).unwrap();
    let p = parse(&db, f, &normalize_ends(&l.tokens)).unwrap();
    let h = nova_hir::lower(&db, &p.arena, p.root).unwrap();
    let r = resolve(&h);
    let id = h
        .nodes()
        .iter()
        .position(|n| matches!(n.kind, HirKind::PatternFloat { .. }))
        .unwrap();
    for change in 0..4 {
        let mut c = check(&h, &r).unwrap();
        match change {
            0 => {
                c.recursive_patterns[id].as_mut().unwrap().kind =
                    nova_typecheck::RecursivePatternKind::Float(nova_types::FloatValue::from_f64(
                        0.0,
                    ))
            }
            1 => {
                c.recursive_patterns[id].as_mut().unwrap().kind =
                    nova_typecheck::RecursivePatternKind::Float(nova_types::FloatValue::from_f32(
                        -0.0,
                    ))
            }
            2 => c.recursive_patterns[id].as_mut().unwrap().ty = Type::Float32,
            _ => c.float_literals[id] = Some(nova_types::FloatValue::from_f64(-0.0)),
        }
        assert_eq!(
            lower(&h, &r, &c, false),
            Err(LoweringError::InvalidAnalysis)
        );
    }
}
#[test]
fn p41_float_mir_same_type_constant_source_and_failure_branch_forgery() {
    let m = pass("func main(){let d:double=1.5;match d{1.5=>{},_=>{}}}");
    for change in 0..3 {
        let mut bad = m.clone();
        let body = &mut bad.bodies[0];
        if change < 2 {
            let s = body
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find(|s| {
                    matches!(
                        s.kind,
                        StatementKind::Assign(
                            _,
                            Rvalue::Binary(
                                Symbol::EqualEqual,
                                _,
                                Operand::Constant(Constant::Float(_))
                            )
                        )
                    )
                })
                .unwrap();
            if change == 0 {
                let StatementKind::Assign(_, Rvalue::Binary(_, _, value)) = &mut s.kind else {
                    panic!()
                };
                *value = Operand::Constant(Constant::Float(nova_types::FloatValue::from_f64(2.5)));
            } else {
                s.source = body.source;
            }
        } else {
            let b = body
                .blocks
                .iter_mut()
                .find(|b| {
                    matches!(
                        b.terminator.as_ref().unwrap().kind,
                        TerminatorKind::Branch { .. }
                    )
                })
                .unwrap();
            let TerminatorKind::Branch {
                then_block,
                else_block,
                ..
            } = &mut b.terminator.as_mut().unwrap().kind
            else {
                panic!()
            };
            std::mem::swap(then_block, else_block);
        }
        assert!(!validate(&bad).is_empty());
    }
}
#[test]
fn p41_float_pattern_one_scrutinee_snapshot_and_raw_negative_zero_constant() {
    let m = pass("func make()->double{return -0.0}func main(){match make(){-0.0=>{},_=>{}}}");
    let b = body_named(&m, "main");
    assert_eq!(b.blocks.iter().filter(|b|matches!(&b.terminator.as_ref().unwrap().kind,TerminatorKind::Call{callee: CallTarget::Direct(callee),..}if m.callees[callee.0].name=="make")).count(),1);
    let literals = b
        .blocks
        .iter()
        .flat_map(|b| &b.statements)
        .filter_map(|s| match s.kind {
            StatementKind::Assign(
                _,
                Rvalue::Binary(Symbol::EqualEqual, _, Operand::Constant(Constant::Float(v))),
            ) => Some(v.bits()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(literals, [0x8000000000000000]);
    assert!(validate(&m).is_empty());
}

#[test]
fn loan_dataflow_tracks_overlaps_without_charging_scalar_bodies() {
    let scalar = pass("func f(x:int)->int{return x+1}");
    assert_eq!(validate_with_stats(&scalar).1, LoanStats::default());
    for (name, source, peak, max_visits) in [
        ("sequential", "func f(){var a=[1];let s=a.asReadOnlySpan();let n=s[0];a=[2];let t=a.asReadOnlySpan();let m=t[0]}",1,1),
        ("overlap", "func f(){var a=[1];let s=a.asReadOnlySpan();let t=a.asReadOnlySpan();let n=s[0]+t[0];a=[2]}",2,1),
        ("loop", "func f(){var a=[1];let s=a.asReadOnlySpan();var i=0;while i<3{i=i+s[0]};a=[2]}",1,5),
    ] {
        let module=pass(source);
        let (errors,stats)=validate_with_stats(&module);
        assert!(errors.is_empty(),"{errors:?}");
        assert!((1..=max_visits).contains(&stats.block_visits),"{name}: {stats:?}");
        assert_eq!(stats.peak_live_views,peak,"{name}");
        assert_eq!(validate_with_stats(&module).1,stats);
        eprintln!("{name} {stats:?}");
    }
}

#[test]
fn guarded_payload_moves_preserve_destructor_risks() {
    let module = pass(
        "
        struct Safe { var n:int; drop { let x = self.n.wrappingAdd(1) } }
        struct Risk { var n:int; drop { let x = self.n + 1 } }
        func safe(take x:Option<Safe>,take y:Safe)->Safe{return (take x).unwrapOr(take y)}
        func risky(take x:Option<Risk>,take y:Risk)->Risk{return (take x).unwrapOr(take y)}
    ",
    );
    let risks = module.panic_risks();
    for name in ["safe", "risky"] {
        let id = module.callees.iter().position(|c| c.name == name).unwrap();
        assert_eq!(
            risks.iter().any(|(callee, _)| callee.0 == id),
            name == "risky",
            "{name}"
        );
    }
}

#[test]
fn forced_extraction_records_panic_edges_and_propagates_risk() {
    let mut module = pass(
        "
    func extract(x:Option<int>)->int { return x.unwrap() }
    func outer(x:Option<int>)->int { return extract(x) }
    func failure(x:Result<int,int>)->int { return x.unwrapErr() }
    func query(x:Option<int>)->bool { return x.isSome() }
    ",
    );
    let mut names = module
        .panic_risks()
        .into_iter()
        .map(|(id, _)| module.callees[id.0].name.clone())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, ["extract", "failure", "outer"]);
    let mut count = 0;
    for term in module
        .bodies
        .iter_mut()
        .flat_map(|b| &mut b.blocks)
        .filter_map(|b| b.terminator.as_mut())
    {
        if let TerminatorKind::SumPanic { expected, .. } = &mut term.kind {
            count += 1;
            expected.index = 2;
        }
    }
    assert_eq!(count, 2);
    assert!(!validate(&module).is_empty());
}

#[test]
fn numeric_operations_validate_receiver_and_rotation_amount() {
    for (source, bad_amount) in [
        ("func f(x:int8)->uint8{return x.abs()}", false),
        ("func f(x:int8)->int8{return x.sign()}", false),
        ("func f(x:float64)->float64{return x.sign()}", false),
        ("func f(x:int8)->uint64{return x.countZeros()}", false),
        ("func f(x:int8)->int8{return x.swapBytes()}", false),
        ("func f(x:int8)->int8{return x.rotateRight(3)}", false),
        ("func f(x:int8)->int8{return x.rotateLeft(3)}", true),
    ] {
        let mut module = pass(source);
        let operand = module.bodies[0]
            .blocks
            .iter_mut()
            .flat_map(|b| &mut b.statements)
            .find_map(|s| {
                let StatementKind::Assign(_, rvalue) = &mut s.kind;
                match rvalue {
                    Rvalue::IntegerAbs(x)
                    | Rvalue::Sign(x)
                    | Rvalue::BitCount(x, _)
                    | Rvalue::SwapBytes(x) => Some(x),
                    Rvalue::Rotate { value, amount, .. } => {
                        Some(if bad_amount { amount } else { value })
                    }
                    _ => None,
                }
            })
            .unwrap();
        *operand = Operand::Constant(if bad_amount {
            Constant::Int32(1)
        } else {
            Constant::Bool(false)
        });
        assert!(validate(&module)
            .iter()
            .any(|e| e.violation == Violation::InvalidType));
    }
}

#[test]
fn extrema_reject_mismatched_numeric_operands() {
    for (source, arity) in [
        ("func f(x:int8)->int8{return x.max(1)}", 2),
        ("func f(x:float64)->float64{return x.clamp(0.0,1.0)}", 3),
    ] {
        for index in 0..arity {
            let mut module = pass(source);
            let operand = module.bodies[0]
                .blocks
                .iter_mut()
                .flat_map(|b| &mut b.statements)
                .find_map(|s| {
                    let StatementKind::Assign(_, rvalue) = &mut s.kind;
                    match rvalue {
                        Rvalue::Extremum { left, right, .. } => {
                            [left, right].into_iter().nth(index)
                        }
                        Rvalue::Clamp(x, a, b) => [x, a, b].into_iter().nth(index),
                        _ => None,
                    }
                })
                .unwrap();
            *operand = Operand::Constant(Constant::Int32(1));
            assert!(validate(&module)
                .iter()
                .any(|e| e.violation == Violation::InvalidType));
        }
    }
}

#[test]
fn exact_conversion_requires_numeric_input_and_matching_option_payload() {
    for corrupt_input in [true, false] {
        let mut module = pass("func f(x:float64)->Option<int16>{return Convert::toInt16(x)}");
        let (input, dest) = module.bodies[0]
            .blocks
            .iter_mut()
            .flat_map(|b| &mut b.statements)
            .find_map(|s| {
                let StatementKind::Assign(_, rvalue) = &mut s.kind;
                if let Rvalue::ExactConvert(input, dest, _) = rvalue {
                    Some((input, dest))
                } else {
                    None
                }
            })
            .unwrap();
        if corrupt_input {
            *input = Operand::Constant(Constant::Bool(false));
        } else {
            *dest = Type::UInt16;
        }
        assert!(validate(&module)
            .iter()
            .any(|e| e.violation == Violation::InvalidType));
    }
}
