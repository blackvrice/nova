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

## V3-ERR-002 · 패닉 위험과 복구 경로

검증된 MIR에서 EnumPayload는 활성 변형을 확인한 읽기다. TakePayload의 첫 단계도 같은 검사를 받는다. 따라서 한 단계 이동과 검증된 읽기는 그 자체로 패닉 위험을 만들지 않는다. 여러 단계 이동은 보수적으로 처리한다. 소멸자 분석은 별도로 수행한다.

- panic_gate_distinguishes_sum_recovery_from_forced_extraction은 mir --deny-panic-risks --function으로 정수 unwrapOr, okOr, ok, try를 허용하고 unwrap, expect, 호출자 및 즉시 평가되는 기본값 식 안의 unwrap을 거부한다.
- guarded_payload_moves_preserve_destructor_risks는 이동하는 기본값의 소멸자가 검사 산술을 쓰면 위험을 유지하고 wrappingAdd를 쓰면 통과함을 확인한다.
- [예제 09](../../examples/v03/09_option_result.nova)는 [기본 API 24개](STDLIB_API_MATRIX.md)를 사용한다. native_profiles의 forced_extraction_reports_call_span_without_printing_payload는 Option과 Result의 unwrap과 expect, Result의 unwrapErr 실패에서 호출 바이트 범위, 메시지 횟수와 비공개 오류 값의 미출력을 검사한다. 두 시험은 Windows 및 Linux에서 debug와 release를 통과했다.

위험 보고가 없더라도 스택 고갈 등 모든 실패가 배제되지는 않는다. [R01](../roadmap/DECISIONS.md)에 따라 선언은 아래 별도 검사를 거친다.

## 할당과 변경 인수의 패닉 위험

[MIR 분석](../../crates/nova-mir/src/effects.rs)은 클래스 생성 시 nova_class_new가 할당에 실패할 수 있음을 보고한다. 배열 remove도 일치하는 원소를 삭제할 때 공유 버퍼를 분리할 수 있다. 일반 구조체 생성과 읽기 전용 원소 검색에는 이 위험을 부여하지 않는다.

change 인수가 지역 변수나 필드에 직접 접근하면 주소만 계산한다. 인덱스가 포함되면 범위 검사 및 버퍼 분리가 가능하다. 따라서 erase(change a)의 위험이 erase에서 비롯되면 전체 호출을, reset(change a[0])에서는 인덱스가 포함된 인수를 표시한다. [회귀 시험](../../crates/nova-mir/tests/mir.rs)의 panic_risks_distinguish_heap_construction_and_mutating_search는 위험 함수 목록과 각 소스 범위를 대조한다. 실제 메모리 부족을 유발하는 시험은 수행하지 않았다.

## noPanic 선언과 N3302

0.2 확장 모드에서 본문이 있는 비제네릭 자유 함수에 사용한다. 접근 제한자, pure, noPanic, func 순으로 적는다. 기존 noPanic() 호출과 함수 이름은 두 판본에서 유지한다.

~~~nova
// nova: 0.2
public pure noPanic func value(x: Option<int>) -> int {
    return x.unwrapOr(0)
}
~~~

계약은 검증된 MIR에서 도달 가능한 언어 수준의 패닉 경로에 적용한다. 입력 자료나 런타임 설정에 따라 안전해질 수 있는 연산도 정적으로 판별할 수 없으면 거부한다. 스택 공간 부족, 운영체제의 종료, 하드웨어 및 백엔드 결함은 계약 밖이다. 종료 자체를 보장하지 않는다.

[판정 구현](../../crates/nova-mir/src/effects.rs)은 다음 순서로 검사한다.

1. 검증된 MIR에서 도달 가능한 위험 연산, 강제 추출 실패 간선, 소멸자 및 미확인 호출이 있는 함수는 증명 대상에서 제외한다. 현재 지역 슬롯은 정수, bool, char, 단위 타입 및 해제가 필요 없는 열거형만 허용한다.
2. 남은 함수에서 직접 호출마다 피호출 함수에 대한 의존성을 하나씩 센다. 의존성이 없는 함수부터 증명하고 각 호출자에서 해당 간선을 제거한다. 모든 호출의 증명이 끝난 함수만 다음 단계로 올라간다.
3. 이 순서에 대한 귀납으로 승인한 본문은 자체 위험 연산이 없으며 모든 도달 가능한 호출 대상도 같은 조건을 만족한다. 순환 호출은 최초 증명 대상을 만들 수 없어 거부된다. 외부·간접 호출, 미분류 연산도 허용하지 않는다. 판정 결과가 없는 함수를 안전하다고 가정하지 않는다.

N3302는 증명에 실패한 연산이나 호출을 주 위치로, 선언을 보조 위치로 표시한다. 예를 들어 x.unwrap()은 실패 간선이 있지만 x.unwrapOr(0)은 없다. 기본값 자체에 위험 연산이 있으면 여전히 거부한다. nova explain N3302로 설명을 볼 수 있다. pure는 별도 효과 계약이다. 일반 mir --deny-panic-risks는 재귀 증명이나 선언의 타입 범위를 검사하지 않는다.
