# 시험과 판정

[기존 지침](../../TESTING.md)의 도구 버전과 fixture를 고정한다. cargo build --workspace --locked --offline 후 cargo test --workspace --locked --offline --no-fail-fast를 실행한다. cargo fmt --all -- --check와 cargo clippy --workspace --all-targets --locked --offline -- -D warnings를 별도 기록한다.

- 단위 시험은 토큰 보존, 타입 제약, CFG 합류다. 통합 시험은 CLI → 실행 파일과 LSP overlay다. compile pass/fail을 쌍으로 두고 실패 코드·주 위치·미생성 산출물을 확인한다. 회귀마다 원본 최소 입력을 유지한다.
- golden은 AST·MIR·출력·종료 상태를 비교한다. property 기반 입력은 formatter 멱등성, lexer 원문 복원을 확인한다. fuzz는 깊은 중첩, 잘린 UTF-8·manifest, 오류 복구를 분리하고 seed와 축소 입력을 보존한다.
- runtime은 NOVA_CLANG 설정 후 cargo test -p nova-cli --test native_profiles -- --ignored를 실행한다. 이 명령은 전체 ignored를 대체하지 않는다. 실패 경로의 누수·중복 해제는 sanitizer와 Drop 계수로 검사한다.
- 양 호스트 C ABI 호출자·이전 헤더·실행 파일을 교차 비교한다. [성능](PERFORMANCE_PLAN.md), [부트스트랩](SELF_HOSTING_PLAN.md), 대규모 의존 DAG의 단일 변경 및 병렬 순서 차이를 별도 기록한다. SELF-001 시험은 이전 단계에서만 필수다.

실행에 사용한 SHA, 명령, 플랫폼, 통과·실패·제외 수와 로그 위치가 없으면 검증 완료로 올리지 않는다.
