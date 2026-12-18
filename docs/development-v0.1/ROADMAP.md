# 문서 동결과 Nova 구현 로드맵

2026-12-18 현재 D01~D30의 [0.1 범위](RELEASE_REVIEW.md)가 승인됐다. [수용 근거](CONFORMANCE_EVIDENCE.md)와 [릴리스 상태](RELEASE_STATUS.md)를 기준으로 진행 상황을 확인한다. 아래 단계별 기록의 승인 대기 표시는 각 기록 작성 시점의 상태다.

T049에서 이동하는 `File` 소유권과 `File::open`·`File::close`를 지원한다. 한글 경로, 오류 분류, 사용이 끝난 파일의 자동 정리를 검증한다. [파일 열기와 닫기](../../TESTING.md#파일-열기와-닫기)

T049의 파일 읽기·쓰기·동기화는 빌린 바이트 범위와 실제 전송 수를 보존한다. 부분 전송과 EOF, 권한 거부, 바이너리 데이터와 빌림 충돌을 검증한다. [파일 바이트 읽기와 쓰기](../../TESTING.md#파일-바이트-읽기와-쓰기)

T049의 표준 입력·출력은 바이트 수와 구조화된 I/O 오류를 반환한다. 표준 출력·오류의 분리와 닫힌 파이프의 오류 처리를 검증한다. [표준 입력·출력](../../TESTING.md#표준-입력출력)

T058에서 COFF와 ELF 오브젝트의 헤더와 섹션 범위를 검사한다. 체크섬이 일치해도 잘린 캐시 레코드는 재사용하지 않고 다시 컴파일한다. [오브젝트 캐시](../../TESTING.md#패키지-오브젝트-캐시)

T051에서 고정 시드로 생성한 32개 사례를 원본과 포맷한 소스로 각각 실행한다. Debug와 Release의 출력, 인자 평가, 조기 반환과 Drop 순서를 기대 결과와 비교한다. [변형 입력과 실행 결과 비교](../../TESTING.md#제한과-변형-입력-검사)

T050의 `Env::get`이 미설정 변수와 빈 값, 잘못된 이름과 변환할 수 없는 OS 값을 구분한다. 환경 읽기의 `pure` 제한을 검증한다. [환경 변수 조회](../../TESTING.md#환경-변수-조회)

T050의 `Clock`은 단조 시간과 시스템 시각을 서로 다른 타입으로 반환한다. 경과 시간의 진행과 Unix 기준 전후의 부호를 검증한다. [시계와 경과 시간](../../TESTING.md#시계와-경과-시간)

T050의 `Random::fillSecure`는 Windows와 Linux에서 빌린 바이트 뷰만 채운다. 부분 실패를 주입해 원래 바이트가 보존되는 것을 검증한다. [운영체제 난수](../../TESTING.md#운영체제-난수)

T050의 `Random::seeded`와 `Random::next`는 순수 함수에서 같은 시드로 동일한 수열을 만든다. 상태 전달과 64비트 경계 시드를 검증한다. [시드 기반 난수](../../TESTING.md#시드-기반-난수)

T052에서 대형 소스와 제네릭·소유권 프로그램의 컴파일 단계와 네이티브 실행 시간을 측정한다. 새 세션과 재사용 세션의 모듈 분석 결과, 반복 중앙값·표준편차, Linux 최대 RSS와 실행 파일 크기를 기록한다. [성능 기준 측정](../../TESTING.md#성능-기준-측정)

T040·T051·T054에서 고정 시드로 정상·비정상 소스를 만들고 포맷과 진단의 반복 결과, 과도한 중첩과 MIR 변형을 검사한다. lexer와 parser는 단계별 상세 오류 100건과 초과 요약을 보존한다. 실패 입력과 재현 정보를 남긴다. [제한과 변형 입력 검사](../../TESTING.md#제한과-변형-입력-검사)

T039에서 두 컴파일러의 실행 출력·정리 순서와 진단, 기존 잠금 파일을 비교한다. 빌드 식별자가 달라지면 네이티브 오브젝트를 다시 만든다. Windows와 Linux에서 이전·최신 런타임 ABI를 교차 연결해 가능한 조합과 실패 심벌을 확인한다. [컴파일러 호환성 비교](../../TESTING.md#컴파일러-호환성-비교)

T032·T059에서 컴파일러·언어·런타임 ABI·LLVM 버전과 호스트 대상을 출력한다. Windows와 Linux의 오프라인 설치·실행·제거, ZIP과 tar.gz의 체크섬 및 압축 해제 후 실행, 최소 Rust 컴파일을 검사한다. [릴리스 설치 검증](../../TESTING.md#릴리스-설치-검증) · [릴리스 준비 상태](RELEASE_STATUS.md)

T056에서 `nova lint`가 미사용 지역 변수·가져오기와 이름 가리기를 검사한다. 모듈별 allow·warn·deny와 안전한 이름 수정을 검증한다. [린트 규칙](../../TESTING.md#린트-규칙)

T045의 소스 분석을 세션 안에서 재사용한다. 본문과 공개 타입 변경, 새 모듈 가져오기, 오류 복구에 대해 캐시를 끈 결과와 비교한다. [소스 분석 캐시](../../TESTING.md#소스-분석-캐시)

T034에서 `nova lsp`가 UTF-16 위치와 문서 버전을 처리한다. 미저장 모듈의 진단, 포맷, 정의 이동, 참조 조회, 자동 완성, 지역 변수 이름 변경을 검증한다. 작업공간에서 최상위 함수의 선언·가져오기·호출을 함께 바꾸며, 로컬 패키지와 명시적 가져오기 별칭도 검사한다. 자동 완성은 복구 가능한 미완성 버퍼에서도 현재 파일의 기호를 제안한다. 취소한 요청에는 오류를 한 번 반환한다. 패키지 의존성은 오프라인으로 해석한다. [편집기 언어 서버](../../TESTING.md#편집기-언어-서버)

T033에서 `Option.isSome()`·`isNone()`과 `Result.isSuccess()`·`isError()`를 지원한다. 상태를 반복 조회한 뒤 소유 페이로드를 사용하는 예제로 수명을 검증한다. [Option과 Result 상태 조회](../../TESTING.md#option과-result-상태-조회)

T033의 `Array::new()`와 `List::new()`는 문맥에서 원소 타입을 받고 할당 없이 빈 배열을 생성한다. `List<T>`는 `Array<T>`의 별칭이며 제네릭 인수, 중첩 배열의 소유권 이전과 크기가 0인 원소를 검사한다. [배열 생성](../../TESTING.md#배열-구문과-타입-검사)

T033·T043에서 정수의 checked·wrapping 덧셈·뺄셈·곱셈, 실수의 NaN·무한대 판정 및 절댓값, 문자 ASCII 판정과 기본 타입의 문자열 변환을 지원한다. 고정 폭 정수 8종의 `parse`는 입력 전체를 검사하고 형식 오류와 범위 초과를 구분한다. [기본 타입 메서드](../../TESTING.md#기본-타입-메서드)·[고정 폭 정수 파싱](../../TESTING.md#고정-폭-정수-파싱)

T033·T042에서 문자열의 `byteLength`, `isEmpty`, `scalarAt`, `concat`을 지원한다. 결합 문자와 범위 초과, 조회와 연결 후의 원본 수명을 검증한다. [UTF-8 문자열 조회와 연결](../../TESTING.md#utf-8-문자열-조회와-연결)

문자열의 `bytes()`에서 읽기 전용 UTF-8 바이트 뷰를 제공한다. 부분 뷰와 원본의 수명을 함께 검증한다. `sliceBytes`는 UTF-8 경계와 범위를 검사한 뒤 소유 복사본을 반환한다. `string::fromUtf8`은 전체 바이트 배열을 검사하고 오류 시 원래 배열과 오류 위치를 반환한다. [문자열의 바이트 뷰](../../TESTING.md#문자열의-바이트-뷰)·[UTF-8 바이트 범위 복사](../../TESTING.md#utf-8-바이트-범위-복사)·[UTF-8 바이트 배열 변환](../../TESTING.md#utf-8-바이트-배열-변환)

T038의 Linux x64 GNU 호스트에서 `nova build`, `run`, `test`와 패키지 캐시·정리를 지원한다. Clang 21.1.8로 두 프로필을 검사한다. AArch64 네이티브 빌드는 미지원이다. [Linux x64 네이티브 검증](../../TESTING.md#linux-x64-네이티브-검증)

T032에서 `nova test`로 파일 또는 패키지 테스트 대상의 진입점을 검사하고 별도 프로세스에서 실행한다. 표준 출력·오류, 종료 코드와 시간 제한을 검증하며 병렬 실행 결과를 입력 순서로 보고한다. [테스트 실행](../../TESTING.md#테스트-실행)

T032·T034·T055에서 `nova doc`이 공개 시그니처와 문서 주석을 HTML 및 JSON으로 출력한다. 비공개 항목과 의존 패키지를 제외하고 링크와 예제를 검사한다. [공개 API 문서](../../TESTING.md#공개-api-문서)

T032·T034에서 `nova fmt`의 파일·표준 입력 처리와 `--check`를 지원한다. 주석과 문자열을 보존하고 다시 파싱해 구조와 반복 실행 결과를 확인한다. [소스 포맷](../../TESTING.md#소스-포맷)

T032의 `nova clean --manifest-path`는 완료 기록과 체크섬이 일치하는 패키지 빌드만 정리하며 `--dry-run`을 지원한다. [패키지 빌드 정리](../../TESTING.md#패키지-빌드-정리)

T032와 T033에서 `nova run`의 `--` 뒤 인수를 프로그램에 전달하고 `args() -> Array<string>`으로 읽는다. 인덱스로 읽은 문자열의 수명과 순수 함수 제한을 검증한다. [프로그램 인수](../../TESTING.md#프로그램-인수)

T031은 `nova.toml` v1의 단일 패키지와 여러 실행·라이브러리 대상, 프로필 선택, 대상 경로 검증을 지원한다. 로컬 경로 의존성 그래프의 순환과 충돌을 검사하며 `nova lock`, `--locked`, `--offline` 및 `sha256-tree-v1`을 지원한다. 직접 의존성 별칭으로 라이브러리의 공개 항목을 가져오며 패키지별 모듈과 접근 범위를 분리한다. Git 의존성의 커밋과 소스 체크섬을 고정하고 오프라인 캐시를 검증한다. Windows 패키지 빌드에 네이티브 오브젝트 메타데이터와 선택적 오브젝트 재사용을 지원한다. 프런트엔드 쿼리 캐시는 후속 범위다. [패키지 오브젝트 캐시](../../TESTING.md#패키지-오브젝트-캐시)·[Git 의존성과 오프라인 캐시](../../TESTING.md#git-의존성과-오프라인-캐시)·[패키지 매니페스트](../../TESTING.md#패키지-매니페스트)·[로컬 패키지 잠금](../../TESTING.md#로컬-패키지-잠금)

T028은 별도 프로세스의 할당 실패, 용량 오버플로와 재귀 오류 보고를 검증한다. 런타임은 치명적인 오류를 보고한 뒤 사용자 `drop`을 실행하지 않고 중단한다. [런타임 할당 실패와 중단](../../TESTING.md#런타임-할당-실패와-중단)

T026에서 `foreign c`로 고정 폭 숫자와 원시 포인터를 받는 함수를 가져오고 `@symbol`이 있는 공개 함수를 C에 내보낸다. 라이브러리와 심벌 이름, ABI 타입, `unsafe` 호출 범위와 `pure` 전파를 검사한다. C → Nova → C 왕복 호출을 두 최적화 수준에서 검증한다. 널과 길이를 검사하고 불투명 핸들을 정상·오류 경로에서 정리하는 예제가 있다. 공개 C 함수와 정확히 일치하는 콜백을 전달하고 동기 호출 동안 컨텍스트를 빌린다. C++ 어댑터는 예외를 상태 코드로 변환하며 Nova는 이를 `Result`로 처리한다. [C 함수 가져오기](../../TESTING.md#c-함수-가져오기)·[C 함수 내보내기](../../TESTING.md#c-함수-내보내기)·[C 포인터와 불투명 핸들](../../TESTING.md#c-포인터와-불투명-핸들)·[C 콜백과 컨텍스트](../../TESTING.md#c-콜백과-컨텍스트)·[외부 예외와 Result](../../TESTING.md#외부-예외와-result)

T027에서 Windows MSVC와 Linux GNU의 x64 C 스칼라 호출 규약과 일반 정렬을 적용한 C 레코드 배치를 검사한다. Clang으로 두 Target의 인자와 반환값, 필드 오프셋을 대조한다. [C 호출 규약 대조](../../TESTING.md#c-호출-규약-대조)

Stage D의 `class`는 이동할 때 객체 주소를 유지한다. 생성자와 메서드, 제네릭, 정적 인터페이스, 재귀 필드를 지원한다. 마지막 소유자가 사라지면 사용자 `drop`, 필드 역순 정리, 저장소 해제를 차례로 수행한다. [클래스의 이동과 정리](../../TESTING.md#클래스의-이동과-정리)

Stage C는 배열의 명시적 이동과 재초기화, `Option`·`Result`·구조체·튜플·사용자 열거형의 배열 소유권, 스코프를 빠져나올 때의 배열 정리를 지원한다. 배열을 소유한 값은 다른 배열의 원소로 저장하거나 `pop()`으로 꺼낼 수 있다. `ReadOnlySpan`과 `Span`은 마지막 사용까지 빌림을 유지하며, 함수는 호환되는 뷰 매개변수 하나에서 파생된 뷰를 반환할 수 있다. [배열 이동](../../TESTING.md#배열-이동)·[배열을 담은 Result](../../TESTING.md#배열을-담은-result)·[배열을 소유하는 구조체와 튜플](../../TESTING.md#배열을-소유하는-구조체와-튜플)·[Move 원소를 담은 배열](../../TESTING.md#move-원소를-담은-배열)·[배열을 소유하는 열거형](../../TESTING.md#배열을-소유하는-열거형)

런타임에서 만든 `String`은 마지막 소유자가 해제할 때 저장소가 정리된다. 배열 원소 및 구조체·튜플·열거형 페이로드에 문자열을 저장할 수 있다. [문자열 소유권과 정리](../../TESTING.md#문자열-소유권과-정리)

가변 지역 변수에서는 배열 인덱스와 구조체·튜플 필드를 섞은 경로에 대입할 수 있다. 경로의 각 배열을 검사하고 복제본이 공유하는 저장소를 분리한 뒤 최종 원소나 필드를 교체한다. [배열 인덱스와 필드를 섞은 대입](../../TESTING.md#배열-인덱스와-필드를-섞은-대입)

일반 `change` 매개변수는 가변 지역 변수와 그 필드·배열 원소를 호출 동안 독점으로 빌린다. 위치·이름 인자와 재빌림을 지원하며, 분리된 필드에는 독립적인 빌림을 허용한다. [change 매개변수](../../TESTING.md#change-매개변수)

구조체 메서드는 `change self`로 호출자의 값을 갱신하고 `take self`로 소유 구조체를 전달받는다. 수신자를 인자보다 먼저 평가하며, 가변성·겹치는 빌림·이동 이후 사용을 검사한다. [메서드 수신자 소유권](../../TESTING.md#메서드-수신자-소유권)

구조체의 사용자 `drop` 블록은 소유값이 정리될 때 한 번 실행되며, 이어서 필드를 선언의 역순으로 정리한다. 소유값 전달과 일반 읽기 인자를 구분한다. [사용자 정의 drop](../../TESTING.md#사용자-정의-drop)

`try`와 소유 열거형 패턴에서 사용자 `drop`이 있는 페이로드를 꺼낼 수 있다. 패턴 가드는 읽기 접근을 사용하고 선택된 분기에 소유권을 전달한다. [drop 페이로드 이동](../../TESTING.md#drop-페이로드-이동)

배열은 사용자 `drop`이 있는 값을 저장하고 `pop()`으로 옮긴다. 용량을 늘리거나 읽기 참조와 공유하는 저장소를 분리할 때 원소의 정리 책임도 옮긴다. 이런 배열의 `clone()`은 원소를 명시적으로 복제하는 계약이 필요한 후속 작업이다. [사용자 drop 배열 원소](../../TESTING.md#사용자-drop-배열-원소)

T020·T021·T022·T041을 소유권·빌림·정리·뷰 회귀 검사에 연결했다. `continue`와 `break`, 부분 초기화 중 오류 반환, 뷰 분할과 원본 재사용을 포함한 공용 예제를 Windows 네이티브와 Linux AddressSanitizer로 실행한다. [Stage C 안전성 수용 검사](../../TESTING.md#stage-c-안전성-수용-검사)

D20의 내부 `Sendable`·`Shareable` 판정을 구현했다. 스칼라와 집합 타입의 구성 요소를 검사하고, 소유권 이전과 읽기 공유를 구분한다. T029의 공개 `Thread::spawn`과 `Thread::join`은 캡처 이동, 한 번의 종료 대기, 실패 시 정리와 핸들 분리를 검증한다. `Mutex<T>`와 `Guard<T>`는 조기 반환 때 잠금을 해제하고, 가드에 종속된 뷰의 수명과 두 스레드의 독점 갱신을 검사한다. [스레드 타입 판정](../../TESTING.md#스레드-타입-판정)·[스레드 런타임](../../TESTING.md#스레드-런타임)

T029의 공개 `Atomic<T>`는 고정 폭 정수의 읽기·쓰기·비교 교환을 지원한다. 두 Nova 스레드에서 복제한 핸들로 같은 값을 갱신하는 것을 검증한다. 허용되지 않는 메모리 순서는 구조화된 오류로 반환하고, 정상적인 비교 불일치는 관측값으로 반환한다. [원자 연산](../../TESTING.md#스레드-런타임)

T025의 `shared T`와 `weak T`를 파서부터 LLVM 코드 생성과 원자적 참조 관리 런타임까지 연결했다. 명시적 복제, 약한 참조 생성과 승격, Copy 값 읽기를 지원한다. 마지막 강한 참조의 값 정리, 마지막 약한 참조의 저장소 해제, 승격과 해제의 경합을 검사한다. [Shared와 Weak의 수명](../../TESTING.md#shared와-weak의-수명)

`ReadOnlySpan`으로 중첩 배열·문자열·사용자 `drop`이 있는 배열 원소를 읽을 수 있다. 읽기 뷰를 분할하거나 함수에서 파생해 반환해도 배열이 원소의 정리 책임을 유지한다. [소유형 배열의 읽기 뷰](../../TESTING.md#소유형-배열의-읽기-뷰)

T048의 명시적 `init`을 구현했다. 모든 정상 경로에서 필드 초기화를 검사하고 `let` 필드 중복 초기화와 `self` 유출을 거부한다. 실패 가능한 `init`은 오류 반환 경로에서 초기화된 필드만 선언의 역순으로 정리한다. [명시적 생성자](../../TESTING.md#명시적-생성자)

T024에서 람다 매개변수의 스코프, 중첩 캡처와 빌린 클로저의 반환을 검사한다. 지역 변수와 매개변수를 읽거나 `change`로 변경하는 람다는 반환 타입을 추론하고 정적 함수로 직접 호출한다. `take`로 받은 값은 람다 생성 시 이동하고, 그 값을 꺼내는 람다는 실행 경로당 한 번만 호출할 수 있다. 실행 경로별로 마지막 호출까지 빌림을 유지한다. `let`의 함수 타입 표기에서 람다 매개변수 타입을 추론하고 반환 타입을 검사한다. 제네릭이 아닌 자유 함수에서는 여러 반환 지점의 람다를 호출자의 `let`으로 받고, 선택된 분기의 캡처만 소유한다. 이름 있는 자유 함수와 캡처 없는 람다는 `func` 값으로 전달할 수 있으며, 인수와 반환값의 함수 타입으로 캡처 없는 람다의 매개변수를 추론한다. 캡처 환경을 값으로 전달하는 작업이 남아 있다. [람다와 캡처 분석](../../TESTING.md#람다와-캡처-분석)

T030의 `pure` 검사에서 재귀 호출과 소유값 정리 경로를 따라 외부 출력과 호출자 상태 변경을 진단한다. `noPanic`의 표기와 증명 규칙은 D14 후속 범위다. [pure 함수 검증](../../TESTING.md#pure-함수와-외부-상태)

Stage D는 `func name<T>(...)` 자유 함수에서 타입 인수를 추론하고, 같은 정규 타입 조합의 구체 본문을 한 번 생성한다. 별칭·모듈 경계·같은 타입의 재귀 호출·소유 인수를 포함해 T023의 추론과 단형화 경로를 검증한다. [제네릭 함수](../../TESTING.md#제네릭-함수)

구조체의 `implements`에서 인터페이스 메서드와 수신자 방식의 일치를 검사한다. 제네릭 함수의 `where`는 정규 타입 인자까지 일치하는 구현을 요구하며, 호출을 구체 메서드로 연결한다. 제네릭 구조체의 조건부 구현은 조건이 증명될 때만 해당 메서드를 제공한다. T023은 패키지 경계에서 같은 이름의 인터페이스를 구분하고, 별칭으로 중복된 구현과 내부 메서드의 직접 호출을 진단한다. [인터페이스와 제네릭 제약](../../TESTING.md#인터페이스와-제네릭-제약)

열거형은 메서드 없는 인터페이스를 구현할 수 있다. `enum Event<T>`의 타입 인자는 페이로드와 결과 타입에서 추론한다. 구체 타입에 따라 인터페이스 제약과 중첩 패턴을 검사하고, 이동하거나 교체한 소유 페이로드의 정리 순서를 검증한다. [제네릭 열거형 검증](../../TESTING.md#제네릭-열거형)

제네릭 타입 별칭을 선언 모듈에서 해석하고 함수 서명과 인터페이스 제약에서 같은 실제 타입으로 정규화한다. 선언 순서에 관계없이 의존성을 해석하며 순환과 과도한 전개를 진단한다. [별칭 검증](../../TESTING.md#인터페이스와-제네릭-제약)

`struct Box<T>`의 타입 인자를 생성자 인수와 결과 타입에서 추론한다. 같은 조합의 레이아웃과 메서드를 재사용하고, 인터페이스 구현이 서로 겹칠 수 있으면 선언 단계에서 진단한다. [제네릭 구조체 검증](../../TESTING.md#제네릭-구조체)

Copy 원소를 담는 배열의 생성·읽기·갱신, 함수 인자·반환, 런타임 경계 검사, `length()`·`capacity()`·`push(value)`·`reserve(additional)`·`pop()`을 Stage B에 구현했다. Move 원소와 사용자 소유권·뷰 규칙은 후속 작업이다. [직접 테스트](../../TESTING.md#배열-구문과-타입-검사)

Stage B는 정수 리터럴 범위 패턴 `low through high`를 지원한다. 두 끝값은 스크루티니의 정수 타입으로 검사하고 포함 범위로 비교한다. 완전성과 도달 가능성은 범위 경계로 나눈 구간에서 검사한다. [직접 테스트](../../TESTING.md#정수-범위-패턴)

현재 구현은 **P41 float literal 패턴까지 완료**다.
[P41 계약](FLOAT_PATTERN_STAGE_B_PROPOSAL.md)·[71-production EBNF](GRAMMAR_STAGE_B_FLOAT_PATTERN.ebnf)·[수용 fixture](float-pattern-proposal-fixtures/README.md)·[구현 기록](FLOAT_PATTERN_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
Float32/64 literal pattern·직접 반올림·signed-zero/NaN IEEE 비교·finite/complement coverage·nested/guard/try를 지원한다. range/or·string literal·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P40 Copy struct 중간 rest 패턴까지 완료**다.
[P40 계약](STRUCT_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](GRAMMAR_STAGE_B_STRUCT_MIDDLE_REST.ebnf)·[수용 fixture](struct-middle-rest-proposal-fixtures/README.md)·[구현 기록](STRUCT_MIDDLE_REST_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
struct middle rest·prefix/suffix·실제 field_indices/annotation·전체 initializer 평가·const/coverage/MIR를 지원한다. shorthand·rest binder·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P39 Copy Enum·sum payload 중간 rest 패턴까지 완료**다.
[P39 계약](PAYLOAD_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](GRAMMAR_STAGE_B_PAYLOAD_MIDDLE_REST.ebnf)·[수용 fixture](payload-middle-rest-proposal-fixtures/README.md)·[구현 기록](PAYLOAD_MIDDLE_REST_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
Enum·sum payload middle rest·prefix/suffix·실제 field_indices/annotation·전체 initializer 평가·const/coverage/MIR를 지원한다. struct middle rest·rest binder·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P38 Copy Tuple 중간 rest 패턴까지 완료**다.
[P38 계약](TUPLE_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](GRAMMAR_STAGE_B_TUPLE_MIDDLE_REST.ebnf)·[수용 fixture](tuple-middle-rest-proposal-fixtures/README.md)·[구현 기록](TUPLE_MIDDLE_REST_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
Tuple middle rest·prefix/suffix·실제 field_indices/annotation·전체 initializer 평가·const/coverage/MIR를 지원한다. struct/Enum middle rest·rest binder·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P37 Copy Enum·sum payload trailing rest 패턴까지 완료**다.
[P37 계약](PAYLOAD_REST_PATTERN_STAGE_B_PROPOSAL.md)·[69-production EBNF](GRAMMAR_STAGE_B_PAYLOAD_REST_PATTERN.ebnf)·[수용 fixture](payload-rest-pattern-proposal-fixtures/README.md)·[구현 기록](PAYLOAD_REST_PATTERN_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
Enum/Option/Result payload trailing rest·명시 prefix·tag/전체 initializer 평가·const/coverage/MIR를 지원한다. middle rest·named payload·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P36 Copy Tuple trailing rest 패턴까지 완료**다.
[P36 계약](TUPLE_REST_PATTERN_STAGE_B_PROPOSAL.md)·[68-production EBNF](GRAMMAR_STAGE_B_TUPLE_REST_PATTERN.ebnf)·[수용 fixture](tuple-rest-pattern-proposal-fixtures/README.md)·[구현 기록](TUPLE_REST_PATTERN_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
Tuple trailing rest·명시 prefix·Unit 구분·전체 initializer 평가·prefix const/coverage/MIR를 지원한다. middle rest·Enum payload rest·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P35 Copy struct trailing rest 패턴까지 완료**다.
[P35 계약](STRUCT_REST_PATTERN_STAGE_B_PROPOSAL.md)·[67-production EBNF](GRAMMAR_STAGE_B_STRUCT_REST_PATTERN.ebnf)·[수용 fixture](struct-rest-pattern-proposal-fixtures/README.md)·[구현 기록](STRUCT_REST_PATTERN_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
struct trailing rest·부분 field 대응·전체 initializer 평가·sparse const/coverage/MIR를 지원한다. shorthand·Tuple/Enum rest·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P34 Copy struct 이름 필드 패턴까지 완료**다.
[P34 계약](STRUCT_NAMED_PATTERN_STAGE_B_PROPOSAL.md)·[66-production EBNF](GRAMMAR_STAGE_B_STRUCT_NAMED_PATTERN.ebnf)·[수용 fixture](struct-named-pattern-proposal-fixtures/README.md)·[구현 기록](STRUCT_NAMED_PATTERN_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
역순/위치 prefix field label·전체 field 대응·정규화 plan·let/var/const·coverage/Source/MIR를 지원한다. rest/shorthand·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P33 Copy struct 위치 패턴까지 완료**다.
[P33 계약](STRUCT_PATTERN_STAGE_B_PROPOSAL.md)·[64-production EBNF](GRAMMAR_STAGE_B_STRUCT_PATTERN.ebnf)·[수용 fixture](struct-pattern-proposal-fixtures/README.md)·[구현 기록](STRUCT_PATTERN_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
nominal/import struct pattern·private field 검사·let/var/const 분해·bounded coverage·Source/MIR projection을 지원한다. 이름 field/rest 패턴·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P32 고정 폭 정수 literal 패턴까지 완료**다.
[P32 계약](INTEGER_PATTERN_STAGE_B_PROPOSAL.md)·[63-production EBNF](GRAMMAR_STAGE_B_INTEGER_PATTERN.ebnf)·[수용 fixture](integer-pattern-proposal-fixtures/README.md)·[구현 기록](INTEGER_PATTERN_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
8종 checked literal·radix/zero alias·Int8/UInt8 전체 domain·nested/guard·MIR equality를 지원한다. float/string literal·field/range pattern·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P31 Unicode char literal 패턴까지 완료**다.
[P31 계약](CHAR_PATTERN_STAGE_B_PROPOSAL.md)·[62-production EBNF](GRAMMAR_STAGE_B_CHAR_PATTERN.ebnf)·[수용 fixture](char-pattern-proposal-fixtures/README.md)·[구현 기록](CHAR_PATTERN_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
root/nested char literal·escape alias·guard·bounded coverage·MIR equality를 지원한다. 정수/float/string literal·field pattern·Array·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P30 숫자·char·Copy struct statement match까지 완료**다.
[P30 계약](COPY_VALUE_MATCH_STAGE_B_PROPOSAL.md)·[수용 fixture](copy-value-match-proposal-fixtures/README.md)·[구현 기록](COPY_VALUE_MATCH_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
whole Copy binder/wildcard·Bool guard·snapshot·보수적 완전성/도달성을 지원한다. Array·literal/field pattern·일반 Move/Drop은 후속 계약이다.


현재 구현은 **P29 전역 Copy const 구조 분해까지 완료**다.
[P29 계약](GLOBAL_CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](GRAMMAR_STAGE_B_GLOBAL_CONST_DESTRUCTURING.ebnf)·[수용 fixture](global-const-destructuring-proposal-fixtures/README.md)·[구현 기록](GLOBAL_CONST_DESTRUCTURING_IMPLEMENTATION.md)·[직접 테스트](../../TESTING.md).
component import/가시성·forward reference·공유 initializer 평가·정적 group 순환을 지원한다. Array·const 함수·일반 Move/Drop은 후속 계약이다.


상태 Draft. Stage A~E 순서는 기존 Freeze를 유지한다. 문서 작성은 완료했어도 아래 승인/구현
gate가 자동 충족되지 않는다. 미래 문서를 전부 승인해야 첫 Lexer 작업을 할 수 있다는 뜻은 아니다.

| Gate | 먼저 동결할 결정/자료 | 구현 산출물 | 완료 증거 |
|---|---|---|---|
| 0 기반 | 기존 IDs/Source/Diagnostic, D02/D25 필요한 부분 | 현재 3 crates의 검증/오류 API 정리 | Cargo 4 checks, Unicode/Span/renderer tests |
| A Frontend | D01~D08 최소 부분, D11 call subset, EBNF/END | syntax/lexer/AST/parser/HIR/resolve/types/typecheck | production snapshots와 pass/fail |
| A Native | D16/D18/D19/D22/D23 print/D28 host pin | 최소 MIR/validation/backend/runtime/link CLI | Hello check/run, output/exit, invalid source codegen 차단 |
| B 기본 언어 | D06~D12 type/control/aggregate, D09 const | modules, primitives, aggregates, loops/match/try | T008~T019/T047~T048과 multi-file corpus |
| C 안전성 | D10/D20 predicate core/View API | initialization/Move/NLL/Drop/View | T020~T022/T041와 sanitizer corpus |
| D 추상화 | D11~D15/D23 generic APIs | Class/interface/generic/closure | T023~T025, specialization cache/inference |
| E 제품화 | D16~D26/D28~D30 | package/lock/cache/formatter/C FFI/std/Targets | locked clean builds, C ABI, tooling, release checklist |

## 상호 의존성 처리

Source Array/Option/Result 문법은 B에서 준비하되 Move element-safe execution은 C, 사용자
Generic/Closure 기반 std API 완성은 D에 의존한다. 특정 라이브러리 기능의 납품을 뒤 Stage로
미루고 안전성 검사를 생략하지 않는다. C/D를 Stage A 전에 선행 구현하는 방식은 금지한다.

## 첫 구현 재개 조건

1. Rust frontend toolchain 및 기존 Cargo fmt/clippy/test/check 실행 완료.
2. D01~D05 승인과 Token/Lexer/Stage A END 구현 완료. D07/D08의 Stage A numeric/condition 의미는 승인 필요.
3. Stage A parser fixtures의 source+expected diagnostic Span 구체화.
4. SourceInfo/Diagnostic API에 승인된 변화만 적용, Lexer부터 순서대로 구현.

현재 Source/Diagnostic과 Token/Lexer/END, P01 Stage A AST/Parser를 구현했다.
2026-10-04 사용자 승인 [P01](PARSER_STAGE_A_PROPOSAL.md)은 구문·복구 subset에 적용한다.
2026-10-04 사용자 승인 [P02](SEMANTICS_STAGE_A_PROPOSAL.md)에 따라 HIR lowering,
단일 파일 이름·타입 검사와 frontend pass/fail harness를 구현했다.
원본 NOVA-081~083/091과 P02에 따른 Stage A [MIR lowering/validation](MIR_IMPLEMENTATION.md)도 구현했다.
문서 검증과 compiler tests, Native 실행 완료는 구분한다. 다음은 Codegen Interface/LLVM Adapter다.
Native 실행 전 arithmetic runtime, panic/print, entry/CLI/LLVM host 계약의 필요한 부분을 별도 동결한다.
후속 [P03](NATIVE_STAGE_A_PROPOSAL.md) 승인으로 최소 계약을 동결하고 Windows x64
[Native/CLI/Runtime](NATIVE_IMPLEMENTATION.md)과 Hello E2E를 구현·검증했다.
다음은 Linux Native host 검증 및 Stage B 착수 범위 검토다.

2026-10-04 Stage B 첫 범위로 [P04](CONTROL_STAGE_B_PROPOSAL.md)의 var/direct-name 대입,
while/break/continue를 사용자 진행 요청에 따라 구현했다. 전용 EBNF, 진단·MIR와
Windows x64 O0/O2 증거는 [P04 구현 기록](CONTROL_IMPLEMENTATION.md)에 있다.
이 범위 완료는 Stage B 전체 완료가 아니다. 다음은 const/Primitive·aggregate/module 상세의 별도 동결이다.
현재 로컬에는 Linux 실행 환경이 없어 Linux Native 검증은 후속이다.

다음 [P05 함수 내부 const](CONST_STAGE_B_PROPOSAL.md)는 사용자 “P05 승인하고 const 구현 진행”
답변에 따라 구현했다. 현재 값 타입의 제한된 상수 표현식·checked 평가·node budget과
전용 EBNF를 적용했고 [구현 기록](CONST_IMPLEMENTATION.md)에 Windows O0/O2 증거를 남겼다.
다음은 전역 상수·Primitive 확장·aggregate/module의 상세 범위 검토다. 전체 Stage B 동결과는 별도다.

다음 최소 범위를 [P06 단일 파일 전역 const·forward dependency/cycle](GLOBAL_CONST_STAGE_B_PROPOSAL.md)로
구체화했고 사용자 “P06 승인하고 전역 const 구현 진행” 답변으로 Accepted다.
P02의 기존 함수 print shadow를 보존하고 전역 const print만 N2002로 거부하는 정정도 승인했다.
[전용 EBNF](GRAMMAR_STAGE_B_GLOBAL_CONST.ebnf)와 root 선언 수집·iterative dependency/SCC 평가,
MIR Constant lowering을 구현했다. [구현·검증 기록](GLOBAL_CONST_IMPLEMENTATION.md)에 실제 Native 증거를 남겼다.
다음은 Primitive 확장·숫자 승격·aggregate/module의 최소 상세 범위 검토다. const function도 별도 후속이다.

다음 최소 범위를 [P07 고정 폭 정수·lossless 승격](INTEGER_STAGE_B_PROPOSAL.md)으로 구체화했다.
8종 정수와 alias·literal 문맥·checked 산술·const·MIR 변환·보간/private Runtime 상세와 수용 계획은
사용자 “P07 승인하고 정수 타입·승격 구현 진행” 답변으로 Accepted다.
타입 검사·const·MIR·LLVM·Runtime과 Windows O0/O2 검증은 [P07 구현 기록](INTEGER_IMPLEMENTATION.md)에 있다.
P07은 기존 P06 grammar를 사용하며 float/cast·aggregate/module은 별도 후속으로 남긴다.

[P08 char·scalar 비교·UTF-8 보간](CHAR_STAGE_B_PROPOSAL.md)은
사용자 “P08 승인하고 char 구현 진행” 답변으로 Accepted다.
D04의 기존 char token/escape를 AST·HIR·타입·const·MIR·Native로 연결했다.
[전용 EBNF](GRAMMAR_STAGE_B_CHAR.ebnf)는 P06 primary에 CHAR만 추가한다.
[구현·검증 기록](CHAR_IMPLEMENTATION.md)에 Windows O0/O2와 Runtime scalar 경계 검증을 기록했다.
float/숫자 cast 최소 계약은 아래 P09/P10을 따르고 aggregate/module은 별도 후속이다.

다음 Primitive 최소 범위 [P09 float·IEEE 결과·숫자 승격·보간](FLOAT_STAGE_B_PROPOSAL.md)은
사용자 “P09 승인하고 float 구현 진행”으로 Accepted다. D04 Float token을 AST→Native까지 연결했다.
[전용 EBNF](GRAMMAR_STAGE_B_FLOAT.ebnf)는 P08 primary에 FLOAT만 추가한다.
[구현 기록](FLOAT_IMPLEMENTATION.md)에 literal/연산/출력의 독립 유리수 oracle과 Windows O0/O2 검증을 기록했다.
숫자 cast는 P10, float remainder/math API·aggregate/module과 전체 D07은 별도 후속이다.

## Backlog 경계

[P10 명시적 숫자 cast](CAST_STAGE_B_PROPOSAL.md)는 사용자 승인으로 Accepted이며 구현했다.
[전용 EBNF](GRAMMAR_STAGE_B_CAST.ebnf)는 P09 postfix에 `as type`만 추가한다.
checked narrowing·직접 RN 반올림·truncation 후 범위 검사·finite narrowing 실패와 const/Runtime
진단의 [구현·검증 기록](CAST_IMPLEMENTATION.md). 후속은 aggregate 최소 계약의 정의·검토와
float remainder/math API, Linux Native host 실행 검증이다. 전체 D07 승인을 의미하지 않는다.

[P11 Module·다중 파일 최소 계약](MODULE_STAGE_B_PROPOSAL.md)은 2026-10-05 사용자 승인 후 구현했다.
[전용 EBNF](GRAMMAR_STAGE_B_MODULE.ebnf)는 top-level use/visibility만 추가한다.
root-relative 함수/전역 const import·alias·가시성·reachable graph·cross-file const/entry/source identity와
[구현·검증 증거](MODULE_IMPLEMENTATION.md)를 따른다. module alias/qualified value/reexport/Package와 전체 D06/D30은 후속이다.
[P12 Copy struct](STRUCT_STAGE_B_PROPOSAL.md)는 2026-10-05 사용자 승인 후 구현했다.
위치 인수 생성·type import·field 읽기/가변 경로·const·private layout/ABI와 자원 한도를 제공한다.
[37-production EBNF](GRAMMAR_STAGE_B_STRUCT.ebnf)와 [두 파일 fixture](struct-proposal-fixtures/README.md)는 Accepted이며
[구현·검증 기록](STRUCT_IMPLEMENTATION.md)을 따른다. String field·명시적 init/Drop·일반 Move/borrow·Enum/Tuple/Array는 별도 후속 계약이다.

Pin/self-reference, dynamic objects/vtable/associated types, async/generator, registry server,
hosted .NET/JVM/Python, self-hosting은 별도 버전/범위 검토. Stage A의 Advanced Optimization,
borrow checker/generalized factory 등은 앞당겨 구현하지 않는다.

[P13 Copy Tuple](TUPLE_STAGE_B_PROPOSAL.md)·[40-production EBNF](GRAMMAR_STAGE_B_TUPLE.ebnf)·
[두 파일 fixture](tuple-proposal-fixtures/README.md)는 2026-10-07 사용자 승인으로 Accepted다.
구조적 Copy 타입·numeric selector subspan·혼합 가변 경로·const·private ABI와 자원 한도를 구현했다.
[구현·검증 기록](TUPLE_IMPLEMENTATION.md)과 [사용자 실행 명령](../../TESTING.md)을 제공한다. Array·일반 Move element는 후속이다.

[P14 Copy Enum·statement match](ENUM_STAGE_B_PROPOSAL.md)는 2026-10-07 사용자 승인 후 구현했다.
[48-production EBNF](GRAMMAR_STAGE_B_ENUM.ebnf), [두 파일·부정 16사례 fixture](enum-proposal-fixtures/README.md),
[구현·검증 기록](ENUM_IMPLEMENTATION.md)과 [사용자 실행 명령](../../TESTING.md)을 제공한다.
Enum/Bool의 유한 coverage·Copy payload·const·private tagged ABI를 지원한다.
Array·Option/Result·guard/nested pattern·일반 Move/borrow/Drop과 전체 D06/D08/D09/D10/D12/D16/D25/D30은 후속이다.

[P15 Copy Option·Result·nullable](OPTION_RESULT_STAGE_B_PROPOSAL.md)는 2026-10-07 사용자 승인 후 구현했다.
[51-production EBNF](GRAMMAR_STAGE_B_OPTION_RESULT.ebnf), [두 파일·부정 21사례](option-result-proposal-fixtures/README.md),
[구현·검증 기록](OPTION_RESULT_IMPLEMENTATION.md)과 [사용자 실행 명령](../../TESTING.md)을 제공한다.
Builtin Copy specialization·T?·생성 문맥·none·match·const·private ABI와 제한을 지원한다.
try·exists·method API·Array·String/Move payload·사용자 Generic·일반 borrow/Drop은 후속이다.

[P16 Copy try·Result 오류 전파](TRY_STAGE_B_PROPOSAL.md)는 2026-10-07 사용자 승인 후 구현했다.
[51-production EBNF](GRAMMAR_STAGE_B_TRY.ebnf)·[두 파일·부정 18사례](try-proposal-fixtures/README.md)·
[구현 기록](TRY_IMPLEMENTATION.md)과 [사용자 실행 명령](../../TESTING.md)을 제공한다.
Prefix 결합·operand 문맥 격리·정확한 E·Copy snapshot·Error 조기 반환·const N3201·Source/CFG 검증을 지원한다.
Option try·error conversion·String/Move payload·일반 Drop와 전체 D08/D09/D10/D12/D16/D23/D25는 후속이다.

[P17 함수 이름 인수](NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md)·[52-production EBNF](GRAMMAR_STAGE_B_NAMED_ARGUMENTS.ebnf)·
[두 파일·부정 16사례 수용 fixture](named-arguments-proposal-fixtures/README.md)는 **Accepted / 구현 완료**다.
[구현 기록](NAMED_ARGUMENTS_IMPLEMENTATION.md)을 따른다.
사용자 함수의 parameter 이름 대응·source-order snapshot/parameter-order 전달·mapped 타입/try 검증을 구현했다.
기본 인수·overload·named constructor·Array·일반 Move/Drop은 포함하지 않는다. 현재 실행 명령은 [TESTING.md](../../TESTING.md)를 따른다.

[P18 상수 표현식 함수 기본 인수](DEFAULT_ARGUMENTS_STAGE_B_PROPOSAL.md)·[52-production EBNF](GRAMMAR_STAGE_B_DEFAULT_ARGUMENTS.ebnf)·
[두 파일·부정 20사례 수용 fixture](default-arguments-proposal-fixtures/README.md)는 **Accepted / 구현 완료**다.
[구현 기록](DEFAULT_ARGUMENTS_IMPLEMENTATION.md)을 따른다.
선언 module의 상수 default·필수/default 혼합·생략 대응·caller materialization·Source/CFG 검증을 구현했다.
runtime default·parameter 참조·overload·named constructor·일반 Move/Drop은 후속이다. 현재 실행 명령은 [TESTING.md](../../TESTING.md)를 따른다.

[P19 loop·정수 범위 for](RANGE_LOOP_STAGE_B_PROPOSAL.md)·[54-production EBNF](GRAMMAR_STAGE_B_RANGE_LOOP.ebnf)·
[두 파일/부정 18/Runtime 2사례](range-loop-proposal-fixtures/README.md)는 **Accepted / 구현 완료**다. [구현 기록](RANGE_LOOP_IMPLEMENTATION.md)을 따른다.
기존 while·정수 승격·try·P18 default를 연결하는 승인 Stage B 최소 범위다.
단일 bound 평가·immutable binder·until/through·MAX 종료·nested jump·보수적 return 분석을 구현했다.
Array/iterable protocol·Range 값·step/descending·일반 Move/Drop은 후속이다.

[P20 Copy Option postfix exists](EXISTS_STAGE_B_PROPOSAL.md)·[54-production EBNF](GRAMMAR_STAGE_B_EXISTS.ebnf)·
[두 파일/정상 2/부정 20/Runtime 1사례](exists-proposal-fixtures/README.md)는 **Accepted / 구현 완료**다.
Bool·const/default·단일 평가·Source/MIR 검증을 구현했고 P01~P19를 보존했다.
[구현 기록](EXISTS_IMPLEMENTATION.md)·[독립 예제/실행 명령](../../TESTING.md)을 제공한다.
Result exists·flow narrowing·Move/Drop·Array는 후속이다.


[P21 비제네릭 Type Alias](ALIAS_STAGE_B_PROPOSAL.md)·[55-production EBNF](GRAMMAR_STAGE_B_ALIAS.ebnf)·
[두 파일·부정 16사례](alias-proposal-fixtures/README.md)는 **Accepted / 구현 완료**다.
type 위치·forward/import·선언 scope·순환/한도·Source/MIR 검증을 구현했다. P01~P20과 원본을 보존한다.
[구현 기록](ALIAS_IMPLEMENTATION.md)·[독립 예제/실행 명령](../../TESTING.md)을 제공한다.
이 단계에서 후속으로 분류한 generic alias는 Stage D에서 구현했다. newtype·alias constructor/variant head·API leak/export 정책·Array·일반 Move/Drop은 P21 계약의 후속 항목이다.


사용자 승인한 [P22 Copy struct Read 메서드](METHOD_STAGE_B_PROPOSAL.md)·[58-production EBNF](GRAMMAR_STAGE_B_METHOD.ebnf)·
[두 파일·정상 1/부정 20/Runtime 1사례](method-proposal-fixtures/README.md)는 **Accepted / 구현 완료**다.
contextual self·member scope/visibility·receiver-first snapshot·named/default·Source/MIR 검증을 구현했다. P01~P21을 보존한다.
[구현 기록](METHOD_IMPLEMENTATION.md)·[독립 예제/실행 명령](../../TESTING.md)을 제공한다.
change/take·일반 Move/borrow/Drop·init·overload·bound method·Enum method·Array는 후속이다.


사용자 승인한 [P23 Copy struct 생성자 이름 인수](STRUCT_NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md)·[수용 fixture](struct-named-arguments-proposal-fixtures/README.md)는 **Accepted / 구현·검증 완료**다.
P22 문법을 재사용하며 field 대응·가시성·source-order snapshot·const/default·Source/MIR를 구현했다.
[구현 기록](STRUCT_NAMED_ARGUMENTS_IMPLEMENTATION.md)·[독립 예제/명령](../../TESTING.md)을 제공한다.
explicit init·field default·Enum/sum named payload·Array·일반 Move/Drop은 별도 계약으로 남긴다.

[P24 중첩 Copy 패턴·Tuple match](NESTED_PATTERN_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
중첩 Enum/Option/Result·Copy Tuple/Unit 패턴, 불변 binder와 합집합 완전성·도달성 검사, 자원·Source/MIR 검증을 지원한다.
[60-production EBNF](GRAMMAR_STAGE_B_NESTED_PATTERN.ebnf)·[수용 fixture](nested-pattern-proposal-fixtures/README.md)·[구현 기록](NESTED_PATTERN_IMPLEMENTATION.md)·[독립 예제/명령](../../TESTING.md)을 제공한다.
guard·or/range·일반 literal·struct destructuring·Array·Move/Drop은 후속 계약이다.


[P25 Copy match guard](GUARD_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
Bool guard·pattern-success 단일 평가·false continuation·unguarded 합집합 coverage·try·Source/MIR 검증을 지원한다.
[61-production EBNF](GRAMMAR_STAGE_B_GUARD.ebnf)·[수용 fixture](guard-proposal-fixtures/README.md)·[구현 기록](GUARD_IMPLEMENTATION.md)·[독립 예제/명령](../../TESTING.md)을 제공한다.
Array·일반 Move/Drop·guard truth/refinement 증명은 후속 계약이다.


[P26 irrefutable Copy let 구조 분해](DESTRUCTURING_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
Tuple/Unit/single-variant Enum·불변 Copy binder·initializer 단일 평가/snapshot·선언 시점·N3103·Source/MIR 검증을 지원한다.
[62-production EBNF](GRAMMAR_STAGE_B_DESTRUCTURING.ebnf)·[수용 fixture](destructuring-proposal-fixtures/README.md)·[구현 기록](DESTRUCTURING_IMPLEMENTATION.md)·[직접 예제/명령](../../TESTING.md)을 제공한다.
var/const/parameter/for/assignment 구조 분해·Array·일반 Move/Drop은 후속 계약이다.


[P27 가변 Copy var 구조 분해](VAR_DESTRUCTURING_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
Tuple/Unit/single-variant Enum의 mutable Copy binder·직접/기존 경로 대입·initializer 단일 평가/snapshot·Source/Resolved/Checked/MIR 검증을 지원한다.
[62-production EBNF](GRAMMAR_STAGE_B_VAR_DESTRUCTURING.ebnf)·[수용 fixture](var-destructuring-proposal-fixtures/README.md)·[구현 기록](VAR_DESTRUCTURING_IMPLEMENTATION.md)·[직접 예제/명령](../../TESTING.md)을 제공한다.
let/match binder는 immutable이다. const/Array·일반 Move/Drop 등은 후속 계약이다.


[P28 함수 내부 Copy const 구조 분해](CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)는 **Accepted / 구현·검증 완료**다.
Tuple/Unit/single-variant Enum·불변 상수 binder·initializer 한 번 평가·cached component 값·실패 전파·Source/Checked/MIR 검증을 지원한다.
[62-production EBNF](GRAMMAR_STAGE_B_CONST_DESTRUCTURING.ebnf)·[수용 fixture](const-destructuring-proposal-fixtures/README.md)·[구현 기록](CONST_DESTRUCTURING_IMPLEMENTATION.md)·[직접 예제/명령](../../TESTING.md)을 제공한다.
전역 구조 분해·const 함수·Array·일반 Move/Drop은 후속 계약이다.
