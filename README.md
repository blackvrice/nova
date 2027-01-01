# Nova 0.3.0

[0.3.0 다운로드](https://github.com/blackvrice/nova/releases/tag/v0.3.0) · [변경 사항과 호환성](docs/development-v0.3/RELEASE_NOTES.md)에서 판본 선택과 이관 범위를 확인할 수 있습니다.

[Nova 1.0 기술 로드맵](docs/roadmap/README.md)에서 현재 구현 근거, 0.2 출시 이력과 이후 버전별 개발 제안을 확인할 수 있습니다.

[언어 확장 설계](docs/roadmap/language/README.md)는 0.3 개발 트리와 1.0 후보 문법을 구분합니다.

[0.1.0 후보 릴리스 노트](docs/development-v0.1/RELEASE_NOTES.md)에서 주요 변경, 설치 확인 명령과 이전 후보에서 전환하는 방법을 확인할 수 있습니다.

개발 전에 읽을 [전체 개발 문서 보완팩](docs/development-v0.1/README.md)을 작성했습니다.
148개 주제별 문서와 구체 EBNF, 30건 결정 초안, API/schema, 수용 테스트 계획을 포함합니다.
D01~D05 Lexer, P01 Parser, P02 이름·타입, P03 Native, P04 가변 변수·반복문, P05 지역 const, P06 전역 const, P07 고정 폭 정수·승격, P08 char, P09 float, P10 숫자 cast, P11 Module, P12 Copy struct, P13 Copy Tuple, P14 Copy Enum·match, P15 Copy Option·Result, P16 Copy try, P17 함수 이름 인수, P18 상수 표현식 기본 인수, P19 loop·정수 범위 for, P20 Copy Option exists, P21 비제네릭 Type Alias, P22 Copy struct Read 메서드, P23 Copy struct 생성자 이름 인수 최소 계약은 Accepted이며,
나머지 상세는 Draft입니다. [P17 함수 이름 인수](docs/development-v0.1/NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md)는 구현·검증 완료입니다. [P18 함수 기본 인수](docs/development-v0.1/DEFAULT_ARGUMENTS_STAGE_B_PROPOSAL.md)와 [P20 Copy Option exists](docs/development-v0.1/EXISTS_STAGE_B_PROPOSAL.md)도 구현·검증 완료입니다. [P21 Type Alias](docs/development-v0.1/ALIAS_STAGE_B_PROPOSAL.md)도 구현·검증 완료입니다. [P22 Read 메서드](docs/development-v0.1/METHOD_STAGE_B_PROPOSAL.md)도 구현·검증 완료입니다. 직접 실행할 [예제·테스트 명령](TESTING.md)을 제공합니다.

Nova 컴파일러의 Stage A와 Stage B 제어 흐름·지역/전역 const·고정 폭 정수·char·float·cast·Module·Copy struct·Copy Tuple·Copy Enum/match 구현입니다. 언어 사양은 `docs/`의 원본
Documentation Pack과 사용자가 제공한 Canonical Decisions를 따릅니다.
원본 사양 파일은 보존하며, 사용자 승인된 상세 계약을 별도 문서로 추가했습니다.

## 현재 구현

Copy struct 패턴의 `Data(n:, ..)`는 `Data(n: n, ..)`과 같은 이름 바인딩입니다.
필드명 뒤의 콜론으로 축약을 표시하며, 기존 위치 패턴 `Data(n, ..)`은 선언 순서로 대응합니다.
축약은 `let`, `var`, `const`, `match`의 struct 패턴에서 사용할 수 있습니다.
[축약 패턴 예제](examples/struct_pattern_shorthand.nova)와 [테스트 명령](TESTING.md#struct-필드-패턴-축약)을 제공합니다.

페이로드가 없는 Enum 및 Option 변형은 `Event::Idle()`, `Option::None()`처럼 빈 괄호를 붙여 생성하고 매칭할 수 있습니다. `Option::None()` 생성식은 `Option<int>`와 같은 기대 타입이 필요합니다. [예제](examples/nullary_variant_patterns.nova)

`Event::Idle(..)`과 `Option::None(..)`도 패턴에서 사용할 수 있습니다. `..`는 남은 필드가 0개인 경우도 허용하며, 지정한 변형의 태그를 검사합니다.

Unit 값 `()`도 `(..)` 또는 `(..,)`에 매칭됩니다. 두 표기는 Unit 문맥에서 변수를 바인딩하지 않습니다. [예제](examples/unit_rest_patterns.nova)

패턴을 괄호로 묶을 수 있습니다. `(p)`는 내부 패턴 `p`를 그대로 적용하고, `(p,)`는 원소가 하나인 튜플을 매칭합니다. [예제](examples/grouped_patterns.nova)

정수 패턴 `low through high`는 양 끝을 포함합니다. 예를 들어 `-3 through 3`은 `-3`부터 `3`까지 매칭합니다. 겹치는 범위와 누락된 구간은 `match` 검사에 반영됩니다. [예제](examples/integer_range_patterns.nova)

Copy 원소를 담는 배열을 `[1, 2]`처럼 만들고 `values[0]`으로 읽을 수 있습니다. `var`로 선언한 배열은 `values[0] = 3`처럼 갱신할 수 있으며, 배열 지역 변수를 다른 변수의 초기값으로 쓰거나 대입하면 소유권이 이동합니다. 이동한 원본을 다시 읽으면 `N4101`이 발생하며, 가변 원본은 새 값으로 재초기화할 수 있습니다. 두 변수에서 배열을 계속 사용하려면 `values.clone()`으로 복제합니다. 중첩 배열은 `matrix[0][1]`처럼 읽고, 가변 배열이라면 같은 경로에 대입할 수 있습니다. 잘못된 인덱스는 해당 소스 위치에서 실행을 중단합니다. [예제](examples/arrays.nova)

`values.length()`와 `values.capacity()`는 각각 길이와 용량을 `uint64`로 반환합니다. 가변 지역 배열에서 `values.push(value)`로 Copy 원소를 추가하고, `values.push(take value)`로 배열을 소유한 원소를 옮길 수 있습니다. 공간이 부족하면 용량을 늘립니다. [예제](examples/array_growth.nova)

`values.reserve(additional)`은 현재 길이에 `additional`을 더한 만큼의 용량을 확보합니다. 배열 길이와 기존 원소는 그대로입니다. [예제](examples/array_reserve.nova)

가변 지역 배열의 `values.pop()`은 마지막 원소를 제거하고 `Option<T>`로 반환합니다. 중첩 배열에서는 빠진 내부 배열의 소유권이 `Some`으로 이동하며, 배열이 비어 있으면 `none`을 반환합니다. [예제](examples/array_pop.nova)

배열을 소유한 구조체, 튜플, `Option`, `Result`를 배열에 담을 수 있습니다. `rows[0].id`처럼 원소의 Copy 필드를 읽거나 `rows.pop()`으로 원소 전체를 꺼낼 수 있습니다. 배열을 복제해도 그 복제본의 원소는 이후 원본의 교체와 제거에 영향을 받지 않습니다. [직접 테스트](TESTING.md#move-원소를-담은-배열)

사용자 `drop`이 있는 값도 배열에 담을 수 있습니다. 원소를 교체하면 이전 값을 정리하고, `pop()`으로 꺼내면 호출자가 소유권을 받습니다. 배열이 정리될 때는 남은 원소의 `drop`을 역순으로 실행합니다. 이 원소를 담은 배열의 `clone()`은 원소 복제 계약이 필요합니다. [직접 테스트](TESTING.md#사용자-drop-배열-원소)

`Result<Array<T>, E>`와 `Result<T, Array<E>>`는 성공값이나 오류값에 배열을 담습니다. `Result::Success(values)`와 `Result::Error(values)`는 배열의 소유권을 옮깁니다. `try`는 성공 배열을 꺼내거나 오류 배열을 호출자에게 전달하며, 오류로 반환할 때 먼저 지역 배열을 정리합니다. [직접 테스트](TESTING.md#배열을-담은-result)

구조체와 튜플도 배열을 소유할 수 있습니다. 생성할 때 배열의 소유권이 구조체나 튜플로 이동합니다. 필드의 원소를 읽거나 `clone()`으로 배열을 복제할 수 있고, `var` 필드에는 새 배열을 대입할 수 있습니다. 이동은 구조체나 튜플 전체를 대상으로 하며, 값이 스코프를 벗어나면 소유한 필드를 역순으로 정리합니다. [직접 테스트](TESTING.md#배열을-소유하는-구조체와-튜플)

가변 지역 변수와 `var` 필드를 거치는 경로는 `table.rows[i].values[j] = value`처럼 갱신할 수 있습니다. 인덱스는 왼쪽부터 평가한 뒤 오른쪽 값을 평가합니다. 대입할 때 각 배열의 경계를 검사하며 `clone()`으로 만든 복제본은 기존 값을 유지합니다. [직접 테스트](TESTING.md#배열-인덱스와-필드를-섞은-대입)

`func increment(change n: int) { n = n + 1 }`은 호출자의 값을 갱신합니다. `increment(change count)`처럼 호출하며, 가변 지역 변수·필드·배열 원소를 인자로 전달할 수 있습니다. 함수가 실행되는 동안 해당 위치를 독점으로 빌립니다. 서로 다른 구조체 필드처럼 겹치지 않는 위치는 같은 호출에서 각각 빌릴 수 있습니다. [직접 테스트](TESTING.md#change-매개변수)

구조체 메서드에서 `change self`는 `item.update()` 호출 시 `item`을 독점으로 빌려 `var` 필드를 갱신합니다. `take self`는 메서드에 소유값을 넘깁니다. 호출한 쪽에서 그 값을 다시 쓰려면 재초기화해야 하며, Copy 값은 복사해서 전달합니다. [직접 테스트](TESTING.md#메서드-수신자-소유권)

구조체에 `drop { print("closed") }`를 선언하면 소유값을 정리할 때 이 블록을 실행합니다. `self`로 필드에 접근할 수 있습니다. 블록이 끝나면 소유 필드를 선언의 역순으로 정리합니다. [직접 테스트](TESTING.md#사용자-정의-drop)

`try outcome`은 `drop`이 있는 페이로드를 담은 `Result`를 소비해 성공값을 꺼내거나 오류값을 호출자에게 전달합니다. `match take outcome`에서도 페이로드를 바인딩할 수 있습니다. 가드는 값을 읽을 수 있고, 선택된 분기가 소유권을 받습니다. [직접 테스트](TESTING.md#drop-페이로드-이동)

사용자 정의 `enum`의 변형에도 배열을 소유하는 값을 담을 수 있습니다. `match value`는 태그와 Copy 필드를 읽습니다. 소유 페이로드를 바인딩하려면 `match take value`로 열거형 전체를 이동하거나 함수에서 새로 반환된 값을 매칭합니다. 해제 시 활성 변형의 필드를 선언 역순으로 정리합니다. [직접 테스트](TESTING.md#배열을-소유하는-열거형)

`String`은 배열·구조체·튜플·열거형의 원소나 필드로 사용할 수 있습니다. 런타임에서 만든 문자열은 마지막 소유자가 스코프를 벗어나거나 값을 교체할 때 메모리가 해제됩니다. 문자열 리터럴은 정적 UTF-8 데이터로 유지되며, 읽기 인자로 넘긴 문자열은 호출이 끝난 뒤에도 호출자가 사용할 수 있습니다. [직접 테스트](TESTING.md#문자열-소유권과-정리)

Copy 원소 배열의 `a.asReadOnlySpan()`은 읽기 전용 지역 뷰를 만듭니다. 뷰는 `length()`, 인덱싱, `slice(start, end)`를 지원합니다. 슬라이스는 끝 인덱스를 제외하며, 범위가 잘못되면 해당 위치에서 실행을 중단합니다. 마지막 사용 전에는 원본 배열을 이동하거나 변경할 수 없으며, 마지막 사용 뒤에는 원본을 다시 변경할 수 있습니다. 가변 배열의 `a.asSpan()`은 뷰의 인덱스로 원소를 변경할 수 있게 하며, 마지막 사용까지 원본에 대한 다른 접근을 제한합니다. 가변 뷰에서 `slice(start, end)`로 만든 자식 뷰를 사용하는 동안에는 부모 뷰에 접근할 수 없습니다. `let (left, right) = span.splitAt(index)`는 겹치지 않는 두 뷰를 만들며, 가변 자식 뷰를 모두 사용한 뒤에는 부모를 다시 사용할 수 있습니다. `readAt(index)`와 `changeAt(index)`는 선택한 원소를 담는 길이 1의 뷰를 만듭니다. 함수는 `ReadOnlySpan<T>`나 `Span<T>` 매개변수로 뷰를 빌릴 수 있습니다. 뷰를 반환하려면 반환 타입과 호환되는 뷰 매개변수가 하나여야 하며, 반환값은 이 매개변수에서 파생되어야 합니다.

`let (_) = expression`은 초기화 식을 평가하고 그 결과를 버립니다. 구조 분해 안에서 `(_)`나 `field: (_)`로 표시한 필드는 따로 읽지 않습니다.

- `nova-core-ids`: 데이터베이스 내에서 안정적인 정수 `FileId`.
- `nova-source`: append-only UTF-8 `SourceDatabase`, 반열린 바이트 `Span`,
  지연 계산되는 `LineIndex`, Unicode scalar 기준의 1-based 표시 위치.
- `nova-diagnostics`: `DiagnosticCode`, Severity, Primary/Secondary Label,
  Note, Suggestion 및 Plain/ANSI/JSON/Snapshot Renderer.
- `nova-syntax`: 공식/승인 키워드, token, END origin 등 단계 독립 자료형.
- `nova-lexer`: UTF-8 lossless scanning, Unicode XID, Literal/Escape, 중첩 주석/보간,
  오류 진단, 결정적 token dump, Stage A END 정규화.
- `nova-ast`: byte Span과 source-order 자식 ID를 보존하는 Arena, AstNodeId,
  Error Node, 반복형 Visitor와 결정적 dump. 의미 TypeId/DefId는 포함하지 않습니다.
- `nova-parser`: 승인된 Stage A 함수·let·return·if/else, typed parameter, positional call,
  기본 표현식·문자열 보간, P04 var·대입·while·break/continue, P05 함수 내부/P06 전역 const, P08 문자/P09 실수 리터럴, P10 cast, P11 import·visibility, P12 struct·field 경로, P13 Tuple·numeric projection, P14 Enum·statement match, P21 top-level type alias, P22 struct Read instance method. 구문 복구 포함.
- `nova-hir`: AST와 분리된 flat HIR, SymbolId/SourceOrigin, Primitive/Unit 정규화와 String/char decode, 파일별 root/ownership/ImportEdge bundle.
- `nova-resolve`: ScopeTree/DefId/DefinitionRegistry/ResolutionMap, 함수·전역 const forward reference, 원 DefId import alias·visibility, 지역 Scope·가변성, P12 분리 type namespace·원자 import, P22 nominal member registry.
- `nova-types`: TypeInterner, 8종 정수·Float32/64·Bool/Char/String/Unit, IntegerValue/FloatValue·lossless conversion와 ConstValue, nominal StructId/FieldId, structural Tuple shape·nominal Enum/Variant와 checked mixed layout.
- `nova-typecheck`: expected type/TypeTable, Literal 범위·인수·return·Bool 조건·불변 대입·loop jump,
  P05/P06 const checked 평가와 10,000-node budget·ConstEvaluation table, cross-file 전역 dependency/SCC 순환 진단, 기대/peer literal 문맥과 승격 metadata, char scalar 비교, Copy struct/Tuple 생성·projection·가변 경로·const, Copy Enum 생성·binder·coverage 검사, P21 선언 scope의 iterative alias 정규화·순환/한도 검사, P22 immutable receiver·member visibility·named/default offset.
- `nova-mir`: 비SSA Place/Operand/Rvalue, BasicBlock CFG, source-order Call Terminator,
  명시적인 Widen·short-circuit/if/return/while·jump/const Lowering과 타입·초기화·순환 CFG 검증, aggregate 생성/읽기/갱신과 원 ID/path/layout 독립 검증, Enum 생성·tag dispatch·active payload CFG proof, P22 receiver-first snapshot·static callee·method full-body proof.
- `nova-codegen`: immutable verified CodegenUnit, Backend trait/Target/Options/Artifact/error 경계.
- `nova-codegen-llvm`: LLVM 21.1.8 textual IR, checked arithmetic/CFG, verify와 COFF/ELF Object 생성, struct snapshot 인수/out 반환 private ABI.
- `nova-driver`: root-relative 파일 discovery, exact spelling·canonical root·physical identity, 1,024-module 제한과 결정적 FileId.
- `nova-cli`: 소스·패키지 검사, 포맷, API 문서, LLVM IR 출력, 편집기 언어 서버, Windows x64 MSVC와 Linux x64 GNU 빌드·실행·테스트.

의존 방향은 `nova-diagnostics → nova-source → nova-core-ids`입니다.
Lexer의 의존 방향은 `nova-lexer → nova-syntax/nova-source/nova-diagnostics`입니다.
Parser의 production 의존 방향은 `nova-parser → nova-ast/nova-syntax/nova-source/nova-diagnostics`입니다.
Lexer 연동은 Parser 테스트의 dev dependency로만 사용합니다.
HIR은 AST/Source/Syntax에, Resolver는 HIR에, TypeChecker는 HIR/Resolver/Types에 의존합니다.
Driver가 Source/AST/HIR discovery를 제공하며 Core는 파일 I/O에 의존하지 않습니다.
HIR→TypeChecker, Types→LLVM 의존은 없습니다.
MIR은 HIR/Resolve/Types/TypeCheck에 의존하고 LLVM을 포함하지 않습니다.
Unicode 18.0.0의 XID 데이터는 고정된 unicode-ident 1.0.26을 vendor에 포함했습니다.
Rust 1.80 이상이 필요하며 `cargo test --workspace --offline`으로 빌드할 수 있습니다.

`check`, `tokens`, `ast`, `hir`, `resolve`, `mir`, `build`, `run`, `emit-ir`에 `--diagnostic-format json`을 지정하면 진단을 표준 오류에 한 줄당 JSON 객체 하나로 출력합니다. 각 객체에 진단 코드, 심각도, UTF-8 바이트 범위, 줄과 열이 포함됩니다. 기본 출력 형식은 `plain`입니다.

`nova tokens <file.nova>`는 한 파일의 토큰 종류, UTF-8 바이트 범위, 원문을 출력합니다. 기본 출력에는 공백과 주석도 포함되며, `--normalized`를 지정하면 파서가 받는 토큰과 문장 종료 토큰의 출처를 확인할 수 있습니다.

`nova ast <file.nova>`는 한 파일의 구문 트리를 출력합니다. 첫 줄에 루트 노드 ID를 표시하고, 이어서 각 노드의 종류, 바이트 범위, 자식 ID를 보여줍니다. 구문 오류가 있어도 복구된 트리를 확인할 수 있습니다.

`nova hir <file.nova>`는 입력 파일과 가져온 모듈의 HIR을 출력합니다. 모듈 간 연결, 심볼, 노드의 원본 바이트 범위 등을 타입 검사 전에 확인할 수 있습니다.

`nova resolve <file.nova>`는 이름 해석 단계의 스코프, 가져온 이름, 선언 ID와 참조의 연결을 출력합니다. 이름을 해석하지 못해도 확인 가능한 결과를 출력하고 진단은 표준 오류에 기록합니다.

`nova mir <file.nova>`는 타입 검사와 MIR 검증을 거친 뒤 함수별 지역 변수, 기본 블록, 분기, 호출, 반환을 출력합니다. `main`이 없는 모듈에도 사용할 수 있습니다.
`--format dot`을 지정하면 함수별 제어 흐름을 Graphviz DOT로 출력합니다.
`--function <name>`은 텍스트와 DOT 출력을 해당 함수의 본문으로 좁힙니다. 이름이 여러 모듈에서 겹치면 `--function lib::helper::value`처럼 모듈 경로를 붙여 선택할 수 있습니다. 모듈 경로의 기준은 `--source-root`입니다.

```powershell
cargo run -p nova-cli --offline -- mir examples/grouped_patterns.nova --format dot --function main > flow.dot
```

Clang과 링커 없이 모듈의 LLVM IR을 표준 출력으로 확인할 수 있습니다. 기본 대상은 Windows x64 MSVC이며, `--target`으로 Linux x64 GNU를 선택할 수 있습니다. 모듈 IR 생성에는 `main`이 필요하지 않습니다.
실행 파일의 시작 코드를 포함하려면 `--executable`을 사용합니다. `-o`를 지정하면 새 파일에 IR을 쓰며, 같은 이름의 파일이 이미 있으면 오류를 반환합니다.

```powershell
cargo run -p nova-cli --offline -- emit-ir examples/hello.nova --target x86_64-unknown-linux-gnu
cargo run -p nova-cli --offline -- emit-ir examples/hello.nova --executable -o hello.ll
```

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace --all-features
```

## 구현 경계

`FileId`는 하나의 데이터베이스 안에서 파일 추가 순서에 따라 배정됩니다.
영구 캐시 ID나 경로/content hash가 아닙니다. 소스는 추가 후 수정할 수 없으므로
기존 ID, Span, 지연 LineIndex는 그대로 유지됩니다.

`Span::new`는 범위 순서를 검사하고 `SourceDatabase::slice`와 진단 Renderer는
파일 존재 여부, 범위, UTF-8 경계를 검사합니다. EOF의 빈 Span은 유효합니다.
잘못된 UTF-8 입력은 교체 문자 없이 `SourceError::InvalidUtf8`로 반환합니다.
Driver는 입력/읽기/UTF-8/root 오류를 N8001 source event 또는 유효한 import Span으로 보고합니다.

LineIndex는 LF, CRLF, CR을 처리하고 원본 바이트를 보존합니다. 이는 소스 표시의
구현 선택이며 Lexer의 문장 종료/END 의미를 정의하지 않습니다.
표시 열은 NOVA-078에 따라 Unicode scalar 수이며 터미널 셀 폭과 다를 수 있습니다.
Snapshot은 ANSI 없이 Plain 형식을 사용하고 경로 구분자를 `/`로 표시합니다.
진단에는 바이트 범위와 원본 위치가 함께 남습니다.

NOVA-070의 `ReadOnlySpan`, `splitAt`, pointer+length ABI 및 region 계약은
NOVA-002와 사용자 Stage 순서에 따라 언어 수준 Stage C 작업으로 남깁니다.
이번 컴파일러 `Span`은 해당 언어 타입과 별개인 소스 위치 자료형입니다.

## 다음 단계

1. Lexer/Token/Stage A END 정규화 완료: [승인 기준](docs/development-v0.1/ACCEPTED_LEXER.md).
2. Stage A Parser/AST 완료: [P01 승인 범위와 전용 EBNF](docs/development-v0.1/PARSER_STAGE_A_PROPOSAL.md).
3. HIR·최소 이름/타입 검사와 frontend pass/fail harness 완료: [P02 승인 범위](docs/development-v0.1/SEMANTICS_STAGE_A_PROPOSAL.md).
4. MIR lowering/validation 완료: [구현·검증 경계](docs/development-v0.1/MIR_IMPLEMENTATION.md).
5. [P03](docs/development-v0.1/NATIVE_STAGE_A_PROPOSAL.md) 승인과 Windows x64 Stage A Native/Hello E2E 완료:
   [명령·지원·검증 기록](docs/development-v0.1/NATIVE_IMPLEMENTATION.md).
6. [P04 가변 변수·반복문](docs/development-v0.1/CONTROL_STAGE_B_PROPOSAL.md)과 Windows Native 검증 완료:
   [구현·검증 기록](docs/development-v0.1/CONTROL_IMPLEMENTATION.md).
7. [P05 함수 내부 const](docs/development-v0.1/CONST_STAGE_B_PROPOSAL.md)와 Windows Native 검증 완료:
   [구현·검증 기록](docs/development-v0.1/CONST_IMPLEMENTATION.md).
8. [P06 단일 파일 전역 const](docs/development-v0.1/GLOBAL_CONST_STAGE_B_PROPOSAL.md)와
   [전용 EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_GLOBAL_CONST.ebnf) 구현 완료:
   [구현·검증 기록](docs/development-v0.1/GLOBAL_CONST_IMPLEMENTATION.md).
9. [P07 고정 폭 정수 타입·손실 없는 승격](docs/development-v0.1/INTEGER_STAGE_B_PROPOSAL.md) 구현 완료:
   [타입·const·MIR·Native 검증 기록](docs/development-v0.1/INTEGER_IMPLEMENTATION.md), [예제](examples/integers.nova).
10. [P08 char·scalar 비교·UTF-8 보간](docs/development-v0.1/CHAR_STAGE_B_PROPOSAL.md)과
    [전용 EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_CHAR.ebnf) 구현 완료:
    [구현·검증 기록](docs/development-v0.1/CHAR_IMPLEMENTATION.md), [예제](examples/characters.nova).
11. [P09 float·IEEE 결과·숫자 승격·보간](docs/development-v0.1/FLOAT_STAGE_B_PROPOSAL.md)과
    [전용 EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_FLOAT.ebnf) 구현 완료:
    [구현·검증 기록](docs/development-v0.1/FLOAT_IMPLEMENTATION.md), [예제](examples/floats.nova).
12. [P10 명시적 숫자 cast](docs/development-v0.1/CAST_STAGE_B_PROPOSAL.md)와
    [전용 EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_CAST.ebnf) 구현 완료:
    [checked 변환·const·Native 검증 기록](docs/development-v0.1/CAST_IMPLEMENTATION.md), [예제](examples/casts.nova).
13. [P11 Module·다중 파일 최소 계약](docs/development-v0.1/MODULE_STAGE_B_PROPOSAL.md)과
    [전용 EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_MODULE.ebnf) 구현 완료:
    [구현·검증 기록](docs/development-v0.1/MODULE_IMPLEMENTATION.md), [두 파일 수용 fixture](docs/development-v0.1/module-proposal-fixtures/README.md).
14. [P12 Copy struct 최소 계약](docs/development-v0.1/STRUCT_STAGE_B_PROPOSAL.md)·[전용 EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_STRUCT.ebnf)·[수용 fixture](docs/development-v0.1/struct-proposal-fixtures/README.md) 구현 완료: [검증 기록](docs/development-v0.1/STRUCT_IMPLEMENTATION.md), [예제](examples/structs.nova).
15. [P13 Copy Tuple 최소 계약](docs/development-v0.1/TUPLE_STAGE_B_PROPOSAL.md)·[전용 EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_TUPLE.ebnf) 구현 완료: [검증 기록](docs/development-v0.1/TUPLE_IMPLEMENTATION.md), [예제](examples/tuples.nova).
16. [P14 Copy Enum·statement match 계약](docs/development-v0.1/ENUM_STAGE_B_PROPOSAL.md)·[전용 EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_ENUM.ebnf) 구현 완료: [검증 기록](docs/development-v0.1/ENUM_IMPLEMENTATION.md), [예제](examples/enums.nova).
17. 후속 float remainder/math API, 패키지 증분 검사 및 릴리스 검증.

제공된 NOVA-014는 일반 요구사항을 담고 있지만 실제 EBNF Production은 없습니다.
Stage A는 별도로 사용자 승인된 `GRAMMAR_STAGE_A.ebnf`를 따릅니다.
P04 확장은 `GRAMMAR_STAGE_B_CONTROL.ebnf`를 따릅니다.
P05 함수 내부 const 확장은 `GRAMMAR_STAGE_B_CONST.ebnf`를 따릅니다.
P06 단일 파일 전역 const 확장은 `GRAMMAR_STAGE_B_GLOBAL_CONST.ebnf`를 따릅니다.
P08 문자 리터럴 확장은 `GRAMMAR_STAGE_B_CHAR.ebnf`를 따릅니다.
P09 실수 리터럴 확장은 `GRAMMAR_STAGE_B_FLOAT.ebnf`를 따릅니다.
P10 명시적 숫자 변환 확장은 `GRAMMAR_STAGE_B_CAST.ebnf`를 따릅니다.
P11 Module/import/visibility 확장은 `GRAMMAR_STAGE_B_MODULE.ebnf`를 따릅니다.
P12 Copy struct/field 확장은 `GRAMMAR_STAGE_B_STRUCT.ebnf`를 따릅니다.
P13 Tuple/type/numeric field 확장은 `GRAMMAR_STAGE_B_TUPLE.ebnf`를 따릅니다.
P14 Enum/match 확장은 `GRAMMAR_STAGE_B_ENUM.ebnf`를 따릅니다.
전체 `GRAMMAR.ebnf`의 미래 Stage 구문은 여전히 Draft입니다.

네이티브 빌드는 Windows x64 MSVC와 Linux x64 GNU에서 호스트용 실행 파일을 만듭니다. Clang 21.1.8, Rust와 호스트 링커가 필요합니다. [Linux 검증](TESTING.md#linux-x64-네이티브-검증)과 [테스트 실행](TESTING.md#테스트-실행)을 참조하세요.
기본 Cargo tests에는 실제 LLVM/Native tests가 ignored이며 별도 명령으로 실행합니다. 기반 테스트는 Rust
기반 계층의 UTF-8, 범위 오류, EOF, 혼합 줄바꿈, 대형 파일, 진단 Snapshot,
JSON escaping 및 Suggestion 위치 검증을 다룹니다.
Lexer lexical pass/fail fixture와 source reconstruction/중첩 mode/END/회귀 테스트도 포함합니다.
lexical pass는 프로그램 전체 타입 검사나 실행 성공을 뜻하지 않습니다.
Parser-pass 역시 구문 수용만 뜻합니다. 이름·타입·실행 결과는 보장하지 않습니다.
frontend-pass는 승인된 Stage A/P04~P14 이름·타입·const 검사 성공을 뜻하며 Native 실행 성공이 아닙니다.
Parser 입력은 normalized tokens여야 하며, 잘못된 API 입력은 ParseInputError로 반환합니다.
잘못된 Nova 구문은 N1101~N1103와 recovery AST로 반환합니다. 호출자는 Lexer와 Parser
오류를 모두 확인한 후 lowering해야 합니다. 기본 nesting limit은 128이며 1~128로 설정 가능합니다.
P04 loop 내부의 nesting limit 초과는 N8901, 가변 지역 var 외 대상 대입은 N3004입니다.
P05 const의 허용성/checked 산술 실패는 N3201, initializer 예산 초과는 N3202입니다.
P06 전역 const도 같은 예산을 따르고 정적 순환은 N3202입니다. 실행을 생략하는 RHS도 dependency graph에 포함합니다.
사용자 함수 print의 builtin shadow는 허용하며 전역 const print는 N2002로 거부합니다.

의미 분석 API/구현 경계는 [P02 구현 계약](docs/development-v0.1/SEMANTICS_IMPLEMENTATION.md)에 있습니다.
Stage A `print`는 `print(string) -> Unit`이며 정수/float/Bool/Char 출력은 보간 문자열을 사용합니다.
P09 float는 IEEE 결과·canonical NaN·±0·점진적 underflow와 최단 fixed decimal 출력을 보존합니다.
float 상수 평가의 host 환경 제어는 현재 x86_64를 지원합니다.
P10 숫자 `as`는 원래 operand 타입을 유지하고 변환 값의 범위를 검사합니다.
실패는 const에서 N3201, Native에서 전체 cast Span의 `numeric cast out of range` Abort입니다.
main 존재/signature는 fragment 검사에서 강제하지 않으며 Native entry 단계에서 검사합니다.
MIR은 arithmetic과 interpolation을 abstract 연산으로 보존하고 LLVM/Runtime이 P03 정책으로 구현합니다.
MIR 검증 성공은 Native 실행 성공을 뜻하지 않습니다. 실제 Native tests는 별도로 실행합니다.

## Hello Nova 실행 (Windows x64)

```powershell
$env:NOVA_CLANG = (Resolve-Path 'target/toolchains/llvm-21.1.8/bin/clang.exe').Path # 또는 설치된 clang.exe
cargo run -p nova-cli -- check examples/hello.nova
cargo run -p nova-cli -- run examples/hello.nova
cargo run -p nova-cli -- build examples/hello.nova -o hello.exe
cargo run -p nova-cli -- run examples/hello.nova --profile release
cargo run -p nova-cli -- run examples/loops.nova
cargo run -p nova-cli -- run examples/loops.nova --profile release
cargo run -p nova-cli -- run examples/constants.nova
cargo run -p nova-cli -- run examples/constants.nova --profile release
cargo run -p nova-cli -- run examples/global_constants.nova
cargo run -p nova-cli -- run examples/global_constants.nova --profile release
cargo run -p nova-cli -- run examples/characters.nova
cargo run -p nova-cli -- run examples/characters.nova --profile release
cargo run -p nova-cli -- run examples/floats.nova
cargo run -p nova-cli -- run examples/floats.nova --profile release
```

출력은 `Hello, Nova` 뒤 LF이며 정상 종료는 0입니다. `-o`는 기존 파일을 덮어쓰지 않습니다.
GitHub clone에는 LLVM binary가 포함되지 않습니다. 설치·시험 방법은 Native 구현 기록을 확인하세요.

[P14 Copy Enum·statement match](docs/development-v0.1/ENUM_STAGE_B_PROPOSAL.md)는 Accepted / 구현 완료다.
[구현 기록](docs/development-v0.1/ENUM_IMPLEMENTATION.md), [standalone 예제](examples/enums.nova),
[두 파일 수용 예제](docs/development-v0.1/enum-proposal-fixtures/README.md)를 제공한다.

[P15 Copy Option·Result·nullable](docs/development-v0.1/OPTION_RESULT_STAGE_B_PROPOSAL.md)는 Accepted / 구현 완료다.
[구현 기록](docs/development-v0.1/OPTION_RESULT_IMPLEMENTATION.md), [standalone 예제](examples/option_result.nova),
[두 파일 수용 예제](docs/development-v0.1/option-result-proposal-fixtures/README.md)와 [직접 실행 명령](TESTING.md)을 제공한다.
Copy payload·T?·문맥/none·match·const·private ABI를 지원한다. try는 P16이며 Array·String/Move payload·사용자 Generic은 후속이다.

[P16 Copy try·Result 오류 전파](docs/development-v0.1/TRY_STAGE_B_PROPOSAL.md)는 Accepted / 구현 완료다.
[구현 기록](docs/development-v0.1/TRY_IMPLEMENTATION.md)·[51-production 문법](docs/development-v0.1/GRAMMAR_STAGE_B_TRY.ebnf)·[두 파일·부정 18사례](docs/development-v0.1/try-proposal-fixtures/README.md)와
[독립 예제](examples/try_result.nova)·[직접 실행 명령](TESTING.md)을 제공한다.

[P17 함수 이름 인수](docs/development-v0.1/NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md)는 Accepted / 구현 완료다.
`f(right:2,left:1)`과 leading positional/named 혼합, import alias·Unicode label·mapped 타입 문맥을 지원한다.
인수는 소스 순서로 한 번씩 평가·snapshot한 뒤 매개변수 순서로 전달한다. try Error는 뒤 인수와 호출을 건너뛴다.
[구현 기록](docs/development-v0.1/NAMED_ARGUMENTS_IMPLEMENTATION.md)·[독립 예제](examples/named_arguments.nova)·[직접 실행 명령](TESTING.md)을 제공한다.
기본 인수는 P18, Read 메서드는 P22, Copy struct 이름 생성자는 P23을 따른다. overload·Enum/sum 이름 생성자는 후속이다.

[P18 상수 표현식 함수 기본 인수](docs/development-v0.1/DEFAULT_ARGUMENTS_STAGE_B_PROPOSAL.md)는 Accepted / 구현 완료다.
`func f(a:int8=1,b:int8=2)`의 생략 인수를 declaration-module scope의 typed 상수로 채운다.
제공 인수를 소스 순서로 평가·snapshot한 뒤 caller에서 생략 기본값을 declaration order로 materialize한다.
[구현 기록](docs/development-v0.1/DEFAULT_ARGUMENTS_IMPLEMENTATION.md)·[독립 예제](examples/default_arguments.nova)·[직접 실행 명령](TESTING.md)을 제공한다.
Copy struct 이름 생성자는 P23을 따른다. runtime/parameter 의존 default·const function·overload·Enum/sum 이름 생성자는 후속이다.

[P19 loop·정수 범위 for](docs/development-v0.1/RANGE_LOOP_STAGE_B_PROPOSAL.md)는 Accepted / 구현·검증 완료다.

[P20 Copy Option postfix exists](docs/development-v0.1/EXISTS_STAGE_B_PROPOSAL.md). Accepted / 구현·검증 완료다.
`value exists`는 intrinsic Option의 Some이면 true, None이면 false다. operand를 한 번 평가하고 const/default에서도 지원한다.
[구현 기록](docs/development-v0.1/EXISTS_IMPLEMENTATION.md)·[독립 예제](examples/exists.nova)·[직접 실행 명령](TESTING.md)을 제공한다.


[P23 Copy struct 생성자 이름 인수](docs/development-v0.1/STRUCT_NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
`Point(y:2,x:1)`의 field 대응·source-order 평가/snapshot·const/default·private 접근·Source/MIR 검증을 지원한다.
[구현 기록](docs/development-v0.1/STRUCT_NAMED_ARGUMENTS_IMPLEMENTATION.md)·[독립 예제](examples/struct_named_arguments.nova)·[직접 실행 명령](TESTING.md)을 제공한다.
P23 생성자 기능을 지원한다. explicit init·field default·Enum/sum named payload·Array·일반 Move/Drop은 후속이다.

[P24 중첩 Copy 패턴·Tuple match](docs/development-v0.1/NESTED_PATTERN_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
중첩 Enum/Option/Result·Copy Tuple/Unit 패턴, 불변 binder와 합집합 완전성·도달성 검사, 자원·Source/MIR 검증을 지원한다.
[60-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_NESTED_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/nested-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/NESTED_PATTERN_IMPLEMENTATION.md)·[독립 예제/명령](TESTING.md)을 제공한다.
guard·or/range·일반 literal·struct destructuring·Array·Move/Drop은 후속 계약이다.


[P25 Copy match guard](docs/development-v0.1/GUARD_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
Bool guard·pattern-success 단일 평가·false continuation·unguarded 합집합 coverage·try·Source/MIR 검증을 지원한다.
[61-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_GUARD.ebnf)·[수용 fixture](docs/development-v0.1/guard-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/GUARD_IMPLEMENTATION.md)·[독립 예제/명령](TESTING.md)을 제공한다.
Array·일반 Move/Drop·guard truth/refinement 증명은 후속 계약이다.


[P26 irrefutable Copy let 구조 분해](docs/development-v0.1/DESTRUCTURING_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
Tuple/Unit/single-variant Enum·불변 Copy binder·initializer 단일 평가/snapshot·선언 시점·N3103·Source/MIR 검증을 지원한다.
[62-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_DESTRUCTURING.ebnf)·[수용 fixture](docs/development-v0.1/destructuring-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/DESTRUCTURING_IMPLEMENTATION.md)·[직접 예제/명령](TESTING.md)을 제공한다.
var/const/parameter/for/assignment 구조 분해·Array·일반 Move/Drop은 후속 계약이다.


[P27 가변 Copy var 구조 분해](docs/development-v0.1/VAR_DESTRUCTURING_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
Tuple/Unit/single-variant Enum의 mutable Copy binder·직접/기존 경로 대입·initializer 단일 평가/snapshot·Source/Resolved/Checked/MIR 검증을 지원한다.
[62-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_VAR_DESTRUCTURING.ebnf)·[수용 fixture](docs/development-v0.1/var-destructuring-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/VAR_DESTRUCTURING_IMPLEMENTATION.md)·[직접 예제/명령](TESTING.md)을 제공한다.
let/match binder는 immutable이다. const/Array·일반 Move/Drop 등은 후속 계약이다.


[P28 함수 내부 Copy const 구조 분해](docs/development-v0.1/CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
Tuple/Unit/single-variant Enum·불변 상수 binder·initializer 한 번 평가·cached component 값·실패 전파·Source/Checked/MIR 검증을 지원한다.
[62-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_CONST_DESTRUCTURING.ebnf)·[수용 fixture](docs/development-v0.1/const-destructuring-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/CONST_DESTRUCTURING_IMPLEMENTATION.md)·[직접 예제/명령](TESTING.md)을 제공한다.
전역 구조 분해·const 함수·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P29 전역 Copy const 구조 분해까지 완료**다.
[P29 계약](docs/development-v0.1/GLOBAL_CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_GLOBAL_CONST_DESTRUCTURING.ebnf)·[수용 fixture](docs/development-v0.1/global-const-destructuring-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/GLOBAL_CONST_DESTRUCTURING_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
component import/가시성·forward reference·공유 initializer 평가·정적 group 순환을 지원한다. Array·const 함수·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P30 숫자·char·Copy struct statement match까지 완료**다.
[P30 계약](docs/development-v0.1/COPY_VALUE_MATCH_STAGE_B_PROPOSAL.md)·[수용 fixture](docs/development-v0.1/copy-value-match-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/COPY_VALUE_MATCH_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
whole Copy binder/wildcard·Bool guard·snapshot·보수적 완전성/도달성을 지원한다. Array·literal/field pattern·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P31 Unicode char literal 패턴까지 완료**다.
[P31 계약](docs/development-v0.1/CHAR_PATTERN_STAGE_B_PROPOSAL.md)·[62-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_CHAR_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/char-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/CHAR_PATTERN_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
root/nested char literal·escape alias·guard·bounded coverage·MIR equality를 지원한다. 정수/float/string literal·field pattern·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P32 고정 폭 정수 literal 패턴까지 완료**다.
[P32 계약](docs/development-v0.1/INTEGER_PATTERN_STAGE_B_PROPOSAL.md)·[63-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_INTEGER_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/integer-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/INTEGER_PATTERN_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
8종 checked literal·radix/zero alias·Int8/UInt8 전체 domain·nested/guard·MIR equality를 지원한다. float/string literal·field/range pattern·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P33 Copy struct 위치 패턴까지 완료**다.
[P33 계약](docs/development-v0.1/STRUCT_PATTERN_STAGE_B_PROPOSAL.md)·[64-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_STRUCT_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/struct-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/STRUCT_PATTERN_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
nominal/import struct pattern·private field 검사·let/var/const 분해·bounded coverage·Source/MIR projection을 지원한다. 이름 field/rest 패턴·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P34 Copy struct 이름 필드 패턴까지 완료**다.
[P34 계약](docs/development-v0.1/STRUCT_NAMED_PATTERN_STAGE_B_PROPOSAL.md)·[66-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_STRUCT_NAMED_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/struct-named-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/STRUCT_NAMED_PATTERN_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
역순/위치 prefix field label·전체 field 대응·정규화 plan·let/var/const·coverage/Source/MIR를 지원한다. rest/shorthand·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P35 Copy struct trailing rest 패턴까지 완료**다.
[P35 계약](docs/development-v0.1/STRUCT_REST_PATTERN_STAGE_B_PROPOSAL.md)·[67-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_STRUCT_REST_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/struct-rest-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/STRUCT_REST_PATTERN_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
struct trailing rest·부분 field 대응·전체 initializer 평가·sparse const/coverage/MIR를 지원한다. shorthand·Tuple/Enum rest·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P36 Copy Tuple trailing rest 패턴까지 완료**다.
[P36 계약](docs/development-v0.1/TUPLE_REST_PATTERN_STAGE_B_PROPOSAL.md)·[68-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_TUPLE_REST_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/tuple-rest-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/TUPLE_REST_PATTERN_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
Tuple trailing rest·명시 prefix·Unit 구분·전체 initializer 평가·prefix const/coverage/MIR를 지원한다. middle rest·Enum payload rest·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P37 Copy Enum·sum payload trailing rest 패턴까지 완료**다.
[P37 계약](docs/development-v0.1/PAYLOAD_REST_PATTERN_STAGE_B_PROPOSAL.md)·[69-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_PAYLOAD_REST_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/payload-rest-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/PAYLOAD_REST_PATTERN_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
Enum/Option/Result payload trailing rest·명시 prefix·tag/전체 initializer 평가·const/coverage/MIR를 지원한다. middle rest·named payload·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P38 Copy Tuple 중간 rest 패턴까지 완료**다.
[P38 계약](docs/development-v0.1/TUPLE_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_TUPLE_MIDDLE_REST.ebnf)·[수용 fixture](docs/development-v0.1/tuple-middle-rest-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/TUPLE_MIDDLE_REST_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
Tuple middle rest·prefix/suffix·실제 field_indices/annotation·전체 initializer 평가·const/coverage/MIR를 지원한다. struct/Enum middle rest·rest binder·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P39 Copy Enum·sum payload 중간 rest 패턴까지 완료**다.
[P39 계약](docs/development-v0.1/PAYLOAD_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_PAYLOAD_MIDDLE_REST.ebnf)·[수용 fixture](docs/development-v0.1/payload-middle-rest-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/PAYLOAD_MIDDLE_REST_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
Enum·sum payload middle rest·prefix/suffix·실제 field_indices/annotation·전체 initializer 평가·const/coverage/MIR를 지원한다. struct middle rest·rest binder·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P40 Copy struct 중간 rest 패턴까지 완료**다.
[P40 계약](docs/development-v0.1/STRUCT_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_STRUCT_MIDDLE_REST.ebnf)·[수용 fixture](docs/development-v0.1/struct-middle-rest-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/STRUCT_MIDDLE_REST_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
struct middle rest·prefix/suffix·실제 field_indices/annotation·전체 initializer 평가·const/coverage/MIR를 지원한다. shorthand·rest binder·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P41 float literal 패턴까지 완료**다.
[P41 계약](docs/development-v0.1/FLOAT_PATTERN_STAGE_B_PROPOSAL.md)·[71-production EBNF](docs/development-v0.1/GRAMMAR_STAGE_B_FLOAT_PATTERN.ebnf)·[수용 fixture](docs/development-v0.1/float-pattern-proposal-fixtures/README.md)·[구현 기록](docs/development-v0.1/FLOAT_PATTERN_IMPLEMENTATION.md)·[직접 테스트](TESTING.md).
Float32/64 literal pattern·직접 반올림·signed-zero/NaN IEEE 비교·finite/complement coverage·nested/guard/try를 지원한다. range/or·string literal·Array·일반 Move/Drop은 후속 계약이다.
