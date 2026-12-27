# COLLECTIONS

기존 List와 Array의 별칭을 유지한다. 단독 소유 버퍼의 용량 변경은 기존 할당을 realloc으로 조정한다. 주소가 바뀔 수 있으며 원소별 참조 유지와 해제는 수행하지 않는다. 용량을 0으로 줄이면 빈 버퍼를 반환한다. 공유 버퍼는 쓰기 전에 분리하고 초기화된 원소만 복사한다. 재할당 가능 연산은 활성 Span과 충돌한다.

## Phase 7 · 기존 판본과의 호환성

nova-typecheck/src/arrays.rs의 builtin_array는 Array와 List를 같은 내장 배열로 해석한다. 사용자 정의 List의 이름 해석은 그대로 둔다. 두 표기는 nova-codegen-llvm/src/emit.rs에서 Type::Array의 %Array 표현을 공유한다. examples/arrays.nova와 기존 CLI 시험은 동적 변경을 전제로 한다. nova-mir/src/validate.rs는 push, reserve, pop에서 살아 있는 뷰와 소유자 변경의 충돌을 추적한다.

| 대안 | 호환성과 ABI | 구현 비용과 사용성 |
| --- | --- | --- |
| A. 판본마다 Array 의미 분리 | 이전 소스는 유지해도 판본 사이의 전달 규칙과 동적 변경 가능 여부를 구분해야 한다 | 호출 경계의 검사와 마이그레이션이 필요하다 |
| B. 기존 Array와 List 구현 공유 | 현재 저장 표현과 소유권 규칙을 유지한다 | 두 이름에 동일한 메서드를 제공하고 기존 코드를 재사용한다 |
| C. 고정 길이 소유 타입 추가 | 기존 배열과 분리할 수 있지만 새 타입의 레이아웃과 전달 규약을 정해야 한다 | 고정 길이를 명시할 수 있다. 크기 계산, 초기화, 복제, 소멸 검증이 필요하다 |

0.3 동적 컬렉션에는 B를 적용한다. 판본 전환만으로 Array의 길이 변경을 막지 않는다. 고정 길이는 별도 타입 FixedArray에서 다루며 저장 위치는 타입 계약에 포함하지 않는다. 새 조회 연산은 뷰를 무효화하지 않아야 하고, 재할당하거나 요소를 제거하는 연산에는 기존 대여 검사를 적용한다.

## 기본 API 범위와 검증

[요구사항 11.1~11.3](REQUIREMENTS.md)의 46개 연산을 아래와 같이 제공한다. [네이티브 시험](../../crates/nova-cli/tests/native_profiles.rs)의 collection_ 및 fixed_array_ 그룹에서 실행 결과와 소유권을, [CLI 시험](../../crates/nova-cli/tests/cli.rs)에서 잘못된 호출과 대여 충돌을 확인한다.

| 범위 | API | 대상과 제약 |
|---|---|---|
| 공통 17개 | length, isEmpty, get, set, first, last, contains, indexOf, lastIndexOf, fill, slice, reverse, sort, binarySearch, copyTo, clone, iter | Array, List, 스칼라 FixedArray. 변경에는 가변 바인딩이 필요하다. 비교와 복제에는 각 원소 계약을 적용한다 |
| 동적 16개 | capacity, push, extend, insert, insertRange, remove, removeAt, removeRange, pop, clear, reserve, resize, shrinkToFit, retain, swap, swapRemove | Array와 List. add와 addRange에 해당하는 기존 이름은 push와 extend다 |
| 함수형 13개 | map, filter, reduce, fold, find, findLast, any, all, count, take, skip, enumerate, zip | Array, List, 읽기 및 쓰기 뷰. FixedArray에서는 iter()가 반환한 뷰를 사용할 수 있다 |

11.4의 P2 컬렉션은 이 표의 대상에서 제외한다. 이동 전용 원소를 일반 반복 변수에 암묵적으로 복제하지 않는다. 원소를 빌려 읽으려면 readAt이나 get을 사용한다.

### 용량과 마지막 원소의 소유권

capacity()는 원소 단위의 용량을 반환한다. reserve(n)은 현재 길이에 n을 더한 만큼의 공간을 확보하며 길이와 원소는 바꾸지 않는다. push(value)는 끝에 한 원소를 추가한다. 용량이 부족하면 0에서 1로, 이후에는 일반적으로 두 배로 확장한다. 단독 소유일 때 push의 분할 상환 시간은 O(1)이다.

pop()은 마지막 원소를 Option<T>로 이전한다. 빈 배열이면 none을 반환한다. 용량은 유지하며 공유 버퍼 분리가 필요하면 O(n), 단독 소유이면 O(1)이다. collection_pop_transfers_last_slot_and_preserves_shared_values 시험은 이전한 원소의 생존과 나머지 원소의 해제 순서를 확인한다.

### 콜백의 캡처 제한

any, all, count, find, findLast, filter, map, retain, fold, reduce는 환경 포인터 없이 호출할 수 있는 함수가 필요하다. 이름 있는 함수 또는 캡처 없는 람다를 사용한다. 지역 값을 캡처한 람다를 넘기면 N1102가 선언 위치를 가리킨다. 외부 값이 필요한 경우 for x in values.iter() 반복문에서 직접 참조할 수 있다. 이 제한은 별도의 방문자 규칙이 있는 forEach에 일괄 적용하지 않는다.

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

## STD-003-E · 오름차순 정렬과 이진 검색

가변 Array<T>, List<T>, Span<T>의 sort()는 오름차순으로 제자리 정렬하고 void를 반환한다. 동등한 값끼리 기존 순서를 보장하지 않는다. 길이가 0 또는 1이면 버퍼를 건드리지 않는다. 공유 배열은 변경 전에 한 번 분리한다. 뷰와의 대여 충돌은 reverse와 동일하게 검사한다.

binarySearch(value)는 같은 비교 규칙으로 이미 오름차순 정렬된 컬렉션에서 첫 번째 일치 위치를 Option<uint64>로 반환한다. ReadOnlySpan<T>에도 사용할 수 있다. 빈 입력이나 불일치는 none이다. 정렬 여부를 미리 검사하지 않으므로 정렬되지 않은 입력의 결과는 보장하지 않는다. 이 경우 indexOf를 사용한다.

- 정수는 부호와 폭에 따른 수치 순서, bool은 false가 먼저, char는 스칼라 값 순서, string은 정규화 없이 UTF-8 바이트 사전 순서를 사용한다.
- 실수의 두 부호의 0은 동등하다. NaN은 정렬에서 모든 수 뒤에 모이고, 기존 동등성 규칙에 따라 NaN 검색은 none이다.
- 사용자 객체와 중첩 컬렉션은 정렬 순서 계약이 없어 거부한다.
- 정렬은 최악 O(n log n)회 비교, 이진 검색은 O(log n)회 비교한다. 문자열 비교는 공통 접두부 길이에 비례한다. 검색은 읽기 전용이며 별도 힙 할당을 하지 않는다.

## STD-003-F · 구간 대여와 복사

Array<T>, List<T>, FixedArray<T, N>의 지역 변수 또는 매개변수에서 slice(start, end)는 ReadOnlySpan<T>를 반환한다. 시작을 포함하고 끝을 제외한다. 0 ≤ start ≤ end ≤ length 범위에서 빈 구간도 유효하다. 잘못된 범위는 기존 Span과 같은 범위 오류로 중단한다. 상수 시간에 저장소를 빌리며 원소를 복제하지 않는다. 가변 뷰가 필요하면 asSpan()을 먼저 호출한 후 slice를 사용한다.

Array, List, FixedArray, Span, ReadOnlySpan에서 copyTo는 원본의 모든 원소를 대상의 시작부터 복사하고 bool을 반환한다. 대상의 원소 타입은 원본과 같아야 한다.

- Array, List, FixedArray는 서로 다른 길이와 저장 방식을 사용할 수 있다. src.copyTo(change dst)로 쓰기 가능한 지역 변수에 복사한다. dst의 현재 길이가 짧으면 false를 반환하고 변경하지 않는다. 예약 용량은 길이에 포함되지 않는다.
- 쓰기 가능한 뷰는 src.copyTo(dst.asSpan().slice(1,3))처럼 전달한다. 원본이 비었거나 자기 자신에게 복사하면 true를 반환한다. 대상의 나머지 원소와 길이는 그대로 유지한다.
- Copy 원소는 겹침에 안전한 memmove로 복사한다. 소유 값은 대상 배열을 필요할 때 한 번 분리하고 각 원소를 보유한 후 이전 원소를 해제한다. 이동 전용 원소는 거부한다.
- 원본과 대상 양쪽의 대여 수명을 검사한다. 마지막 사용에서도 원본과 그 원본의 변경 가능한 뷰를 동시에 사용하거나 하위 뷰를 빌린 상태로 상위 뷰를 변경할 수 없다. splitAt으로 분리한 두 구간은 서로 복사할 수 있다.

원본 n개 복사는 O(n)이며, 공유된 대상 배열의 분리가 필요하면 대상 길이에 비례하는 시간과 공간이 추가된다. 개별 원소의 보유와 해제 비용은 별도다.

## STD-003-G · 교환, 비우기와 용량 축소

- swap(i, j)는 가변 Array, List, Span에서 두 원소를 교환하고 bool을 반환한다. 두 위치 인수는 정수이며 왼쪽부터 한 번씩 평가한다. 음수 또는 길이 이상인 인덱스가 하나라도 있으면 false를 반환하고 배열은 그대로 둔다. 유효한 동일 위치는 true를 반환하며 쓰기를 생략한다. 기존 변경 메서드의 대여 규칙에 따라 원본 길이를 인덱스에 사용하려면 호출 전에 변수로 읽는다.
- clear()는 가변 Array와 List의 길이를 0으로 바꾸고 용량은 유지한다. 소유 원소는 마지막 칸부터 해제한다. 복제본은 기존 내용을 유지한다. 빈 입력에서 반복 호출할 수 있다.
- shrinkToFit()은 가변 Array와 List의 용량을 길이까지 줄인다. 원소와 순서는 유지한다. 비어 있으면 예약한 저장 공간에 대한 참조를 반환한다. 두 용량이 이미 같으면 재할당하지 않는다. clear와 shrinkToFit은 void를 반환한다.

swap은 원소의 소유권도 함께 옮기며 소멸자를 실행하지 않는다. 단독 소유 또는 가변 뷰의 교환은 O(1), 공유 저장소 분리는 O(n)이다. clear는 Copy 원소에서 O(1), 소유 원소에서 O(n)이며 소멸자 자체의 비용은 별도다. 용량 축소는 이동이 필요한 경우 O(n)이고, 기존 할당 실패 규칙을 따른다.

## STD-003-H · 위치로 원소 꺼내기

가변 Array<T>와 List<T>의 removeAt(index)와 swapRemove(index)는 Option<T>를 반환한다. 인덱스는 정수이며 0부터 센다. 음수, 길이 이상의 인덱스 또는 빈 배열에서는 none을 반환하고 버퍼를 분리하지 않는다. 성공하면 제거한 원소를 Some에 옮기고 길이만 1 줄인다. 용량은 유지한다. 요소를 빌리는 Span에서는 길이를 바꿀 수 없다.

- removeAt은 빈자리를 채우기 위해 뒤쪽 구간을 왼쪽으로 한 칸 이동한다. 순서를 유지하며 이동 비용은 O(n − index − 1)이다.
- swapRemove는 마지막 요소로 빈자리를 채운다. 순서는 달라질 수 있으며 이동 비용은 O(1)이다.
- 두 연산 모두 공유 버퍼를 쓰기 전에 분리할 때 O(n)의 추가 비용이 든다. 마지막 위치도 유효하다. 원소의 소멸 책임은 반환된 Option으로 이동한다. 원본 배열을 비워도 이미 꺼낸 원소는 유지된다.

[1, 2, 3, 4]에 removeAt(1)을 호출하면 2가 반환되고 [1, 3, 4]가 남는다. 이어서 swapRemove(0)을 호출하면 1이 반환되고 [4, 3]이 남는다.

## STD-003-I · 삽입과 구간 삭제

가변 Array<T>와 List<T>의 insert(index, value)와 removeRange(start, end)는 성공하면 true, 범위가 잘못되면 배열을 그대로 유지하고 false를 반환한다. 두 메서드는 위치 인수를 왼쪽부터 한 번씩 평가한다. 사용 중인 뷰와 충돌하는 변경을 거부한다.

- insert는 0부터 현재 길이까지 허용하며 지정한 위치부터 뒤쪽 원소를 한 칸씩 오른쪽으로 옮긴다. 끝에 삽입할 때는 push처럼 필요하면 용량을 늘린다. 소유 원소는 take로 전달한다. 범위가 잘못된 경우에도 인수를 소비하며 전달받은 원소는 한 번 해제한다.
- removeRange는 slice와 같이 시작을 포함하고 끝을 제외한다. 0 ≤ start ≤ end ≤ length일 때 유효하다. 빈 구간은 저장소 분리 없이 성공한다. 삭제 대상의 소멸자를 뒤에서부터 호출하고 나머지 원소를 왼쪽으로 옮긴다. 용량은 유지한다.

단독 소유 버퍼의 삽입은 뒤쪽 원소 수에 비례하고 끝 삽입은 분할 상환 O(1)이다. 구간 삭제 비용은 이동한 원소 수와 삭제한 소유 값의 해제 비용에 따라 달라진다. 두 메서드 모두 공유 버퍼를 분리하거나 용량을 늘릴 때 추가로 O(n) 복사가 발생할 수 있다.

## STD-003-J · 구간 삽입

가변 Array<T>와 List<T>에서 extend(source)는 끝에, insertRange(index, source)는 지정한 위치에 원본 원소를 순서대로 복사한다. 성공하면 true를 반환한다. 인덱스가 0부터 현재 길이까지의 범위를 벗어나거나 결과 길이가 int64 최댓값을 넘으면 변경 없이 false를 반환한다. 유효한 위치에 빈 원본을 넣으면 버퍼를 분리하지 않고 성공한다.

원본은 같은 원소 타입의 배열 또는 Span, ReadOnlySpan이다. 원본을 빌리므로 호출 후에도 사용할 수 있다. 문자열과 중첩 배열은 참조를 유지한다. 이동 전용 원소, 자기 자신이나 자기 뷰를 원본으로 쓰는 호출은 거부한다. 자기 데이터를 삽입하려면 호출 전에 별도 변수에 clone() 결과를 저장한다.

호출당 한 번 쓰기 버퍼를 준비한다. 원본 길이를 m, 삽입 위치 뒤의 원소 수를 k라 하면 복사와 이동 비용은 O(m + k)다. 저장소 분리 또는 확장 시 기존 n개 원소 복사 비용이 추가될 수 있다.

## STD-003-K · 값으로 삭제

가변 Array<T>와 List<T>의 remove(value)는 indexOf와 같은 동등성 규칙으로 첫 일치 원소를 찾아 삭제한다. 내장 동등성을 지원하는 스칼라와 문자열에 제공하며 문자열 검색 인수는 호출 뒤에도 사용할 수 있다. 일치하면 true를 반환하고 나머지 원소 순서와 배열 용량을 유지한다. 빈 배열이거나 일치하는 값이 없으면 쓰기 버퍼를 준비하지 않고 false를 반환한다.

최대 n번 비교하고 일치 위치 뒤의 원소를 한 칸씩 당긴다. 공유 배열을 변경하면 저장소가 분리될 수 있다. Map의 remove(key)는 기존 반환 타입을 유지한다.

## STD-003-L · 배열 길이 변경

가변 Array<T>와 List<T>의 resize(length, value)는 길이를 맞추고 true를 반환한다. 음수이거나 int64 최댓값을 넘는 길이는 배열을 변경하지 않고 false를 반환한다. 길이가 같으면 저장소를 분리하지 않는다. 인수는 길이를 줄일 때도 왼쪽부터 한 번씩 평가한다.

- 길이를 늘리면 기존 원소를 보존하고 새 슬롯마다 value를 복제한다. 문자열과 중첩 배열은 참조를 유지하며 원본은 호출 후에도 사용할 수 있다. 이동 전용 원소와 take 또는 change로 전달한 값은 거부한다.
- 길이를 줄이면 뒤에서부터 제거한 원소를 해제한다. 용량은 유지한다. 길이가 0이 되어도 이후 추가에 버퍼를 재사용할 수 있다.
- 길이 차이만큼 초기화 또는 해제 작업이 발생한다. 저장소 확장 및 공유 버퍼 분리에는 기존 원소 수에 비례하는 복사가 추가될 수 있다.

## STD-003-M · 조건에 맞는 원소 유지

가변 Array<T> 및 List<T>의 retain(predicate)는 원소를 앞에서부터 순서대로 한 번씩 읽고 조건이 참인 원소만 원래 순서대로 남긴다. 결과 타입은 void다. 조건 함수는 원소 하나를 읽기 전용으로 받아 bool을 반환한다. 이름 있는 함수와 캡처가 없는 람다를 지원한다. 현재 캡처 람다는 N1102로 거부한다.

예를 들어 [1, 2, 3, 4]를 담은 가변 배열 a에 a.retain(lambda(n:int)=>n%2==1)을 호출하면 [1, 3]이 남는다. 빈 배열은 조건 함수를 호출하지 않는다. 사용 중인 뷰와 충돌하는 변경은 거부한다.

공유 버퍼는 순회 전에 분리할 수 있다. 단독 소유 배열은 별도 결과 배열을 할당하지 않고 기존 용량을 유지한다. 제외한 원소는 해당 조건 평가 직후 해제하고 남길 원소는 소유권을 옮긴다. 순회 비용은 O(n)에 조건 평가와 해제 비용을 더한 값이다.

## STD-003-N · 조건 검사와 개수 집계

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>에서 원소 하나를 읽고 bool을 반환하는 위치 인수를 받는다. 이름 있는 함수와 캡처 없는 람다를 사용할 수 있다. 원소를 앞에서부터 즉시 평가하고, 원본을 변경하거나 별도 결과 배열을 할당하지 않는다.

| 호출 | 평가 종료 조건 | 빈 입력 결과 |
| --- | --- | --- |
| any(predicate) | 처음 참을 만나면 true를 반환한다. 끝까지 참이 없으면 false다. | false |
| all(predicate) | 처음 거짓을 만나면 false를 반환한다. 끝까지 거짓이 없으면 true다. | true |
| count(predicate) | 모든 원소를 한 번씩 방문하고 참인 원소 수를 uint64로 반환한다. | 0 |

예를 들어 [1, 2, 3, 4]를 담은 배열 a에서 a.any(lambda(n:int)=>n%2==0)은 두 번째 원소에서 멈춘다. 같은 조건을 count에 넘기면 네 원소를 모두 검사해 2를 반환한다.

## STD-003-O · 조건으로 원소 빌리기

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>에서 find(predicate)는 앞에서부터, findLast(predicate)는 뒤에서부터 검사한다. 조건 함수는 원소 하나를 읽고 bool을 반환한다. 두 메서드는 조건을 처음 만족하는 원소에서 멈추며 즉시 평가한다. 빈 입력이나 일치하는 원소가 없으면 none을 반환한다.

반환 타입은 first 및 last와 같은 Option<ReadOnlySpan<T>>다. 원소를 복사하거나 결과 배열을 할당하지 않는다. 길이 1의 뷰를 사용하는 동안 원본을 변경할 수 없다. none 분기에서는 대여가 유지되지 않는다. 최대 n회 조건을 평가한다.

    var data: List<int> = [1, 2, 3, 4]
    match data.findLast(lambda(n:int)=>n%2==0) {
        Option::Some(slot) => { println(slot[0]) }
        none => { data.push(2) }
    }

## STD-003-P · 앞부분 선택과 건너뛰기

take(n)은 앞에서 최대 n개를 선택하고 skip(n)은 앞에서 최대 n개를 건너뛴 나머지를 반환한다. 정수 인수는 한 번 평가한다. 음수는 0으로, 길이를 넘는 값은 현재 길이로 제한한다. uint64 최댓값도 길이로 제한한다. 빈 입력은 두 경우 모두 빈 뷰를 반환한다.

두 메서드는 즉시 O(1)에 뷰를 만들고 원소를 복사하거나 별도 저장소를 할당하지 않는다. Array<T>, List<T>, ReadOnlySpan<T>에서는 읽기 전용 뷰가 나오고 Span<T>에서는 가변 뷰가 나온다. slice와 마찬가지로 하위 뷰의 대여가 끝나기 전에는 충돌하는 원본 접근을 거부한다.

    var a: List<int> = [1, 2, 3, 4]
    let middle = a.skip(1).take(2)
    println(middle[0])
    let writable = a.asSpan().skip(1).take(2)
    writable.set(1, 9)
    println(a[2])

점 뒤의 take는 메서드 이름이다. 소유권 이전을 나타내는 take 표현식의 의미는 유지되며 지역 변수 이름으로는 사용할 수 없다.

## STD-003-Q · 조건을 만족하는 원소 복제

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>에서 filter(predicate)는 원소를 앞에서부터 한 번씩 즉시 검사한다. 조건 함수는 읽기 전용 원소 하나를 받아 bool을 반환한다. 호출이 끝나면 조건을 만족하는 원소만 원래 순서대로 담은 독립적인 Array<T>를 반환한다. 이름 있는 함수와 캡처 없는 람다를 지원한다.

    var a: List<int> = [1, 2, 3, 4]
    let even = a.filter(lambda(n:int)=>n%2==0)
    a.clear()
    println(even[1])

문자열 및 중첩 배열은 결과에 포함된 원소의 참조를 유지한다. 이동 전용 원소는 거부한다. 원본이 비었거나 일치하는 원소가 없으면 결과 저장소를 할당하지 않는다. 일치하는 첫 원소를 만날 때 입력 길이만큼 한 번에 확보하므로 최악의 경우 추가 공간은 O(n)이다. 검사 횟수는 n회이며 결과에 포함되는 원소만 복제한다.

## STD-003-R · 왼쪽부터 누산하기

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>에서 fold와 reduce는 원소 순서대로 즉시 평가한다. 이름 있는 함수와 캡처 없는 람다를 사용할 수 있다.

- fold(initial, combine)은 초기값에서 누산 타입 A를 추론한다. combine은 A와 T를 읽고 새 A를 반환한다. 원소마다 한 번 호출하고 빈 입력이면 초기값을 반환한다.
- reduce(combine)은 첫 원소에서 시작한다. combine은 두 T를 읽고 새 T를 반환한다. 원소가 n개면 최대 n−1번 호출한다. 빈 입력은 none, 그 외에는 최종 값이 담긴 Option<T>를 반환한다.

    let numbers = [1, 2, 3]
    println(numbers.fold(4, lambda(a:int,n:int)=>a*10+n))
    println(numbers.reduce(lambda(a:int,n:int)=>a*10+n) ?? 0)

출력은 각각 4123과 123이다. 초기값 표현식에서 원본을 읽을 수 있지만 변경하거나 이동할 수 없다. 초기값과 첫 원소의 소유권은 원본에 유지하며 누산에 필요한 참조만 추가한다. 다음 값이 준비되면 이전 값을 해제한다. 이동 전용 값이나 뷰는 누산값으로 쓸 수 없다. 순회 자체는 길이에 관계없이 고정된 수의 임시 슬롯을 쓰며 결합 함수와 반환값의 할당 비용은 별도다.

## STD-003-S · 원소 타입 변환

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>의 map(transform)은 원소를 앞에서부터 한 번씩 읽고 변환 결과를 같은 순서의 Array<U>에 담아 반환한다. 이름 있는 함수와 캡처 없는 람다를 지원한다. 변환 함수의 입력은 읽기 전용 T 하나이며 반환 타입 U는 배열에 저장할 수 있는 값이어야 한다. void와 뷰는 거부한다.

    let values = [1, 2, 3]
    let flags: Array<bool> = values.map(lambda(n:int)=>n>1)
    println(flags[0])
    println(flags[2])

즉시 평가하며 빈 입력에서는 변환 함수를 호출하거나 결과 버퍼를 할당하지 않는다. 그 외에는 원소 수만큼 한 번 확보한다. 각 반환값의 소유권은 결과 슬롯으로 이전한다. 사용자 소멸자가 있는 객체도 원본과 별도로 해제된다. 입력 길이 n에 대해 변환 함수 호출은 n회, 결과 저장 공간은 O(n)이다.

## STD-003-T · 인덱스와 원소 묶기

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>에서 enumerate()는 0부터 시작하는 uint64 인덱스와 원소를 묶는다. 부분 뷰의 첫 인덱스도 0이다. zip(other)는 두 입력의 같은 위치에 있는 원소를 묶고 짧은 쪽 길이에서 멈춘다. 양쪽 원소의 타입은 서로 달라도 된다.

    let values = [10, 20, 30]
    let names = ["a", "b"]
    let indexed = values.skip(1).enumerate()
    let pairs = values.zip(names)
    println(indexed[0].0)
    println(pairs[1].1)

두 메서드는 즉시 평가하며 독립된 튜플 배열을 반환한다. 결과가 비면 버퍼를 할당하지 않는다. 그 외에는 결과 길이만큼 한 번에 확보한다. 문자열과 중첩 배열은 참조를 유지하며 이동 전용 원소는 거부한다. 양쪽 대여는 순회가 끝날 때까지 유효해야 한다. 결과 길이 k에 대해 시간과 추가 공간은 O(k)다.

## STD-003-U · 읽기 전용 순회

Array<T>, List<T>, Span<T>, ReadOnlySpan<T>의 iter()는 원본을 한 번 평가하고 읽기 전용 뷰를 만든다. 뷰 생성은 O(1)이며 별도 배열을 할당하지 않는다. for 문의 입력에는 iter() 호출을 직접 쓴다. 저장한 뷰도 다시 iter()를 호출해 순회할 수 있다.

    var values: List<int> = [1, 2, 3, 4]
    for value in values.iter() {
        if value == 2 { continue }
        if value == 4 { break }
        println(value)
    }
    values.clear()

위 코드는 1과 3을 출력한다. 순회는 앞에서부터 진행하고 빈 입력에서는 본문을 실행하지 않는다. 반복 변수는 변경할 수 없다. 원소는 값으로 읽고 문자열과 중첩 배열은 참조를 유지한다. 이동 전용 원소를 순회 변수로 복제하는 것은 허용하지 않는다. 뷰가 이후에도 사용되는 동안 원본을 변경할 수 없다. 기존 정수 범위와 마찬가지로 break와 continue는 가장 안쪽 반복문에 적용된다. 범용 Iterator 및 지연 평가는 0.4 후속 범위다.

## Map

Map<K, V>는 키마다 하나의 값을 저장한다. K에는 정수, bool, char, string 또는 Hash와 Equality를 구현한 구조체를 쓴다. V는 저장할 수 있는 타입이어야 한다. 문자열 키는 Unicode 정규화 없이 UTF-8 바이트로 비교한다. 구조체의 hash와 equals는 읽기 전용 pure 메서드다. 같은 키는 같은 해시를 반환해야 한다. 해시 충돌만으로 두 키를 같다고 판단하지 않는다.

|호출|결과|소유권과 비용|
|---|---|---|
|Map::new()|타입 문맥에 맞는 빈 Map|새 저장소를 만든다.|
|length(), isEmpty()|uint64, bool|항목을 빌리거나 복사하지 않고 O(1)에 조회한다.|
|insert(key, value)|Option<V>|새 키에는 none, 교체 시에는 이전 값을 돌려준다. 해제가 필요한 키와 값은 각각 take로 넘긴다. 항목 저장 및 인덱스 확장 시 할당할 수 있다.|
|remove(key)|Option<V>|키를 빌려 검색한다. 없으면 none이다. 있으면 저장된 키를 해제하고 값의 소유권을 호출자에게 넘긴다. 검색에 쓴 키는 계속 사용할 수 있다.|
|forEach(visitor)|각 항목에 방문 함수 호출|키와 값을 읽는다. 순회 중 원본을 변경할 수 없다.|

insert와 remove는 변경 가능한 이름에 위치 인수로 호출한다. 키의 해시 계산과 비교 비용 외에 같은 해시로 몰린 항목 수만큼 비교할 수 있다. [삽입과 삭제 예제](../../examples/map.nova)는 교체된 값과 삭제한 값의 소멸 시점을 보여 준다. [충돌 예제](../../examples/map_keys.nova)에서는 모든 키가 0을 해시로 반환한다. id가 같은 키를 교체하면 기존 키 10이 해제되고 값 11을 돌려받는다. id가 다른 항목은 남아 있어 별도로 삭제할 수 있다. [순회 예제](../../examples/v02/map_visits.nova)는 외부 값을 읽는 방문 함수를 보여 준다.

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

## FixedArray<T, N> · 인라인 값과 길이 검사

0.2 확장 모드에서 고정 배열의 타입은 원소 타입과 길이를 모두 포함한다. 길이는 0부터 1024까지의 10진 정수 리터럴로 적는다. 현재 지원하는 원소는 고정 폭 정수, 실수, bool, char다. 정수 별칭은 기존 타입 규칙을 따른다.

~~~nova
// nova: 0.2
func pick<T>(values: FixedArray<T, 3>, i: int) -> T {
    return values[i]
}
func main() {
    var a: FixedArray<int, 3> = [4, 5, 6]
    let b = a.clone()
    a[1] = 9
    println(pick(a, 1))
    println(pick(b, 1))
}
~~~

출력은 9와 5다. 배열 리터럴은 목적 타입을 따르므로 길이가 다르면 N2101이다. 문맥이 없는 배열 리터럴은 기존 Array로 추론한다. FixedArray의 길이는 형식 매개변수와 반환 타입에도 포함된다. 서로 다른 원소 타입은 길이가 0이어도 구별한다. 숫자 필드 선택 대신 대괄호를 사용한다.

| 연산 | 계약 |
|---|---|
| length(), isEmpty() | 각각 uint64와 bool 상수로 낮춘다. O(1) |
| a[i], a[i] = x | 정수 인덱스를 검사한다. 음수와 길이 이상은 런타임 오류다. 수정에는 가변 바인딩이 필요하다. O(1) 주소 계산 |
| clone(), 값 대입 | 원소를 포함한 값을 복사한다. O(N) |
| first(), last(), get(i) | 일치하는 위치의 원소 한 개를 Option<ReadOnlySpan<T>>로 빌린다. 빈 배열이나 유효하지 않은 인덱스에는 none을 반환한다 |
| getChange(i) | 가변 원소 한 개를 Option<Span<T>>로 빌린다. 유효하지 않은 인덱스에는 none을 반환한다 |
| readAt(i), changeAt(i) | 읽기 전용 또는 가변 원소 뷰를 빌린다. 범위를 벗어나면 실행을 중단한다 |
| asReadOnlySpan(), iter(), asSpan() | 앞의 두 메서드는 전체 읽기 전용 뷰, 마지막 메서드는 전체 가변 뷰를 반환한다 |
| slice(start,end), take(n), skip(n) | 읽기 전용 부분 뷰를 반환한다. slice는 끝을 제외하고 범위를 검사한다. take와 skip은 개수를 0과 길이 사이로 제한한다 |
| contains(x) | 일치하는 원소가 있으면 true. O(N) |
| indexOf(x), lastIndexOf(x) | 첫 번째 또는 마지막 일치 위치를 Option<uint64>로 반환한다. O(N) |
| binarySearch(x) | 오름차순 입력에서 첫 일치 위치를 Option<uint64>로 반환한다. 정렬 여부를 검사하지 않는다. O(log N) |
| set(i,x) | 범위 안이면 값을 교체하고 true, 음수 또는 길이 이상이면 원본을 유지하고 false. O(1) |
| swap(i,j) | 두 인덱스 모두 유효하면 교환하고 true. 같은 위치도 유효하다. 하나라도 범위 밖이면 변경 없이 false. O(1) |
| fill(x), reverse() | 각각 전체를 같은 값으로 채우거나 순서를 뒤집는다. O(N) |
| sort() | Array와 같은 비교 규칙으로 오름차순 정렬한다 |
| copyTo(change dst), copyTo(span) | 대상의 시작부터 N개를 복사한다. 대상이 짧으면 변경 없이 false. 쓰기 가능한 Span이나 가변 Array, List, FixedArray를 받는다 |
| push 등 길이 변경 | N2101. 크기가 변하는 데이터에는 Array 또는 List를 사용한다 |

set, swap, fill, reverse, sort에는 var 또는 change가 필요하다. 빈 배열에서도 fill, reverse, sort를 호출할 수 있다. 이 메서드들은 인라인 원소를 직접 변경한다.

검색은 Array와 같은 비교 규칙을 사용한다. 빈 배열이나 불일치 시 contains는 false, 위치 검색은 none을 반환한다.

기존 인라인 집합체 레이아웃과 호출 규약을 재사용한다. 동적 배열 버퍼를 만들지 않으며 물리적인 스택 배치는 보장하지 않는다. 길이는 기존 집합체의 원소 수 한도를 적용하며 초과 시 N8901이다. 길이 매개변수의 추론과 자원 소유 원소는 후속 작업이다.

### 뷰와 함수형 연산

뷰는 지역 변수 또는 매개변수의 인라인 원소 주소와 길이를 사용한다. 생성은 O(1)이며 별도 버퍼를 할당하지 않는다. 읽기 전용 뷰가 마지막으로 사용될 때까지 원본 변경이 금지된다. 가변 뷰는 var 또는 change에서만 빌릴 수 있으며 대여 중 원본 읽기도 금지된다(N4201). 지역 배열의 뷰를 함수 밖으로 반환할 수 없다(N4202).

함수형 연산은 iter()가 반환한 ReadOnlySpan에서 호출한다. 예제에서는 가변 부분 뷰로 두 원소를 뒤집고, 전체를 빌려 짝수만 새 배열에 저장한다. fold에서 마지막으로 읽은 뒤 원본을 비워도 결과 배열은 유지된다.

~~~nova
// nova: 0.2
func main() {
    var values: FixedArray<int, 4> = [3, 1, 4, 2]
    let middle = values.asSpan().slice(1, 3)
    middle.reverse()
    let items = values.iter()
    let even = items.filter(lambda(n:int)=>n%2==0)
    println(items.fold(0, lambda(sum:int,n:int)=>sum+n))
    values.fill(0)
    for n in even.iter() {
        println(n)
    }
}
~~~

출력은 순서대로 10, 4, 2다. filter와 fold는 즉시 평가하며 이 예제의 람다는 외부 변수를 캡처하지 않는다.
