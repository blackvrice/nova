# Nova v0.3.0 · 타입·수명

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V3-MEM-002 수명·탈출 분석

- 선행 V2-TEST-001, MEM-001 / 후속 V3-TYPE-005, V3-ERR-002, V5-OOP-003, V6-ASYNC-002, V7-FFI-002
- 대상 `crates/nova-mir/src/validate.rs`, `crates/nova-mir/src/captures.rs`
- 경로별 소유자와 뷰 추적. 정상 사례는 `마지막 읽기 후 변경`, 경계 사례는 `뷰 사용 전 재할당`로 고정한다. 판본 위험인 ‘과도한 거부’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-mir` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 탈출과 무효화 차단 및 기존 검사 통과가 종료 조건이다.

## Phase 2 · V3-TYPE-005 제약·추론 안정화

- 선행 TYPE-003, V3-MEM-002 / 후속 V4-STD-003, V4-STD-004, V5-OOP-004, V5-OOP-007
- 대상 `crates/nova-typecheck/src/interfaces.rs`
- 공개 서명과 제약 해석 고정. 정상 사례는 `유일한 제약`, 경계 사례는 `순환 제약`로 고정한다. 판본 위험인 ‘과도한 거부’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 순환 경로 진단 및 기존 검사 통과가 종료 조건이다.

## Phase 3 · V3-ERR-002 오류와 정리

- 선행 ERR-001, V3-MEM-002 / 후속 V3-LANG-006, V4-STD-003, V5-OOP-006
- 대상 `crates/nova-mir/src/lower.rs`
- try와 조기 반환의 Drop 순서. 정상 사례는 `실패 전파`, 경계 사례는 `이미 이동한 자원 정리`로 고정한다. 판본 위험인 ‘과도한 거부’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-mir` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 각 생존 자원 역순 한 번 및 기존 검사 통과가 종료 조건이다.

## Phase 4 · V3-LANG-006 defer·using

- 선행 V3-ERR-002 / 후속 판본 심사
- 대상 `crates/nova-parser/src/parser.rs`, `crates/nova-mir/src/lower.rs`
- 어휘 범위 정리. 정상 사례는 `파일 닫기 등록`, 경계 사례는 `등록 뒤 소유권 이동`로 고정한다. 판본 위험인 ‘과도한 거부’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-parser` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 중복 정리 거부 및 기존 검사 통과가 종료 조건이다.
