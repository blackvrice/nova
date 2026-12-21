# Nova v0.9.0 · 출시 후보 검증

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V9-SDK-001 외부 SDK 검증

- 선행 V7-FFI-002, V8-PKG-003 / 후속 판본 심사
- 대상 `crates/nova-cli/tests/runtime_abi.rs`
- 한 모듈 비교. 정상 사례는 `동일 입력 재생`, 경계 사례는 `ABI 버전 불일치`로 고정한다. 판본 위험인 ‘개발자 캐시 의존’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-cli` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 실행 전 불일치 검출 및 기존 검사 통과가 종료 조건이다.

## Phase 2 · V9-TEST-002 실사용·RC

- 선행 V8-TOOL-003, V8-PKG-003, V5-OOP-004 / 후속 V10-REL-001
- 대상 `crates/nova-cli/tests/native_profiles.rs`
- 설치와 복구. 정상 사례는 `깨끗한 호스트`, 경계 사례는 `손상된 산출물`로 고정한다. 판본 위험인 ‘개발자 캐시 의존’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-cli` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 배포 중단과 복구 및 기존 검사 통과가 종료 조건이다.

- [언어 설계 검토안](../../language/LANGUAGE_VERSION_PLAN.md) · 공개 후보 · 공개 문법·EBNF, 진단, 표준 API, 지원 ABI와 호환 정책을 동결한다.
