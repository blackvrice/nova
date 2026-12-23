# TEST PLAN

기준 커밋 2ff285a의 Windows workspace에서 941건 PASS. ignored 네이티브 시험은 별도로 실행한다.

## 목표 범위

19. 테스트 및 검증

각 Phase 완료 시 관련 테스트를 실행한다.

기존 Rust workspace 구조를 확인하고 적용 가능한 경우
다음 명령을 실행한다.

cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked

저장소에서 지정한 offline, toolchain, feature 및
CI 실행 규칙이 있다면 해당 규칙을 우선한다.

반드시 다음 테스트를 포함한다.

- Unit Test
- Integration Test
- Compile-pass Test
- Compile-fail Test
- Regression Test
- Golden Test
- Runtime Test
- Native Backend Test
- Memory Safety Test
- Performance Test
- Edition Compatibility Test
- Package Integration Test
- Installation Test

테스트 결과는 다음으로 구분한다.

PASS
FAIL
BLOCKED
NOT RUN

실행하지 않은 테스트를 PASS로 기록하지 않는다.

환경 문제와 실제 구현 오류를 구분한다.

## Phase 5.5 · UTF-8 문자열 편집

native_profiles에서 mutable_string 및 unicode_string을 Debug와 Release로 실행한다. cli의 mutable_string은 불변성, 이동, 뷰 충돌과 LLVM 호출 횟수를 검사한다. runtime_float에서 string_edit로 단독 재사용, 분리, 경계 실패를 검사한다. runtime_abi의 무시된 교차 연결 시험에는 이전 컴파일러와 런타임을 지정한다.
