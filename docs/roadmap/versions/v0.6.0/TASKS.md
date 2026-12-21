# Nova v0.6.0 · 동시성 경계

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V6-ASYNC-002 전송·메모리 모델

- 선행 ASYNC-001, V3-MEM-002, V4-STD-005 / 후속 V6-ASYNC-003, V7-OPT-001
- 대상 `crates/nova-mir/src/captures.rs`
- 공유와 이동 구별. 정상 사례는 `소유권 이전`, 경계 사례는 `지역 뷰 전송`로 고정한다. 판본 위험인 ‘교착과 취소 누락’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-mir` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 경쟁 가능한 캡처 거부 및 기존 검사 통과가 종료 조건이다.

## Phase 2 · V6-ASYNC-003 Task·채널·취소

- 선행 V6-ASYNC-002 / 후속 ASYNC-004
- 대상 `crates/nova-runtime/src/lib.rs`
- 부모 종료 전 join. 정상 사례는 `자식 정상 종료`, 경계 사례는 `취소된 대기`로 고정한다. 판본 위험인 ‘교착과 취소 누락’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-runtime` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 자원과 작업자 잔류 없음 및 기존 검사 통과가 종료 조건이다.

- [언어 설계 검토안](../../language/LANGUAGE_VERSION_PLAN.md) · NX-02·04·19·27 · 전송과 join을 먼저 검증한다. 값 분기와 파이프는 비용 재심만 한다.
