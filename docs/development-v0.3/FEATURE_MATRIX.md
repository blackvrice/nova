# 구현 상태

경로는 crates/ 아래다. 미검증은 지원을 뜻하지 않는다.

|ID|상태|소스|시험|근거|
|---|---|---|---|---|
|MEM-002|Partially Implemented|nova-mir/src/validate.rs|nova-cli/tests/cli.rs|마지막 사용과 반환 검사 및 [분석 비용](PERFORMANCE.md) 확인. [캡처·부분 이동 경계](MEMORY_SAFETY.md) 검증, [부분 생성 정리](RESOURCE_MANAGEMENT.md) 검증|
|TYPE-005|Partially Implemented|nova-typecheck/src/generics.rs|nova-cli/tests/cli.rs|구체 타입 추론 시험 통과, [제약 순환 경로](TYPE_SYSTEM.md) 확인, 중첩 배열·반환 타입과 공개 별칭 검증|
|ERR-002|Partially Implemented|nova-typecheck/src/primitives.rs, nova-mir/src/lower.rs|nova-cli/tests/cli.rs, nova-cli/tests/native_profiles.rs, nova-cli/tests/native.rs, nova-mir/tests/mir.rs|[filter·okOr·ok·err 변환, andThen·orElse의 합류, map·mapErr의 분기와 소유권, 강제 추출과 panic, 기본값, 초기화 실패와 루프 이탈 정리](RESOURCE_MANAGEMENT.md) 검증|
|LANG-006|Partially Implemented|nova-parser/src/parser.rs, nova-typecheck/src/lib.rs, nova-mir/src/lower.rs|nova-cli/tests/cli.rs, native_profiles.rs|[using과 직접 호출 defer](RESOURCE_MANAGEMENT.md) 지원. 지역 구조체 한 개의 읽기 빌림 지원|
|STD-003|Partially Implemented|nova-typecheck/src/arrays.rs, nova-mir/src/validate.rs|nova-cli/tests/native_profiles.rs, nova-cli/tests/cli.rs|Array와 List 별칭 유지. 배열과 뷰의 isEmpty, first, last 및 Map.isEmpty 구현. 추가 컬렉션 API와 고정 길이 타입 필요|
|V3-NUM|Partially Implemented|nova-typecheck/src/primitives.rs, nova-mir/src/lower.rs|nova-cli/tests/cli.rs, nova-cli/tests/native_profiles.rs|정수·실수 범위와 실수 epsilon, isFinite 및 반올림 계열, 정수 checkedDiv, 포화 산술 및 비트 연산 7종, 정수·실수 절댓값과 부호, min/max/clamp 및 정수 2~36진 변환 및 실수 파싱 구현. Convert 정확 변환 구현. 두 호스트 최종 검증 필요|
|STD-005|Partially Implemented|nova-typecheck/src/primitives.rs, nova-cli/runtime/stage_a.rs|nova-cli/tests/native_profiles.rs|기본 조회, 스칼라 배열, 포함·접두사·접미사와 위치·횟수 검색, 대소문자·공백·자소 뒤집기 구현. 치환·반복과 split·lines·splitOnce·join·substring·slice·패딩·toString 구현. UTF-8 변환·검사와 format 구현. StringBuilder 생성·추가·용량·변환·편집 구현. 두 호스트 최종 검증 필요|
|STD-004|Partially Implemented|nova-resolve/src/lib.rs|nova-driver/tests/modules.rs, nova-cli/tests/cli.rs|Core Prelude 우선순위와 판본 격리 검증. 모듈 단위 use와 한정 호출 구현|
|PERF-020|Partially Implemented|nova-mir/src/validate.rs|nova-cli/benches/conformance.rs|두 플랫폼 후보 측정 필요|

## Phase 5.5 · UTF-8 문자열 편집

V3-STR-003~009 구현 · UTF-8 공유, 수정 시 분리, 스칼라 편집, Builder 변환, 0.2 판본 연결 연산자. [범위](STRING_MEMORY_MODEL.md)
