# ERROR HANDLING

try는 오류 타입과 정리 순서를 보존해야 한다. Option의 none과 Result의 Err를 구분한다. crates/nova-typecheck/src/sums.rs에서 기존 처리를 확인한다.

## 목표 범위

Option 및 Result 개선

기존 구현을 확인하고 부족한 API를 추가한다.

Option<T>

- isSome
- isNone
- unwrap
- unwrapOr
- unwrapOrElse
- expect
- map
- andThen
- filter
- orElse
- okOr

Result<T, E>

- isOk
- isErr
- unwrap
- unwrapErr
- unwrapOr
- unwrapOrElse
- expect
- map
- mapErr
- andThen
- orElse
- ok
- err

기존 try 및 Option 기본값 연산자와 의미를 통일한다.

콜백 기반 API는 현재 제네릭과 함수 타입의
실제 지원 범위를 확인한 후 구현한다.

noPanic 계약을 위반하는 호출은 정확히 진단한다.
