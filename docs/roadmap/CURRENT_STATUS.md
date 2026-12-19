# 분석 기준과 증거

로컬 main 88828cf, 시작 시 origin/main 추적값과 동일. v0.1.0 → bf8d08b부터 73개 파일 차이. 102cea5 watch → 0697a49 explain → e2dd01b 심벌·수정 → 88828cf 명시적 보간 순이다. [Cargo](../../Cargo.toml)는 Rust 1.80, 패키지 0.1.0이다. 루트 AGENTS.md와 하위 추적 AGENTS.md가 없다. vendor와 생성 캐시는 언어 구현으로 세지 않았다.

## 직접 확인

Windows x64에서 같은 HEAD로 cargo build --workspace --locked --offline 성공. cargo test --workspace --locked --offline --no-fail-fast에서 61개 결과 합계 920 통과, 실패 0, ignored 204. NOVA_CLANG에 로컬 21.1.8을 지정하고 cargo test -p nova-cli --test native_profiles --locked --offline -- --ignored로 그중 3개 통과. 나머지 201개, Linux 재실행, Miri·sanitizer, 전체 성능·깨끗한 설치, 태그 독립 재빌드는 이번 조사에서 미검증이다. 실행 로그는 로컬 target/road-{build,tests,native}.log이며 영구 증거는 커밋과 명령 및 테스트 이름이다.

- [네이티브 시험](../../crates/nova-cli/tests/native_profiles.rs) generated_programs_preserve_observable_behavior_across_formatting_and_profiles는 LANG-001/002/004의 정상 조합과 평가 순서, edition_output_separates_streams_and_keeps_legacy_module_newlines는 STD-002를 다룬다. 모든 피연산자 조합의 증명은 아니다.
- [frontend](../../crates/nova-typecheck/tests/frontend.rs) method_overloads_check_visibility_mutability_and_ties는 OOP-002, [LSP](../../crates/nova-cli/tests/lsp.rs) quick_fix_is_versioned_range_scoped_and_requires_selection 등은 TOOL-002의 증거다.
- [CI](../../.github/workflows/ci.yml)는 check, minimum-rust, runtime-safety, ownership-sanitizer, 두 native, 후보 증거 및 두 clean 작업을 정의한다. 정의만으로 성공을 판정하지 않는다. [테스트 지침](../../TESTING.md)과 [기존 증거](../development-v0.1/CONFORMANCE_EVIDENCE.md)를 분리한다.
- [루트 설명](../../README.md)의 P17~23 후속 표기는 당시 경계다. [초기화](../../crates/nova-typecheck/src/initializers.rs) 및 [CLI 사례](../../crates/nova-cli/tests/cli.rs)에 public/internal init과 분기 초기화가 있다. class는 [HIR](../../crates/nova-hir/src/lib.rs)의 class 표시를 가진 구조이며 상속 근거가 되지 않는다.
- [초기 EBNF](../development-v0.1/GRAMMAR.ebnf), [증분 EBNF](../development-v0.2/GRAMMAR.ebnf)와 parser.rs를 대조했다. 증분 파일만으로 전체 문자열·판본·대입을 재구축할 수 없다. [원본 결정](../canonical_decisions.json), [승인 범위](../development-v0.1/RELEASE_REVIEW.md), [현재 설계](../development-v0.2/DECISIONS.md)는 각각 다른 시점이다.
- crates에서 TODO, FIXME, todo!(, unimplemented!( 표식 검색 결과 없음. tools/docs/topics-middle.mjs의 미래용 TODO 설명은 실행 코드가 아니다. 미지원은 [계약표](FEATURE_CONTRACTS.md)의 구현 경계 및 요구사항 차이로 판단했다. 모든 경로를 형식 검증한 결과가 아니다.

설계 승인 범위는 0.1 검토표에 한정한다. 0.2 동작 관측은 범위 승인과 별개다. 이후 판본과 번호는 모두 제안이다.

COMP-001은 lexer_and_parser_bound_diagnostics_without_losing_source_recovery와 ids_source_order_and_recovery_snapshot_are_stable에서 복구 경계를 확인했다. LANG-001은 const_exponents_and_shift_bounds_are_checked를 함께 실행했다. CLI의 class A 인스턴스 a == a 반례에는 N2101이 기대된다. 객체 동일성 연산의 근거가 아니다.
