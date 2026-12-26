# RESOURCE MANAGEMENT

기존 crates/nova-mir/src/lower.rs의 정리 경로를 확장한다. defer와 using의 첫 지원 범위는 아래와 같다. 강제 종료 시 정리 보장을 약속하지 않는다.

## 목표 범위

7. Phase 3 — 자원 관리와 오류 처리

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

## V3-ERR-002-A · 생성 도중 오류와 루프 이탈

[예제 10](../../examples/v03/10_error_propagation.nova)과 [기대 출력](../../examples/v03/10_error_propagation.stdout.txt)은 기존 [MIR 정리 경로](../../crates/nova-mir/src/lower.rs)의 관측 결과를 고정한다. Ticket의 식별자는 생성 순서를 보여 준다.

| 경로 | 관측 순서 |
|---|---|
| Pair의 두 번째 인수에서 try 실패 | 생성한 2, 바깥 1을 해제한 뒤 오류 42를 받는다. 3은 생성되지 않는다. |
| 생성 성공 후 return | 3, 2, 1을 해제한 뒤 합계 5를 받는다. |
| 첫 회차 continue | 20, 10을 해제한다. |
| 두 번째 회차에 11을 finish로 이동 | finish에서 11을 해제하고 호출자는 21만 해제한다. |
| 세 번째 회차 break | 22, 12를 해제하고 네 번째 회차를 시작하지 않는다. |

두 번째 인수 평가 실패와 명시적 init 내부에서의 부분 초기화 실패는 별개다. 이 시험은 전자만 다룬다. defer와 using의 등록·실행 순서는 예제 11에서 별도로 확인한다.

## V3-ERR-002-B · 명시적 초기화 실패

[기존 생성자 시험](../../tools/tests/fixtures/stage-c/initializers.nova)과 [기대 출력](../../tools/tests/fixtures/stage-c/initializers.stdout.txt)을 Windows와 Linux에서 debug, release로 실행했다. 첫 필드보다 둘째 필드를 먼저 대입하는 코드다.

- 명시적 오류 반환과 첫 try 실패에서는 둘째 필드만 해제한다.
- 마지막 try 실패에서는 둘째, 첫째 순으로 해제한다. 미완성 Package의 drop은 실행하지 않는다.
- 성공하면 Package.drop 이후 last, second, first 순으로 해제한다.

필드의 정리는 [0.1의 명시적 생성자 계약](../development-v0.1/ROADMAP.md)에 따라 선언의 역순이다. 지역 자원의 생성 역순과 구분한다. [기존 CLI 시험](../../crates/nova-cli/tests/cli.rs)의 explicit_initializers_check_field_initialization_and_self_escapes는 초기화 전 읽기, let 재대입과 self 탈출을 각각 N4101, N3004, N4202로 거부한다.

## V3-LANG-006-A · 어휘 범위 정리

[예제 11](../../examples/v03/11_defer_cleanup.nova)은 기존 // nova: 0.2 확장 모드에서 실행한다. 기본 판본에서는 이 구문을 활성화하지 않는다. defer는 뒤에 이름이 올 때만 문맥 키워드이므로 기존 defer() 호출과 변수 이름은 유효하다.

- using ticket = Ticket(1) { ... }은 블록 안에 불변 바인딩을 만든다. 초기화가 성공하면 정리할 자원으로 등록한다. 별도의 close 호출을 삽입하지 않는다. 정리가 필요 없는 타입은 N2101이다.
- defer first()와 defer finish(take ticket)은 반환값이 없는 일반 함수의 직접 호출을 예약한다. 인수는 등록할 때 소유권을 이동하며 이후 원래 바인딩을 읽거나 다시 이동하면 N4101이다. 호출이 소유권을 받아 정리하므로 기존 위치에서 중복 해제하지 않는다.
- 같은 블록의 자원과 호출을 등록 역순으로 처리한다. 내부 블록부터 정상 종료, return, try 실패, continue, break로 벗어나는 범위만 정리한다. 도달하지 않은 등록은 실행하지 않는다. panic, abort와 강제 종료 시에는 보장하지 않는다.
- change, 일반 값 인수, 메서드, 명명 인수 및 생략 인수는 지원하지 않는다. 읽기 빌림 범위는 아래에 설명한다.

[예제 12](../../examples/v03/12_using_file.nova)는 경로 인수로 받은 파일을 읽기 전용으로 연다. 첫 호출은 블록 종료로 정리하고 두 번째는 File::close(take file)로 소유권을 넘겨 결과를 반환한다. 세 번째는 시험에서 존재하지 않는 경로를 열기 때문에 defer 등록 전에 실패한다. native_profiles는 비어 있지 않은 임시 파일을 만들어 읽은 바이트 수와 leaving 출력 횟수, 오류 여부를 검사한다. 운영체제 핸들 수를 직접 측정하지 않는다.

## V3-LANG-006-B · 정리 시점까지 지역 자원 빌리기

예제 11의 defer inspect(ticket)과 defer inspectPair(sharedTicket, second)는 정리가 필요한 지역 구조체를 하나 이상 이름으로 빌린다. 같은 자원을 여러 읽기 인수로 전달할 수 있다. 읽기 인수는 등록할 때 복사하거나 소유권을 넘기지 않는다. MIR에서 같은 저장 위치를 정리 호출에 전달한다. 정리 호출을 등록한 블록을 나갈 때까지 다른 읽기와 중첩 읽기 등록은 허용한다. 안쪽 블록이 끝나면 그 블록에서 등록한 빌림만 해제한다. 빌린 원본을 정리 호출 전에 이동하거나 수정하면 N4201이다.

같은 호출에서 서로 다른 자원의 읽기와 명시적 take를 섞을 수 있다. take는 대응하는 매개변수도 take여야 한다. 읽기 매개변수에 take를 쓰는 예약 호출은 N2101이다. 동일 자원을 빌린 뒤 이동하면 N4201, 이동한 뒤 읽으면 N4101이다.

예제 11에서 moved를 다시 초기화해도 첫 예약은 32를 보존한다. 두 번째 예약은 33을 받는다. inspect 30, pair 30 31, reverse 33 31, drop 33, settle 30 32, drop 32, drop 31 순서로 정리한 뒤 바깥에서 sharedTicket을 finish로 이동한다. try 실패 경로에서도 settle 1 3 이후 3과 1을 순서대로 한 번씩 해제한다. 조기 반환 경로에서는 이 호출을 등록하지 않는다.

- 이동한 자원을 등록하면 N4101이다. 등록 뒤 소유권 이동, 재대입, 필드 쓰기, change 인수 전달에는 N4201과 등록 위치를 표시한다.
- 여러 빌린 인수, 매개변수나 필드의 직접 캡처, 읽기와 take의 혼합은 이번 지원 범위 밖이다.
- 예제 12에 두 번째 경로를 주면 추가 쓰기 전용 모드로 열고 읽기를 시도한다. 경로가 없으면 파일이 만들어질 수 있다. native_profiles는 임시 폴더의 scratch.txt를 사용한다. 열기 실패와 달리 읽기 실패는 등록 뒤에 발생하므로 leaving을 한 번 출력한 뒤 오류를 반환한다.

## V3-ERR-002-C · 값 추출과 기본값 평가

[예제 09](../../examples/v03/09_option_result.nova)는 Option<T>와 Result<T,E>의 첫 변형을 각각 Some과 Success로 처리한다. isSome·isNone, isOk·isErr와 isSuccess·isError는 기존 조회다. 새 두 메서드의 반환형은 T다.

|호출|평가 규칙|
|---|---|
|value.unwrapOr(expr)|수신자를 먼저 확정하고 expr을 성공 여부와 관계없이 한 번 평가한다. None 또는 Error이면 expr 값을 사용한다.|
|value.unwrapOrElse(fallback)|함수 값을 인수로 평가하되 None 또는 Error인 경우에만 한 번 호출한다. 두 타입 모두 인수 없이 T를 반환하는 함수 포인터를 받는다. E를 전달하지 않는다.|
|value ?? expr|기존 Option 지연 대체식이다. 성공한 경우 expr을 평가하지 않는다.|

Copy 페이로드는 원래 컨테이너를 읽는다. 예제의 clear가 수신자 변수를 none으로 바꾸더라도 결과는 기존 값 4다. 소유 페이로드는 (take a).unwrapOr(take b) 또는 (take a).unwrapOrElse(make)처럼 이전을 명시한다. 선택된 결과만 유지하고 사용하지 않은 임시와 Error의 소유 자원은 합류 지점에서 역순 정리한다. 예제의 Ticket(2)와 Ticket(3)은 각각 결과를 출력하기 전에 해제된다. 이동된 이름의 재사용은 N4101이다. 빌린 뷰처럼 Copy도 아니고 이전할 소유 값도 아닌 타입은 지원하지 않는다.

타입 검사는 [원시 메서드](../../crates/nova-typecheck/src/primitives.rs)에서 인수 하나와 타입을 검사한다. [MIR](../../crates/nova-mir/src/lower.rs)의 lower_sum_extraction는 변형 검사와 페이로드 추출을 기존 match 검증 경로에 연결한다. 지연 호출은 실패 블록의 간접 호출로만 생성한다. 런타임과 ABI는 바꾸지 않았다.

강제 추출은 D, map과 mapErr는 E에서 다룬다. andThen과 orElse는 F에서 다룬다. filter·okOr·ok·err는 G에서 다룬다.

## V3-ERR-002-D · 강제 추출

[예제 09](../../examples/v03/09_option_result.nova)에서 성공한 추출과 소유 자원의 해제를 확인한다.

|호출|결과|실패 시 런타임 사유|
|---|---|---|
|Option<T>.unwrap() 또는 expect(message)|Some의 T|11 · expected Some, found None|
|Result<T,E>.unwrap() 또는 expect(message)|Success의 T|12 · expected Success, found Error|
|Result<T,E>.unwrapErr()|Error의 E|13 · expected Error, found Success|

수신자를 먼저 평가하고 expect의 string 인수도 일반 인수처럼 평가한다. 성공하면 메시지를 출력하지 않는다. 실패하면 명시된 메시지만 표준 오류에 한 줄 출력한 뒤 기존 nova_panic에 변형별 사유와 호출식의 파일 ID·바이트 범위를 넘긴다. 페이로드는 자동으로 문자열화하지 않는다. 메시지에 민감한 값을 직접 넣지 않는다. abort 경로에는 unwind와 defer 실행을 보장하지 않는다. 복구해야 하면 match, try 또는 기본값 API를 쓴다.

Copy 결과는 읽기로 꺼낸다. 자원 소유 결과는 (take item).unwrap()이나 (take failed).unwrapErr()로 전체 컨테이너를 이동한다. 성공 간선에서만 해당 변형의 필드를 옮기고 원래 슬롯을 비운다. 이미 이전한 컨테이너의 재사용은 N4101이다. 소유권을 이전할 수 없는 비Copy 뷰는 지원하지 않는다.

[타입 검사](../../crates/nova-typecheck/src/primitives.rs)는 Option.unwrapErr와 잘못된 인수 수·메시지 타입을 거부한다. [MIR 검증](../../crates/nova-mir/src/validate.rs)은 SumPanic의 출처와 기대 변형·메시지를 대조한다. [효과 검사](../../crates/nova-mir/src/effects.rs)는 직접 위험과 호출자 위험을 기록한다. 위험 보고와 별도로 [noPanic 선언 검사](ERROR_HANDLING.md)를 수행한다. [LLVM](../../crates/nova-codegen-llvm/src/emit.rs)은 실패 경로를 noreturn 호출과 unreachable로 끝낸다. 외부 함수 서명은 유지하며 [런타임](../../crates/nova-cli/runtime/stage_a.rs)의 사유 코드를 확장했다. 이전 런타임과 연결할 경우 새 사유가 일반 오류로 표시될 수 있다.

## V3-ERR-002-E · map과 mapErr

[예제 09](../../examples/v03/09_option_result.nova)의 mapped, mappedOwners, mappedContext가 분기별 호출과 소유권, 결과 타입 문맥을 다룬다.

|입력|콜백|결과|함수를 호출하지 않는 경로|
|---|---|---|---|
|Option<T>.map|T → U|Option<U>|None을 유지한다.|
|Result<T,E>.map|T → U|Result<U,E>|Error의 E를 그대로 옮긴다.|
|Result<T,E>.mapErr|E → F|Result<T,F>|Success의 T를 그대로 옮긴다.|

수신자와 함수 표현식은 소스 순서로 한 번씩 평가한다. 태그가 선택한 쪽에서만 콜백을 한 번 호출한다. 콜백은 정확히 한 개의 일치하는 Read 매개변수를 받는 함수 포인터여야 한다. change와 take 매개변수는 지원하지 않는다. 반환 타입은 콜백에서 추론하며 목적 타입을 명시하면 그 문맥으로 오버로드 선택과 람다 타입 검사를 돕는다. 콜백이 Option을 반환해도 map은 중첩을 보존한다.

모든 입력 페이로드가 Copy이면 원본을 다시 쓸 수 있다. 어느 쪽이든 소유 값이 있으면 (take value).map(f) 또는 (take value).mapErr(f)로 전체를 이전한다. 매핑한 입력은 콜백 종료 뒤 정리하며 변환하지 않은 소유 값은 새 컨테이너로 이동한다. 예제의 Ticket(11)은 콜백 뒤 한 번 해제되고 Ticket(12)와 Ticket(13)은 추출한 소유자의 범위 종료까지 유지된다. Ticket(14)는 변환 함수가 새로 생성한 자원이다.

[타입 검사](../../crates/nova-typecheck/src/primitives.rs)에서 입력과 출력의 타입 인수를 구분한다. [MIR](../../crates/nova-mir/src/lower.rs)의 lower_sum_transform은 두 분기의 페이로드 출처와 생성 변형을 따로 기록한다. 분기별 임시는 합류 전에 정리한다. 기존 간접 호출과 enum 표현을 사용하며 새 런타임 심벌은 없다. [CLI 검사](../../crates/nova-cli/tests/cli.rs)의 sum_map_checks_payload_modes_result_context_and_moves에서 잘못된 인수 수·타입·모드 및 이동 후 사용을 거부한다.

## V3-ERR-002-F · andThen과 orElse

[예제 09](../../examples/v03/09_option_result.nova)의 chained에서 콜백의 호출 순서와 반환 타입을 확인한다. map과 달리 콜백의 반환값이 결과 컨테이너 자체다. 수신자와 함수 표현식을 순서대로 평가하고 태그를 검사한 뒤 해당 콜백을 최대 한 번 호출한다.

|수신자와 메서드|콜백|결과|호출하지 않는 경로|
|---|---|---|---|
|Option<T>.andThen|T → Option<U>|Option<U>|None|
|Option<T>.orElse|() → Option<T>|Option<T>|Some의 T를 그대로 전달|
|Result<T,E>.andThen|T → Result<U,E>|Result<U,E>|Error의 E를 그대로 전달|
|Result<T,E>.orElse|E → Result<T,F>|Result<T,F>|Success의 T를 그대로 전달|

[타입 검사](../../crates/nova-typecheck/src/primitives.rs)는 콜백의 반환 계열과 변환하지 않는 쪽의 타입을 검사한다. Option.orElse는 인수 없는 함수를 요구한다. 나머지는 한 개의 Read 인수를 받는다. 함수 서명에서 결과를 추론하며 람다의 Result::Success만으로 오류 타입을 알 수 없을 때에는 예제의 combined처럼 결과에 Result<bool, int>를 명시한다. 다른 계열이나 유지해야 할 타입을 바꾸면 N2101이다.

입력에 소유 자원이 있으면 (take value)로 컨테이너 전체를 이전한다. 콜백이 읽은 자원은 호출을 마친 뒤 정리한다. 콜백을 건너뛴 쪽의 자원은 결과로 옮긴다. [MIR](../../crates/nova-mir/src/lower.rs)의 lower_sum_map에서 선택한 분기는 콜백 결과를 합류 슬롯에 직접 기록한다. None 복구 경로는 페이로드 추출 없이 호출한다. 예제의 Ticket(22)는 오류가 유지된 경우, Ticket(23)은 새로 복구한 경우이며 각각 한 번씩 해제된다.

## V3-ERR-002-G · 필터와 변환

[예제 09](../../examples/v03/09_option_result.nova)의 conversions와 [기대 출력](../../examples/v03/09_option_result.stdout.txt)에서 평가와 해제 순서를 대조한다.

|호출|반환|평가와 소유권|
|---|---|---|
|Option<T>.filter(predicate)|Option<T>|Some이면 T를 읽는 bool 조건 함수를 한 번 호출한다. 참이면 원래 값을 전달하고 거짓이면 정리 후 None이다. None은 함수를 호출하지 않는다.|
|Option<T>.okOr(error)|Result<T,E>|수신자 뒤 오류 인수를 한 번 평가한다. Some이면 Success로 옮기고 오류 임시를 정리한다. None이면 그 오류를 Error로 옮긴다.|
|Result<T,E>.ok()|Option<T>|Success만 Some으로 전달한다. Error이면 오류를 정리하고 None이다.|
|Result<T,E>.err()|Option<E>|Error만 Some으로 전달한다. Success이면 값을 정리하고 None이다.|

모든 입력 페이로드가 Copy이면 수신자를 다시 사용할 수 있다. 소유 값이 있으면 (take value)로 전체를 이전한다. okOr의 오류 타입은 인수에서 추론하며 Result 목적 타입이 있으면 E를 인수 문맥으로 전달한다. 이동이 필요한 오류 자원은 명시적 take 또는 새 값을 반환하는 호출을 사용한다. 특정 변형만 선택하더라도 이미 이동한 이름의 재사용은 N4101이다.

[MIR](../../crates/nova-mir/src/lower.rs)의 lower_sum_transform은 err에서 입력 Error 태그를 출력 Some 태그로 바꾼다. 버려질 Result 페이로드는 꺼내지 않고 수신자 정리 시 해제한다. filter 거짓 간선은 읽기를 마친 원소를 정리한 뒤 합류한다. 예제에서 31~34는 선택되지 않아 다음 출력 전에 해제되고 30과 35는 소유자가 범위를 나갈 때 역순으로 해제된다. [CLI 검사](../../crates/nova-cli/tests/cli.rs)의 sum_conversions_check_predicates_arity_and_ownership이 인수 개수, 잘못된 수신 타입, 조건 반환 타입과 소유권을 확인한다.
