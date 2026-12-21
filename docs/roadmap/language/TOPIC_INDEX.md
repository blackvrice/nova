# 주제별 판정 인덱스

번호는 검토 요구 절이다. 아래 항목은 [상위 계약](LANGUAGE_FEATURE_MATRIX.md)의 세부 조건과 대안이므로 별도 기능으로 합산하지 않는다. IMPLEMENTED는 해당 표기의 기본 경로, PARTIAL은 일부 동작, UNKNOWN은 세부 범위 미확인이다. DRAFT는 설계 방향, BLOCKED는 검증·승인 대기, DEFERRED는 연기, REJECTED는 이 제안에서 제외하는 대안이다. 세부 조건의 초안 상태는 기존 구현 부재를 뜻하지 않는다. 표의 영문은 검색용 원래 용어다.

## 4.1 · NX-01, NX-02, NX-26

- DEFERRED · `Guard`, `let else`, `Match Expression`, `If Expression`, `Loop Expression`, `Named Loop`, `Labelled Break / Continue`
- DRAFT · `guard let`, `if let`, `while let`, `Pattern Condition`, `Error Defer`
- IMPLEMENTED · `Match Guard`, `Early Return`
- PARTIAL · `Defer`, `Scope 기반 자원 정리`

## 4.2 · NX-04, NX-22

- IMPLEMENTED · `기존 산술 연산자`, `증감 연산자`, `비교 연산자`, `삼항 연산자`, `Option 기본값 연산자`, `Option 기본값 대입`
- PARTIAL · `복합 대입`, `비트 연산자`, `Option 안전 접근`, `Range 연산자`
- DEFERRED · `Pipeline 연산자 |>`
- DRAFT · `역방향 인덱스 ^`, `사용자 정의 연산자 오버로딩`

## 4.3 · NX-03, NX-18

- IMPLEMENTED · `지역 타입 추론`, `초기화 전 접근 방지`
- PARTIAL · `문맥 기반 타입 추론`, `구조 분해 선언`, `다중 반환`, `사용하지 않는 값 생략 _`, `변수 Shadowing 규칙`, `상수 및 불변 객체`
- DEFERRED · `제네릭 인수 부분 생략`
- DRAFT · `구조 분해 대입`, `변수 교환`
- REJECTED · `다중 변수 선언`

## 4.4 · NX-05

- IMPLEMENTED · `문자열 보간`, `Raw String`, `Escape`, `Unicode`
- PARTIAL · `Multiline String`, `Formatter`, `UTF-8`
- DRAFT · `문자열 슬라이싱`, `StringView`
- REJECTED · `문자열 리터럴 결합`, `사용자 정의 리터럴 도입 여부`
- DEFERRED · `숫자 구분자`

## 5.1 · NX-06

- DRAFT · `FixedArray<T, N>`, `Dictionary<K, V>`, `Set<T>`, `Queue<T>`, `Stack<T>`, `Deque<T>`, `PriorityQueue<T>`
- PARTIAL · `Array<T>`, `List<T>`, `Span<T> 또는 기존 View 타입`, `읽기 전용 View`, `변경 가능한 View`

## 5.2 · NX-07

- DEFERRED · `FixedArray<T, Rows, Columns>`, `Array<T, Rank>`
- DRAFT · `Array2D<T>`, `Array3D<T>`, `Tensor<T, Rank>`, `Rank`, `Shape`, `Length`, `Stride`, `Row-major`, `Column-major`, `연속 메모리`, `비연속 View`, `인덱스 범위 검사`, `차원 불일치 진단`, `전체 크기 계산 Overflow`, `Zero-sized dimension`, `Memory Alignment`, `SIMD 최적화 가능성`
- PARTIAL · `중첩 Array<Array<T>>`

## 5.3 · NX-08

- DRAFT · `포함 및 제외 범위`, `빈 범위`, `잘못된 범위`, `역방향 인덱스`, `Step 및 Stride`, `Slice 반환 타입`, `Zero-copy View`, `명시적 복사`, `중첩 Slice`, `Overlapping Slice`, `비연속 메모리 접근 비용`
- PARTIAL · `읽기 전용 접근`, `변경 가능한 접근`, `원본 소유자의 수명`, `원본 재할당 시 View 무효화`

## 5.4 · NX-09

- PARTIAL · `Collection Literal`
- DRAFT · `Spread`, `Dictionary Literal`, `Set Literal`, `반복 초기화`, `타입 추론`, `용량 사전 계산`, `Copy 및 Move`, `임시 컬렉션 생성 최소화`
- DEFERRED · `Collection Comprehension`

## 6 · NX-10

- DRAFT · `읽기 전용 인덱서`, `읽기/쓰기 인덱서`, `단일 인덱스`, `다중 인덱스`, `문자열 인덱스`, `Enum 인덱스`, `Generic 인덱서`, `Range 인덱서`, `인덱서 오버로딩`, `Interface 인덱서`, `값 반환`, `읽기 전용 View 반환`, `Getter 호출 순서`, `Setter 호출 순서`, `Compound Assignment`, `증감 연산`, `Overload Resolution`, `접근 권한`, `소유권 이동`, `임시 객체 수명`, `Bounds Check`, `Inlining`, `오류 반환 정책`
- DEFERRED · `쓰기 전용 인덱서 필요성`, `변경 가능한 참조 반환`

## 7.1 · NX-11, NX-12

- PARTIAL · `Class`, `Struct`, `Enum`, `Interface`, `Destructor`
- DEFERRED · `Abstract Class`, `Static Member`, `Partial Type 도입 여부`
- BLOCKED · `Single Inheritance`, `Virtual`, `Override`
- DRAFT · `Multiple Interface`, `Sealed`, `Abstract`, `Primary Constructor`, `Constructor Delegation`, `Named Constructor`, `Field Initializer`, `Nested Type`

## 7.2 · NX-12

- DRAFT · `자동 Getter / Setter`, `읽기 전용 Property`, `Private Setter`, `Init-only Property`, `Required Field`, `Computed Property`, `접근자별 접근 권한`, `Interface Property`
- DEFERRED · `Lazy Initialization`
- BLOCKED · `Property Override`

## 7.3 · NX-13

- PARTIAL · `Struct Copy`
- DRAFT · `Immutable Update`, `Shallow Copy`, `Deep Copy`, `Clone`, `Move-only Field`, `Resource Ownership`, `Class 복사 제한`, `부분 필드 변경`, `생성자 및 불변 조건 유지`

## 7.4 · NX-14

- DRAFT · `필드별 타입 제약`, `수동 구현과 충돌`, `재귀 자료구조`, `순환 참조`, `민감 정보 출력 제한`, `Equality와 Hash 일관성`, `부동소수점 NaN`, `객체 동일성`, `값 동등성`, `사용자 정의 비교`

## 7.5 · NX-15

- DRAFT · `위임 대상 수명`, `복수 위임`, `메서드 충돌`, `직접 구현 우선순위`, `기본 인터페이스 구현`, `가상 호출`, `정적 호출`, `소유권 및 복사 비용`

## 8.1 · NX-17

- DRAFT · `명시적 생성`, `암시적 변환 제한`, `내부 값 접근`, `연산자 지원`, `Equality`, `Hash`, `ABI`, `Generic 호환성`, `Zero-cost Abstraction`

## 8.2 · NX-16

- DRAFT · `정수 상수 인수`, `상수 표현식`, `크기 계산`, `음수 크기 제한`, `Overflow`, `Monomorphization`, `타입 동일성`, `컴파일 시간 제한`, `바이너리 크기 증가`, `재귀 특수화 제한`
- DEFERRED · `Boolean 상수 인수`, `Enum 상수 인수`

## 8.3 · NX-18

- PARTIAL · `Generic Function`, `Generic Struct`, `Generic Constraint`, `Where Clause`, `타입 인수 추론`
- UNKNOWN · `Generic Class`, `Generic Interface`, `Generic Method`
- DRAFT · `Default Type Parameter`
- DEFERRED · `부분 타입 인수 생략`, `Variance`, `Associated Type`, `Specialization`

## 8.4 · NX-17

- DRAFT · `Length`, `Mass`, `Time`, `Temperature`, `Voltage`, `Current`, `Frequency`, `Angle`, `Data Size`

## 9 · NX-19

- PARTIAL · `Lambda`, `Closure`, `Function Type`, `Higher-order Function`, `Function Reference`, `Recursive Function`, `Read`, `Change`, `Take`, `Copy`, `Move`, `Escape`, `Lifetime`
- IMPLEMENTED · `Named Argument`, `Default Argument`
- DRAFT · `Extension Method`, `Iterator`
- UNKNOWN · `Local Function`, `Tail Call Optimization`, `Heap Allocation`
- DEFERRED · `Partial Application`, `Method Reference`, `Generic Lambda`, `Generator`, `Yield`
- BLOCKED · `Thread Transfer`

## 10.1 · NX-20

- PARTIAL · `Native Layout`, `C Layout`, `Endianness`, `ABI`, `Struct Layout`, `Enum Layout`
- DEFERRED · `Explicit Layout`, `Packed Layout`, `SIMD`, `GPU Buffer Layout`, `Union 필요성`
- DRAFT · `Alignment`, `Padding`, `Bit Field 필요성`

## 10.2 · NX-21

- PARTIAL · `Default Allocator`
- DRAFT · `Arena Allocator`, `Pool Allocator`, `Stack Allocator`, `Fixed Buffer Allocator`, `Custom Allocator`

## 10.3 · NX-22

- PARTIAL · `Signed Overflow`, `Unsigned Overflow`, `Divide by Zero`, `최소 음수 나누기 -1`, `Shift 범위`, `Narrowing Conversion`, `Float to Integer`, `Debug / Release 일관성`, `컴파일 타임 상수 계산`
- DEFERRED · `SIMD 연산`

## 10.4 · NX-20

- PARTIAL · `Unsafe 기능 필요성`, `FFI`
- DEFERRED · `Raw Pointer`, `Native Handle`
- DRAFT · `Pointer Arithmetic`, `Memory Alignment`, `Lifetime`, `Aliasing`, `외부 함수 계약`, `안전한 Wrapper`, `Resource Release`, `Callback 수명`

## 11 · NX-23

- PARTIAL · `Const Expression`
- DEFERRED · `Const Function`, `Compile-time Type Information`, `Reflection`, `Macro`, `Source Generator`
- DRAFT · `Compile-time Assertion`, `Compile-time Branch`, `Conditional Compilation`, `Target OS`, `Target Architecture`, `Feature Flag`, `Attribute`, `컴파일 타임 실행 예산`, `최대 재귀 깊이`, `최대 메모리 사용량`, `무한 루프 방지`, `파일 시스템 접근 제한`, `네트워크 접근 제한`, `빌드 재현성`, `증분 빌드`, `Cache`, `Cross Compilation`

## 12 · NX-24

- DRAFT · `컴파일러가 증명하는 보장`, `사용자가 명시하는 외부 계약`, `컴파일러 최적화 힌트`, `진단 및 개발 도구용 메타데이터`, `함수 호출 그래프 분석`, `효과 추론`, `효과 전파`, `재귀 함수`, `Generic 특수화`, `Virtual Dispatch`, `Function Pointer`, `Closure`, `FFI`, `외부 패키지`, `암시적인 메모리 할당`, `Destructor`, `Error Path`, `Bounds Check`, `Arithmetic Overflow`, `Panic 가능성`, `동일 실행 환경`, `동일 플랫폼`, `서로 다른 CPU`, `서로 다른 운영체제`, `네트워크 동기화 시뮬레이션`

## 13 · NX-25

- DEFERRED · `Requires`, `Ensures`, `Invariant`, `결과값 참조`, `변경 전 값 참조`, `부작용 제한`, `컴파일 타임 검증`, `런타임 검증`, `검증 실패 처리`, `Debug / Release 일관성`, `상속과 계약`, `Interface 계약`

## 14 · NX-26

- PARTIAL · `Option<T>`, `Result<T, E>`, `try`, `결정적 자원 해제`, `Ownership`, `Option Chaining`, `Error Propagation`, `Defer`, `Resource Cleanup`
- IMPLEMENTED · `Panic Abort`, `Result Pattern Matching`
- DRAFT · `Option Mapping`, `Error Mapping`, `Error Context`, `Error Conversion`, `Error Defer`, `Scope Guard`, `Must-use Result`
- BLOCKED · `Cancellation Cleanup`

## 15 · NX-27

- PARTIAL · `Thread`, `Worker`, `Atomic`, `Mutex`
- DRAFT · `Read Write Lock`, `Semaphore`, `Channel`, `Bounded Channel`, `Thread Pool`, `Future`, `Promise`, `Spawn`, `Select`, `Task Group`, `Structured Concurrency`, `Parallel For`, `Parallel Iterator`, `Cancellation`, `Timeout`, `Isolated State`, `Data Race 방지`, `메모리 모델`, `Atomic Ordering`, `Happens-before`, `Ownership Transfer`, `Borrow Lifetime`, `Thread-safe Type`, `Shared Mutable State`, `Deadlock 위험`, `Backpressure`, `작업 종료 시점`, `부모 작업과 자식 작업의 수명`, `취소 시 자원 정리`, `Panic 전파 정책`, `Await 경계를 넘는 참조`, `결정적 병렬 실행 가능성`
- BLOCKED · `Async / Await`
- DEFERRED · `Actor Model 도입 여부`

## 16 · NX-28

- PARTIAL · `Unit Test`, `Integration Test`, `Benchmark`, `Compile-fail Test`
- UNKNOWN · `Documentation Test`, `Property-based Test`, `Fuzz Test`
- DEFERRED · `Test Attribute`
- REJECTED · `내장 Test Block`
- DRAFT · `Conditional Test Build`
