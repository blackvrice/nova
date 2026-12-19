# Nova v0.2.0 · 생산성 수렴

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V2-LANG-001 비트·거듭제곱

- 선행 COMP-003 / 후속 V2-LANG-002
- 대상 `crates/nova-typecheck/src/const_eval.rs`
- 정수 폭과 우선순위. 정상 사례는 `1 << 2`, 경계 사례는 `폭 이상의 이동`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 위치 포함 panic 및 기존 검사 통과가 종료 조건이다.

## Phase 2 · V2-LANG-002 증감·복합대입

- 선행 V2-LANG-001 / 후속 V2-TEST-001
- 대상 `crates/nova-mir/src/lower.rs`
- 기존 저장 위치를 한 번 계산. 정상 사례는 `가변 정수 i++`, 경계 사례는 `let에 ++`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-mir` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 불변 쓰기 거부 및 기존 검사 통과가 종료 조건이다.

## Phase 3 · V2-LANG-003 삼항·안전접근·기본값

- 선행 ERR-001 / 후속 V2-TEST-001
- 대상 `crates/nova-typecheck/src/sums.rs`
- Copy 필드와 지연 분기. 정상 사례는 `full?.x ?? 0`, 경계 사례는 `소유 필드 이동`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 대체식 중복 실행 없음 및 기존 검사 통과가 종료 조건이다.

## Phase 4 · V2-LANG-004 명시적 보간·raw

- 선행 RT-001 / 후속 V2-LANG-005
- 대상 `crates/nova-lexer/src/scanner.rs`, `crates/nova-hir/src/lib.rs`
- 중괄호와 원문 보존. 정상 사례는 `$"값 {n}"`, 경계 사례는 `미종결 raw`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-lexer` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 호출 순서와 원문 바이트 일치 및 기존 검사 통과가 종료 조건이다.

## Phase 5 · V2-STD-002 출력·edition

- 선행 RT-001 / 후속 V2-TEST-001
- 대상 `crates/nova-runtime/src/lib.rs`
- 스트림과 줄바꿈. 정상 사례는 `println()`, 경계 사례는 `print()`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-runtime` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 빈 print 거부 및 기존 검사 통과가 종료 조건이다.

## Phase 6 · V2-TOOL-002 LSP·빠른수정

- 선행 TOOL-001 / 후속 V2-TEST-001, V8-TOOL-003
- 대상 `crates/nova-cli/src/lsp.rs`
- UTF-16 심벌 검색과 추천. 정상 사례는 `미저장 이름 검색`, 경계 사례는 `오래된 버전 편집`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-cli` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 최신 버전만 제시 및 기존 검사 통과가 종료 조건이다.

## Phase 7 · V2-PKG-002 CLI·의존성 편집

- 선행 PKG-001 / 후속 V2-TEST-001, V8-PKG-003
- 대상 `crates/nova-cli/src/dependencies.rs`
- new/init, add/remove/tree/update, watch, fix, explain. 정상 사례는 `로컬 추가`, 경계 사례는 `순환 추가`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-cli` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 실패 시 manifest 보존 및 기존 검사 통과가 종료 조건이다.

## Phase 8 · V2-LANG-005 정수 포맷

- 선행 V2-LANG-004 / 후속 V2-TEST-001
- 대상 `crates/nova-lexer/src/scanner.rs`, `crates/nova-parser/src/parser.rs`, `crates/nova-hir/src/lib.rs`, `crates/nova-typecheck/src/lib.rs`, `crates/nova-mir/src/lower.rs`, `crates/nova-codegen-llvm/src/emit.rs`
- 십진 최소 폭. 정상 사례는 `{n:04}`, 경계 사례는 `{n:00}`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-lexer` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 부호 포함 폭과 범위 진단 및 기존 검사 통과가 종료 조건이다.

## Phase 9 · V2-TEST-001 판본 전환

- 선행 V2-LANG-002, V2-LANG-003, V2-LANG-005, V2-STD-002, V2-TOOL-002, V2-PKG-002 / 후속 V3-MEM-002
- 대상 `crates/nova-cli/src/main.rs`, `crates/nova-cli/src/version.rs`
- 0.2 이관과 범위 서명. 정상 사례는 `구판 print 이관`, 경계 사례는 `판본 충돌`로 고정한다. 판본 위험인 ‘기존 중괄호·삼항 콜론 충돌’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-cli` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 기존 출력과 같고 재적용 차이 없음 및 기존 검사 통과가 종료 조건이다.

## 가장 먼저 착수할 순서

1. V2-TEST-001-A · 선행 없음. 원안 §17의 15개 조합을 기존 evidence에 행별 연결하고 판본 선택 유무, 파일 첫 줄과 manifest 충돌을 고정한다. cargo test -p nova-cli --test native_profiles -- --ignored에서 기존 세 사례를 보존한다. 범위 승인 전 버전 문자열과 태그 변경 금지.
2. V2-LANG-005-A · A 기준 확보 후 scanner.rs와 parser.rs에서 최상위 콜론만 구분한다. cargo test -p nova-lexer 및 cargo test -p nova-parser로 중첩 호출, 삼항, 손상된 중괄호의 span을 확인한다. 공용 숫자 규칙 변경 금지.
3. V2-LANG-005-B · 앞 단계 후 HIR과 타입 검사에서 폭 범위와 정수 타입을 분리한다. cargo test -p nova-hir 및 cargo test -p nova-typecheck로 음수 최소값 통과와 float 거부를 확인한다. 암시적 문자열 변환 추가 금지.
4. V2-LANG-005-C · B 후 MIR과 LLVM 및 native_profiles.rs를 연결한다. 위 네이티브 명령으로 부호·폭·호출 횟수·formatter 왕복을 비교한 뒤 V2-TEST-001 최종 판정에 전달한다. 기존 ABI와 panic 위치 변경 금지.
