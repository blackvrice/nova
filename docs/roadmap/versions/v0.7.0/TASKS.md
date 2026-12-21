# Nova v0.7.0 · 네이티브 품질

아래 Phase는 기능 단위로 분리한다. 기존 구현은 재현 후 부족한 경로만 변경한다. 선행·후속이 다른 판본이면 해당 ID의 원장 증거를 사용한다. P1 이하는 미채택 시 격리한다.

## Phase 1 · V7-OPT-001 최적화 검증

- 선행 V6-ASYNC-002, COMP-003, RT-001 / 후속 V7-COMP-004
- 대상 `crates/nova-codegen-llvm/src/emit.rs`
- 관측 의미 보존. 정상 사례는 `안전한 상수식`, 경계 사례는 `미선택 분기 overflow`로 고정한다. 판본 위험인 ‘잘못된 캐시 적중’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-codegen-llvm` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. O0와 O2 관측 일치 및 기존 검사 통과가 종료 조건이다.

## Phase 2 · V7-COMP-004 증분·디버그 정보

- 선행 V7-OPT-001, PKG-001 / 후속 V7-OS-001, V8-TOOL-003, SELF-001
- 대상 `crates/nova-driver/src/cache.rs`
- 의존 키와 소스 매핑. 정상 사례는 `본문만 수정`, 경계 사례는 `타깃 변경 후 캐시 재사용`로 고정한다. 판본 위험인 ‘잘못된 캐시 적중’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-driver` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 깨끗한 빌드와 의미 일치 및 기존 검사 통과가 종료 조건이다.

## Phase 3 · V7-FFI-002 헤더·핸들

- 선행 FFI-001, V3-MEM-002 / 후속 V7-OS-001, V9-SDK-001
- 대상 `crates/nova-typecheck/src/foreign.rs`
- 소유권 해제 계약. 정상 사례는 `정상 close`, 경계 사례는 `폐기한 핸들`로 고정한다. 판본 위험인 ‘잘못된 캐시 적중’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-typecheck` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 오류 코드로 차단 및 기존 검사 통과가 종료 조건이다.

## Phase 4 · V7-OS-001 Windows·Linux x64

- 선행 V7-FFI-002, V7-COMP-004 / 후속 V8-PKG-003, OS-002
- 대상 `crates/nova-codegen-llvm/src/toolchain.rs`
- COFF와 ELF 계약. 정상 사례는 `동일 타깃 링크`, 경계 사례는 `타깃 혼용`로 고정한다. 판본 위험인 ‘잘못된 캐시 적중’에 주의한다. 기존 golden 완화 금지.
- `cargo test --locked --offline -p nova-codegen-llvm` 실행 후 [통합 시험](TEST_PLAN.md)을 수행한다. 링크 전 오류 및 기존 검사 통과가 종료 조건이다.

- [언어 설계 검토안](../../language/LANGUAGE_VERSION_PLAN.md) · NX-20·21·23·24 · 대상별 ABI와 할당 출처, 상수 평가 한도, 효과 요약을 검토한다.
