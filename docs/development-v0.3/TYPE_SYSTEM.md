# TYPE SYSTEM

crates/nova-typecheck/src/generics.rs와 interfaces.rs의 추론과 제약을 재사용한다. 상충하는 구체 인수는 암묵적 축소 없이 거부한다.

## 목표 범위

6. Phase 2 — 타입 시스템과 제네릭 안정화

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

## V3-TYPE-005-A · 구현 증거와 제약 순환

[인터페이스 검사](../../crates/nova-typecheck/src/interfaces.rs)는 선언된 구현이 확인되면 자기 참조와 상호 참조도 허용한다. 구현이 없는 호출에서는 실패한 제약의 타입 인수부터 참조하는 매개변수를 따라 너비 우선으로 탐색한다. 튜플, 함수, 내장·명목 타입 내부의 매개변수도 포함한다. 실패와 무관한 다른 조건의 순환은 표시하지 않는다.

- A가 I<B>, B가 I<A>를 요구할 때 양쪽 구현이 있으면 통과한다. B의 구현만 없으면 N2101에 B → A → B 경로와 원래 제약 위치를 남긴다.
- 기본 타입 인수는 치환 후 표시한다. I<bool>이 필요하고 실제 구현이 I<int>라면 표준 이름 I<int32>를 보여 준다. 기존 구현 예시는 최대 세 개다. 중첩 제약도 치환 후 표시한다. I + J<Array<Box<B>>> 중 I만 충족하고 B가 int32이면 J<Array<Box<int32>>>가 필요하다는 메시지와 기존 J<Array<Box<bool>>> 구현을 함께 표시한다. 필요한 인수 목록과 각 구현 예시에 별도로 64개 노드 한도를 적용한다. 조건부 구현은 기존 활성화 규칙을 유지하며 호출이 요구한 인터페이스를 기준으로 보고한다.
- [CLI 시험](../../crates/nova-cli/tests/cli.rs)의 interfaces_prove_explicit_implementations_and_constrained_calls는 중첩 Option, 자기 참조, 상호 참조, 무관한 순환과 복수 구현을 확인한다. [제네릭 컬렉션 예제](../../examples/v03/18_generic_collection.nova)는 빈 배열과 길이 3의 배열을 같은 함수로 처리한다.

## V3-TYPE-005-B · 중첩 배열과 제네릭 호출

이전 컴파일러는 같은 Array<T>를 요구하는 두 인수에서 [[1]], [[]]를 허용했지만 순서를 바꾸면 첫 빈 배열에 N2103을 보고했다. [호출 검사](../../crates/nova-typecheck/src/generics.rs)는 이제 타입이 정해진 식, 기본 타입을 선택할 수 있는 숫자 리터럴, 문맥이 필요한 식 순으로 타입을 결정한다. 원소가 빈 배열, Array::new() 또는 none뿐인 배열도 문맥이 필요하다. 매개변수 슬롯은 이름 인수를 먼저 연결한 결과를 사용한다.

[배열 검사](../../crates/nova-typecheck/src/lib.rs)는 명시적 원소 타입이 없을 때 스스로 타입을 제공할 수 있는 형제 원소를 먼저 검사한다. 대기 중인 원소에 그 타입과 근거 위치를 전달한다. 분석 순서만 바뀌며 소스와 MIR의 원소 순서를 바꾸지 않는다. 노드별 우선순위는 정수·실수 리터럴과 함께 자식부터 한 번 계산한다. 시간은 노드와 자식 간선 수에 비례하며 노드당 u8 하나를 추가로 저장한다.

| 입력 | 판정 |
|---|---|
| [[], [2], Array::new()] | Array<Array<int32>> |
| [none, Option::Some(1)] | Array<Option<int32>> |
| [[], []]에 외부 타입 정보 없음 | N2103 |
| Array<int8> 인수와 [127] 또는 [128] | 127 허용, 128은 N2102 |
| 반환 문맥 Array<Array<int32>>와 인수 Array<Array<bool>> | N2101에 두 타입과 수정 단서 표시 |
| 빌린 배열을 그대로 소유 반환 | N4202 유지 |

충돌한 타입 변수의 표시에는 기존 특수화 표현을 최대 64개 노드까지 사용한다. 한도를 넘으면 생략 표시를 사용한다. 이 제한은 오류 메시지에만 적용된다. 구조체·열거형·튜플의 N2101 불일치 진단에도 이 표시 방식을 사용한다. 이름 타입의 특수화 인수는 공유될 수 있으므로 표시 단계에서도 별도로 64개 노드 한도를 적용한다. Box<Box<int32>>와 Box<Box<bool>> 충돌, 여섯 단계의 Pair<T,T> 반복 확장 생략을 CLI에서 검증했다.

[CLI 시험](../../crates/nova-cli/tests/cli.rs)의 nested_array_inference_uses_typed_peers_without_guessing_or_narrowing과 imported_generic_signature_contextualizes_empty_rows_after_named_binding에서 판정과 공개 모듈 별칭을 확인한다. [타입 검사 시험](../../crates/nova-typecheck/tests/frontend.rs)은 Bytes 별칭에서 추론된 원소가 실제 uint8인지 확인한다. [예제 18](../../examples/v03/18_generic_collection.nova)은 중첩 배열 인덱스와 두 인수의 길이 합계를 출력한다.

## Phase 5.5 · UTF-8 문자열 편집

let, 읽기 매개변수와 리터럴의 수정은 N3004, take 이후 사용은 N4101이다. var 또는 change로 수정한다. clone은 string, capacity는 uint64, 수정 메서드는 bool을 반환한다. [메서드 표](STRING_AND_UNICODE.md)

## V3-TYPE-005 검증 결과

타입 인수가 결정되지 않은 경우 N2101은 매개변수 이름, 호출 위치와 선언 위치, 주석으로 수정하는 방법을 제공한다. 이미 결정된 인수는 치환하고 미결정 인수는 변수 이름으로 유지한다. 관련 where 조건은 최대 세 개까지 표시한다. 구현 목록에서 임의로 타입을 선택하지 않는다.

| 확인 항목 | CLI 회귀 시험과 판정 |
|---|---|
| 인수·반환 문맥, 중첩 배열, 빈 값, 숫자 범위 | nested_array_inference_uses_typed_peers_without_guessing_or_narrowing에서 int8의 127 허용, 128 거부, 문맥 없는 빈 배열 N2103 및 중첩 불일치 N2101 |
| 복수·순환 제약, 모호성 | interfaces_prove_explicit_implementations_and_constrained_calls에서 Reader가 Read<Array<bool>>과 Read<Array<int>>를 모두 구현한다. 결과 주석이 없으면 Reader implements Read<Array<T>>만 제시하며 무관한 Marker는 제외한다. 두 결과 주석을 각각 지정하면 성공한다. 상호 제약은 증명이 있는 경우 허용한다 |
| 공개 시그니처 및 별칭 | imported_generic_signature_contextualizes_empty_rows_after_named_binding과 generic_aliases_expand_in_declaration_scope_and_preserve_constraints에서 외부 호출의 문맥 및 선언 모듈의 타입 정체성을 확인한다 |
| 재귀 타입 | generic_structs_infer_nominal_arguments_and_check_unused_declarations에서 직접 재귀 필드는 N2101, 계속 커지는 특수화는 N8901로 차단한다 |

Windows CLI 221건과 frontend 215건, Linux 오프라인 workspace 1,034건이 통과했다. 위 사례는 각 테스트 집합에 포함된다.
