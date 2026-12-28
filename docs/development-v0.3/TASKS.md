# 작업 목록

V3-MEM-002-A · P0 · V2-TEST-001 이후. validate.rs에서 Module을 빌려 오류 목록과 생존 통계를 반환한다. 지역 뷰 탈출 또는 소유자 무효화는 실패다. 역방향 고정점에서 방문당 문장 수와 생존 집합 크기에 비례하는 집합 연산을 수행한다. 뷰가 없으면 생존 집합을 할당하지 않는다. 마지막 사용, 분기, 루프, 반환 거부와 중첩 뷰 수를 검사한다. 원자료와 회귀 결과는 PROGRESS에 남긴다.

- V3-MEM-002 · 5. Phase 1 — 메모리 안전성 강화 · [요구사항](REQUIREMENTS.md)
- V3-TYPE-005 · 6. Phase 2 — 타입 시스템과 제네릭 안정화 · [요구사항](REQUIREMENTS.md)
- V3-ERR-002 / V3-LANG-006 · 7. Phase 3 — 자원 관리와 오류 처리 · [요구사항](REQUIREMENTS.md)
- STD-004 · 8. Phase 4 — 표준 라이브러리 아키텍처 · [요구사항](REQUIREMENTS.md)
- STD-005 · 9. Phase 5 — 문자열 및 Unicode · [요구사항](REQUIREMENTS.md)
- V3-NUM · 10. Phase 6 — Numeric 및 Convert · [요구사항](REQUIREMENTS.md)
- STD-003 · 11. Phase 7 — Collections · [요구사항](REQUIREMENTS.md)
- V3-MATH · 12. Phase 8 — Math · [요구사항](REQUIREMENTS.md)
- V3-IO · 13. Phase 9 — Console, IO, File System · [요구사항](REQUIREMENTS.md)
- V3-TIME · 14. Phase 10 — Time, DateTime, Random · [요구사항](REQUIREMENTS.md)
- V3-TOOLS · 15. Phase 11 — 추가 개발 생산성 기능 · [요구사항](REQUIREMENTS.md)
- V3-TEST · 16. Phase 12 — Testing 및 Debug · [요구사항](REQUIREMENTS.md)
- PERF-020 · 17. Phase 13 — 성능 최적화 · [요구사항](REQUIREMENTS.md)
- V3-EX · 18. Phase 14 — 통합 예제 프로젝트 · [요구사항](REQUIREMENTS.md)

## 독립 작업

- V3-MEM-002-B · P0 · A 이후. crates/nova-mir/src/validate.rs와 captures.rs에서 분기별 재초기화, 조기 반환과 캡처 수명을 대조한다. 미초기화 경로는 거부하고 모든 생존 경로에서 재초기화한 값은 허용한다.
- STD-005-A · P1 · 기존 Result 판별에 의존한다. [호출 계약](STDLIB_API_MATRIX.md)과 기존 이름의 출력이 양쪽 프로필에서 같고 잘못된 호출을 거부하면 완료한다.
- V3-EX-A · P1 · [실행 예제](../../examples/v03/README.md). 표준 출력을 바이트 단위로 비교한다. 메모리 예제의 실패 경로는 CLI에서 N4201로 확인한다.

## 상태

- V3-MEM-002-A · PASS. [측정 자료](MEMORY_SAFETY.md)와 [벤치마크](PERFORMANCE.md)를 확인한다.
- V3-MEM-002-B · 분기·루프 재초기화 PASS. 다음 작업은 클로저 캡처가 조기 반환 경로에 걸친 경우와 부분 이동 검사다.
- V3-TYPE-005 · 공개 시그니처와 복수 제약의 순환 거부 진단을 고정한 후 중첩 제네릭 추론을 검증한다.
- STD-005-A · PASS. 두 호스트에서 성공·실패와 기존 이름의 동치, 잘못된 인수·수신자 거부를 확인했다.
- V3-EX-A · 01, 03, 04, 07, 08, 09, 10, 19 PASS. 나머지 12개와 통합 프로젝트 4개는 미완료다.

## 282a541 이후 진행

- V3-MEM-002-B · PASS. 캡처 빌림 전파, 분기별 전체 이동과 조기 반환, 부분 이동 거부를 [검증](MEMORY_SAFETY.md)했다. 부분 이동 허용은 범위 밖이다.
- V3-TYPE-005-A · PASS. [구현이 누락된 제약의 순환 경로](TYPE_SYSTEM.md), 복수 구현과 기본 타입 인수의 불일치를 진단한다.
- V3-EX-A · 18 추가. 현재 9개 예제 검증, 11개와 추가 통합 프로젝트 4개가 남았다.
- V3-TYPE-005-B · 다음 P0. generics.rs의 infer_generic_argument와 unify_generic에서 인수와 반환 문맥이 서로 다른 중첩 타입을 요구할 때 충돌 위치와 두 타입을 확인한다. 빈 컬렉션과 리터럴의 유일한 추론은 통과시키고 모호한 호출과 축소 변환은 거부한다. 기존 CLI와 타입 검사 시험에 정상·실패 쌍을 고정한다.

## e7c6cb2 이후

- V3-TYPE-005-B · PASS. [문맥 추론 계약](TYPE_SYSTEM.md)과 공개 모듈 시험에 정상·실패 사례를 추가했다. 컴파일 비용은 [Windows 표본](PERFORMANCE.md)에 기록했다.
- V3-ERR-002-A · P0. [예제 10](../../examples/v03/10_error_propagation.nova)의 필드 인수 평가 중 try 실패, 성공 후 return, continue, break와 take 이동의 출력 순서를 고정했다. 런타임 ABI 변경은 없다.
- V3-ERR-002-B · PASS. 명시적 init에서 가능한 오류 경로를 crates/nova-typecheck/src 및 crates/nova-mir/src/lower.rs에서 확인한다. 성공한 필드만 역순으로 한 번 해제하는지, 미완성 self가 탈출하는지 검사한다. 지원하지 않는 초기화 형태는 컴파일 실패와 위치를 검증한다.

- V3-LANG-006-A · 직접 호출과 명시적 take 범위 구현. nova-syntax의 기존 using 예약어와 구판에서 식별자로 쓰이는 defer를 구분한다. 구판 소스를 유지하는 판본별 파싱, 등록 위치와 스코프를 보존하는 HIR, 정상·조기 이탈 시 MIR 정리 순서와 빌림 검사까지 연결한다. 등록되지 않은 경로와 중복 정리는 [자원 계약](RESOURCE_MANAGEMENT.md)에 따라 검사한다.

- V3-LANG-006-B · 지역 구조체 한 개의 읽기 빌림 구현. 빌린 인수의 수명을 정리 시점까지 유지하고 그 사이 이동과 변경을 거부한다. [파일 예제](../../examples/v03/12_using_file.nova)의 정상 종료, 열기 실패와 명시적 이전에 이어 등록 후 읽기 오류를 시험한다.

- V3-ERR-002-C · unwrapOr와 unwrapOrElse 범위 구현. 7.4 Option과 Result의 기존 API와 누락된 API를 대조하고 예제 09에 값 추출과 기본값 처리의 성공·실패 경로를 추가한다. 소유 페이로드 이동과 기본값 평가 순서를 함께 검사한다.

- V3-ERR-002-D · 강제 추출과 실패 진단 구현. unwrap, unwrapErr, expect의 잘못된 변형에서 기존 panic abort 경로와 소스 위치를 유지한다. 소유 값 성공 경로와 panic 위험 요약을 두 프로필에서 검증한다.

- V3-ERR-002-E · 단일 Read 콜백으로 map과 mapErr 구현. Option.map과 Result.map·mapErr부터 함수 인수의 타입 추론, 선택한 변형에서만 한 번 호출하는지, 선택하지 않은 소유 페이로드를 그대로 이전하는지 검사한다. 이후 andThen·orElse와 filter·okOr·ok·err로 확장한다.

- V3-ERR-002-F · andThen·orElse의 컨테이너 반환과 분기 합류 구현. andThen과 orElse의 콜백 결과를 중첩하지 않고 합류시킨다. Option의 none 복구 함수는 무인수로, Result는 성공 또는 오류 타입이 유지되는지 검사한다. 선택되지 않은 분기의 호출 횟수와 자원 이전도 검증한다.

- V3-ERR-002-G · 네 가지 변환 구현. Option.filter와 okOr, Result.ok와 err에 대해 선택한 값의 소유권 이전, 버린 페이로드 정리, 조건 함수 호출 횟수와 오류 기본값의 평가 순서를 검증한다.

- STD-004-A · 내장 이름 해석 구현. 8.1 Core Prelude의 내장 타입과 판본별 함수 등록 위치를 확인한다. 지역 선언·명시 import·자동 이름의 우선순위, 누락 import와 이름 충돌을 해석기 및 CLI 시험에 고정한다. 기존 키워드와 내장 이름은 중복 등록하지 않는다.

- STD-004-B · 단일 모듈 가져오기와 한정 호출 구현. 8.2의 모듈 단위 use와 한정 호출을 파서부터 이름 해석까지 연결하고 기존 항목 import, 비공개 항목, 별칭 충돌을 검증한다.

- STD-005-A · 기본 조회 구현. 9.1 string의 기본 조회 API를 점검하고 Unicode 문자 수와 UTF-8 바이트 수, 빈 문자열과 공백 판정의 차이를 시험한다.

- STD-005-B · 문자열 검색 구현. 9.1 문자열 검색의 contains, startsWith, endsWith를 구현하고 빈 패턴과 다국어 경계를 검증한다.

- STD-005-C · 위치·횟수 조회 구현. indexOf, lastIndexOf, count의 인덱스 단위와 일치 실패, 겹치는 패턴, 빈 패턴 처리 규칙을 정하고 구현한다.

- STD-005-D · 단항 문자열 변환 구현. toUpper, toLower, trim, trimStart, trimEnd와 reverse를 구현하고 다국어 대소문자 확장, 공백, 자소 경계를 검증한다.

- STD-005-E · 치환·반복 구현. replace, replaceFirst, repeat의 빈 패턴과 교체 순서, 반복 길이 오버플로 처리 및 네이티브 실행을 검증한다.

- STD-005-F · 문자열 분리 구현. split과 lines가 소유하는 Array<string>을 반환하도록 구현한다. 빈 구분자와 빈 필드, CRLF, 마지막 줄바꿈, 배열 해제와 소유권 이전을 검증한다. 이후 splitOnce, join, substring, slice로 이어간다.

- STD-005-G · 첫 구분자 분리 구현. splitOnce의 첫 구분자 앞뒤를 Option<(string, string)>으로 반환하고 구분자 누락과 빈 구분자, 튜플 소유권을 검증한다. 이후 join, substring, slice를 구현한다.

- STD-005-H · 문자열 결합 구현. 구분자 문자열의 join으로 Array<string>을 결합하고 빈 배열, 빈 필드, 임시 배열, 소유권, 길이 초과 검사를 검증한다. 이후 substring과 slice를 구현한다.

- STD-005-I · 부분 문자열 구현. substring과 slice의 스칼라 범위 계약을 정의하고 기존 sliceBytes와 비교해 빈 범위, 역순, 범위 초과, 다국어 UTF-8 경계를 검증한다.

- STD-005-J · 문자열 패딩과 toString 구현. padLeft, padRight의 너비 단위와 채움 문자 계약을 정하고 기본 공백, 다국어, 이미 충분한 너비, 길이 초과를 검증한다. 기존 보간 서식과 toString 지원 범위를 점검한다.

- STD-005-K · UTF-8 변환·검사 구현. toUtf8의 독립적인 Array<uint8> 반환과 isValidUtf8의 비소비 검사를 구현한다. fromUtf8 왕복 및 잘못된 바이트를 검증하고 이어서 format의 호출 계약과 구현을 진행한다.

- STD-005-L · 동적 서식 구현. 문자열 format의 자리 표시자와 인자 계약을 정의하고 기존 보간식과의 호환성, 잘못된 서식, Unicode, 출력 크기와 소유권을 검증한다. 이후 9.2 StringBuilder를 진행한다.

- STD-005-M · 버퍼와 기본 연산 구현. 9.2 StringBuilder의 버퍼 소유권과 생성, append, appendLine, appendChar, length, capacity, reserve, toString을 구현한다. 반복 추가의 용량 재사용과 스냅샷 독립성을 검증하고 insert, remove, clear로 이어간다.

- STD-005-N · 빌더 편집 구현. StringBuilder.insert, remove, clear의 스칼라 범위와 실패 계약을 구현하고 빈 입력, 용량 재사용, 복제 후 분리와 다국어 편집을 검증한다.

- V3-NUM-A · 구현. 10장 고정 폭 정수의 minValue, maxValue를 구현하고 부호별·폭별 경계 및 기존 파싱·산술 동작과의 호환을 검증한다.
- V3-NUM-B · 구현. float32와 float64의 minValue, maxValue, epsilon 및 별칭을 검증한다.
- V3-NUM-C · 구현. 실수 isFinite와 floor, ceil, round, trunc, fract의 연산 계약 및 특수값 동작을 구현한다.
- V3-NUM-D · 구현. 정수 checkedDiv와 saturatingAdd/Sub/Mul을 구현하고 0 나눗셈, 최솟값과 −1, 부호별 포화 경계를 검증한다.
- V3-NUM-E · 구현. 정수 countOnes, countZeros, leadingZeros, trailingZeros, rotateLeft, rotateRight, swapBytes의 비트 폭과 회전량 규칙을 구현하고 검증한다.
- V3-NUM-F · 구현. 정수 abs와 sign의 최솟값·부호·반환 타입 규칙을 구현하고 실수 sign의 NaN 및 부호 있는 0 동작을 검증한다.
- V3-NUM-G · 구현. 정수와 실수 min, max, clamp의 타입 일치, 경계 순서, NaN 및 부호 있는 0 규칙을 구현하고 검증한다.
- V3-NUM-H · 구현. 기존 정수 parse의 Result 계약과 10진 동작을 유지하고 진법 지정 파싱과 형식화를 구현한다.
- V3-NUM-I · 구현. float32와 float64의 Result 기반 parse와 형식·범위 오류, 특수값 및 문자열 왕복을 검증한다.
- V3-NUM-J · 구현. 기존 숫자 변환과 Convert 요구사항을 대조하고 손실·범위 초과·특수값에 대한 명시적 변환 및 호환성 시험을 완성한다.
- STD-003-A · 구현. Phase 7 기존 Array의 판본별 호환성과 소유권·뷰 계약을 조사하고 세 가지 대안을 비교한다. 동적 Array와 List의 별칭을 유지하고 두 타입 및 Span, ReadOnlySpan의 isEmpty, first, last와 Map.isEmpty 조회를 구현한다.
- STD-003-B · 구현. 기존 인덱스 대입과 getChange를 대조하고 Array, List, 가변 Span의 set 호출에서 범위 실패와 값 소유권, 읽기 전용 뷰 및 대여 충돌을 검증한다.

- STD-003-C · 구현. Array, List, Span, ReadOnlySpan의 contains, indexOf 및 lastIndexOf에 기존 동등성 규칙을 적용한다.

- STD-003-D · 구현. fill, reverse의 쓰기 대여 검사, 공유 분리 및 요소 소유권 검증.

- STD-003-E · 구현. 정렬과 binarySearch의 비교 규칙, 빈 입력 및 중복 경계, 공유 배열 분리를 검증한다.

- STD-003-F · 구현. copyTo와 기존 slice의 범위, 복제, 겹침 및 대여 규칙을 검증한다.

- STD-003-G · 구현. 동적 컬렉션의 swap, clear 및 shrinkToFit에서 범위 실패, 원소 해제 및 공유 버퍼 정책을 검증한다.

- STD-003-H · 구현. removeAt과 swapRemove의 반환 소유권, 원소 순서, 범위 실패와 소멸 순서를 검증한다.

- STD-003-I · 구현. insert와 removeRange의 범위, 용량 확장, 이동 및 소멸 계약을 검증한다.

- STD-003-J · extend와 insertRange의 구간 복사, 용량 확보, 원본 대여 및 소유 원소 복제 구현.
- STD-003-K · remove(value)의 첫 일치 삭제와 미일치 시 원본 보존 구현.
- STD-003-L · resize의 길이 변경, 원소 초기화와 역순 해제 구현.
- STD-003-M · retain 조건 함수와 순서 보존, 제거 원소 해제 구현. 캡처 람다는 후속 과제.
- STD-003-N · any, all의 단락 평가와 count 집계 구현.
- STD-003-O · find, findLast의 양방향 조건 평가와 읽기 전용 뷰 대여 구현.
- STD-003-P · take, skip의 개수 제한 및 부분 뷰 대여 구현.
- STD-003-Q · filter의 즉시 평가, 결과 배열 소유권과 원본 보존 구현.
- STD-003-R · fold와 reduce의 순차 누산, 빈 입력과 반환값 소유권 구현.
- STD-003-S · map의 결과 타입 변환과 소유권 이전 구현.
- STD-003-T · enumerate, zip의 튜플 생성과 입력 길이, 결과 소유권 구현.
- STD-003-U · iter 읽기 전용 뷰와 for 순회, 원본 대여 구현. 이동 전용 원소 순회는 미지원이다.
- V3-MATH-A · 내장 math 모듈의 상수 6개와 프로젝트 및 패키지 우선 조회 구현.
- V3-MATH-B · 기본 수학 함수와 삼각함수 31개, 실수 타입과 경계값 구현.
- V3-MATH-C · gcd, lcm, factorial 및 보간 함수 3개 구현.
- V3-IO-A · 구현. 표준 출력, 표준 오류와 flush의 판본별 동작을 검증한다.
- V3-IO-B · 구현. Stdin::readLine, readChar, readToEnd에서 빈 입력과 EOF, 오류를 구분한다.
- V3-IO-C · 구현. File의 전체 읽기와 쓰기, 줄 단위 읽기와 텍스트 덧쓰기를 검증했다.
- V3-IO-D · 구현. File의 create, exists, copy, move, remove와 핸들 seek, position, size를 검증했다.
- V3-IO-E · 구현. Directory 생성, 조회, 목록과 삭제를 검증했다.
- V3-IO-F · Path 13개 연산 구현. Windows 네이티브 시험 통과. 12_using_file 예제에서 자동 정리, 명시적 close, 실패 시 defer 출력을 확인했다. Linux 네이티브 CI 51530176225 통과.

## Phase 5.5 · STD-003-B보다 먼저 진행

- V3-STR-001 · 기존 구현 분석 및 기준 성능 측정. [원자료](STRING_BENCHMARK.md)
- V3-STR-002 · [가변성과 메모리 모델](STRING_MEMORY_MODEL.md)
- V3-STR-003 · UTF-8 버퍼 공유와 쓰기 시 분리
- V3-STR-004 · 가변성, 소유권 및 대여 검사
- V3-STR-005 · 수정 및 메모리 관리 API
- V3-STR-006 · +, += 및 연속 연결 최적화
- V3-STR-007 · Unicode와 메모리 안전성 검증
- V3-STR-008 · StringBuilder 변환과 호환성
- V3-STR-009 · MIR, LLVM 및 실행 경로 검증
- V3-STR-010 · 회귀 시험 및 동일 조건 성능 비교
- V3-STR-011 · 문서 및 완료 판정 후 STD-003-B 재개 준비

V3-STR-001~011 완료. [시험 범위와 미실행 항목](PROGRESS.md). STD-003-B부터의 진행 내역은 위 Phase 7 항목에서 관리한다.

- V3-TIME-A · Duration 생성·변환과 Instant 단조 시계 API 검증.
- V3-TIME-B · time::Stopwatch의 상태 전이와 누적 시간 검증.
- V3-TIME-C · UTC DateTime, Unix 밀리초, 그레고리력, UTC 문자열 변환 검증.
- V3-TIME-D · 시스템 지역 시각과 고정 UTC 오프셋 지원. Linux 계절별 오프셋 시험을 포함한 CI 51533850178의 check와 native-linux 통과.
- V3-TIME-E · random 모듈의 시드 재현성, 범위 추출, choice와 shuffle 검증.

## Phase 11 · V3-TOOLS

- 기존 제네릭 별칭은 generic_aliases_expand_in_declaration_scope_and_preserve_constraints, 배열·슬라이스 순회와 enumerate는 Phase 7의 STD-003-T/U에서 다룬다.
- V3-TOOLS-A · [호출 결과 경고와 명시적 무시](LINT.md). 타입 검사 후 Result와 그 외 반환값을 구분한다.
- V3-TOOLS-B · 지역 var의 쓰기·가변 대여 추적과 도달 불가능한 문장 진단.
- V3-TOOLS-C · 내장 clone의 임시 값과 연속 복제를 구분해 경고한다.
- V3-TOOLS-D · Duration과 Timestamp의 보간, toString 및 직접 출력 지원.

## Phase 12 · V3-TEST

- V3-TEST-A · testing 모듈의 11개 함수와 N8401 진단.
- V3-TEST-B · debugPrint, debugAssert, sourceLocation 직접 호출 구현.
- V3-TEST-C · typeName, sizeOf, alignOf 구현.
- V3-TEST-D · CLI 지원 점검 및 testing과 debugAssert 직접 호출의 사용자 위치 표시 구현.

## Phase 13 · PERF-020

- PERF-020-A · [토큰 처리 최적화 및 기존 14건 재측정](perf-020/README.md).
- PERF-020-B · [분석 표와 검증된 MIR 재사용](perf-020/ANALYSIS.md).
- PERF-020-C · [LLVM IR 선언 수집 단일 순회와 결과 검증](perf-020/IR.md).
- PERF-020-D · Windows 실행 파일 크기와 Linux HIR·제네릭 IR 및 신규 초과 지표 분석. 단계별 추가 계측 및 재검증 필요.

## Phase 14 · 통합 예제

- V3-EX-A · [번호 예제 01~20](../../examples/v03/README.md)과 입력을 받는 세 예제의 실제 실행 검사.
- V3-EX-B · [추가 프로젝트 A~D](../../examples/v03/README.md) 구현 및 양 플랫폼 실행 검증 통과.

- V3-MEM-002 검증 완료. 중첩 뷰와 CFG 비용 회귀 검사 추가 후 workspace Windows 1,026건, Linux 1,033건 통과. Linux 초기화 및 해제 두 사례는 두 프로필에서 별도 통과. b186f7a 개발 패키지 양쪽 설치 통과, 최종 0.3.0 패키지 재검증 필요.

- STD-005 문자열과 StringBuilder 검증 완료. Windows 및 Linux에서 동일한 native_profiles 20건씩 통과. 문자열 성능과 할당량은 Windows 측정값이다.

- V3-TYPE-005 · N2101 중첩 제네릭 인수 표시와 공유 타입 확장 한도 검증. Windows CLI 221건, frontend 215건 및 두 패키지 Clippy 통과.

- V3-TYPE-005 · 복수 제약에서 실패한 중첩 인터페이스와 기존 구현 예시 표시. 조건부 구현과 열거형의 구체 인수도 검증했다. Windows CLI 221건, frontend 215건 및 두 패키지 Clippy 통과.

- V3-TYPE-005 완료. 모호한 호출에서 미결정 변수에 관련된 제약만 표시하고 두 반환 주석의 성공을 확인했다. Windows CLI 221건, frontend 215건, Clippy 및 Linux workspace 1,034건 통과.

- V3-LANG-006 · defer 다중 읽기 빌림 지원. Windows와 Linux에서 lexical_cleanup 및 productivity_examples의 debug/release 출력 대조 통과. 동일 자원 반복 읽기 허용, 양쪽 인수의 이동·수정 차단과 블록 종료 후 이동 검증.

- V3-LANG-006 완료. defer의 읽기와 take 혼용, 재초기화, 동일 자원 충돌 및 try 실패 정리를 검증했다. 예제 11 Windows·Linux debug/release 통과. Windows CLI 221건, frontend 215건, Clippy와 Linux workspace 1,034건 통과.

- V3-ERR-002 · Option 11개, Result 13개 기본 API 완료. MIR 위험 판정 변경 후 Windows workspace 1,029건, Linux 1,036건 통과. 이후 양쪽에서 예제 09 및 강제 추출 실패 5종을 debug/release로 확인했다. noPanic 선언 검사는 미완료다.

- V3-ERR-002 · 클래스 생성 및 배열 삭제의 할당 위험 누락 수정. change 인수의 인덱스 접근과 호출자 위치 구분. Windows와 Linux 각각 CLI 222건 및 MIR 148건 통과. noPanic 선언 증명은 남아 있다.

- V3-ERR-002 · 7.4 기본 API와 비제네릭 자유 함수의 noPanic 계약 검사 완료. N3302는 확인할 수 없는 호출과 재귀도 거부한다. AST/HIR 선언 필드 출력 갱신 후 Windows workspace 1,031건과 Linux 1,038건, fmt, Clippy 통과. Windows에서 두 프로필 실행 및 build 거부 위치를 확인했다.

- STD-004 완료. assert와 panic의 지역 선언 및 use 우선순위, 실패한 import, 판본 격리 검증. Windows workspace 1,032건, Linux 1,039건 및 두 플랫폼의 별도 debug/release 네이티브 시험 통과. FixedArray는 Phase 7에서 별도 추적한다.

- V3-NUM 완료. 고정 폭 정수 8개 타입에서 산술 10종의 기준 출력 1,080개 대조. Windows 및 Linux 네이티브 17건씩 두 프로필 통과. Windows에서 integer_parse와 primitives 예제도 두 프로필 통과.

- STD-003 · FixedArray<T, N> 스칼라 원소 인라인 값, 길이·타입 검사, 제네릭 전달, 인덱스 읽기·쓰기, clone 및 길이 조회 구현. Windows workspace 1,033건, Linux 1,040건과 두 플랫폼의 별도 debug/release 네이티브 시험 통과. Linux 최초 libm 링크 실패 후 새 컨테이너에서 작업 수 2, Rust 디버그 정보와 증분 빌드를 끄고 재검증했다. 나머지 공통 API는 진행 중이다.

- STD-003 · FixedArray의 contains, indexOf, lastIndexOf, binarySearch 구현. Windows workspace 1,033건과 Linux 1,040건 통과. 두 플랫폼에서 별도 debug/release 시험으로 빈 배열, 중복값, 임시 값, 실수 및 uint8 검색 확인. 고정 배열 공통 API는 계속 진행 중이다.

- STD-003 · FixedArray set, swap, fill, reverse, sort 구현. Windows workspace 1,033건, Linux 1,040건과 두 플랫폼 별도 네이티브 시험 통과. Windows 기존 컬렉션 변경·정렬 네이티브 시험 5건 통과.

- STD-003 · FixedArray copyTo를 Array, List, Span 및 다른 길이의 고정 배열과 연결했다. Windows와 Linux 각각 네이티브 시험 4건과 타입 검사 1건 통과. 대상 길이 부족, 자기 복사, 빈 입력, 공유 버퍼 보존, 범위 삽입 회귀를 확인했다. Windows fmt와 Clippy 통과.

- STD-003 · FixedArray의 get, first, last, slice, iter와 읽기·쓰기 뷰를 구현했다. N4201 충돌 및 N4202 탈출 검사 포함 Windows workspace 1,033건, Linux 1,040건과 양 플랫폼 별도 네이티브 시험 각 4건 통과. Windows debug 및 release에서 문서 예제 출력 10, 4, 2 확인. 스칼라 고정 배열에 11.1 공통 API를 제공한다.

- STD-003 · 단독 소유 배열의 용량을 네 번 조정하는 원소 2개 시험에서 불필요한 참조 유지·해제 호출이 16회에서 0회로 감소했다. Windows workspace 1,034건, Linux 1,041건 및 양 플랫폼 별도 네이티브 23건씩 통과. Windows 배열 관련 네이티브 28건 추가 통과. Linux 최초 병렬 링크 실패 후 네이티브 시험을 직렬로 재실행했다.

- STD-003 · 11.1~11.3 기본 API 46개 대조. 콜백 10종과 불변 별칭에서 N1102 안내를 검증했다. Windows workspace 1,035건, Linux 1,042건 통과. pop의 공유본과 해제 순서 시험을 추가한 뒤 두 플랫폼의 collection_ 및 fixed_array_ 네이티브 시험 24건씩 통과. 11.4 P2는 별도 범위다.

- V3-TOOLS · 15개 후보의 기능과 시험을 PRODUCTIVITY.md에 기록했다. 내장 연산 11종의 임시 값 복제 경고를 추가했다. Windows workspace 1,037건, Linux 1,044건과 별도 네이티브 각 3건, fmt 및 Clippy 통과.

- PERF-020-D · 타입 정보 표 통합 및 고정 배열 키 압축. 반복 분석에서 누적 할당 요청량 감소를 확인했다. Windows workspace 1,037건, Linux 1,044건, 양쪽 네이티브 각 2건 및 Windows fmt·Clippy 통과. 정식 성능 지표는 별도 확인한다.

- PERF-020 · 8649089 양 플랫폼 공식 3×5회 재측정. 기존 예외 중 Windows 3건과 Linux 1건이 여전히 초과했고 추가 34건도 검토 대상이다. 기준을 변경하지 않았다.

- PERF-020-E · LLVM 모듈의 참조를 기준으로 런타임 내보내기를 선택한다. Windows workspace 1,038건, Linux 1,045건, 두 플랫폼 native_profiles 각각 85건, Windows runtime_abi 2건 및 fmt와 Clippy 통과.

- PERF-020-E · c71902f 공식 기준 재측정. 네 입력 모두 컴파일·링크와 실행 파일 크기가 직전보다 낮았다. bf8d08b 대비 Windows 21건, Linux 3건이 초과해 PERF-020은 계속 진행한다.

- PERF-020-F · 토큰 수 기반 AST 예약과 HIR 생성 중 메서드 소유자·모듈·별칭·인터페이스 수집. Windows 1038건, Linux 1045건 및 각각 네이티브 3건 통과. 성능 판정은 별도 측정.

- PERF-020-F 및 V3-STR-010 후속 · 6c05c3b 양 플랫폼 49개 지표 측정. bf8d08b 대비 Windows 23개, Linux 6개 초과. Linux 문자열 기준 159건과 후보 496건 결과 검증 및 원자료 기록.

- Phase 13 · 컴파일러 패키지 0.3.0 전환. 판본 0.1·0.2와 ABI 2 유지. Windows 오프라인 설치·ZIP 검증, workspace check, 릴리스 도구 시험 9건 통과. 태그와 배포는 별도 승인 대상.

- Phase 13 · aee4c11 양 플랫폼 설치·제거·재포장·압축 해제 실행 및 소스 해시 일치. Windows workspace 1038건, Linux 1045건과 Linux 네이티브 프로필 86건 통과. PACKAGE_VERIFICATION.md에 로컬 시험 범위 기록.

- 표준 API 색인과 Map 키 소유권·File 핸들 계약 보완. Windows native_profiles 86건, LLVM emission 38건과 Node 13건 통과. 네 문서의 로컬 링크 및 절 제목 검사를 CI에 추가했다.

- 0.3.0 API 문서 · 정수 오버플로, 실수 분류와 concat 비용을 보완하고 링크 검사 4건 통과. 7cfc520과 a257542의 ABI 교차 연결은 Windows와 Linux에서 O0·O2 통과. Linux 공통 입력은 11개씩 4회 통과.

- 요구사항 20절 · STD-003~005의 검증된 기본 동작을 0.3 원장에 반영하고 0.4 작업 카드에서 회귀 검사와 확장을 구분했다. FOLLOW_UP.md에 재개 조건을 기록했다. 문서 링크 시험 6건과 상위 문서 10개 경로 68건 검사 통과.

- PERF-020-G · 미사용 Map 및 자소 처리 구간을 생략한다. Windows workspace 1039건과 네이티브 21건, Linux workspace 1046건과 네이티브 86건 통과. 두 구간을 생략한 입력은 Rust 소스 31895 B 감소. 속도는 별도 판정한다.

- PERF-020-G 측정 · fe4f4b5의 Windows 런타임 컴파일·링크 중앙값은 직전 대비 18.6~23.4% 감소. bf8d08b 초과 Windows 11건, Linux 0건. Linux는 첫 컨테이너의 CPU 점유로 재검증 필요. 변경 전 Windows native 162건은 별도로 모두 통과했다.

- PERF-020-H · 선언만 있는 런타임 함수의 내보내기를 생략하고 ABI 표식과 실제 참조를 보존했다. Windows workspace 1040건, Linux 1047건, 각 native_profiles 86건 및 Windows native 선별 7건 통과. Windows 첫 실행은 nova.exe 시작 시 OS 오류 5로 1건 실패했고 단독 및 전체 재실행 통과.

- PERF-020-I · stdout 쓰기 오류의 단락 평가와 문자열 합계의 사전 범위 검사. Windows workspace 1040건, Linux 1047건, 네이티브 프로필 각 86건과 Linux 끊어진 파이프 시험 통과. O0·O2에서 concat 할당 실패 진단 검증.

- PERF-020-H·I 측정 · 4b32992에서 기존 Windows 예외 6건은 기준 이내. 실행 시간 3건과 모듈 로딩 4건 초과. 호스트 간섭 및 Linux 재측정 필요성을 perf-020/OUTPUT.md에 기록했다.

- PERF-020-J · 한 번의 로딩에서 형제 모듈의 디렉터리 순회를 재사용하고 파일 식별과 본문 읽기에 같은 핸들을 사용한다. Windows 1041건, Linux 1048건 및 양쪽 네이티브 각 4건 통과. Linux 첫 빌드는 ld.bfd 실패 후 새 컨테이너 단일 빌드로 통과했다.

- PERF-020-J 교차 측정 · 3efba6d 대비 11e19cb 모듈 로딩 중앙값이 Windows 53.6~63.3%, Linux 34.4~50.1% 감소했다. 첫 측정과 교차 측정의 초과 지표를 모두 perf-020/DISCOVERY.md에 기록했다.

- PERF-020-K · 줄바꿈 정규화의 구분자 128개를 인라인으로 저장하고 초과분만 동적 확장한다. 127·128·129·4096단계와 복구 경계 검사 추가. Windows 1043건, Linux 1050건, 각 네이티브 4건 및 fmt·Clippy 통과.

- PERF-020-K 검증 · b449f70 Windows 및 Linux에서 각각 49개 지표 기준 충족. a9e6a71 단계별 시간과 두 플랫폼 초기화·할당 횟수는 perf-020/DELIMITERS.md에 별도 기록했다.

- Nova 0.3.0 개발 검증 완료 · a9e6a71 CI, 양 플랫폼 설치 패키지 및 PERF-020 판정을 development-v0.3/COMPLETION_REPORT.md에 기록했다. 태그 및 정식 배포는 별도다.
