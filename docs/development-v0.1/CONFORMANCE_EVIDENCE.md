# Nova 0.1 수용 테스트 근거

[T001–T060 수용 계획](CONFORMANCE.md)의 각 계약을 현재 테스트나 구현에 연결한다. **추가 확인**은 계획에 명시된 범위 중 구현이 남았거나 전용 검증을 찾지 못한 부분이다. 네이티브 실행과 릴리스 산출물의 결과는 검증한 커밋과 대상별로 기록한다. [릴리스 준비 상태](RELEASE_STATUS.md)

| ID | 현재 검증 근거 | 추가 확인 |
|---|---|---|
| T001 | 예약어·문맥 이름과 item import, 기본 타입 이름과 별칭의 Lexer·이름 해석·타입 검사 결과를 대조한다. [Lexer](../../crates/nova-lexer/tests/lexer.rs) · [Parser](../../crates/nova-parser/tests/parser.rs) · [타입 검사](../../crates/nova-typecheck/tests/frontend.rs) | |
| T002 | BOM과 Unicode를 포함한 CRLF 소스의 바이트·UTF-16 위치와 EOF, 손상된 UTF-8을 검사한다. [Lexer](../../crates/nova-lexer/tests/lexer.rs) · [Parser](../../crates/nova-parser/tests/parser.rs) · [변형 입력 검사](../../TESTING.md#제한과-변형-입력-검사) | |
| T003 | 정상 정수·실수 리터럴과 손상된 숫자 토큰을 구분한다. [Lexer](../../crates/nova-lexer/tests/lexer.rs) | |
| T004 | 중첩 보간, 이스케이프, 열린 구분자와 EOF 위치를 검사한다. [Lexer](../../crates/nova-lexer/tests/lexer.rs) | |
| T005 | 중첩 주석의 줄바꿈과 닫히지 않은 주석을 검사한다. [Lexer](../../crates/nova-lexer/tests/lexer.rs) | |
| T006 | 줄바꿈·세미콜론·EOF 구분과 연산자·호출·else 연결을 검사한다. [Lexer](../../crates/nova-lexer/tests/lexer.rs) · [Parser](../../crates/nova-parser/tests/parser.rs) | |
| T007 | 산술 우선순위와 비교 연쇄·대입 사용 오류를 검사한다. [Parser](../../crates/nova-parser/tests/parser.rs) | |
| T008 | 리터럴 문맥과 8종 정수의 최소·최대 경계를 검사한다. [타입 검사](../../crates/nova-typecheck/tests/frontend.rs) | |
| T009 | `int32`에서 `float32`로의 암시 변환을 거부하고 `float64` 변환을 검사한다. [타입 검사](../../crates/nova-typecheck/tests/frontend.rs) | |
| T010 | 오버플로·0으로 나누기·MIN/-1의 중단 위치를 두 프로필에서 검사한다. [Windows 네이티브 테스트](../../crates/nova-cli/tests/native.rs) | |
| T011 | 동일·다중 파일의 이름 해석과 잘못된 import·중복 정의를 검사한다. import 순서가 달라도 모듈의 ID와 호출 대상이 일치하는지 대조한다. [모듈 테스트](../../crates/nova-driver/tests/modules.rs) · [타입 검사](../../crates/nova-typecheck/tests/frontend.rs) | |
| T012 | Bool 조건과 단락 평가, 범위 순회와 루프 정리를 검사한다. [Windows 네이티브 테스트](../../crates/nova-cli/tests/native.rs) · [네이티브 비교](../../crates/nova-cli/tests/native_profiles.rs) | |
| T013 | Unit main으로 Hello를 실행하고 잘못된 진입점을 빌드 전에 차단한다. [CLI 테스트](../../crates/nova-cli/tests/cli.rs) · [설치 검증](../../TESTING.md#릴리스-설치-검증) | |
| T014 | 이름 인자 평가 순서와 생략된 기본 인자 평가 시점을 검사한다. [MIR 테스트](../../crates/nova-mir/tests/mir.rs) [함수 오버로드](../../TESTING.md#함수-오버로드)의 Pareto 동률, 가시성, 제네릭 후보와 메서드 수신자 및 인터페이스 제약을 검사한다. [D11](RELEASE_REVIEW.md)의 일반 함수·인스턴스 메서드와 함수 값 범위에 한정한다. | |
| T015 | 숨겨진 타입의 공개 노출과 비공개 항목 접근을 거부한다. [CLI 테스트](../../crates/nova-cli/tests/cli.rs) · [타입 검사](../../crates/nova-typecheck/tests/frontend.rs) | |
| T016 | 배열·튜플·열거형의 페이로드와 배치, 재귀 타입의 정적 한계를 검사한다. [타입 검사](../../crates/nova-typecheck/tests/frontend.rs) · [배열 이동](../../TESTING.md#배열-이동) | |
| T017 | Option·Result의 타입 추론, `try`의 오류 일치와 정리를 검사한다. [CLI 테스트](../../crates/nova-cli/tests/cli.rs) · [배열을 담은 Result](../../TESTING.md#배열을-담은-result) | |
| T018 | 상수식의 산술, 순환, 평가 예산과 효과 있는 구성을 검사한다. [타입 검사](../../crates/nova-typecheck/tests/frontend.rs) | |
| T019 | 분기·루프에서의 초기화, 전체 실행 경로의 재초기화를 검사한다. [안전성 수용 검사](../../TESTING.md#stage-c-안전성-수용-검사) | |
| T020 | 전체 소유권 이동을 허용하고 이동 후 접근과 일부 필드 이동을 거부한다. [안전성 수용 검사](../../TESTING.md#stage-c-안전성-수용-검사) | |
| T021 | 빌림 충돌과 마지막 사용 후의 변경을 검사한다. [안전성 수용 검사](../../TESTING.md#stage-c-안전성-수용-검사) | |
| T022 | 조기 반환·루프·교체·부분 초기화에서 정리 순서를 검사한다. [Drop 예제](../../tools/tests/fixtures/stage-c/drop-order.nova) · [네이티브 비교](../../crates/nova-cli/tests/native_profiles.rs) | |
| T023 | 추론·단형화·수신자 방식·중복 구현을 검사한다. 패키지 별칭과 동명 인터페이스의 선언을 구분하며, 증명한 구현을 통해서만 다른 패키지의 내부 메서드에 접근한다. [제네릭 함수](../../TESTING.md#제네릭-함수) · [인터페이스와 제약](../../TESTING.md#인터페이스와-제네릭-제약) | |
| T024 | 빌린 클로저 탈출과 소유값을 꺼낸 뒤의 재호출을 거부한다. 여러 반환 지점에서 선택한 람다의 호출·캡처·Drop을 검사한다. 이름 있는 함수와 캡처 없는 람다를 값으로 전달하며 문맥의 타입 추론, 간접 호출 모드와 평가 순서를 검사한다. [람다와 캡처](../../TESTING.md#람다와-캡처-분석) · [캡처 콜백](../../tools/tests/fixtures/stage-d/function-values.nova)의 이름 인자·반복 변경·소유권 이전과 지역 클로저의 직접 호출·반복 전달·다단계 재전달, 탈출 및 중복 이동 거부와 임시·지역 환경의 단일 Drop 시점을 검사한다. | — |
| T025 | 강한·약한 참조 해제 순서와 승격 경합을 검사한다. [Shared·Weak 테스트](../../TESTING.md#shared와-weak의-수명) | |
| T026 | C import·export, 불투명 핸들·콜백, null·길이, 외부 예외 처리 경계를 검사한다. [C 콜백](../../TESTING.md#c-콜백과-컨텍스트) · [외부 예외](../../TESTING.md#외부-예외와-result) | |
| T027 | Windows·Linux x64의 레코드 배치와 C 스칼라 호출을 Clang과 대조한다. [C 호출 규약](../../TESTING.md#c-호출-규약-대조) | |
| T028 | 할당 실패·오버플로·재귀 오류 보고에서 정리 없이 중단하는지 검사한다. [런타임 할당 실패](../../TESTING.md#런타임-할당-실패와-중단) | |
| T029 | 공개 스레드의 캡처 이전·종료 대기·오류 정리와 `Atomic<T>`의 순서·동시 갱신을 검사한다. `Mutex<T>`의 조기 반환·재잠금과 스레드에 종속된 가드의 배타적 뷰 수명을 확인한다. [스레드 런타임](../../TESTING.md#스레드-런타임) | — |
| T030 | 호출, 소유값 정리, 호출자 변경에 대한 `pure` 제한을 검사한다. [pure 검증](../../TESTING.md#pure-함수와-외부-상태) [D14](RELEASE_REVIEW.md)에 따라 [MIR 패닉 위험](../../crates/nova-mir/src/effects.rs)을 검사하고 noPanic 선언은 후속 버전으로 보류한다. | |
| T031 | 잠금·오프라인 해석, 체크섬, 종속성 충돌, 캐시 복구와 동시 쓰기를 검사한다. [잠금 테스트](../../crates/nova-driver/tests/lock.rs) · [Git 캐시 테스트](../../crates/nova-driver/tests/git.rs) | |
| T032 | 종료 코드·check 실행 범위·인수·표준 스트림·clean의 보존 범위를 검사한다. [CLI 테스트](../../crates/nova-cli/tests/cli.rs) · [표준 입출력](../../TESTING.md#표준-입력출력) | |
| T033 | 기본 타입·배열·문자열·Option·Result와 시스템 API를 검사한다. `List<T>`와 `Array<T>`의 타입 동일성 및 원소 소유권을 검증한다. [배열과 List](../../TESTING.md#배열-구문과-타입-검사) · [기본 타입 메서드](../../TESTING.md#기본-타입-메서드) · [표준 라이브러리 계획](STDLIB_API.md) · [조건부 배열 뷰](../../examples/array_get.nova)의 경계·빌림·원소 해제를 검사한다. [Map](../../examples/map.nova)의 내장 키, 교체·삭제, 소유권 이전과 읽기 전용 콜백 순회를 검사한다. [구조체 키](../../examples/map_keys.nova)는 Hash/Equality 구현, 충돌 처리와 키 해제를 검증한다. [Iterable 제약](../../examples/iterable.nova)으로 배열, Span, Map과 사용자 정의 컬렉션을 순회한다. [D15·D23](RELEASE_REVIEW.md)의 읽기 전용 순회 계약을 적용한다. | |
| T034 | 포맷 반복, UTF-16 편집, 버전 순서, HTML 이스케이프와 LSP 요청 취소를 검사한다. 반환 람다의 분기별 매개변수, 지역 람다의 중첩 캡처 및 이름 인자, 지역 변수의 캡처 모드 보존과 최상위 함수 매개변수 변경 시 별칭 호출의 이름 인자 갱신을 검사한다. 타입 이름 변경은 생성자·패턴·제약 및 제네릭 이름 가림을 검사한다. 메서드는 수신 타입을 구별하고 인터페이스 선언·구현·제약 호출의 일괄 변경과 충돌 거부를 검사한다. 최상위 함수 이름 변경은 열린 파일과 닫힌 파일, 로컬 패키지, 별칭 보존과 충돌을 검증한다. [편집기 언어 서버](../../TESTING.md#편집기-언어-서버) · [공개 API 문서](../../TESTING.md#공개-api-문서) | — |
| T035 | 코드, 바이트 범위, 부가 진단, JSON 이스케이프, 오류 단계와 종료 코드를 검사한다. [CLI JSON 진단](../../TESTING.md#cli-json-진단) · [CLI 테스트](../../crates/nova-cli/tests/cli.rs) | |
| T036 | 두 최적화 프로필의 실행 결과와 정리 순서를 대조하고 fast-math 기본값을 검사한다. [네이티브 비교](../../crates/nova-cli/tests/native_profiles.rs) · [LLVM 테스트](../../crates/nova-codegen-llvm/tests/emission.rs) | |
| T037 | 호스팅 어댑터를 0.1의 후속 범위로 기록한다. [D27](DECISIONS.md) | |
| T038 | 두 x64 네이티브 대상에서 오프라인 빌드·실행·설치를 검사하고 지원 대상을 출력한다. [CI](../../.github/workflows/ci.yml) · [릴리스 설치 검증](../../TESTING.md#릴리스-설치-검증) | |
| T039 | 이전 후보와 프로그램 출력, 거부된 입력, 잠금 파일과 캐시를 대조한다. Windows·Linux에서 ABI 1·2 오브젝트와 런타임을 교차 연결하고 실패 심벌까지 검사한다. [호환성 검사](../../TESTING.md#컴파일러-호환성-비교) | — |
| T040 | 입력 깊이·개수·오류 예산·MIR 구조 변형에 대한 진단과 종료를 검사한다. [제한과 변형 입력](../../TESTING.md#제한과-변형-입력-검사) | |
| T041 | 양 끝에서 분할한 뷰, 자식 범위 비중첩과 부모·소유자 수명을 검사한다. [안전성 수용 검사](../../TESTING.md#stage-c-안전성-수용-검사) · [Windows 네이티브 테스트](../../crates/nova-cli/tests/native.rs) | |
| T042 | UTF-8 바이트·스칼라·확장 그래핌 수, [Unicode 18.0.0 경계 853개 사례](../../crates/nova-cli/tests/graphemes.rs), 바이트 경계 오류, 검증 실패 시 원본 소유권을 검사한다. [UTF-8 검증](../../TESTING.md#utf-8-문자열-조회와-연결) | — |
| T043 | 정수 checked·wrapping, 파싱 경계, NaN·음의 0의 출력을 검사한다. [기본 타입 메서드](../../TESTING.md#기본-타입-메서드) · [Windows 네이티브 테스트](../../crates/nova-cli/tests/native.rs) | |
| T044 | 알 수 없는 파일·잘못된 UTF-8 경계·EOF 레이블을 검사한다. [소스 테스트](../../crates/nova-source/src/lib.rs) · [진단 테스트](../../crates/nova-diagnostics/src/lib.rs) | |
| T045 | 소스 분석 캐시와 오브젝트 캐시의 변경 감지, 캐시 비활성화 때의 동등성을 검사한다. [소스 캐시](../../TESTING.md#소스-분석-캐시) · [오브젝트 메타데이터 테스트](../../crates/nova-driver/tests/artifact.rs) | |
| T046 | 잘못된 CFG·호출·타입·정리를 담은 MIR 변형을 거부한다. 직렬 빌드와 여덟 병렬 빌드의 MIR 텍스트·그래프가 일치하는지 검사한다. [MIR 테스트](../../crates/nova-mir/tests/mir.rs) | |
| T047 | 열거형·Bool·튜플의 중첩 패턴, guard와 도달 가능성을 검사한다. [타입 검사](../../crates/nova-typecheck/tests/frontend.rs) · [중첩 패턴 검사](../../TESTING.md#p24-중첩-copy-패턴tuple-match) | |
| T048 | 생성자 필드 누락·중복 초기화·self 탈출과 부분 초기화 정리를 검사한다. [명시적 생성자](../../TESTING.md#명시적-생성자) | |
| T049 | 읽기·쓰기·EOF·권한·파일 정리·Unicode 경로와 표준 스트림을 검사한다. [파일 I/O](../../TESTING.md#파일-열기와-닫기) · [표준 입출력](../../TESTING.md#표준-입력출력) | |
| T050 | 실행 중 벽시계가 뒤로 이동할 때 단조 경과 시간이 증가하는지 확인한다. 벽시계 표현, 시드·시스템 난수, 환경 변수 누락·빈 값도 검사한다. [시계](../../TESTING.md#시계와-경과-시간) · [난수](../../TESTING.md#운영체제-난수) · [환경 변수](../../TESTING.md#환경-변수-조회) | — |
| T051 | 토큰 복원, 포맷 반복, 고정 시드 프로그램의 포맷 및 최적화 전후 결과를 대조한다. [Lexer 테스트](../../crates/nova-lexer/tests/lexer.rs) · [네이티브 비교](../../crates/nova-cli/tests/native_profiles.rs) | |
| T052 | Cold·warm·캐시 미사용 시간, 도구·호스트 정보와 Linux 최고 RSS, Windows 최대 작업 집합 크기를 기록한다. [성능 기준 측정](../../TESTING.md#성능-기준-측정)의 두 호스트별 49개 지표에서 후보 3회 중앙값이 기준 3회 최댓값을 초과하면 재검토한다. [경계 및 원본 검증](../../tools/tests/compare-benchmarks.test.mjs) | |
| T053 | C 콜백, 정수·포인터 캐스트 제한과 정렬 오류를 검증한다. 배열 복사·용량 확장에서 포인터 값의 보존, 할당 실패와 Shared 수명을 검사한다. [ASan 검사](../../tools/tests/stage-c-asan.sh) · [런타임 중단](../../TESTING.md#런타임-할당-실패와-중단) · [C 포인터](../../TESTING.md#c-포인터와-불투명-핸들) · C·C++ 호스트 UBSan, 배열과 Shared의 Miri 검사 및 작업 스레드의 TSan 검사 [실행 스크립트](../../tools/tests/runtime-safety.sh) | |
| T054 | 변형 입력의 실패 조건, 실행 시간 초과, 재현용 소스와 시드를 보존한다. [변형 입력 검사](../../tools/tests/fuzz.mjs) · [수용 fixture](CONFORMANCE.md) | |
| T055 | 공개 시그니처·모드·효과, 비공개 항목 제외와 문서 예제 진단을 검사한다. [공개 API 문서](../../TESTING.md#공개-api-문서) | |
| T056 | allow·warn·deny와 미사용·가리기 진단, 안전한 수정과 수정 거부를 검사한다. [린트 규칙](../../TESTING.md#린트-규칙) | |
| T057 | 동적 인터페이스 객체·Pin·레지스트리·자기 호스팅 등을 0.1 후속 범위로 기록한다. [D27](DECISIONS.md) · [로드맵](ROADMAP.md#backlog-경계) | |
| T058 | [매니페스트](../../crates/nova-driver/tests/manifest.rs)와 [캐시](../../crates/nova-driver/tests/artifact.rs)의 크기·스키마·경로·체크섬과 [오브젝트 헤더](../../crates/nova-codegen-llvm/src/object.rs)를 검사한다. Linux의 디렉터리 교체와 Windows의 작업 중 이름 변경을 검사한다. [두 호스트의 실행 테스트](../../crates/nova-cli/tests/native_profiles.rs)에서 다른 정상 오브젝트와 그 체크섬으로 교체한 기록을 외부 해시로 거부하고 원래 프로그램을 다시 빌드해 출력을 확인한다. [신뢰 조건](../../TESTING.md#패키지-오브젝트-캐시)에 따라 기준 해시를 별도로 보호해야 한다. 고정하지 않은 캐시는 신뢰한 경로에서만 사용하며 작성자 신원을 인증하지 않는다. | |
| T059 | 두 호스트에서 아카이브 체크섬과 압축 해제 후 실행, 설치·제거를 검사한다. [후보 검증](../../tools/tests/release-evidence.mjs)에서 커밋과 버전·ABI를 대조한다. [릴리스 검증 기록](RELEASE_STATUS.md)에 bf8d08b의 두 아카이브와 새 러너의 실행 결과, 성능 재검토와 제한을 고정했다. [CI](../../.github/workflows/ci.yml) | |
| T060 | 문서 번호, 결정, Stage, 링크, fixture의 연결을 기계적으로 검사한다. [문서 검증 결과](VALIDATION.md) · [결정 기록](DECISIONS.md) [승인 범위](RELEASE_REVIEW.md)와 매니페스트의 일치 여부를 검사한다. | |
