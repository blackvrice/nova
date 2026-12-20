# RESOURCE MANAGEMENT

기존 crates/nova-mir/src/lower.rs의 정리 경로를 확장한다. 새 defer와 using은 미지원이다. 강제 종료 시 정리 보장을 약속하지 않는다.

## 목표 범위

7. Phase 3 — 자원 관리와 오류 처리

기존 V3-ERR-002와 V3-LANG-006을 구현한다.

7.1 Drop

- 스코프 종료 시 자원 해제
- 생성된 자원의 역순 해제
- 이미 이동된 자원 제외
- 부분 초기화 객체 처리
- 중복 Drop 방지
- 정상 반환 및 조기 반환 처리
- try 오류 전파 처리
- break 및 continue 처리

7.2 defer

스코프 종료 시 실행할 정리 작업을 등록한다.

- 여러 defer의 역순 실행
- 중첩 스코프 지원
- 등록된 이후의 캡처 수명 검사
- 조기 반환 시 실행
- 오류 전파 시 실행
- 반복문별 실행
- 등록되지 않은 경로에서 실행하지 않음
- 정리 대상의 잘못된 이동 차단

7.3 using

파일, 스트림 등 자원 소유 객체에 대한
어휘 범위 기반 자동 정리를 지원한다.

기존 Drop 및 defer와의 실행 순서를 명확하게 정의한다.

동일 자원에 대해 자동 정리와 명시적 정리가
중복 실행되지 않도록 한다.

panic, abort, 프로세스 강제 종료 시의 보장 범위는
기존 런타임 구조에 맞게 정확히 문서화한다.

7.4 Option 및 Result 개선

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
