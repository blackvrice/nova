# 구현 상태

경로는 crates/ 아래다. 미검증은 지원을 뜻하지 않는다.

|ID|상태|소스|시험|근거|
|---|---|---|---|---|
|MEM-002|Implemented|nova-mir/src/validate.rs|nova-cli/tests/cli.rs|마지막 사용과 반환 검사 및 [분석 비용](PERFORMANCE.md) 확인. [캡처·부분 이동 경계](MEMORY_SAFETY.md) 검증, [부분 생성 정리](RESOURCE_MANAGEMENT.md) 검증|
|TYPE-005|Implemented|nova-typecheck/src/generics.rs|nova-cli/tests/cli.rs|구체 타입 추론 시험 통과, [제약 순환 경로](TYPE_SYSTEM.md) 확인, 중첩 배열·반환 타입과 공개 별칭 검증|
|ERR-002|Implemented|nova-typecheck/src/primitives.rs, nova-mir/src/lower.rs|nova-cli/tests/cli.rs, nova-cli/tests/native_profiles.rs, nova-cli/tests/native.rs, nova-mir/tests/mir.rs|[filter·okOr·ok·err 변환, andThen·orElse의 합류, map·mapErr의 분기와 소유권, 강제 추출과 panic, 기본값, 초기화 실패와 루프 이탈 정리](RESOURCE_MANAGEMENT.md) 검증. [비제네릭 자유 함수의 noPanic 계약과 N3302](ERROR_HANDLING.md) 구현|
|LANG-006|Implemented|nova-parser/src/parser.rs, nova-typecheck/src/lib.rs, nova-mir/src/lower.rs|nova-cli/tests/cli.rs, native_profiles.rs|[using과 직접 호출 defer](RESOURCE_MANAGEMENT.md) 지원. 지역 구조체의 다중 읽기와 별도 자원의 take 혼용 지원|
|STD-003|Implemented|nova-typecheck/src/arrays.rs, nova-mir/src/validate.rs|nova-cli/tests/native_profiles.rs, nova-cli/tests/cli.rs|[Array와 List, 뷰의 조회와 수정, 정렬, 필터, 변환과 순회](COLLECTIONS.md) 구현. [고정 길이 스칼라 값, 인덱싱, 선형·이진 검색, 원소 교체, 정렬, 복사와 대여 뷰](COLLECTIONS.md) 구현. 고정 배열의 함수형 연산은 iter() 뷰에서 사용한다. 11.1~11.3 기본 API 46개. 함수 포인터 기반 콜백의 캡처는 N1102로 진단한다. P2는 별도 범위다.|
|V3-NUM|Implemented|nova-typecheck/src/primitives.rs, nova-mir/src/lower.rs|nova-cli/tests/cli.rs, nova-cli/tests/native_profiles.rs|정수·실수 범위와 실수 epsilon, isFinite 및 반올림 계열, 정수 checkedDiv, 포화 산술 및 비트 연산 7종, 정수·실수 절댓값과 부호, min/max/clamp 및 정수 2~36진 변환 및 실수 파싱 구현. Convert 정확 변환 구현. [두 호스트 네이티브 검증](STANDARD_LIBRARY.md) 통과|
|STD-005|Implemented|nova-typecheck/src/primitives.rs, nova-cli/runtime/stage_a.rs|nova-cli/tests/native_profiles.rs|기본 조회, 스칼라 배열, 포함·접두사·접미사와 위치·횟수 검색, 대소문자·공백·자소 뒤집기 구현. 치환·반복과 split·lines·splitOnce·join·substring·slice·패딩·toString 구현. UTF-8 변환·검사와 format 구현. StringBuilder 생성·추가·용량·변환·편집 구현. [양쪽 20건 통과](STRING_AND_UNICODE.md)|
|STD-004|Implemented|nova-resolve/src/lib.rs|nova-driver/tests/modules.rs, nova-cli/tests/cli.rs|Core Prelude 우선순위와 판본 격리 검증. 모듈 단위 use와 한정 호출 및 [assert와 panic](STANDARD_LIBRARY.md) 구현|
|V3-TOOLS|Implemented|nova-cli/src/lint.rs, nova-typecheck/src/aliases.rs|nova-cli/tests/cli.rs, nova-cli/tests/native_profiles.rs|[P1 범위와 검증](PRODUCTIVITY.md). 임시 결과의 중복 복제 및 match 진단 포함|
|PERF-020|Partially Implemented|nova-lexer/src/normalize.rs, nova-mir/src/lower.rs, nova-codegen-llvm/src/emit.rs|nova-cli/benches/conformance.rs|[4b32992 Windows 재측정과 Linux 검증 범위](PERFORMANCE.md). 기존 및 신규 초과 지표 재검토 필요|
|V3-TEST|Partially Implemented|nova-driver/src/stdlib, nova-codegen-llvm/src/emit.rs|nova-cli/tests/native_profiles.rs|[검사와 디버깅](STANDARD_LIBRARY.md) 구현. 간접 호출 위치 전달 미지원|
|V3-EX|Implemented|../examples/v03|nova-cli/tests/native_profiles.rs|[20개 예제와 4개 프로젝트](../../examples/v03/README.md) 두 플랫폼과 두 프로필에서 실행|

## Phase 5.5 · UTF-8 문자열 편집

V3-STR-003~009 구현 · UTF-8 공유, 수정 시 분리, 스칼라 편집, Builder 변환, 0.2 판본 연결 연산자. [범위](STRING_MEMORY_MODEL.md)
