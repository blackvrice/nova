# Nova v0.8.0 · 프로젝트와 도구

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V8-PKG-003 Workspace·재현 빌드

- 선행 V2-PKG-002, V7-OS-001 / 후속 V9-SDK-001, V9-TEST-002, PKG-004
- 대상 `crates/nova-driver/src/package/lock.rs`
- 다중 패키지 고정. 정상 사례는 `동일 lock 재빌드`, 경계 사례는 `서로 충돌하는 버전`로 고정한다. 판본 위험인 ‘오래된 인덱스’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-driver` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 결정적 충돌 경로 및 기존 검사 통과가 종료 조건이다.

## Phase 2 · V8-TOOL-003 편집·디버깅

- 선행 V2-TOOL-002, V7-COMP-004, V4-STD-004 / 후속 V9-TEST-002
- 대상 `crates/nova-cli/src/lsp.rs`
- 시그니처, import, 인레이, 중단점. 정상 사례는 `유효 호출`, 경계 사례는 `모호한 후보 자동 선택`로 고정한다. 판본 위험인 ‘오래된 인덱스’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-cli` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 선택 강제 없이 후보 표시 및 기존 검사 통과가 종료 조건이다.

- [언어 설계 검토안](../../language/LANGUAGE_VERSION_PLAN.md) · NX-28·29 · 시험 발견, 판본별 도구 및 오프라인 패키지 검증을 연결한다.
