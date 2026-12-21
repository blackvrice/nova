# 구현 대조

기준은 d29ca1d893e0e6e51f9d38b820459c370ef2d890, v0.2.0 이후 일곱 커밋이다. [워크스페이스](../../../Cargo.toml) 버전은 0.2.0이다. [릴리스 기록](../../development-v0.2/RELEASE_NOTES.md)과 [개발 기록](../../development-v0.3/PROGRESS.md)을 구분한다. 기본 0.1, 확장 파일의 `// nova: 0.2`를 유지한다. 0.3 출시나 새 판본을 가정하지 않는다. 추적된 AGENTS.md는 없었다.

[전체 텍스트 조사](INVENTORY.md) → [0.1 통합 사양](../../Nova_All_Specifications.md) 및 [결정](../../canonical_decisions.json) → [0.1 범위](../../development-v0.1/RELEASE_REVIEW.md) → [0.2 증분 문법](../../development-v0.2/GRAMMAR.ebnf) → [최신 구현표](../../development-v0.3/FEATURE_MATRIX.md) 순으로 차이를 조사했다. 원문에만 있는 기능은 구현 근거가 아니다. VERIFIED는 해당 기록의 범위로 한정한다.

|층과 근거|관찰과 한계|
|---|---|
|[Lexer](../../../crates/nova-lexer/src/scanner.rs) · [토큰](../../../crates/nova-syntax/src/lib.rs) · [Parser](../../../crates/nova-parser/src/parser.rs)|IMPLEMENTED. 확장 raw, 보간, 인접 토큰 연산, END, range for, 문맥 defer와 예약 using. 전체 후보 문법은 [충돌표](GRAMMAR_CONFLICT_ANALYSIS.md)에서 분리한다.|
|[AST](../../../crates/nova-ast/src/lib.rs) · [HIR](../../../crates/nova-hir/src/lib.rs) · [해석](../../../crates/nova-resolve/src/lib.rs)|IMPLEMENTED. Binding, Block, Defer, Using과 정의 참조를 구분한다. 새 접근자는 아직 이 경로를 공유한다는 보장이 없다.|
|[타입](../../../crates/nova-typecheck/src/lib.rs) · [원시 메서드](../../../crates/nova-typecheck/src/primitives.rs) · [예제 09](../../../examples/v03/09_option_result.nova)|PARTIAL. 제네릭 추론·패턴과 Result 상태 별칭이 있다. isSome, isNone의 존재로 map이나 unwrap 지원을 추정하지 않는다.|
|[정리](../../../crates/nova-mir/src/lower.rs) · [소유권](../../../crates/nova-mir/src/validate.rs) · [효과](../../../crates/nova-mir/src/effects.rs)|PARTIAL. lexical cleanup과 뷰 생존, 위험 요약은 noPanic 증명이 아니다. [예제 11](../../../examples/v03/11_defer_cleanup.nova)과 [12](../../../examples/v03/12_using_file.nova)의 Windows 검증은 개발 기록에 있다.|
|[배열](../../../crates/nova-typecheck/src/arrays.rs) · [List](../../../examples/v03/08_dynamic_list.nova) · [객체](../../../examples/v02/object_oriented.nova)|PARTIAL. STD-003의 PLANNED는 전체 계약이다. 이미 List 호출이 있으며 class의 존재가 상속 승인을 뜻하지 않는다. 독립 표준 패키지 제공 범위는 UNKNOWN이다.|
|[코드 생성](../../../crates/nova-codegen/src/lib.rs) · [LLVM](../../../crates/nova-codegen-llvm/src/lib.rs) · [런타임](../../../crates/nova-runtime/src/lib.rs)|IMPLEMENTED. 기존 네이티브 경로와 런타임을 기준으로 삼는다. 제안 레이아웃과 타깃별 ABI는 미검증이다.|
|[CLI](../../../crates/nova-cli/src/main.rs) · [드라이버](../../../crates/nova-driver/src/lib.rs) · [통합 시험](../../../crates/nova-cli/tests/cli.rs) · [네이티브](../../../crates/nova-cli/tests/native_profiles.rs) · [CI](../../../.github/workflows/ci.yml)|VERIFIED 범위는 기존 기록의 실행 표본이다. 기존 CURRENT_STATUS의 920과 후속 945는 다른 시점의 집계다. 이번 문서 작업은 그 수치를 재측정하지 않았다.|

구판과 원장 차이는 [별도 제안](LANGUAGE_DECISIONS.md)에서 다룬다. 근거가 모자란 세부 표기는 UNKNOWN이며 DRAFT는 채택이나 미구현 판정이 아니다.
