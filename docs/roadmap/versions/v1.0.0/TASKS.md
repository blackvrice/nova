# Nova v1.0.0 · 안정 계약

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V10-REL-001 안정판

- 선행 V9-TEST-002 / 후속 판본 심사
- 대상 `crates/nova-cli/src/version.rs`
- 사양과 지원 계약 봉인. 정상 사례는 `공개 API 재빌드`, 경계 사례는 `무통지 삭제`로 고정한다. 판본 위험인 ‘RC 이후 변경 유입’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-cli` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 호환성 검사 차단 및 기존 검사 통과가 종료 조건이다.

- [언어 설계 검토안](../../language/LANGUAGE_VERSION_PLAN.md) · REL-001 · RC 이후 변경 목록을 심사하고 실험 표기와 공개 지원표를 분리한다.
