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
|assert(condition: bool)|0.2 확장 모드에서 조건을 한 번 평가한다. 참이면 출력 없이 끝나고 거짓이면 assertion failed와 호출 위치를 보고한 뒤 중단한다. Release에서도 실행한다.|
|panic(message: string)|0.2 확장 모드에서 문자열과 호출 위치를 표준 오류에 출력한 뒤 중단한다. 숫자나 bool은 자동으로 문자열화하지 않는다.|
|FixedArray|[길이가 타입에 포함되는 인라인 값](COLLECTIONS.md)이다. 스칼라 원소와 0~1024 길이를 지원한다. get, first, last는 선택적 원소 뷰를 반환하며 iter와 slice는 읽기 전용 뷰를 반환한다.|

두 함수는 반환 타입이 ()인 직접 호출이다. 실패 시 unwind나 defer 실행을 보장하지 않는다. noPanic 함수에서 두 내장 함수를 호출하면 N3302다. assert는 testing::assert와 달리 testing 모듈을 가져오지 않아도 된다. panicMessage는 기존 코드를 위해 유지한다. panic은 구판에서 예약어이며 확장 모드에서는 일반 식별자로 해석한다.

~~~nova
// nova: 0.2
func main() {
    let count = 3
    assert(count > 0)
    if count > 10 { panic("too many items") }
    println(count)
}
~~~

use math::sqrt는 프로젝트의 math 모듈이 있으면 해당 모듈에서 가져온다. 없으면 아래 우선순위를 따른다.
## 8.2 모듈 경로 (STD-004-B)

프로젝트의 math.nova에 public func twice(n:int)->int{return n+n}가 있으면 다음 프로그램은 16을 출력한다.

    // nova: 0.2
    use math
    use math as m
    use math::twice
    func main(){println(math::twice(m::twice(twice(2))))}

한 구간의 use는 모듈 이름이나 별칭만 연다. 두 구간 이상은 기존 경로의 마지막 항목을 가져온다. 모듈의 직접 선언 값만 한정 이름으로 찾고 기존 패키지 접근 규칙을 적용한다. 없는 항목은 N2001, 중복 이름은 N2002, 접근 제한은 N2004로 보고한다. 모듈로 가져오지 않은 경로의 열거형 해석은 유지한다. 한정 타입 문법은 후속 범위다.

## V3-MATH-A · math 상수

use math로 모듈을 가져오거나 use math::PI as circle로 항목을 선택한다. 패키지 의존성 별칭과 프로젝트의 math.nova를 먼저 찾는다. 해당 모듈이 없을 때만 컴파일러에 포함된 math 모듈을 사용한다. 선택한 모듈에 없는 항목을 다른 모듈에서 보충하지 않는다. 읽기 오류와 소스 루트 이탈 오류도 그대로 보고한다.

    use math
    use math::PI as circle
    const HALF:float64 = circle / 2.0
    func main(){ println(math::TAU) }

| 상수 | 의미 | float64 출력 |
|---|---|---|
| PI | 원주율 | 3.141592653589793 |
| TAU | 원주율의 두 배 | 6.283185307179586 |
| E | 자연로그의 밑 | 2.718281828459045 |
| SQRT2 | 2의 양의 제곱근 | 1.4142135623730951 |
| LN2 | 2의 자연로그 | 0.6931471805599453 |
| LN10 | 10의 자연로그 | 2.302585092994046 |

위 상수는 모듈 가져오기 없이 전역에 노출되지 않는다.

## Phase 6 · 수치 타입 경계

    let low: int8 = int8::minValue()
    let high: uint64 = uint64::maxValue()
    let step: float32 = float32::epsilon()

minValue()와 maxValue()는 인수 없이 호출하며 해당 타입의 값을 반환한다. 컴파일러는 호출을 MIR 상수로 변환한다. 부호 있는 n비트 정수 범위는 −2^(n−1)부터 2^(n−1)−1까지이고 부호 없는 정수는 0부터 2^n−1까지다. n은 8, 16, 32, 64 중 하나다. int, uint, byte는 각각 int32, uint32, uint8과 같다. uint와 byte에서도 parse를 호출할 수 있다.

float32(float)와 float64(double)의 양 끝값은 유한한 최솟값과 최댓값이다. minValue()는 −maxValue()와 같다. epsilon()은 1과 그보다 큰 다음 표현 가능 값의 차이로 각각 2^−23과 2^−52다.

## Phase 6 · 실수 분류와 반올림

float32와 float64의 다음 메서드는 인수를 받지 않는다. isFinite()는 두 부호의 0을 포함한 유한한 값에 true를 반환하고 무한대와 NaN에 false를 반환한다. isNaN()은 NaN에서만, isInfinite()는 양의 무한대와 음의 무한대에서만 true를 반환한다. 두 부호의 0에서는 둘 다 false다. 아래 반올림 메서드는 입력의 실수 타입을 유지한다.

| 호출 | 규칙 | x = −2.5 |
| --- | --- | --- |
| x.floor() | 음의 무한대 방향 | −3.0 |
| x.ceil() | 양의 무한대 방향 | −2.0 |
| x.round() | 가장 가까운 정수, 중간값은 0에서 먼 쪽 | −3.0 |
| x.trunc() | 0 방향 | −2.0 |
| x.fract() | x − x.trunc() | −0.5 |

floor, ceil, round, trunc는 무한대와 부호 있는 0을 보존한다. fract는 무한대에서 NaN, 유한한 정수에서 +0을 반환한다. 다섯 메서드 모두 NaN 입력에는 Nova의 표준 NaN을 반환한다.

## Phase 6 · 정수 나눗셈과 포화 산술

8·16·32·64비트 부호 있는 정수와 부호 없는 정수 T에서 다음 메서드는 T 타입 인수 하나를 받는다. 모두 pure 함수 안에서 쓸 수 있다.

- x.checkedAdd(y), x.checkedSub(y), x.checkedMul(y)는 각각 합, 차, 곱을 Option<T>로 반환한다. 계산 결과를 T에 담을 수 없으면 none이다.
- x.wrappingAdd(y), x.wrappingSub(y), x.wrappingMul(y)는 결과의 하위 비트만 남겨 T로 반환한다. 예를 들어 uint8의 255에 1을 더하면 checkedAdd는 none, wrappingAdd는 0, saturatingAdd는 255를 반환한다.
- x.checkedDiv(y)는 0 방향으로 잘라낸 몫을 Option<T>의 Some으로 반환한다. y가 0이거나 부호 있는 최솟값을 −1로 나누면 none이다.
- x.saturatingAdd(y), x.saturatingSub(y), x.saturatingMul(y)는 각 계산 결과가 T 범위를 벗어나면 가까운 경계값을 반환한다. 부호 없는 정수의 뺄셈은 0에서 멈춘다.

    let x: int8 = -128
    let quotient = x.checkedDiv(-1)  // none
    let product = x.saturatingMul(-1)  // 127
    let delta = x.saturatingSub(1)  // -128

## Phase 6 · 정수 비트 연산

모든 고정 폭 정수에서 부호 비트를 포함한 원래 폭을 사용한다. 음수는 2의 보수 비트열로 처리한다.

- countOnes()와 countZeros()는 각각 1과 0인 비트 수를 uint64로 반환한다.
- leadingZeros()와 trailingZeros()는 각각 최상위와 최하위부터 연속된 0의 수를 uint64로 반환한다. 입력이 0이면 원래 정수의 비트 폭을 반환한다.
- rotateLeft(n)과 rotateRight(n)은 uint64 회전량 n을 비트 폭으로 나눈 나머지만큼 순환 이동한다. 결과는 입력과 같은 타입이다.
- swapBytes()는 바이트 순서를 뒤집고 원래 타입을 유지한다. 8비트 정수에서는 값이 그대로다.

    let x: uint16 = 4660  // 0x1234
    let y = x.rotateLeft(20)  // 0x2341
    let z = x.swapBytes()  // 0x3412

## Phase 6 · 절댓값과 부호

정수 x.abs()는 같은 비트 폭의 부호 없는 정수를 반환한다. 부호 없는 입력은 그대로 돌려준다. 부호 있는 최솟값의 크기도 손실 없이 표현한다. 실수 x.abs()는 기존처럼 입력 타입을 유지하고 부호 비트를 지운다.

x.sign()은 입력과 같은 타입으로 음수에 −1, 양수에 1, 0에 0을 반환한다. 실수의 +0과 −0은 부호를 유지하고 양의 무한대는 1, 음의 무한대는 −1, NaN은 표준 NaN이 된다. 두 메서드는 인수를 받지 않으며 pure 함수에서 사용할 수 있다.

    let x: int8 = -128
    let magnitude: uint8 = x.abs()  // 128
    let direction: int8 = x.sign()  // -1
    let largest: uint64 = int64::minValue().abs()  // 9223372036854775808

## Phase 6 · 최솟값과 최댓값 비교, 범위 제한

정수 8종과 실수 2종에서 x.min(y)는 작은 값, x.max(y)는 큰 값을 반환한다. x.clamp(a, b)는 두 경계가 만드는 닫힌 구간 안에서는 x를, 밖에서는 가까운 경계를 반환한다. 경계 순서는 자유롭고 두 경계가 같으면 해당 값으로 제한한다. 인수와 결과는 수신자와 같은 타입이며 세 메서드 모두 pure 함수에서 쓸 수 있다.

    let x: int16 = 12
    let y = x.min(10)  // 10
    let z = x.clamp(10, 0)  // 10

실수에서는 어느 위치에든 NaN이 들어오면 표준 NaN을 반환한다. 비교 순서는 −∞부터 +∞까지이며 −0을 +0보다 앞에 둔다. 따라서 두 부호의 0을 비교할 때 min은 −0, max는 +0을 반환한다. clamp는 x.max(a.min(b)).min(a.max(b))와 같은 값을 내며 각 입력 표현식은 한 번만 평가한다.

## Phase 6 · 정수 진법 변환

모든 고정 폭 정수 T에서 기존 T::parse(text)와 x.toString()은 10진수를 사용한다. 진법을 지정할 때는 2부터 36까지의 uint64 값을 사용한다.

    let parsed: Result<int8, ParseError> = int8::parseRadix("-80", 16)
    let value: uint8 = 255
    let hex: Option<string> = value.toRadix(16)  // Some("ff")

T::parseRadix(text, base)는 ASCII 숫자와 대소문자를 구분하지 않는 영문자를 읽는다. 맨 앞의 + 또는 - 하나를 허용하며 그 뒤에는 적어도 한 자리 숫자가 필요하다. 공백과 구분자를 건너뛰거나 진법 접두사를 제거하지 않는다. 진법 또는 자릿값이 유효하지 않으면 ParseError::InvalidInput, 문법은 맞지만 T로 표현할 수 없으면 ParseError::OutOfRange다. 부호 없는 타입의 -0은 0으로 읽는다. 실패를 Result로 처리하므로 별도의 tryParse를 두지 않는다.

x.toRadix(base)는 소문자 영문자를 사용하고 음수 앞에만 -를 붙인다. 접두사와 앞자리 채움 없이 0은 "0"으로 쓴다. 유효한 진법이면 변환한 문자열을 Some으로 감싸고 범위 밖이면 none을 반환한다.

## Phase 6 · 실수 파싱

float32::parse(text)와 float64::parse(text)는 각각 Result<float32, ParseError>와 Result<float64, ParseError>를 반환한다. float과 double 별칭에서도 호출할 수 있다. 정수 파싱처럼 실패 원인을 Result에 담으므로 tryParse는 별도로 제공하지 않는다.

    let rate: Result<float32, ParseError> = float32::parse("+1.25e-2")
    let limit: Result<float64, ParseError> = double::parse("-inf")

- 선택적인 부호, ASCII 십진 숫자와 소수점, 선택적인 e 또는 E 지수부를 읽는다. 가수에 숫자가 적어도 하나 필요하고 지수부에는 부호 뒤에 숫자가 필요하다. 공백, 밑줄, 다른 문자가 있으면 InvalidInput이다.
- 특수값은 대소문자를 구분해 NaN, inf, +inf, -inf를 받는다. NaN은 표준 비트 표현으로 정규화하며 음의 0은 부호를 유지한다.
- 목표 정밀도로 직접 반올림한다. 유한한 십진 입력이 무한대로 넘치거나 0이 아닌 값이 0으로 반올림되면 OutOfRange다. 표현 가능한 비정규 수는 허용한다.

## Phase 6 · Convert 숫자 변환

Convert의 정적 메서드는 정수 또는 실수 값 하나를 받아 지정한 타입 T로 값이 정확히 표현되면 Option<T>의 Some, 그렇지 않으면 none을 반환한다. pure 함수에서 호출할 수 있다.

| 메서드 | 대상 타입 |
| --- | --- |
| toInt8, toInt16, toInt32, toInt64 | int8, int16, int32, int64 |
| toUInt8, toUInt16, toUInt32, toUInt64 | uint8, uint16, uint32, uint64 |
| toFloat32, toFloat64 | float32, float64 |
| toByte, toInt, toUInt, toFloat, toDouble | uint8, int32, uint32, float32, float64 |

    let wide: int64 = 16777217
    let exact = Convert::toFloat32(wide)  // none
    let rounded = wide as float32  // 16777216
    let whole = Convert::toInt8(127.0)  // Some(127)
    let fraction = Convert::toInt8(127.5)  // none

- 정수 대상에서는 대상 범위를 벗어나거나 소수부가 있는 값, NaN 및 무한대를 거부한다. 양쪽 부호의 0은 정수 0이 된다.
- 실수 대상에서는 반올림으로 값이 달라지면 실패한다. 실수 사이의 변환은 부호 있는 0과 무한대를 보존하고 NaN을 표준화한다.
- 입력은 변환 전 자체 타입으로 평가한다. 예를 들어 타입 지정이 없는 0.1은 이미 float32다. float64에서 축소할 때의 정밀도 손실을 검사하려면 float64 값을 전달한다.
- 기존 as의 명시적 반올림, 소수부 절삭 및 범위 오류 처리와 암묵적 확대 규칙은 유지한다.

## Phase 7 · 컬렉션 조회

배열 및 뷰의 isEmpty(), first(), last()와 Map.isEmpty()의 반환 타입, 빈 입력, 대여 규칙은 [컬렉션 명세](COLLECTIONS.md)를 따른다.

## Phase 5.5 · UTF-8 문자열 편집

완성된 UTF-8 값에 반복해서 추가할 때에는 var string과 reserve를 사용한다. 스칼라 단위로 조립하는 기존 코드는 StringBuilder를 유지할 수 있다. toStringBuilder와 toString은 각각 독립된 결과를 만든다. [API와 비용](STRING_AND_UNICODE.md)

## V3-MATH-B · 기본 연산과 삼각함수

math 모듈의 다음 순수 함수는 float64를 받아 float64를 반환한다. 같은 이름의 실수 메서드는 수신자의 float32 또는 float64 정밀도를 유지한다. 두 번째 인수도 같은 타입이다.

| 구분 | 함수와 규칙 |
|---|---|
| 비교 | abs, min, max, clamp(x, low, high), sign. sign은 양수에 1, 음수에 −1을 반환하며 부호 있는 0을 보존한다. |
| 반올림 | floor, ceil, round, trunc. round는 정확히 절반일 때 0에서 멀어지는 쪽을 고른다. |
| 거듭제곱 | sqrt, cbrt, pow(x, y), exp, exp2. 음수의 제곱근은 NaN이며 음수의 세제곱근은 음수다. |
| 로그 | log는 자연로그, log2와 log10은 각각 밑이 2와 10이다. 0은 음의 무한대, 음수는 NaN을 반환한다. |
| 나머지와 거리 | remainder(x, y)는 몫을 0 방향으로 버려 나머지를 구한다. 제수가 0이면 NaN이다. hypot(x, y)는 원점에서의 거리다. |
| 각도 | sin, cos, tan, asin, acos, atan, atan2(y, x)는 라디안 기준이다. asin과 acos는 절댓값이 1을 넘으면 NaN을 반환한다. radians는 도를 라디안으로, degrees는 반대로 변환한다. |
| 쌍곡선 | sinh, cosh, tanh |

    use math
    func main(){ println(math::hypot(3.0, 4.0)) }

실수 범위를 넘는 지수 결과는 무한대가 될 수 있다. 플랫폼 수학 라이브러리의 반올림 차이를 고려해 현재 유한값 회귀 예제의 절대 오차 기준은 float64에서 1e-12 미만, float32에서 1e-6 미만이다. 모든 입력 범위의 오차 보증은 아니다. NaN과 무한대는 분류 메서드로 확인한다.

## V3-MATH-C · 정수 함수와 보간

정수 입력은 uint64다. gcd(a, b)는 유클리드 알고리즘으로 최대공약수를 반환한다. gcd(0, 0)은 0이다. lcm(a, b)는 최대공약수로 먼저 나눈 뒤 곱셈 가능 범위를 검사한다. 한쪽이라도 0이면 0을 담은 Option을 반환한다. factorial(n)은 0과 1에서 1을 반환하며 20까지 정확히 계산한다. lcm과 factorial의 반환 타입은 Option<uint64>이며 표현 범위를 초과하면 none이다.

보간 함수는 float64를 사용한다.

- lerp(a, b, t)는 t가 0과 1일 때 각 끝점을 그대로 반환한다. 범위 밖에서는 외삽한다. 부호가 다른 유한 끝점은 가중합으로 계산한다.
- inverseLerp(a, b, x)는 구간 내 상대 위치를 반환한다. 차이가 무한대로 넘치면 입력을 절반씩 줄여 비율을 계산한다.
- smoothstep(a, b, x)는 상대 위치 t를 0과 1 사이로 제한한 뒤 t²(3−2t)를 반환한다. 역방향 구간도 허용한다.
- 끝점이 같으면 inverseLerp와 smoothstep은 NaN을 반환한다.

[계산기 예제](../../examples/v03/06_math_calculator.nova)

## 콘솔 출력

0.2 판본에서 print와 eprint는 각각 표준 출력과 표준 오류에 줄바꿈 없이 쓴다. println과 eprintln은 마지막에 LF를 추가하며 인자를 생략하면 LF만 쓴다. 각 호출은 해당 스트림을 비운다. 0.1 모듈의 print는 기존처럼 줄바꿈을 포함한다.

0.3 컴파일러는 0.2 판본에서 flush()를 제공한다. 인자와 반환값이 없으며 두 스트림 모두에 flush를 시도한다. 실패하면 기존 출력 오류처럼 호출 위치에서 실행을 중단한다. 사용자 정의 함수가 우선한다. 런타임 nova_output의 모드 4는 문자열을 읽지 않으며 기존 모드 0~3은 유지한다.

## 콘솔 입력

| 호출 | 반환 타입 | 읽는 범위 |
| --- | --- | --- |
| Stdin::readLine() | `Result<Option<string>, IoError>` | 한 줄에서 마지막 LF 또는 CRLF를 제거한다. 끝에 줄바꿈이 없는 줄도 반환한다. |
| Stdin::readChar() | `Result<Option<char>, IoError>` | UTF-8 유니코드 스칼라 하나를 읽는다. |
| Stdin::readToEnd() | `Result<Option<string>, IoError>` | 남은 입력 전체를 줄바꿈까지 보존한다. |

세 함수 모두 읽기 시작 시 EOF이면 성공 값이 None이다. 빈 줄은 readLine에서 Some("")이 된다. 잘못된 UTF-8이나 읽기 실패는 IoError를 반환하며 오류 이전에 읽은 바이트는 되돌리지 않는다. 바이너리 입력에는 기존 Stdin::read를 사용한다.

## 경로로 파일 읽고 쓰기

첫 인자는 string 경로다. 각 호출은 파일을 열고 작업 후 닫으며 Result의 오류 타입은 IoError다. 빈 경로와 NUL을 포함한 경로는 거부한다.

| 호출 | 성공 값 | 동작 |
| --- | --- | --- |
| File::readAllText(path) | string | UTF-8을 검사하고 줄바꿈을 보존한다. |
| File::readAllBytes(path) | Array<uint8> | 0과 255를 포함해 모든 바이트를 보존한다. |
| File::readLines(path) | Array<string> | UTF-8을 검사하고 LF와 CRLF로 나눈다. 중간 빈 줄은 유지하고 마지막 줄바꿈 뒤에 빈 원소를 추가하지 않는다. |
| File::writeAllText(path, text) | () | string을 UTF-8로 쓴다. |
| File::writeAllBytes(path, data) | () | Array<uint8>의 바이트를 쓴다. |
| File::append(path, text) | () | string을 줄바꿈 추가 없이 끝에 쓴다. |

쓰기 함수는 파일이 없으면 생성한다. writeAllText와 writeAllBytes는 기존 내용을 덮어쓴다. 쓰기 중 실패하면 일부만 기록될 수 있다.

## 파일 핸들

File::open(path, mode)는 Result<File, IoError>를 반환한다. 경로는 빌리고 성공한 호출자가 파일을 소유한다. FileMode::Read는 기존 파일을 읽는다. FileMode::Write는 파일을 만들거나 기존 내용을 지운 뒤 쓴다. FileMode::Append는 파일이 없으면 만들고 쓰기마다 끝에 추가한다.

|호출|성공 값|사용 규칙|
|---|---|---|
|file.read(buffer)|uint64|Span<uint8>을 빌려 읽은 바이트 수만큼 앞에서부터 채운다. 길이가 양수인 버퍼에서 0은 EOF다.|
|file.write(bytes)|uint64|ReadOnlySpan<uint8>을 빌린다. 반환한 바이트 수로 쓰기 결과를 확인한다.|
|file.flush()|()|열린 핸들의 출력을 비운다. 핸들은 계속 사용할 수 있다.|
|File::close(take file)|()|소유권을 넘긴다. 닫기 결과와 관계없이 같은 핸들을 다시 사용할 수 없다.|

각 호출은 Result를 반환하며 오류 타입은 IoError다. [바이트 전송](../../examples/file_transfer.nova)은 NUL을 포함한 UTF-8을 기록하고 부분 버퍼로 읽은 뒤 EOF와 쓰기 실패를 구분한다. 닫기 오류를 직접 처리하려면 명시적으로 닫는다. [using 예제](../../examples/v03/12_using_file.nova)는 정상 종료와 조기 반환에서 블록이 핸들을 정리하는 방식이다.

## 파일 관리와 위치

모든 호출은 Result로 성공 값 또는 IoError를 반환한다.

- File::create(path)는 FileMode::Write로 연 File을 반환한다. 기존 파일의 길이를 0으로 줄인다. 명시적으로 닫으려면 File::close(take file)을 사용한다.
- File::exists(path)는 일반 파일이면 true, 디렉터리이거나 파일이 없으면 false를 반환한다. 접근 실패는 오류로 전달한다.
- File::copy(src, dst)는 새 파일에 내용을 복사한다. 대상이 이미 있으면 실패한다. 복사 도중 오류가 나면 일부 데이터가 남을 수 있다.
- File::move(src, dst)는 운영체제의 이름 변경 연산을 사용한다. 대상 파일을 교체할 수 있고 파일 시스템 간 이동은 실패할 수 있다. copy와 move는 원본으로 일반 파일만 허용한다.
- File::remove(path)는 파일 하나를 삭제한다. copy, move, remove의 성공 값은 ()이다.
- 열린 핸들의 file.seek(offset)은 시작점 기준 바이트 위치로 이동한다. file.position()은 현재 위치를, file.size()는 커서를 옮기지 않고 파일 크기를 반환한다. 인자와 성공 값은 uint64다. 추가 모드의 쓰기는 항상 끝에 기록한다.

## 디렉터리

Directory 함수는 모두 Result로 성공 값 또는 IoError를 반환한다. 경로는 string이며 빈 문자열과 NUL을 포함한 경로는 거부한다.

- create(path)는 한 단계만 생성하며 대상이 이미 있으면 실패한다. createAll(path)는 필요한 상위 디렉터리까지 만들며 이미 존재하는 디렉터리도 허용한다.
- exists(path)는 링크를 따라 디렉터리인지 확인한다. 일반 파일이나 없는 경로라면 false다.
- list(path), listFiles(path), listDirectories(path)는 바로 아래의 이름을 UTF-8 바이트 순으로 정렬한 Array<string>을 반환한다. list는 링크도 포함한다. 나머지 두 함수는 링크를 따라가지 않고 각각 일반 파일과 디렉터리만 반환한다. UTF-8로 표현할 수 없는 이름은 오류로 처리한다.
- remove(path)는 빈 디렉터리를 삭제한다. removeAll(path)는 지정한 디렉터리와 하위 항목을 재귀적으로 삭제하며 오류 발생 시 이미 삭제한 항목을 복구하지 않는다. 생성과 삭제의 성공 값은 ()이다.
- current()와 temp()는 각각 프로세스의 현재 작업 디렉터리와 운영체제의 임시 디렉터리 경로를 string으로 반환한다. temp()는 새 디렉터리를 만들지 않는다.

## 경로

Path 함수는 운영체제의 경로 구문을 사용한다. 인자는 string이며 결과는 Result<string, IoError>다. isAbsolute와 isRelative는 Result<bool, IoError>를 반환한다. 빈 입력 경로와 NUL은 허용하지 않는다.

- join(base, child)와 combine(base, child)는 동일하다. 절대 경로인 child는 base를 대체할 수 있다. 두 함수 모두 하위 디렉터리 제한을 보장하지 않는다.
- normalize(path)는 파일 시스템을 조회하지 않고 현재 디렉터리와 상위 디렉터리 구성 요소를 정리한다. 상대 경로의 선행 ..는 보존하며 결과가 비면 .을 반환한다. 심볼릭 링크를 통과하는 경로의 실제 의미가 달라질 수 있다.
- parent, fileName, fileStem은 해당 구성 요소가 없으면 실패한다. 파일명 하나의 parent는 빈 문자열이다. extension은 마지막 확장자를 점 없이 반환하며 없으면 빈 문자열이다. changeExtension(path, ext)는 확장자를 바꾸며 빈 ext는 확장자를 제거한다.
- isAbsolute와 isRelative는 경로 형식을 판별한다. absolute는 현재 작업 디렉터리를 기준으로 절대 경로를 만들며 실제 파일이 없어도 된다. canonicalize는 파일 시스템에서 링크를 해석하며 대상이 없으면 실패한다.
- relative(base, target)는 정규화한 두 절대 경로를 비교해 base 디렉터리에서 target까지의 경로를 만든다. 동일한 경로는 .을 반환하며 다른 드라이브처럼 루트를 공유하지 않는 경우 실패한다.

## Duration과 Instant

Duration::fromNanos, fromMicros, fromMillis, fromSeconds, fromMinutes, fromHours는 uint64를 받아 Duration을 만든다. 내부 값은 나노초이며 변환 결과가 uint64를 넘으면 정수 오버플로로 실행을 중단한다. asNanos(), asMicros(), asMillis(), asSeconds()는 해당 단위의 완전한 개수를 uint64로 반환한다. 예를 들어 Duration::fromMicros(1999).asMillis()는 1이다.

Instant::now()는 Clock::monotonicNow()와 같은 단조 시계를 읽는다. start.elapsed()는 호출 시점까지 경과한 Duration을 반환한다. end.durationSince(start)는 시계를 다시 읽지 않으며 end가 start보다 이르면 0 나노초를 반환한다. 벽시계의 Timestamp는 Instant 인자에 사용할 수 없다.

## Stopwatch

프로젝트에 time 모듈이 있으면 그 모듈을 먼저 사용한다. 기본 제공 모듈의 Stopwatch는 단조 시계를 사용하며 처음에는 0에서 정지해 있다.

```nova
// nova: 0.2
use time::Stopwatch
func main() {
    var watch = Stopwatch()
    watch.start()
    watch.stop()
    println(watch.elapsed().asMicros())
}
```

start()는 누적 시간을 유지하고 측정을 재개한다. 실행 중에 다시 호출해도 시작점이 바뀌지 않는다. stop()은 현재 구간을 누적하고 정지한다. 정지 중 다시 호출하면 아무 일도 하지 않는다. 누적 시간이 uint64의 나노초 범위를 넘으면 최댓값을 유지한다.

reset()은 정지하고 누적 시간을 지운다. restart()는 시간을 지우고 즉시 다시 측정한다. isRunning()은 실행 여부를, elapsed()는 진행 중인 구간을 포함한 Duration을 반환한다.

## DateTime과 UTC

```nova
// nova: 0.2
use datetime
func main() {
    let date = datetime::fromUnixTimestamp(-1)
    println(date.format())
    println(date.dayOfWeek())
}
```

예제의 출력은 1969-12-31T23:59:59.999Z와 3이다. fromUnixTimestamp와 toUnixTimestamp는 기존 Timestamp::UnixMilliseconds와 동일한 int64 밀리초를 사용한다. utcNow()는 시스템 벽시계를 읽는다.

year, month, day, hour, minute, second, millisecond는 해당 값을 int64로 반환한다. dayOfWeek는 월요일 1부터 일요일 7까지다. isLeapYear는 그레고리력의 4년, 100년, 400년 규칙을 적용한다. 과거에도 같은 달력을 적용하며 0년을 포함한다.

format()의 UTC 형식은 YYYY-MM-DDThh:mm:ss.sssZ다. 음수 연도에는 빼기 기호, 9999를 넘는 연도에는 더하기 기호를 붙인다. datetime::parse(text)는 이 표기와 일치하는 경우 Option::Some(DateTime)을 반환한다. 잘못된 날짜, 윤초, 밀리초 범위 초과는 none이다.

### 지역 시각과 고정 오프셋

datetime::now()와 datetime::localFromUnixTimestamp(millis)는 해당 시점의 운영체제 시간대 규칙을 적용해 Option<DateTime>을 반환한다. Clock::localOffsetMinutes(millis)는 UTC 동쪽을 양수로 하는 Option<int64>를 반환한다. 운영체제의 지원 범위를 벗어나거나 시차가 분 단위로 정확히 표현되지 않으면 none이다. 시간대 이름과 규칙 데이터베이스는 저장하지 않는다.

datetime::withOffset(millis, minutes)는 -1439부터 1439까지의 분 단위 시차를 적용한다. 지역 달력으로 변환한 밀리초도 int64 범위 안에 있어야 한다. 범위를 벗어나면 none이다. toUnixTimestamp()는 원래 시각을 유지하며 offsetMinutes()는 적용된 시차를 반환한다.

format()과 parse()는 UTC의 Z 외에 ±HH:MM 표기를 지원한다. isUtc()는 Z로 표시되는 UTC 값에서만 true다. 예를 들어 같은 Unix 밀리초 0을 UTC에서는 1970-01-01T00:00:00.000Z로, -210분에서는 1969-12-31T20:30:00.000-03:30으로 표현한다.

## 시드 기반 난수

```nova
// nova: 0.2
use random
func main() {
    var state = random::seed(0)
    var cards = [1, 2, 3, 4]
    random::shuffle(change state, change cards)
    println(random::range(change state, 1, 7).unwrap())
}
```

random::seed와 Random::seed는 기존 Random::seeded와 같은 RandomState를 만든다. random 모듈의 추출 함수는 change state로 상태를 갱신한다. 기존 Random::next(state)는 계속해서 값과 다음 상태를 쌍으로 반환한다. 같은 시드에 같은 순서와 인자로 호출하면 결과가 재현된다.

- next는 SplitMix64의 uint64 한 개를 반환한다. nextBool은 최상위 비트를 사용한다. nextFloat은 상위 53비트를 2의 53제곱으로 나누어 0 이상 1 미만의 float64를 만든다.
- nextInt(change state, bound)는 0 이상 bound 미만, range(change state, low, high)는 low 이상 high 미만의 Option<uint64>를 반환한다. 빈 범위는 상태를 소비하지 않고 none을 반환한다.
- 폭이 b인 구간에서는 2의 64제곱을 b로 나눈 나머지보다 작은 값을 거부한다. 남은 값의 개수가 b의 배수이므로 나머지 연산에 의한 편향이 없다. 한 번에 여러 난수 값을 소비할 수 있다.
- choice(change state, items)는 배열 원소 하나를 Option으로 반환한다. 빈 배열이면 none이다. shuffle(change state, change items)는 Fisher–Yates 방식으로 배열을 섞는다. 원소가 두 개 미만이면 상태를 소비하지 않는다.

시드 기반 난수는 시뮬레이션과 재현 가능한 시험에 사용한다. 키, 토큰 등 예측할 수 없어야 하는 값에는 운영체제의 Random::fillSecure를 사용하고 오류를 처리한다.

## 시간 값의 문자열 표현

Duration은 나노초 값에 ns를 붙이고 Timestamp는 Unix 밀리초 값에 ms를 붙인다. 보간과 toString()은 같은 형식을 사용한다. 0.2 판본의 print, println, eprint, eprintln에서도 직접 출력할 수 있다.

```nova
// nova: 0.2
func main() {
    let duration = Duration::fromMillis(2)
    println($"elapsed={duration}")
    println(duration.toString())
}
```

첫 줄은 elapsed=2000000ns, 둘째 줄은 2000000ns다. 정수 자릿수 지정이 필요하면 asNanos() 등으로 단위를 선택한 뒤 정수에 적용한다. Instant는 직접 보간하지 않고 elapsed() 또는 durationSince()로 구한 Duration을 사용한다. 달력 형식은 datetime 모듈의 DateTime.format()을 사용한다.

## testing

```nova
use testing
func main() {
    testing::assertEqual(2 + 3, 5)
    testing::assertApproxEqual(0.1 + 0.2, 0.3, 0.000001)
    let value: Option<int> = none
    testing::assertNone(value)
}
```

- assert와 assertTrue는 true를, assertFalse는 false를 요구한다.
- assertEqual(actual, expected)과 assertNotEqual(actual, expected)은 정수, 실수, bool, char, string에 대한 오버로드를 제공한다. 문자열은 정규화 없이 비교한다.
- assertApproxEqual(actual, expected, tolerance)은 float64의 절대 오차가 허용값 이하인지 검사한다. 허용값은 유한한 음이 아닌 수여야 한다. NaN은 비교에 실패하고 같은 부호의 무한대는 일치한다.
- assertSome, assertNone은 Option의 상태를, assertOk, assertErr는 Result의 상태를 검사한다.
- fail(message)는 항상 실패한다. 실패 시 표준 오류에 N8401과 원인을 표시하고 현재 프로세스를 중단한다. nova explain N8401으로 설명을 확인한다. 내장 testing과 debug::debugAssert의 직접 호출은 사용자 파일명, 1부터 시작하는 행과 유니코드 스칼라 열, 파일 번호와 바이트 범위를 표시한다. 예를 들어 main.nova:4:23: Nova panic: N8401 testing: assertEqual expected 3, got 2로 시작한다. 검사 내부에서 fail을 호출해도 최초 검사 위치를 유지한다. 함수 포인터를 통한 간접 호출은 원래 호출 규약을 유지하며 사용자 위치를 전달하지 않는다.

성공한 검사는 출력하지 않는다. 0.2 판본에서 제공하는 panicMessage는 런타임 오류로 실행을 중단하므로 자원 정리가 필요한 일반적인 오류 처리에는 Result를 사용한다.

## debug

```nova
use debug
func main() {
    debug::debugPrint(debug::sourceLocation())
    debug::debugAssert(true, "expected a valid state")
}
```

debugPrint는 eprintln이 지원하는 값을 표준 오류에 한 줄로 출력한다. debugAssert는 debug와 release 모두에서 조건을 검사하며 실패하면 N8402와 메시지를 출력하고 중단한다. 두 번째 인자는 생략할 수 있다.

sourceLocation() 직접 호출은 파일명, 1부터 세는 행과 유니코드 문자 기준 열을 main.nova:3:23 형식으로 반환한다. 디렉터리 경로나 메모리 주소를 포함하지 않는다. 함수 포인터 등 간접 호출은 <unknown>을 반환한다. 프로젝트의 debug 모듈은 내장 모듈보다 우선한다.

### debug 타입 조회

debug::typeName(value)는 정적 타입 이름을 string으로 반환한다. 함수 포인터는 func, 원시 포인터는 pointer로 요약한다. 반환값은 진단용이며 타입의 고유 식별자로 사용하지 않는다.

debug::sizeOf(value)와 debug::alignOf(value)는 x64에서 값의 저장 크기와 정렬을 바이트 단위 int로 반환한다. 구조체 패딩은 포함하고 힙에 따로 저장된 내용은 제외한다. 예를 들어 string은 내용 길이에 관계없이 크기 24, 정렬 8이다. 세 함수 모두 인자를 일반 호출처럼 평가한다.

### 테스트 및 성능 명령

nova check, nova build, nova run, nova test, nova version을 사용한다. nova test는 --check로 실행 없이 검사할 수 있다. nova bench는 현재 지원하지 않는다. 컴파일러 측정은 cargo bench -p nova-cli --bench conformance, 문자열 런타임 측정은 [기존 절차](STRING_BENCHMARK.md)를 사용한다. 두 측정의 입력과 지표가 달라 통합 명령은 공통 결과 형식과 대상 선택 방식을 정한 뒤 검토한다.

## Phase 6 검증 · Numeric 및 Convert

[네이티브 시험](../../crates/nova-cli/tests/native_profiles.rs)은 Windows와 Linux에서 각각 17건 통과했다. 각 시험에서 debug와 release를 실행했다.

    cargo test --locked --offline -p nova-cli --test native_profiles -- --ignored integer_ float_ numeric_ math_ --test-threads=2

- integer_checked_division_and_saturation은 부호 있는 4개 폭에서 각각 17쌍, 부호 없는 4개 폭에서 각각 10쌍을 검사한다. 입력쌍마다 checked 4종, wrapping 3종, saturating 3종의 출력 총 1,080개를 프로필별로 대조한다. 0으로 나누기와 부호 있는 최솟값을 −1로 나누면 none이다.
- 기준값은 i128에서 계산한다. uint64 최댓값끼리 곱하면 i128도 넘는다. checked는 표현 범위를 확인하고, saturating은 목적 타입의 경계로 제한한다. wrapping은 곱의 하위 비트를 남긴 뒤 부호를 해석한다.
- integer_radix_roundtrip은 8개 타입의 양 끝값을 2~36진수로 왕복하고 숫자 표기도 대조한다. parse는 실패 이유가 있는 Result를 반환하며 tryParse를 따로 제공하지 않는다.
- float_rounding_and_classification, float_parse_roundtrips_and_errors 및 exact_numeric_conversion_matrix와 boundaries 시험은 실수 특수값, 잘못된 입력 및 정확한 변환 경계를 확인한다.
