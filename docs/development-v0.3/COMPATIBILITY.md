# 판본 대조

[0.2 배포 기록](../roadmap/versions/v0.2.0/COMPLETION_REPORT.md)과 tools/tests/compatibility.sh를 기준으로 출력, 오류 위치, 잠금 파일, 캐시를 비교한다. 기존 출력 함수 동작을 판본별로 고정한다. 전체 구판 비교는 NOT RUN.

## e7c6cb2 이후 중첩 추론 변경 검증

Windows x64에서 이전 0.1.0과 0.2.0의 release 실행 파일, 이번 개발 빌드로 각 입력의 기대 출력을 debug와 release에서 대조했다. 6개 입력 × 해당 구판과 개발판 × 2개 프로필의 24회가 통과했다. Linux x64 GNU에서는 개발 빌드로 같은 입력을 실행했다.

- 0.1 · tools/tests/fixtures/stage-d/generics.nova, examples/utf8.nova, examples/sums.nova
- 0.2 · examples/v02/generic_library.nova, examples/v02/collections.nova, examples/v02/generic_visits.nova

새로운 타입 근거가 없는 [[], []]는 계속 거부한다. 두 판본의 기본 문법과 기존 출력 함수에 변경이 없다. 이 표본만으로 전체 구판 호환성이나 설치를 승인하지 않는다.

## Phase 5.5 · UTF-8 문자열 편집

기존 3필드 string 레이아웃과 C FFI 허용 타입을 유지한다. 새 내부 심볼을 사용하는 코드는 컴파일러와 런타임을 함께 갱신한다. 기존 concat 및 보간과 StringBuilder를 유지한다.

## STD-003-E · 정렬 런타임

sort와 binarySearch는 내부 심볼 nova_collection_order를 사용한다. 기존 Array와 Span의 필드와 공개 FFI 타입은 유지한다. 새 메서드를 사용하는 프로그램은 같은 빌드의 런타임과 연결한다.
