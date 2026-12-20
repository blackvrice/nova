# Nova 0.3.0 요구사항

## 1. 프로젝트 목표

버전명
Nova v0.3.0

개발 주제
Type Safety, Resource Management and Standard Library Foundation

핵심 목표

1. 메모리 및 소유권 안전성 강화
2. 타입 검사와 제네릭 안정화
3. 자원 자동 정리 및 오류 처리 강화
4. 실용적인 표준 라이브러리 구축
5. 개발 생산성 향상
6. 컴파일러 및 런타임 성능 개선
7. 0.1 및 0.2 프로그램 호환성 유지
8. 향후 Nova 자체 SDK 개발 기반 마련
9. 향후 Self-hosting 컴파일러 개발 기반 마련
10. Windows 및 Linux 간 동작 일관성 확보

기존 0.3 로드맵의 필수 기능을 유지하면서
0.4에 계획된 표준 라이브러리 중 선행 구현이 가능한 기능을
0.3으로 앞당긴다.

기존 기능을 중복 구현하지 않는다.

## 4. 개발 원칙

- 기존 Nova 아키텍처를 존중한다.
- 기존 Canonical Decisions와의 충돌을 분석한다.
- 기존 정상 프로그램의 동작을 임의로 변경하지 않는다.
- 0.1과 0.2 판본의 호환성을 유지한다.
- 신규 문법은 필요한 경우 0.3 판본으로 격리한다.
- 기본 판본 변경은 별도 호환성 검토 없이 수행하지 않는다.
- 기존 테스트를 삭제하거나 완화하여 통과시키지 않는다.
- 임시 구현, 빈 함수, 하드코딩으로 완료 처리하지 않는다.
- 실제로 지원하지 않는 API를 공개하지 않는다.
- 불필요한 외부 의존성을 추가하지 않는다.
- 외부 라이브러리 도입 시 라이선스와 배포 영향을 확인한다.
- 표준 라이브러리가 외부 SDK에 의존하지 않도록 한다.
- 가능한 표준 라이브러리 기능은 Nova 자체 코드로 작성한다.
- 컴파일러 intrinsic과 런타임 구현은 필요한 부분으로 제한한다.
- 기존 언어 문법으로 구현하기 어려운 부분은 원인을 기록한다.
- LLVM, 런타임, 네이티브 백엔드의 동작을 일치시킨다.
- 미검증 플랫폼을 지원 완료로 표시하지 않는다.

## 5. Phase 1 — 메모리 안전성 강화

기존 V3-MEM-002를 완성한다.

주요 구현 대상

- 소유권 이동 추적
- 마지막 사용 지점 분석
- 지역 변수 수명 분석
- 반환값 탈출 분석
- 참조 및 뷰 탈출 검사
- 가변 참조 충돌 검사
- 분기별 초기화 상태 분석
- 반복문 내부 소유권 분석
- 재할당 이후 기존 뷰 무효화 방지
- 함수 인수의 소유권 전달
- 구조체 필드 이동 추적
- 클로저 캡처 수명 분석
- 조기 반환 시 자원 상태 분석
- 부분 초기화와 부분 이동 처리

특히 다음 사례를 검증한다.

1. 마지막 읽기 이후 원본 수정 허용
2. 활성 뷰가 존재하는 상태에서 저장소 교체 방지
3. 지역 변수의 참조 반환 방지
4. 이동된 객체 재사용 방지
5. 중복 해제 방지
6. 분기별 재초기화가 정상적인 경우 허용
7. 반복문마다 생성되는 자원의 정상 해제
8. 중첩 스코프에서의 소유권 처리

잘못된 프로그램을 거부하는 것과 함께
정상적인 프로그램을 과도하게 거부하지 않는 것도 검증한다.

CFG 분석 반복 횟수, 최대 활성 뷰 수,
컴파일 시간 증가량을 측정한다.

## 6. Phase 2 — 타입 시스템과 제네릭 안정화

기존 V3-TYPE-005를 완성한다.

구현 및 검증 항목

- 제네릭 타입 인수 추론
- 중첩 제네릭 추론
- 반환 타입 기반 추론
- 함수 인수 기반 추론
- 인터페이스 제약 검사
- 복수 제약 처리
- 순환 제약 탐지
- 모호한 타입 추론 진단
- 재귀 타입 검사
- 공개 함수 시그니처 안정화
- 제네릭 타입 별칭 지원 가능성 검토
- 컬렉션 요소 타입 추론
- 빈 컬렉션 타입 추론 진단
- 숫자 리터럴 타입 추론 개선

표준 라이브러리 구현에 필요한 제네릭 기능을 우선한다.

암묵적인 데이터 손실이 발생하는 숫자 변환은 허용하지 않는다.

타입 추론 실패 시 다음 정보를 제공한다.

- 예상 타입
- 실제 타입
- 충돌 위치
- 제약 조건
- 가능한 수정 방법

## 7. Phase 3 — 자원 관리와 오류 처리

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

## 8. Phase 4 — 표준 라이브러리 아키텍처

다음 논리적 모듈 구조를 기준으로 설계한다.

core
collections
string
text
unicode
numeric
math
io
fs
path
os
time
datetime
random
convert
iter
algorithm
testing
debug

실제 디렉터리 및 패키지 구조는 기존 저장소 규칙을 따른다.

8.1 Core Prelude

개발자가 매번 import하지 않아도 되는
최소한의 기본 타입과 함수를 선정한다.

자동 import 후보

- 기본 정수 타입
- 기본 실수 타입
- bool
- char
- string
- Option
- Result
- Array
- FixedArray
- List
- print
- println
- assert
- panic

이미 언어 키워드나 내장 타입인 경우 중복 등록하지 않는다.

다음 이름 탐색 우선순위를 유지한다.

1. 지역 선언
2. 명시적인 use
3. 자동으로 열린 core 이름

명시적인 import가 실패한 경우
Prelude 이름으로 조용히 대체하지 않는다.

모든 표준 라이브러리에 std:: 접두사를 강제하지 않는다.

기존 Nova 모듈 경로는 ::를 사용하고
인스턴스 멤버 접근은 .을 사용한다.

다음 형태를 기존 문법과 호환되도록 지원한다.

use math
use math::sqrt

math::sqrt(16.0)
sqrt(16.0)

기존 패키지가 math 등의 이름을 사용하고 있을 때
기존 모듈이 임의로 가려지지 않도록 한다.

## 9. Phase 5 — 문자열 및 Unicode

9.1 string

다음 API를 검토하고 구현한다.

기본 조회
- length
- byteLength
- isEmpty
- isBlank
- chars
- bytes

검색
- contains
- startsWith
- endsWith
- indexOf
- lastIndexOf
- count

변환
- toUpper
- toLower
- trim
- trimStart
- trimEnd
- replace
- replaceFirst
- repeat
- reverse

분리 및 결합
- split
- splitOnce
- lines
- join
- substring
- slice
- concat

서식
- padLeft
- padRight
- format
- toString

인코딩
- fromUtf8
- toUtf8
- isValidUtf8

UTF-8 바이트 길이, Unicode 스칼라 개수,
사용자가 인식하는 글자 개수를 구분한다.

인덱스가 바이트 단위인지 스칼라 단위인지
각 API별로 명확하게 정의한다.

UTF-8 중간 바이트를 잘라 잘못된 string을 만들지 않는다.

한글, 영어, 일본어, 이모지, 결합 문자,
빈 문자열, 잘못된 UTF-8을 테스트한다.

Unicode 전체 기능을 지원하지 않는 경우
ASCII 전용 기능과 명확히 구분한다.

9.2 StringBuilder

- append
- appendLine
- appendChar
- insert
- remove
- clear
- reserve
- length
- capacity
- toString

반복 문자열 연결 시 불필요한 복사와
메모리 재할당을 줄인다.

## 10. Phase 6 — Numeric 및 Convert

Nova가 지원하는 모든 고정 폭 정수 및 실수 타입에 대해
다음 기능을 일관성 있게 제공한다.

- minValue
- maxValue
- parse
- tryParse
- toString
- abs
- min
- max
- clamp
- sign

정수 연산

- checkedAdd
- checkedSub
- checkedMul
- checkedDiv
- saturatingAdd
- saturatingSub
- saturatingMul
- wrappingAdd
- wrappingSub
- wrappingMul
- countOnes
- countZeros
- leadingZeros
- trailingZeros
- rotateLeft
- rotateRight
- swapBytes

실수 연산

- isNaN
- isInfinite
- isFinite
- floor
- ceil
- round
- trunc
- fract
- epsilon

진법 변환

- 2진수
- 8진수
- 10진수
- 16진수
- 지원 범위 내 임의 진법

경계값 테스트

- 정수 최솟값과 최댓값
- 최소 음수의 절댓값
- 0으로 나누기
- 오버플로와 언더플로
- NaN과 Infinity
- 음의 0
- 잘못된 숫자 문자열
- 부호 및 공백 처리
- 표현 가능 범위를 초과한 변환

parse와 tryParse의 역할이 중복된다면
Result 또는 Option 기반의 일관된 API로 통합한다.

## 11. Phase 7 — Collections

기존 Array 구현과 이전 판본의 호환성을 먼저 분석한다.

목표 설계

FixedArray<T, N>
- 컴파일 타임 고정 길이
- 인라인 저장이 가능한 값 타입
- 크기 변경 불가능

Array<T>
- 런타임에서 길이를 결정할 수 있는 고정 길이 배열 후보
- 생성 이후 길이 변경 불가능

List<T>
- 동적 크기
- 용량 관리
- 자동 확장

Span<T>
- 비소유 연속 메모리 뷰

ReadOnlySpan<T>
- 읽기 전용 비소유 뷰

주의사항

기존 Array는 동적 배열로 사용되고 있으므로
기존 프로그램의 의미를 조용히 변경하지 않는다.

새 구조가 기존 구현과 충돌한다면 다음 대안을 비교한다.

A. 판본별 Array 의미 분리
B. 기존 동적 Array와 List의 구현 공유
C. 고정 길이 소유 배열에 별도 타입 도입

호환성, ABI, 구현 복잡도 및 개발 생산성을 평가하고
가장 안전한 방식을 채택한다.

고정 길이와 실제 Stack 저장을 동일한 개념으로 취급하지 않는다.
객체의 탈출 여부와 크기에 따라 컴파일러가 저장 위치를
최적화할 수 있도록 한다.

11.1 공통 API

- length
- isEmpty
- get
- set
- first
- last
- contains
- indexOf
- lastIndexOf
- fill
- slice
- reverse
- sort
- binarySearch
- copyTo
- clone
- iter

11.2 동적 컬렉션 API

- capacity
- add 또는 push
- addRange 또는 extend
- insert
- insertRange
- remove
- removeAt
- removeRange
- pop
- clear
- reserve
- resize
- shrinkToFit
- retain
- swap
- swapRemove

동일한 의미의 메서드를 불필요하게 중복하지 않는다.

11.3 함수형 컬렉션 API

- map
- filter
- reduce
- fold
- find
- findLast
- any
- all
- count
- take
- skip
- enumerate
- zip

즉시 평가와 지연 평가를 구분한다.
각 함수의 소유권과 할당 여부를 문서화한다.

11.4 추가 컬렉션 P2

- Map<K, V>
- Set<T>
- Queue<T>
- Deque<T>
- Stack<T>
- PriorityQueue<T>

Map과 Set은 동등성 및 해시 계약이 확보된 타입부터 지원한다.

사용자 정의 객체의 동등성 계약이 확정되지 않았다면
해당 타입 지원은 0.5 이후로 이관한다.

## 12. Phase 8 — Math

상수

- PI
- TAU
- E
- SQRT2
- LN2
- LN10

기본 연산

- abs
- min
- max
- clamp
- sign
- sqrt
- cbrt
- pow
- exp
- exp2
- log
- log2
- log10
- floor
- ceil
- round
- trunc
- remainder
- hypot

삼각함수

- sin
- cos
- tan
- asin
- acos
- atan
- atan2
- sinh
- cosh
- tanh
- radians
- degrees

추가 수학 함수

- gcd
- lcm
- lerp
- inverseLerp
- smoothstep
- factorial

타입별 입력 범위와 오버플로 정책을 명확하게 정의한다.

플랫폼별 실수 연산 결과에 대한 적절한 허용 오차를 정한다.

Vector, Matrix, Quaternion, SIMD 고급 연산은
향후 Math SDK와 역할이 중복되지 않도록 분리한다.

## 13. Phase 9 — Console, IO, File System

13.1 Console

- print
- println
- eprint
- eprintln
- readLine
- readChar
- readToEnd
- flush

0.2의 print 및 println 동작을 유지한다.
0.1의 기존 출력 동작도 유지한다.

빈 입력, EOF 및 IO 오류를 구분한다.

13.2 File

- open
- create
- read
- readAllBytes
- readAllText
- readLines
- write
- writeAllBytes
- writeAllText
- append
- flush
- seek
- position
- size
- exists
- copy
- move
- remove
- close

13.3 Directory

- create
- createAll
- exists
- list
- listFiles
- listDirectories
- remove
- removeAll
- current
- temp

13.4 Path

- join
- combine
- normalize
- parent
- fileName
- fileStem
- extension
- changeExtension
- isAbsolute
- isRelative
- absolute
- relative
- canonicalize

Windows와 Linux의 경로 처리 차이를 검증한다.

파일과 디렉터리 오류는 구조화된 Result로 반환한다.

파일 자원은 Drop, defer, using과 통합한다.

파일 시스템 테스트는 임시 테스트 디렉터리에서 수행한다.

## 14. Phase 10 — Time, DateTime, Random

14.1 Duration

- fromNanos
- fromMicros
- fromMillis
- fromSeconds
- fromMinutes
- fromHours
- asNanos
- asMicros
- asMillis
- asSeconds

14.2 Instant 및 Stopwatch

- now
- elapsed
- durationSince
- start
- stop
- reset
- restart

경과 시간 측정에는 단조 시계를 사용한다.

14.3 DateTime

- now
- utcNow
- fromUnixTimestamp
- toUnixTimestamp
- year
- month
- day
- hour
- minute
- second
- millisecond
- dayOfWeek
- isLeapYear
- format
- parse

UTC와 지역 시간의 의미를 구분한다.
시간대 데이터베이스 전체 지원은 별도 기능으로 분리한다.

14.4 Random

- seed
- next
- nextInt
- nextFloat
- nextBool
- range
- choice
- shuffle

시드 기반 재현 가능성을 검증한다.

일반 난수와 보안 목적 난수의 용도를 구분하고
일반 난수를 보안 용도로 사용하지 않도록 문서화한다.

## 15. Phase 11 — 추가 개발 생산성 기능

기존 0.2 구현을 확인한 후 부족한 기능을 추가한다.

P1 후보

1. 제네릭 타입 별칭
2. 컬렉션 for 순회 개선
3. 인덱스와 값을 동시에 순회하는 enumerate
4. 사용하지 않는 Result 경고
5. 사용하지 않는 반환값 진단
6. 명시적인 반환값 무시 기능
7. 불필요한 가변 변수 경고
8. 도달 불가능한 코드 진단
9. 중복 match 패턴 진단
10. 누락된 match 분기 진단
11. 구조 분해 바인딩 개선
12. 컴파일 타임 상수 평가 개선
13. 불필요한 복사 및 복제 진단
14. 문자열 보간의 표준 타입 지원 확대
15. 표준 타입의 기본 문자열 표현 제공

기존 문법에 동일한 기능이 존재하면 확장하거나 재사용한다.

새로운 문법을 과도하게 도입하지 않는다.

다음 기능은 0.5 이후의 객체 계약과 연관되므로
이번 버전에서 무리하게 구현하지 않는다.

- 클래스 다중 상속
- 사용자 정의 연산자 오버로딩
- 자동 프로퍼티
- 사용자 정의 객체 동등성
- 자동 파생 메서드 전체 기능

## 16. Phase 12 — Testing 및 Debug

표준 테스트 및 디버깅 API를 구축한다.

testing

- assert
- assertEqual
- assertNotEqual
- assertTrue
- assertFalse
- assertApproxEqual
- assertSome
- assertNone
- assertOk
- assertErr
- fail

debug

- debugPrint
- debugAssert
- typeName
- sizeOf
- alignOf
- sourceLocation

메모리 주소를 직접 노출하는 공개 API는 추가하지 않는다.

가능한 범위에서 다음 정보를 오류에 표시한다.

- 소스 파일
- 행 번호
- 열 번호
- 관련 함수명
- 오류 코드
- 오류 발생 원인
- 수정 제안
- 관련된 이전 선언 위치

기존 CLI를 분석하고 다음 명령의 지원 여부를 확인한다.

nova check
nova run
nova build
nova test
nova bench
nova version

이미 지원하는 기능은 재사용한다.

새로운 CLI 하위 명령이 과도한 작업을 요구한다면
기존 테스트 인프라를 활용하고 후속 계획을 기록한다.

## 17. Phase 13 — 성능 최적화

기존 PERF-020을 반드시 수행한다.

0.2.0에서 예외 승인된 Windows 6건,
Linux 8건의 성능 기준 초과 항목을 분석한다.

기준 자료

tools/tests/baselines/3b82c4c/

다음 항목을 측정한다.

- Lexer 처리 시간
- Parser 처리 시간
- HIR 생성 시간
- 타입 검사 시간
- MIR 생성 시간
- MIR 검증 시간
- LLVM IR 생성 시간
- 네이티브 컴파일 시간
- 최대 메모리 사용량
- 실행 파일 크기
- 런타임 메모리 할당 횟수
- 표준 라이브러리 초기화 비용

최적화 후보

- 중복 AST 순회 제거
- 중복 타입 검사 제거
- 타입 및 문자열 interning
- 불필요한 clone 제거
- 중복 제네릭 인스턴스 생성 방지
- 중간 자료구조 할당 감소
- 불필요한 문자열 복사 제거
- 컬렉션 용량 사전 확보
- 불필요한 bounds check 최적화 검토
- 사용하지 않는 표준 라이브러리 코드 제거
- 중복 런타임 심볼 제거

최적화 전후에 동일한 조건으로 반복 측정한다.

측정 환경, 반복 횟수, 중앙값, 변동 폭을 기록한다.

기존 성능 기준을 임의로 낮추지 않는다.
0.2의 예외 승인을 자동으로 연장하지 않는다.

메모리 안전성 및 오류 진단을 희생하는 최적화는 금지한다.

## 18. Phase 14 — 통합 예제 프로젝트

examples/v03/에 실제 실행 가능한 예제를 추가한다.

01_hello_world
02_console_input
03_string_processing
04_unicode_korean
05_numeric_conversion
06_math_calculator
07_array_operations
08_dynamic_list
09_option_result
10_error_propagation
11_defer_cleanup
12_using_file
13_file_reader
14_directory_browser
15_path_handling
16_stopwatch
17_random_numbers
18_generic_collection
19_memory_safety
20_unit_testing

추가 통합 프로젝트

A. CLI 계산기
- 콘솔 입력
- 숫자 변환
- 수학 함수
- 오류 처리

B. 텍스트 파일 분석기
- 파일 읽기
- 줄 수 계산
- 문자 수 계산
- 검색 및 치환
- 결과 파일 저장

C. 학생 성적 관리 프로그램
- 구조체
- 컬렉션
- 정렬
- 평균 및 통계
- 파일 저장과 불러오기

D. 간단한 게임 시뮬레이션
- 난수
- 컬렉션
- 시간 측정
- 상태 변경
- 자원 관리

예제는 실제 Nova 컴파일러로 빌드 및 실행한다.

구현되지 않은 문법을 사용한 가상 예제를
동작하는 예제로 등록하지 않는다.

## 19. 테스트 및 검증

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

## 20. 이후 버전 로드맵 조정

0.3에 선행 구현한 0.4 기능을 FEATURE_MATRIX 및
관련 로드맵에 반영한다.

기존 기능 ID를 가능한 한 유지한다.

0.4에 동일 기능이 중복으로 남지 않도록 한다.

권장 후속 범위

0.4
- 고급 컬렉션
- Iterator 및 Lazy Evaluation
- 표준 라이브러리 API 안정화
- JSON, CSV 등 데이터 처리
- 고급 문자열과 Unicode 지원
- Hash 및 Equality 기반 컬렉션 확장

0.5
- 클래스 및 객체 계약
- 프로퍼티
- 상속
- 연산자 오버로딩
- 동등성
- 자동 생성 메서드

0.6
- 비동기
- 동시성
- 스레드 안전성

0.7
- FFI 및 ABI
- 네이티브 SDK 연동

0.8 이후
- 개발 도구 및 패키지 생태계
- 출시 검증
- 1.0 안정화

기존 MASTER_ROADMAP을 무조건 덮어쓰지 말고
변경 이유와 의존성을 기록한다.

## 22. v0.3.0 최종 완료 기준

다음 조건을 충족해야 한다.

[ ] 기존 0.1 및 0.2 호환성 검증
[ ] V3-MEM-002 완료
[ ] V3-TYPE-005 완료
[ ] V3-ERR-002 완료
[ ] V3-LANG-006 완료
[ ] PERF-020 검증 및 미해결 회귀 해소
[ ] Core Prelude 구현
[ ] Option 및 Result 기본 API 완성
[ ] String 및 UTF-8 안전성 검증
[ ] Numeric 기본 API 완성
[ ] Collections 기본 API 완성
[ ] 채택된 P1 기능 구현 및 검증
[ ] 표준 라이브러리 API 문서 작성
[ ] 실제 실행 가능한 통합 예제 검증
[ ] 기존 테스트 회귀 없음
[ ] 신규 기능의 정상 및 실패 테스트 통과
[ ] Windows 및 Linux 지원 범위 검증
[ ] 설치 패키지 검증
[ ] 이전 판본 Migration Guide 작성
[ ] 릴리스 노트 작성
[ ] 미완료 기능의 이관 근거 기록

체크리스트가 모두 충족되기 전에는
0.3.0 정식 릴리스 완료로 표시하지 않는다.

승인 없이 원격 릴리스, 태그 생성, 배포를 수행하지 않는다.
