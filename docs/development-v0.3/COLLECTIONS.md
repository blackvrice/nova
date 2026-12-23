# COLLECTIONS

기존 List와 Array의 별칭을 유지한다. 재할당 가능 연산은 활성 Span과 충돌한다.

## Phase 7 · 기존 판본과의 호환성

nova-typecheck/src/arrays.rs의 builtin_array는 Array와 List를 같은 내장 배열로 해석한다. 사용자 정의 List의 이름 해석은 그대로 둔다. 두 표기는 nova-codegen-llvm/src/emit.rs에서 Type::Array의 %Array 표현을 공유한다. examples/arrays.nova와 기존 CLI 시험은 동적 변경을 전제로 한다. nova-mir/src/validate.rs는 push, reserve, pop에서 살아 있는 뷰와 소유자 변경의 충돌을 추적한다.

| 대안 | 호환성과 ABI | 구현 비용과 사용성 |
| --- | --- | --- |
| A. 판본마다 Array 의미 분리 | 이전 소스는 유지해도 판본 사이의 전달 규칙과 동적 변경 가능 여부를 구분해야 한다 | 호출 경계의 검사와 마이그레이션이 필요하다 |
| B. 기존 Array와 List 구현 공유 | 현재 저장 표현과 소유권 규칙을 유지한다 | 두 이름에 동일한 메서드를 제공하고 기존 코드를 재사용한다 |
| C. 고정 길이 소유 타입 추가 | 기존 배열과 분리할 수 있지만 새 타입의 레이아웃과 전달 규약을 정해야 한다 | 고정 길이를 명시할 수 있다. 크기 계산, 초기화, 복제, 소멸 검증이 필요하다 |

0.3 동적 컬렉션에는 B를 적용한다. 판본 전환만으로 Array의 길이 변경을 막지 않는다. 고정 길이는 별도의 FixedArray 설계에서 다루며 저장 위치는 타입 계약에 포함하지 않는다. 새 조회 연산은 뷰를 무효화하지 않아야 하고, 재할당하거나 요소를 제거하는 연산에는 기존 대여 검사를 적용한다.

## STD-003-A · 비어 있는지 확인하고 양 끝 요소 읽기

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>는 다음 메서드를 지원한다. 세 연산은 모두 인수 없이 호출하며 즉시 평가한다. 요소를 복제하거나 별도 저장 공간을 할당하지 않는다.

- isEmpty()는 길이가 0이면 true를 반환한다. 예약 용량은 결과에 영향을 주지 않는다. Map<K, V>에서도 항목 수로 같은 검사를 한다.
- first()와 last()는 각각 첫 요소와 마지막 요소를 길이 1의 Option<ReadOnlySpan<T>>로 빌린다. 빈 입력은 none이다. 변경 가능한 Span에서도 반환 뷰는 읽기 전용이다.

    var data: List<int> = [7, 9]
    match data.last() {
        Option::Some(slot) => { println(slot[0]) }
        none => { println("empty") }
    }
    data.push(11)

뷰가 사용되는 동안 원본을 변경하거나 재할당할 수 없다. 위 예시는 마지막 사용이 끝난 뒤 push를 호출한다. none 분기에는 요소 대여가 없어 그 분기에서도 원본을 변경할 수 있다.

## STD-003-B · 범위를 검사하는 set

Array<T> 및 List<T>의 가변 지역 변수와 Span<T>는 set(index, value)로 한 요소를 교체한다. 인덱스는 정수이고 0부터 시작한다. 값은 요소 타입이어야 한다. 호출 전에 인덱스와 값을 차례로 한 번씩 평가한다. 유효한 위치는 true를 반환한다. 음수, 길이 이상, 빈 배열에서는 저장소를 변경하지 않고 false를 반환한다. 길이와 논리 용량은 변하지 않는다.

- 기존 인덱스 대입은 범위 오류로 중단한다. getChange는 변경 가능한 단일 요소 뷰를 선택적으로 빌린다. set은 뷰를 반환하지 않는다.
- 소유 값은 push처럼 명시적으로 take한다. 성공하면 기존 요소, 실패하면 전달한 값을 해제한다. 어느 경우에도 전달한 값을 다시 쓸 수 없다. 소멸자의 효과도 pure 검사에 포함된다.
- 공유 배열은 쓰기에 성공할 때 기존 인덱스 대입과 같은 방식으로 분리한다. 단독 버퍼나 Span은 O(1), 공유 분리는 O(n)이다. 요소 자체의 소멸 비용은 별도다.
- ReadOnlySpan에는 제공하지 않는다. 살아 있는 뷰와 충돌하는 원본 변경 및 활성 하위 뷰와 충돌하는 Span 쓰기는 거부한다.

## STD-003-C · 값 검색

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>에서 원소와 같은 타입의 위치 인수 하나를 받는다. 검색에 필요한 읽기만 수행하며 원소를 이동하거나 복제하지 않는다. 인수 평가 중 원본의 변경이나 이동은 거부한다.

| 호출 | 결과 | 빈 입력 또는 불일치 |
| --- | --- | --- |
| contains(value) | 일치 여부를 bool로 반환 | false |
| indexOf(value) | 첫 위치를 Option<uint64>로 반환 | none |
| lastIndexOf(value) | 마지막 위치를 Option<uint64>로 반환 | none |

위치는 수신자의 첫 요소부터 0으로 센다. 예를 들어 [2, 7, 2, 4]에서 2의 첫 위치는 0, 마지막 위치는 2다. 문자열의 bytes() 뷰에서는 바이트 단위로 센다. 검색은 즉시 실행하며 첫 일치 시 중단한다. lastIndexOf는 끝에서 시작한다. 최악 n회 비교에 추가 공간 O(1)이고 별도의 힙 할당은 없다.

정수, bool, char는 값으로 비교한다. 부동소수점 비교에서 양·음의 0은 같고 NaN은 자기 자신과도 일치하지 않는다. string은 Map 키와 마찬가지로 UTF-8 바이트 전체를 비교하며 정규화하지 않는다. 사용자 정의 객체와 중첩 컬렉션의 동등성은 지원하지 않는다.

## STD-003-D · 전체 채우기와 뒤집기

가변 Array<T>와 List<T>, 쓰기 가능한 Span<T>에서 fill(value)와 reverse()를 호출할 수 있다. 두 연산은 즉시 실행되며 반환값은 void다. 원소 수와 논리 용량을 바꾸지 않는다. 읽기 전용 뷰나 사용 중인 하위 대여와 충돌하는 변경은 허용하지 않는다.

- fill은 빈 배열에서도 인수를 한 번 평가한다. 각 칸의 이전 값을 해제하고 새 값을 복제한다. string과 같이 참조 수로 공유되는 값은 각 칸이 독립적으로 보유한다. 사용자 소멸자가 있는 값 등 명시적으로 이동해야 하는 원소는 자동으로 복제하지 않는다.
- reverse는 양쪽 끝부터 원소를 교환한다. 소멸자를 호출하거나 원소를 복제하지 않고 소유권도 함께 옮긴다. 길이가 0이나 1이면 쓰지 않는다.
- 두 연산은 원소 수에 비례하는 시간이 든다. 단독 소유 배열과 Span은 추가 공간 O(1)이다. 공유 배열은 쓰기가 필요할 때 한 번 분리하며 이 경우 O(n)의 저장 공간을 확보한다. 요소별 소유권 처리 비용은 별도다.

## 목표 범위

11. Phase 7 — Collections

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
