# STANDARD LIBRARY

중복 API를 추가하기 전에 기존 변환과 실패 타입을 확인한다. 아래는 후보 목록이다. 수학, IO와 시간은 요구사항 12~14절을 따른다.

## 목표 범위

10. Phase 6 — Numeric 및 Convert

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

## 8.1 Core Prelude (STD-004-A)

지역 선언을 먼저 찾고 명시적인 use를 확인한 뒤 기본 이름을 찾는다. 예를 들어 use math::sqrt as println이 있으면 println(4)는 가져온 함수를 호출한다. 블록에서 같은 이름을 선언하면 그 블록에서는 지역 선언이 우선한다. 가져오지 못한 이름은 오류로 남긴다.

|이름|처리 위치와 범위|
|---|---|
|정수, 실수, bool, char, string|기존 nova-types와 타입 검사기의 기본 타입 규칙을 유지한다.|
|Option, Result|nova-typecheck/src/sums.rs에서 기존 합 타입을 판별한다.|
|Array, List|nova-typecheck의 arrays.rs와 aggregates.rs에 있는 타입별 지원 범위를 유지한다.|
|print, args|nova-resolve의 CorePrelude에서 공통 이름을 관리한다. 기존 print 예약 규칙을 유지한다.|
|println, eprint, eprintln 및 확장 print|호출이 있는 소스 파일의 0.2 판본 표시를 확인한다. 같은 컴파일 안에서 같은 출력 정의를 재사용한다.|
|FixedArray, assert, panic|후보로 남긴다. 이번 단계에서 새 기본 이름을 등록하지 않는다.|

현재 use math::sqrt는 프로젝트 모듈에서 항목을 가져온다.
## 8.2 모듈 경로 (STD-004-B)

프로젝트의 math.nova에 public func twice(n:int)->int{return n+n}가 있으면 다음 프로그램은 16을 출력한다.

    // nova: 0.2
    use math
    use math as m
    use math::twice
    func main(){println(math::twice(m::twice(twice(2))))}

한 구간의 use는 모듈 이름이나 별칭만 연다. 두 구간 이상은 기존 경로의 마지막 항목을 가져온다. 모듈의 직접 선언 값만 한정 이름으로 찾고 기존 패키지 접근 규칙을 적용한다. 없는 항목은 N2001, 중복 이름은 N2002, 접근 제한은 N2004로 보고한다. 모듈로 가져오지 않은 경로의 열거형 해석은 유지한다. 한정 타입 문법이나 내장 math 패키지는 추가하지 않았다.
