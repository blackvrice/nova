# Nova v0.5.0 · 객체 계약

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V5-OOP-003 Property·getter/setter

- 선행 V3-MEM-002, OOP-002, V4-STD-003 / 후속 V5-OOP-004, V5-OOP-006
- 대상 `crates/nova-typecheck/src/aggregates.rs`
- 접근 권한 분리. 정상 사례는 `읽기 전용 조회`, 경계 사례는 `읽기 전용 증가`로 고정한다. 판본 위험인 ‘재귀 파생과 중복 호출’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 쓰기 권한 진단 및 기존 검사 통과가 종료 조건이다.

## Phase 2 · V5-OOP-004 자동 생성·값 비교

- 선행 V5-OOP-003, V3-TYPE-005 / 후속 V5-OOP-005, V9-TEST-002
- 대상 `crates/nova-typecheck/src/generic_structs.rs`
- toString, equals, hashCode 계약. 정상 사례는 `동일 필드 값`, 경계 사례는 `비교 불가 필드`로 고정한다. 판본 위험인 ‘재귀 파생과 중복 호출’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 동등한 값의 해시 일치 및 기존 검사 통과가 종료 조건이다.

## Phase 3 · V5-OOP-005 연산자 오버로딩

- 선행 V5-OOP-004 / 후속 판본 심사
- 대상 `crates/nova-typecheck/src/overloads.rs`
- 고정 기호와 유일 후보. 정상 사례는 `로컬 타입 덧셈`, 경계 사례는 `양쪽 동률`로 고정한다. 판본 위험인 ‘재귀 파생과 중복 호출’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 모호성 진단 및 기존 검사 통과가 종료 조건이다.

## Phase 4 · V5-OOP-006 단일 상속·동일성

- 선행 V5-OOP-003, V3-ERR-002 / 후속 판본 심사
- 대상 `crates/nova-hir/src/lib.rs`, `crates/nova-mir/src/lower.rs`
- 부모와 자식의 동일 객체. 정상 사례는 `유효 override`, 경계 사례는 `sealed 재정의`로 고정한다. 판본 위험인 ‘재귀 파생과 중복 호출’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-hir` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 실제 타입 정리 한 번 및 기존 검사 통과가 종료 조건이다.

## Phase 5 · V5-OOP-007 기본 구현·확장

- 선행 V3-TYPE-005, OOP-002 / 후속 판본 심사
- 대상 `crates/nova-typecheck/src/interfaces.rs`
- 명시적 충돌 해소. 정상 사례는 `고유 기본 구현`, 경계 사례는 `기본 구현 둘`로 고정한다. 판본 위험인 ‘재귀 파생과 중복 호출’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 구현 요구 진단 및 기존 검사 통과가 종료 조건이다.

- [언어 설계 검토안](../../language/LANGUAGE_VERSION_PLAN.md) · NX-10~15 · 초기화·프로퍼티부터 검증하고 인덱서·파생·위임을 검토한다. 클래스 상속은 승인 전 격리한다.
