# Nova v0.4.0 · 컬렉션·표준 기반

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V4-STD-003 FixedArray·Array·List

- 선행 V3-TYPE-005, V3-ERR-002 / 후속 V4-STD-005, V5-OOP-003
- 대상 `crates/nova-typecheck/src/arrays.rs`
- 길이와 용량, 뷰 구분. 정상 사례는 `길이 2에 원소 둘`, 경계 사례는 `길이 불일치`로 고정한다. 판본 위험인 ‘Array 의미 변경’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 고정 크기 불일치 정적 거부 및 기존 검사 통과가 종료 조건이다.

## Phase 2 · V4-STD-004 Core·Prelude

- 선행 V3-TYPE-005 / 후속 V4-STD-005, V8-TOOL-003
- 대상 `crates/nova-resolve/src/lib.rs`
- 최소 이름 집합. 정상 사례는 `명시 use로 가리기`, 경계 사례는 `실패한 use`로 고정한다. 판본 위험인 ‘Array 의미 변경’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-resolve` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 내장으로 오류 은폐 금지 및 기존 검사 통과가 종료 조건이다.

## Phase 3 · V4-STD-005 필수 표준 API

- 선행 V4-STD-003, V4-STD-004 / 후속 V6-ASYNC-002, SELF-001
- 대상 `crates/nova-runtime/src/lib.rs`
- 텍스트·파일·경로와 반복. 정상 사례는 `UTF-8 왕복`, 경계 사례는 `손상된 바이트`로 고정한다. 판본 위험인 ‘Array 의미 변경’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-runtime` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 오류와 자원 반환 및 기존 검사 통과가 종료 조건이다.

- [언어 설계 검토안](../../language/LANGUAGE_VERSION_PLAN.md) · NX-05~09·16~18 · 제약과 상수 키 → 인라인 길이 → shape → 뷰 순으로 검토한다. 명목 ID와 텍스트 경계를 별도 시험한다.
