# Nova 0.3 진단

## 사용하지 않는 호출 결과

nova lint는 정상적으로 컴파일되는 코드에서 호출만 단독 문장으로 쓰면 반환 타입을 확인한다. 두 규칙의 기본 수준은 경고이며 N8302의 규칙 이름으로 구분한다.

| 규칙 | 적용 대상 |
| --- | --- |
| unused-result | Result의 성공과 오류를 모두 무시하는 호출 |
| unused-return | Result 이외의 값을 반환하는 호출. () 반환은 제외한다. |

```nova
func answer() -> int { return 42 }
func work() -> Result<int, int> { return Result::Success(1) }
func main() {
    work()
    answer()
    let _ignored = answer()
}
```

위 함수의 첫 두 호출에 각각 경고가 하나씩 나온다. 오류를 처리하려면 match를 사용하거나 Result를 반환하는 함수에서 try로 전파한다. 반환값을 의도적으로 보관하고 사용하지 않는 경우 기존 밑줄 접두사 바인딩을 사용한다. 바인딩한 자원은 해당 스코프의 수명 규칙을 따른다.

```text
nova lint main.nova --deny unused-result --allow unused-return
nova lint main.nova --allow utils::unused-return
```

모듈별 설정과 JSON 출력은 기존 lint 규칙을 따른다. 제네릭 함수의 동일한 호출 위치가 여러 타입으로 구체화되어도 한 번만 보고한다. 호출에 부수 효과가 있을 수 있으므로 --fix는 이 진단을 근거로 호출을 삭제하거나 바인딩을 추가하지 않는다.

## 불필요한 가변 선언

unnecessary-var는 사용하지만 변경할 필요가 없는 지역 var 바인딩에 let을 제안한다. 대입, 복합 대입, 구조체 필드나 배열 요소 쓰기, change 인자와 수신자, 배열의 쓰기 가능한 asSpan()을 검사한다. 사용하지 않는 지역 변수는 unused-local에서만 보고한다. 여러 제네릭 인스턴스 중 하나라도 변경이 필요하면 원본 선언을 경고하지 않는다.

## 도달 불가능한 문장

unreachable-code는 블록 안에서 return, break, continue 또는 모든 분기가 빠져나가는 조건문 뒤의 첫 문장에 경고한다. 한쪽 분기만 반환하거나 반복문이 한 번도 실행되지 않을 수 있으면 그 다음 문장에 경고하지 않는다. 도달할 수 없는 코드에도 이름과 타입 검사가 적용된다. 두 규칙 모두 기본 수준은 경고이며 --allow, --warn, --deny로 조절할 수 있다.

## 중복 복제

redundant-clone은 문자열 리터럴, 보간 문자열, 배열 리터럴에 대한 내장 clone 호출과 string, Array, StringBuilder의 연속된 내장 clone 호출을 경고한다. 예를 들어 values.clone().clone()에서는 두 번째 복제를 생략할 수 있다.

이름으로 참조하는 원본과 별도 소유자가 필요할 수 있으므로 values.clone() 자체는 경고하지 않는다. 사용자가 정의한 clone 메서드도 제외한다. --fix는 복제 호출을 삭제하지 않는다. map, filter, zip, enumerate로 생성한 배열을 곧바로 복제해도 경고한다. 문자열의 toUtf8, split, lines, chars와 toStringBuilder, StringBuilder::new 및 빌더의 toString 결과도 포함한다. 예를 들어 values.filter(lambda(n:int)=>n>0).clone()에서 filter가 이미 독립된 결과 배열을 반환하므로 마지막 clone을 생략할 수 있다. 같은 이름의 사용자 정의 메서드는 이 판단에 사용하지 않는다.

경고를 오류로 취급하려면 nova lint main.nova --deny redundant-clone을 사용한다.
