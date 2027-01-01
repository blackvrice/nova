# 진행 기록

Step 1 · 2ff285a에서 cargo test --workspace --locked --offline --no-fail-fast 실행. Windows 941 PASS, 실패 0. Step 2 · 요구사항과 단계별 계획 등록. 다음 V3-MEM-002-A.

## Step 3 · V3-MEM-002-A 완료, B 진행 중

- crates/nova-mir/src/validate.rs와 lib.rs에서 뷰 분석의 역방향 방문, 종료 집합 재계산과 통계 API를 구현했다. 기존 스칼라 함수 생략 경로는 유지했다. crates/nova-mir/tests/mir.rs의 수치와 crates/nova-cli/tests/cli.rs의 분기·루프 판정은 [메모리 기록](MEMORY_SAFETY.md)에 있다.
- [성능 측정](PERFORMANCE.md) 도구는 tools/tests/bench-view-loans.mjs다. 기준 0.2.0과 후보의 Windows 단일 입력만 대조했다.
- STD-005-A 완료. crates/nova-typecheck/src/primitives.rs에서 Result 판별을 확장했다. 기존 MIR과 런타임 태그를 재사용하며 신규 ABI와 외부 의존성이 없다.
- V3-EX-A의 [예제 8개](../../examples/v03/README.md)를 crates/nova-cli/tests/native_profiles.rs에서 debug와 release로 실행했다. 정식 판본 변경은 없다.

## 최종 검증

| 대상 | 결과 | 명령 또는 환경 |
|---|---|---|
| Windows x64 MSVC | PASS 942 | cargo test --workspace --locked --offline --no-fail-fast |
| Linux x64 GNU | PASS 947 | 같은 명령, 네트워크를 끈 nova-verify:llvm-21.1.8 컨테이너 |
| 두 호스트 네이티브 | PASS 각 5 | cargo test -p nova-cli --test native_profiles --offline --locked -- --ignored, Linux는 --test-threads=1 추가 |
| Windows 형식·빌드·정적 검사 | PASS | cargo fmt --all -- --check, cargo check --workspace --locked --offline, cargo clippy --workspace --all-targets --locked --offline -- -D warnings |
| 변경된 예제·구판 판본별 출력·패키지 이관 | PASS | native_profiles에서 검증한 범위 |
| 구판 바이너리 전체 비교·설치·나머지 ignored 시험·PERF-020 전체 | NOT RUN | 기존 릴리스 결과를 재사용하지 않는다 |

중간 실패는 예제의 예약어 view, 측정 입력의 0.1 print 정수 인수, 수정 중의 BasicBlock 타입명 오류였다. 각각 window, 명시적 toString(), BasicBlockData로 수정 후 재실행했다. Windows 증분 캐시의 하드 링크 경고는 파일 복사로 대체됐으며 최종 시험 실패는 0건이다.

## 다음 시작점

V3-MEM-002-B에서 crates/nova-mir/src/captures.rs와 validate.rs의 캡처·탈출 및 부분 초기화 경계를 대조한다. 다음으로 TYPE-005 제약 순환, ERR-002 정리 순서, LANG-006 defer와 using을 진행한다. [미완료 목록](RELEASE_CHECKLIST.md)은 별도 승인 없이 줄이지 않는다.

## Step 3~4 · 282a541 이후

V3-MEM-002-B와 V3-TYPE-005-A 완료. crates/nova-mir/src/captures.rs의 전파 방식을 변경하고 crates/nova-typecheck/src/generics.rs와 interfaces.rs에 제약 진단을 추가했다. [메모리](MEMORY_SAFETY.md)와 [타입](TYPE_SYSTEM.md) 문서에 시험 범위를 기록했다. crates/nova-cli/tests/cli.rs와 native_profiles.rs에 회귀 시험과 [18번 예제](../../examples/v03/18_generic_collection.nova)를 연결했다. tools/tests/bench-view-loans.mjs로 [Windows 측정](PERFORMANCE.md)을 수행했다.

- PASS · cargo fmt --all -- --check, cargo check --workspace --locked --offline, cargo clippy --workspace --all-targets --offline --locked -- -D warnings, Windows release 빌드.
- PASS · 위와 같은 전체 시험 명령으로 Windows 942건, Linux 947건. 별도 native_profiles는 각각 5건이며 0.3 예제 9개의 debug와 release 출력을 포함한다. 최종 실패 0건.
- NOT RUN · 신규 설치 패키지, 두 플랫폼 전체 성능 비교, 구판 전체 바이너리 대조, 나머지 ignored 시험. 배포 판본은 유지한다.
- 다음 V3-TYPE-005-B. 중첩 타입 추론과 공개 서명 안정화 후 ERR-002의 부분 생성 실패·try 정리와 LANG-006을 진행한다.

## Step 4~5 · e7c6cb2 이후

V3-TYPE-005-B, V3-ERR-002-A, V3-ERR-002-B의 이번 시험 범위를 완료했다. [타입 추론](TYPE_SYSTEM.md)은 crates/nova-typecheck/src/lib.rs와 generics.rs에 구현했다. crates/nova-cli/tests/cli.rs, crates/nova-typecheck/tests/frontend.rs, examples/v03의 10·18번 소스와 기대 출력을 보강했다. 자원 정리는 [기존 구현과 신규 예제](RESOURCE_MANAGEMENT.md)로 검증했으며 ABI를 변경하지 않았다. tools/tests/bench-view-loans.mjs의 --arrays와 [측정 기록](PERFORMANCE.md)을 추가했다.

- PASS · Windows workspace 944건, Linux workspace 949건. 각 호스트 native_profiles 5건과 [구판 출력 표본](COMPATIBILITY.md), 명시적 init과 오류 전파 예제의 debug·release 실행 통과. Windows fmt, check, Clippy와 release 빌드도 통과했다.
- 중간 실패 · 빌린 배열을 소유 반환한 시험이 N4202로 거부됐다. 거부 사례로 고정하고 정상 문맥 추론은 Option 반환으로 분리했다. Linux 첫 실행은 Docker 연결 종료, 두 번째는 링커 신호 11로 끝났다. 네트워크를 끈 동일 이미지에서 빌드와 테스트 병렬 수를 각각 2로 제한해 처음부터 재실행했다. 최종 실패 0건.
- NOT RUN · PERF-020 전체 14건의 해소 여부, 전체 구판 바이너리 대조, 설치 배포 검증, 나머지 ignored 시험. 새 배열 측정은 별도 순회에서 초과했고 통합 순회에서 기준 이내였다. 성능 개선은 확정하지 않았다.
- 다음 V3-LANG-006-A. defer와 using은 미구현이다. 표준 라이브러리, 통합 예제, 성능과 설치 검증 등 [릴리스 조건](RELEASE_CHECKLIST.md)이 남아 있다.

## V3-LANG-006-A · 3b53ad9 이후

[자원 관리](RESOURCE_MANAGEMENT.md)의 using과 defer를 파서, AST, HIR, 타입 검사 및 MIR에 연결했다. 확장 모드의 직접 호출과 명시적 take만 지원한다. 런타임 ABI 및 기본 언어 판본은 유지했다.

- PASS · Windows workspace 945건. 예제 12 추가 후 native_profiles의 productivity_examples 시험을 다시 실행해 debug·release 예제 묶음과 실제 파일 인수 경로를 검증했다. fmt, Clippy, diff 검사 통과.
- 중간 실패 · 기본 판본 시험에서 println을 제거했다. Windows 경로 권한 및 링크 오류는 일반 Windows 환경에서 재검증했다. 격리된 예제 시험에서 입력 파일을 찾지 못한 문제는 파일 경로를 인수로 전달하는 별도 실행으로 수정했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능 회귀와 설치 검증.
- 다음 V3-LANG-006-B · 빌림 캡처 수명과 등록 뒤 읽기 실패 경로. 전체 0.3.0 릴리스 조건은 아직 충족하지 않았다.

## V3-LANG-006-B · 4c36447 이후

nova-typecheck의 블록별 빌림 검사와 nova-mir의 원본 위치 전달을 연결했다. [자원 관리](RESOURCE_MANAGEMENT.md)에 지역 구조체 한 개의 읽기 빌림과 예제 12의 임시 파일 조건을 명시했다. 언어 판본과 ABI는 유지했다.

- PASS · Windows workspace 945건, native_profiles의 productivity_examples debug·release, fmt, Clippy, diff 검사. 전체 시험 시작 뒤 추가한 중첩 읽기, 필드 변경, 이미 이동한 값 관련 검사는 lexical_cleanup 시험을 별도 재실행해 통과했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능 및 설치 검증.
- 다음 V3-ERR-002-C · primitives.rs에 Option과 Result 판별 메서드가 있다. 7.4의 값 추출과 기본값 API를 점검한다.

## V3-ERR-002-C · 655202f 이후

[기본값 추출](RESOURCE_MANAGEMENT.md)을 타입 검사와 MIR에 추가했다. 즉시 평가와 지연 호출, 소유 페이로드의 명시 이전을 구분한다. 첫 실행에서 선택되지 않은 소유 기본값이 블록 종료까지 남아 호출 합류 시 임시를 정리하도록 수정했다.

- PASS · Windows workspace 946건, native_profiles의 productivity_examples debug·release, fmt, Clippy, git diff 검사. 수신자를 변경하는 인수 사례를 추가한 뒤 예제 09 두 프로필과 sum_defaults CLI 시험을 별도로 다시 실행했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능 회귀와 설치 검증.
- 다음 V3-ERR-002-D · 강제 추출과 panic 경로의 진단 및 위험 요약. Result의 지연 함수에 오류 인수를 넘기는 형태는 이번 범위에 포함하지 않았다.

## V3-ERR-002-D · 1fe04b2 이후

[강제 추출과 진단](RESOURCE_MANAGEMENT.md)을 타입 검사, MIR 분기와 위험 전파, LLVM 및 런타임에 연결했다. 예제 09에서 소유 값과 오류를 옮겨 한 번씩 해제한다.

- PASS · Windows workspace 947건, native_profiles의 productivity_examples debug·release, native의 forced_extraction 실패 사례 5개 × 2개 프로필, fmt, Clippy, git diff 검사. 추가로 성공한 expect의 메시지 식이 한 번 실행되고 메시지 자체는 출력되지 않음을 release에서 확인했다.
- 중간 실패 · 네이티브 시험과 전체 시험이 nova.exe를 동시에 사용해 Windows가 교체를 거부했다. 네이티브 시험 종료 뒤 순차 재실행했다. 추가 확인용 0.1 표본에서 정수 print를 문자열 보간으로 수정했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 구 런타임 교차 링크, 전체 성능과 설치 검증.
- 다음 V3-ERR-002-E · Option.map과 Result.map·mapErr의 타입 검사 및 분기별 호출·소유권 이전.

## V3-ERR-002-E · 22f51e9 이후

[map·mapErr](RESOURCE_MANAGEMENT.md)의 콜백 서명과 결과 타입을 검사하고 MIR의 분기별 호출, 소유 페이로드 이전과 정리를 구현했다. 콜백은 단일 Read 인수로 한정한다. 런타임과 ABI 변경은 없다.

- PASS · Windows workspace 948건, native_profiles의 productivity_examples debug·release, fmt, Clippy, git diff 검사. 별도 debug 표본에서 Result<bool,int>의 오류를 string으로 변환하고 Option을 반환하는 map의 중첩을 확인했다.
- 중간 실패 · 이동 후 사용 시험에서 같은 이름이 있는 두 함수의 출력문을 동시에 치환해 다른 타입의 필드 오류가 먼저 발생했다. 해당 소유자를 옮긴 함수에만 위반문을 삽입하도록 시험을 수정하고 N4101을 확인했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 V3-ERR-002-F · andThen과 orElse의 결과 타입 및 분기 합류.

## V3-ERR-002-F · dfb39d9 이후

[andThen·orElse](RESOURCE_MANAGEMENT.md)의 반환 계열과 보존할 타입을 검사하고 기존 map 분기에 콜백 결과를 직접 기록하는 경로를 추가했다. 런타임과 ABI 변경은 없다.

- PASS · Windows workspace 948건, native_profiles의 productivity_examples debug·release, fmt, Clippy, git diff 검사. 연속 호출 예제를 보강한 뒤 예제 09의 두 프로필과 CLI sum_ 시험 4건을 별도 재실행했다. 추가 debug 표본에서 소유 입력을 읽은 뒤 한 번 정리하고 andThen→orElse→andThen으로 연결하는 경로를 확인했다.
- 중간 실패 · 초기 편집에서 반환 타입 검사가 잘못된 분기에 들어가 빌드 오류를 수정했다. 연속 호출 예제에서 오류 타입을 결정할 수 없는 Result::Success 람다가 N2103으로 거부되어 목적 타입을 명시했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 V3-ERR-002-G · filter·okOr·ok·err의 분기와 소유권 처리.

## V3-ERR-002-G · 05227d4 이후

[7.4 API 표](STDLIB_API_MATRIX.md)와 [예제 09](../../examples/v03/09_option_result.nova)에 Option.filter·okOr 및 Result.ok·err를 반영했다. 기존 MIR의 변형 검사와 임시 정리를 재사용하며 런타임 및 ABI 변경은 없다.

- PASS · Windows workspace 949건, CLI sum_ 5건, native_profiles의 productivity_examples debug·release, fmt, Clippy, git diff 검사. 별도 release 표본에서 문자열 오류 추출, int64 오류 문맥, 문자열 필터를 확인했다.
- 중간 실패 · 추가 표본의 string == string이 N2101로 거부되어 조건식을 !s.isEmpty()로 바꿨다. 문자열 동등성 규칙은 변경하지 않았다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 및 전체 호환 검증. 7.4 API 구현과 릴리스 승인 여부는 구별한다.
- 다음 STD-004-A · Core Prelude 이름 해석과 명시 import 충돌 검증.

## STD-004-A · Core Prelude

- 지역 선언과 명시 use를 먼저 찾고 소스 판본에 허용된 기본 함수를 선택한다. 비공개 타입과 없는 항목의 별칭이 print 또는 Option으로 해석되는 경로를 차단했다.
- PASS · Windows workspace 953건(신규 4건 포함), native_profiles productivity_examples debug·release, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 및 전체 호환 검증.
- 다음 STD-004-B · 모듈 단위 use와 한정 호출.

## STD-004-B · 모듈 단위 use와 한정 호출

- 단일 모듈과 별칭을 의존 그래프에 포함하고 프로젝트 모듈의 직접 선언을 해석한다. 편집기에서 함수 이름 변경 시 한정 호출의 접두사를 보존한다.
- PASS · Windows workspace 954건, qualified_module 네이티브 debug·release 출력 16. 이후 편집기 수정 후 LSP 20건과 Clippy 재검증. fmt와 git diff 검사 통과.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능과 설치 검증.
- 다음 STD-005-A · 문자열 기본 조회와 Unicode 경계 검증.

## STD-005-A · 문자열 기본 조회

- length는 scalarLength와 같은 uint64 결과를 사용한다. isBlank는 빈 문자열과 Unicode 공백을 판정하며 chars는 원본과 독립된 Array<char>를 만든다.
- PASS · Windows workspace 954건, native_profiles의 unicode_string_queries Debug·Release, CLI utf8_string_methods 보강 후 재실행, 런타임 내보내기 검사, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 이전 컴파일러와의 교차 링크 및 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-B · contains, startsWith, endsWith와 빈 패턴 처리.

## STD-005-B · 문자열 포함·접두사·접미사 검색

- contains, startsWith, endsWith의 타입 검사와 MIR 검증, LLVM 호출 및 런타임을 연결했다. 빈 패턴, 결합 문자, 대소문자, NUL, 임시 문자열 등 11개 입력 쌍을 검증했다.
- PASS · Windows workspace 954건, native_profiles의 unicode_string 2건 Debug·Release, 런타임 내보내기 검사, fmt, Clippy, git diff 검사.
- 중간 실패 · Windows 링크 단계에서 LNK1181이 발생했다. 시험 폴더에 긴 스레드 이름 대신 프로세스 번호와 일련번호를 사용한 뒤 두 시험이 통과했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 이전 컴파일러와의 교차 링크 및 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-C · indexOf, lastIndexOf, count.

## STD-005-C · 문자열 일치 위치와 횟수

- indexOf와 lastIndexOf는 스칼라 위치를 Option<uint64>로 반환한다. count는 비중첩 일치를 센다. 빈 패턴은 모든 스칼라 경계에서 일치한다.
- PASS · Windows workspace 954건, native_profiles unicode_string 3건 Debug·Release, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-D · 대소문자 변환, 공백 제거, 자소 단위 뒤집기.

## STD-005-D · 단항 문자열 변환

- toUpper, toLower, trim, trimStart, trimEnd, reverse를 구현했다. 다국어 대소문자 확장, Unicode 공백 제거, 이모지와 결합 문자의 자소 경계 보존, 임시 문자열의 변환을 검증했다.
- PASS · Windows workspace 954건, native_profiles unicode_string 4건 Debug·Release, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-E · 문자열 치환 및 반복.

## STD-005-E · 문자열 치환과 반복

- replace, replaceFirst, repeat를 구현했다. 빈 패턴과 겹치는 일치, NUL, 임시 문자열, 0회 반복을 검증했다. 두 종류의 길이 초과와 치환·반복의 할당 실패를 별도 프로세스에서 확인했다.
- PASS · Windows workspace 954건(런타임 오류와 ABI 검사 포함), native_profiles unicode_string 5건 Debug·Release, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-F · split과 lines 및 문자열 배열의 소유권 검증.

## STD-005-F · split과 lines

- 문자열 필드를 독립적으로 소유하는 Array<string>을 반환한다. 연속·후행·빈 구분자, LF와 CRLF, 단독 CR, 임시 문자열과 배열 이전을 확인했다. 원본을 해제한 뒤 필드가 유지되고 마지막 배열 참조를 해제하면 남은 문자열 할당이 0개임을 시험했다.
- PASS · Windows workspace 955건, native_profiles unicode_string 6건 Debug·Release, 런타임 ABI, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-G · splitOnce의 선택적 튜플과 소유권.

## STD-005-G · splitOnce

- 첫 구분자를 기준으로 독립적인 두 문자열을 Option<(string, string)>으로 반환한다. 누락, 빈 구분자, NUL, 다국어, 임시 원본과 개별 해제를 검증했다.
- 중간 실패 · 소유 필드의 패턴 분리가 N4103으로 거부됐다. 튜플 필드 접근으로 실행 시험을 수정하고 기존 거부 규칙을 CLI 회귀 시험에 추가했다.
- PASS · Windows workspace 957건, native_profiles unicode_string 7건 Debug·Release, 런타임 ABI, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-H · join.

## STD-005-H · 문자열 배열 결합

- separator.join(fields)는 배열을 빌려 독립적인 string을 만든다. 빈 배열, 빈 필드, 임시 배열, 원본 수정, NUL, 다국어 구분자와 split 왕복을 검증했다. 결과 길이 계산 함수의 합산 초과와 join 호출의 할당 실패를 별도 프로세스에서 확인했다.
- PASS · Windows workspace 957건, native_profiles unicode_string 8건 Debug·Release, 런타임 ABI 및 오류 처리, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-I · substring과 slice.

## STD-005-I · 스칼라 범위와 길이 기반 부분 문자열

- slice(start, end)와 substring(start, count)를 구현했다. 270개 범위 조합의 결과와 해제를 검증하고 byte 경계 오류, 결합 문자, NUL, 덧셈 초과, 임시 원본을 확인했다.
- 중간 실패 · 임시 Result의 문자열을 바로 unwrap한 시험이 N2101로 거부됐다. 명시적으로 (take nul).unwrap()을 사용했다.
- PASS · Windows workspace 958건, native_profiles unicode_string 9건 Debug·Release, 런타임 ABI, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-J · padLeft와 padRight.

## STD-005-J · 문자열 패딩과 toString

- padLeft, padRight에 최소 스칼라 너비와 선택적인 char 채움을 지원한다. 문자열의 toString을 추가하고 기존 정수 보간과 구분해 문서화했다. 다국어 채움, 결합 문자, NUL, 너비 초과와 할당 실패를 검증했다.
- PASS · Windows workspace 958건, native_profiles unicode_string 10건 Debug·Release, 런타임 ABI 및 오류 처리, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-K · UTF-8 변환과 유효성 검사. format 구현은 후속 작업이다.

## STD-005-K · UTF-8 인코딩과 유효성 검사

- toUtf8은 독립된 Array<uint8>을 반환하고 string::isValidUtf8은 입력 배열을 빌려 검사한다. fromUtf8과의 왕복, 원본 보존, 최대 스칼라, NUL, 잘린 시퀀스와 잘못된 바이트의 오류 위치를 검증했다.
- PASS · Windows workspace 959건, native_profiles unicode_string 11건 Debug·Release, 런타임 ABI, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-L · 문자열 format.

## STD-005-L · 동적 문자열 서식

- format은 문자열 배열을 빌려 순서대로 {}를 채우며 {{와 }}를 지원한다. 잘못된 토큰, 인자 부족과 초과를 UTF-8 바이트 위치로 보고한다. 원본 배열 변경, 임시 입력, 정수 보간, 잘못된 서식과 할당 실패를 검증했다.
- PASS · Windows workspace 959건, native_profiles unicode_string 12건 Debug·Release, 런타임 ABI 및 오류 처리, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-M · StringBuilder 버퍼와 기본 연산.

## STD-005-M · StringBuilder 기본 연산

- Unicode 스칼라 버퍼를 도입하고 new, append, appendLine, appendChar, reserve, length, capacity, clone, toString을 구현했다. 32회 추가 시 예약 버퍼가 재사용되고 복제 후 변경 시 분리되는지 검사했다. 일반 대입은 이동이므로 복제 시험에 clone()을 사용하고 N4101 거부 시험을 추가했다.
- PASS · Windows workspace 961건, native_profiles unicode_string 13건 Debug·Release 및 함수 경계 시험 추가 후 builder 2건 재확인, 런타임 ABI와 용량 초과, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-005-N · 삽입, 삭제, 초기화.

## STD-005-N · StringBuilder 편집

- insert, remove와 clear를 구현했다. 스칼라 위치·개수 49개 조합을 참조 벡터와 비교하고 예약 버퍼 재사용, 공유 후 수정, 길이 초과 시 내용 보존, change 매개변수를 검증했다.
- PASS · Windows workspace 962건, native_profiles unicode_string 15건 Debug·Release, 런타임 ABI, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 V3-NUM-A · 고정 폭 정수 경계.

## V3-NUM-A · V3-NUM-B · 수치 타입 경계

- 고정 폭 정수 8종과 실수 2종의 minValue, maxValue 및 실수 epsilon을 MIR 상수로 구현했다. 별칭, 최대·최소 리터럴, 파싱과 산술, 인수 개수 및 반환 타입 오류를 검증했다.
- PASS · Windows workspace 963건, native_profiles _limits 2건 Debug·Release, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux, 나머지 ignored 시험, 성능·설치 검증.
- 다음 V3-NUM-C · 실수 유한성 검사 및 반올림 계열.

## V3-NUM-C · 실수 분류와 반올림

- float32와 float64의 isFinite, floor, ceil, round, trunc, fract를 구현했다. 두 부호의 중간값, 음의 0, 최대 유한값, 무한대, NaN, 인수 개수 및 결과 타입을 검사했다.
- PASS · Windows workspace 964건, native_profiles float_ 2건 Debug·Release, LLVM emission p09_ 2건(Windows COFF 및 Linux ELF O0·O2), fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux의 libm 링크 및 실행, 나머지 ignored 시험, 성능·설치 검증. Linux 링크 순서 보완 후 fmt와 Clippy를 재검사했다.
- 다음 V3-NUM-D · 정수 checkedDiv 및 포화 연산.

## V3-NUM-D · 정수 checkedDiv 및 포화 산술

- 8개 정수 타입의 checkedDiv와 saturatingAdd/Sub/Mul 구현. LLVM 나눗셈 전에 무효 제수를 1로 치환하고 오류 결과는 none으로 선택한다. MIR에서 wrapping 및 saturating 나눗셈은 거부한다.
- PASS · Windows workspace 965건, Debug·Release native_profiles integer_checked 각 80쌍 × 4연산, LLVM emission p07_ 2건(COFF·ELF O0·O2), fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux 실행, 나머지 ignored 시험, 성능·설치 검증.
- 다음 V3-NUM-E · 정수 비트 연산.

## V3-NUM-E · 정수 비트 연산

- 8개 정수 타입에서 비트 개수와 연속 0 개수, 좌우 회전, 바이트 순서 반전을 구현했다. 회전량과 개수 타입은 uint64다. MIR 검증에서 잘못된 입력 및 회전량 타입을 거부한다.
- PASS · Windows workspace 967건, Debug·Release native_profiles integer_bit 각 2,016개 결과를 Rust 정수 메서드와 비교, emission p07_ 2건(COFF·ELF O0·O2), fmt, Clippy, git diff 검사. Clippy가 지적한 시험의 불필요한 else 제거 후 MIR 단위 시험과 Clippy를 재실행했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux 실행, 나머지 ignored 시험, 성능·설치 검증.
- 다음 V3-NUM-F · 절댓값과 부호.

## V3-NUM-F · 절댓값과 부호

- 정수 abs는 같은 폭의 부호 없는 크기를 반환한다. sign은 정수와 실수의 입력 타입을 유지하며 실수의 부호 있는 0과 NaN을 처리한다.
- PASS · Windows workspace 968건, native_profiles numeric_sign Debug·Release 각 98개 출력, emission p07_ 및 p09_ 4건(COFF·ELF O0·O2), 잘못된 MIR 피연산자 거부, fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux 실행, 나머지 ignored 시험, 성능·설치 검증.
- 다음 V3-NUM-G · min, max, clamp.

## V3-NUM-G · min, max, clamp

- 숫자 10종에서 비교와 닫힌 구간 제한을 구현했다. 두 경계의 순서와 관계없이 동작하고 NaN을 전파하며 −0과 +0을 구분한다.
- PASS · Windows workspace 970건, native_profiles numeric_extrema Debug·Release(경계·특수값 52개 출력과 입력 평가 순서), MIR 피연산자 타입 거부, emission p07_ 및 p09_ 4건(COFF·ELF O0·O2), fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux 실행, 나머지 ignored 시험, 성능·설치 검증.
- 다음 V3-NUM-H · 정수 진법 변환.

## V3-NUM-H · 정수 진법 변환

- parseRadix는 Result<T, ParseError>, toRadix는 Option<string>을 반환한다. 기존 10진 parse ABI를 유지하고 2~36진 입력의 문법과 범위 오류를 구분한다.
- PASS · Windows workspace 971건(기존 ABI 내보내기 포함), native_profiles integer_radix 2건 Debug·Release 각 560개 경계값 왕복 및 오류 검증, emission p07_ 2건(COFF·ELF O0·O2), fmt, Clippy, git diff 검사. 기존 10진 native integer_parse는 실행 파일 잠금 해제 후 재실행해 통과했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux 실행, 나머지 ignored 시험, 이전 컴파일러 교차 링크, 성능·설치 검증.
- 다음 V3-NUM-I · 실수 파싱.

## V3-NUM-I · 실수 파싱

- float32, float64와 별칭의 parse가 Result<T, ParseError>를 반환한다. 직접 반올림, 부호 있는 0, 비정규 수, 무한대, 표준 NaN, 문법·범위 오류를 검증했다.
- PASS · Windows workspace 972건(ABI 포함), 추가 반올림 시험을 포함한 runtime::tests 18건 재실행, 2,474개 출력 표본 파싱 및 비트 검증(NaN 정규화), native_profiles float_parse Debug·Release, emission p09_ 2건(COFF·ELF O0·O2), fmt, Clippy, git diff 검사.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux 실행, 나머지 ignored 시험, 이전 컴파일러 교차 링크, 성능·설치 검증.
- 다음 V3-NUM-J · 숫자 변환 및 Convert.

## V3-NUM-J · Convert 정확 변환

- 10개 숫자 타입의 Convert::toX가 정확히 표현할 수 있는 경우에만 Some을 반환한다. 기존 as와 암묵적 확대 규칙은 유지했다. LLVM 실수→정수 변환은 범위 검사 후 안전한 피연산자로 수행한다.
- PASS · Windows workspace 975건, native_profiles exact_numeric Debug·Release 100개 타입 조합 및 16개 경계 검사, 기존 native p10_cast 3건, emission p10_ 2건(COFF·ELF O0·O2), fmt, Clippy, git diff 검사. 기본 실수 리터럴이 float32임을 반영해 float64 축소 시험의 입력 타입을 명시하고 재검증했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux 실행, 나머지 ignored 시험, 성능·설치 검증.
- Phase 7 준비 · COLLECTIONS.md에 세 대안을 비교하고 동적 Array/List 구현 공유를 유지했다. 다음 STD-003-A 조회 연산.

## STD-003-A · 빈 컬렉션과 양 끝 요소

- Array, List, Span, ReadOnlySpan의 isEmpty, first, last 및 Map.isEmpty 구현. 길이 1의 읽기 전용 뷰와 none 분기, 소유자 소멸, 재할당 차단 및 뷰 탈출 거부를 검증했다.
- PASS · Windows workspace 977건, Debug·Release native_profiles collection_endpoint 및 기존 native array_get, 두 대상의 LLVM IR 범위 확인, fmt, Clippy, git diff 검사. 기본 판본에서 println을 쓰던 IR 시험을 수정한 뒤 전체 시험을 재실행했다.
- FAIL 0건, BLOCKED 없음. NOT RUN · Linux 실행, 나머지 ignored 시험, 성능·설치 검증.
- 다음 STD-003-B · set과 기존 인덱스 대입의 호환성.

## Phase 5.5 · V3-STR-001, V3-STR-002

- 기준 bafafe0의 Windows 최적화 런타임 159개 조합을 실측했다. 기존 +와 += 및 clone 미지원 확인. 메모리 모델과 실험 조건을 기록했다. Clippy 통과. Linux 미실행.
- 다음 V3-STR-003. 컬렉션 STD-003-B는 대기한다.

## Phase 5.5 · 완료 기록

| 작업 | 결과 | 근거 |
| --- | --- | --- |
| V3-STR-003 | PASS | 단독 버퍼 재사용, 공유 분리, 자기 삽입 및 해제 시험 |
| V3-STR-004 | PASS | let, 읽기 인자, 리터럴, 이동 후 및 살아 있는 뷰의 쓰기 거부 |
| V3-STR-005 | PASS | 수정 12종 및 용량, 범위 실패 후 내용 보존 |
| V3-STR-006 | PASS | 0.2 판본 +, +=, 상수 및 평가 순서. 기본 판본 회귀 발견 후 판본 검사로 수정 |
| V3-STR-007 | PASS | 혼합 UTF-8, 결합 문자, NUL, 경계, Map 키와 List 독립성. Windows 구조체와 클래스에 복제한 abcd가 원본 변경 후에도 유지됨 |
| V3-STR-008 | PASS | 빌더 왕복 후 추가 변경과 반환값 독립성 |
| V3-STR-009 | PASS | MIR 검증, 네 조각 연결 시 LLVM concat 1회와 예약·추가 edit 2회, 양 플랫폼 네이티브 |
| V3-STR-010 | PASS | 아래 회귀 결과와 [측정](STRING_BENCHMARK.md) |
| V3-STR-011 | PASS | 문서 예제 Windows Release 실행 및 출력 확인. 다음 STD-003-B 재개 가능 |

Windows에서 fmt, check, Clippy 경고 금지, diff 검사 통과. workspace 980건 통과 후 IR 시험을 추가하고 CLI 문자열 시험 2건을 별도 실행했다. Debug 및 Release native_profiles 37건, native 문자열·UTF-8·패키지 관련 27건, runtime_abi 2건 통과. 병행 빌드 중 실행 파일 잠금으로 중단된 검사는 순차 재실행했다.

Linux Docker LLVM 21.1.8에서 문자열 프로필 18건, runtime_float 42건, compatibility.sh와 runtime_abi 2건 통과. 교차 연결 기준은 7cfc520이다. NOT RUN · Linux 전체 workspace와 벤치마크, 별도 범용 인터프리터, Sanitizer, Miri, SSO 비교. 런타임 계측과 수명 시험의 범위를 넘어선 메모리 안전성 증명은 제공하지 않는다.

## STD-003-B · 범위 검사와 요소 교체

- Array, List, Span의 set 구현. 인덱스와 값을 순차 평가하고 실패 시 저장소 변경 없이 false를 반환한다. 기존 인덱스 대입의 공유 분리와 해제 경로를 사용한다.
- Windows workspace 982건, Debug·Release collection_ 프로필 2건, fmt와 Clippy 통과. 빈 배열, 음수, 최대 uint64, 복제본 유지, Span 쓰기, 성공과 실패의 소멸 순서를 확인했다. CLI는 살아 있는 하위 뷰, 이동 후 사용, pure 함수 내 소멸자 효과 등 10개 실패 사례를 확인한다.
- Linux Docker 실행 지연으로 이 커밋의 Linux 결과는 미확인. 다음 STD-003-C 검색 연산.

## STD-003-C · 동등성 기반 검색

- Array, List, Span 및 ReadOnlySpan의 contains, indexOf, lastIndexOf를 타입 검사에서 LLVM까지 구현했다. 앞뒤 순회 중 첫 일치에서 멈춘다. 문자열은 기존 Map의 UTF-8 비교를 사용한다.
- Windows workspace 983건, collection_ Debug·Release 3건, fmt, Clippy 및 diff 검사 통과. 빈 입력, 중복, 음의 0, NaN, UTF-8 바이트 뷰, 동적 문자열과 리터럴, 5개 실패 진단을 검증했다. 별도 Release 실행에서 Map과 문자열 읽기 뷰 검색 및 pure 숫자 검색을 함께 확인했다.
- Linux 검색 시험 NOT RUN. 이전 Docker 실행 지연 중. 다음 STD-003-D fill 및 reverse.

## STD-003-D · fill과 reverse

- Array, List, 가변 Span의 전체 채우기 및 순서 뒤집기 구현. 실제 쓰기가 필요할 때만 한 번 공유를 분리한다. fill은 이동 전용 원소를 거부하며 reverse는 소멸 없이 두 칸의 소유권을 교환한다.
- Windows workspace 984건, collection_ Debug·Release 4건, fmt, Clippy, diff 검사 통과. CLI에서 불변성, 대여 충돌, 이동 전용 원소 등 실패 10건 검증. 빈 배열에서도 인수 1회 평가, 문자열 자기 참조와 공유본 독립성 및 소멸 순서를 검증했다. 별도 Release 실행에서 중첩 배열을 채운 뒤 원본과 각 행이 분리되는 것을 확인했다.
- Linux NOT RUN. 이전 Docker 실행 응답 지연 중. 다음 STD-003-E 정렬과 이진 검색.

## STD-003-E · 정렬과 이진 검색

- 가변 배열과 Span의 sort, 읽기 전용 뷰를 포함한 binarySearch를 구현했다. 런타임은 같은 비교 함수로 오름차순 정렬하고 중복 구간의 첫 위치를 찾는다. 정수 8종, 실수 2종, bool, char, UTF-8 string을 검증했다.
- Windows workspace 986건, collection_ Debug·Release 6건, 실패 진단 8건, 런타임 ABI 내보내기 및 오류 주입 시험 통과. 별도 Release 시험에서 slice(1,5) 정렬 후 양 끝 보존과 부분 뷰 기준 위치를 확인했다. fmt, 단독 rustfmt, Clippy, 전체 기능 check, 문서 팩 검사, Node 시험 9건, diff 검사 통과.
- Windows Debug CLI에서 180중 괄호가 진단 전에 스택을 소진했다. CLI 스택 예약을 8 MiB로 조정하고 N1102 및 종료 코드 1 회귀 시험을 추가했다. 시드 421031 퍼징 69건 통과. 이전 CI에서 발견한 fault_probe.rs의 rustfmt 차이도 정리했다.
- [3bf09b7 Linux 실행 기록](https://github.com/blackvrice/nova/actions/runs/51261193960/job/158343482103)에서 STD-003-A~D 네이티브 시험 4건과 ABI 교차 연결 통과 확인. 로컬 Docker 요청은 여전히 응답 대기 중이다. STD-003-E의 Linux 결과는 아직 확인하지 않았다. 다음 STD-003-F.

## STD-003-F · copyTo 및 배열 slice

- 배열과 뷰의 copyTo, Array와 List의 읽기 전용 slice를 구현했다. MIR에서 목적지와 원본 뷰 모두를 역방향 생존 분석에 포함했다. 길이 부족 시 쓰기와 분리를 생략하며 소유 원소는 공유 분리 후 보유 및 해제한다.
- Windows workspace 987건, Debug·Release collection_ 7건, CLI의 오류 진단 15개, fmt, Clippy 및 diff 검사 통과. 길이 2인 배열을 Release에서 확인한 결과 (0,0)과 (2,2)는 길이 0, (-1,0), (2,1), (0,3)은 Span slice out of bounds를 보고했다.
- [이전 STD-003-E CI](https://github.com/blackvrice/nova/actions/runs/51262755231)에서 check, minimum-rust, Miri, TSan, ownership-sanitizer 작업 통과 확인. 이 커밋의 Linux 실행 결과는 아직 확인하지 않았다. 다음 STD-003-G.

## STD-003-G · swap, clear, shrinkToFit

- 배열과 가변 뷰의 swap은 범위를 확인한 뒤 다른 두 슬롯의 소유권을 교환한다. 배열 clear는 용량을 유지하고 소유 원소를 역순으로 해제한다. shrinkToFit은 기존 용량 조정 경로에서 길이를 새 용량으로 사용한다.
- Windows workspace 988건, Debug·Release collection_ 8건, CLI 거부 13개 사례, fmt, Clippy, diff 검사 통과. 인덱스 평가 순서, 최대 uint64, 복제본 유지, 빈 배열 재사용, 사용자 소멸자의 순서와 pure 위반을 확인했다.
- [STD-003-E Linux 실행](https://github.com/blackvrice/nova/actions/runs/51262755231/job/158348520193)에서 정렬·검색 2건 및 ABI 교차 연결 통과 확인. 이번 단계의 Linux 실행은 아직 확인하지 않았다. 다음 STD-003-H.

## STD-003-H · removeAt 및 swapRemove

- Array와 List의 위치 기반 제거를 구현했다. 범위 실패는 none이며 성공 시 꺼낸 값을 Some으로 이동한다. removeAt은 뒤쪽 원소를 순서대로 앞당기고 swapRemove는 마지막 원소로 교체한다.
- Windows workspace 990건, Debug·Release collection_ 9건, CLI 거부 11개 사례, fmt, Clippy, diff 검사 통과. MIR에서 두 이동 방식의 구분과 잘못된 인덱스 거부를 검사했다. 별도 Release 실행으로 중첩 배열 반환 후 원본 초기화 및 문자열 반복 제거와 공유본 유지를 확인했다.
- [STD-003-F Linux 실행](https://github.com/blackvrice/nova/actions/runs/51263996235/job/158352557679)에서 copyTo와 ABI 교차 연결 통과 확인. 이번 단계의 Linux 결과는 아직 확인하지 않았다. 다음 STD-003-I.

## STD-003-I · insert 및 removeRange

- Array와 List의 지정 위치 삽입 및 반열린 구간 삭제를 구현했다. push와 삽입이 동일한 용량 확장 경로를 사용하며 겹치는 구간 이동은 LLVM memmove로 처리한다. 실패 시 전달한 소유 값의 해제, 삭제한 원소의 역순 소멸과 pure 검사에 반영했다.
- Windows workspace 991건, Debug·Release collection_ 10건, CLI 오류 사례 12건, fmt, Clippy, diff 검사 통과. 별도 Release 실행에서 동적 문자열 1,000개 앞 삽입 후 중간 998개 삭제와 공유본 유지 및 중첩 배열 이동을 확인했다.
- [STD-003-H CI](https://github.com/blackvrice/nova/actions/runs/51265866840)의 Windows 및 Linux 네이티브 작업 통과. clean 설치 작업은 건너뛰었다. STD-003-I의 Linux 결과는 아직 확인하지 않았다. 다음 STD-003-J.

## STD-003-J · 배열 구간 삽입

- extend와 insertRange 구현. 빈 원본, 잘못된 위치, 공유 배열, 문자열과 중첩 배열, 두 종류의 뷰 및 대여 충돌을 검사했다.
- Windows workspace 992건과 별도 collection_ 네이티브 11건 통과. fmt, Clippy 경고 거부 및 diff 검사 통과.
- [STD-003-I CI](https://github.com/blackvrice/nova/actions/runs/51336707714)에서 Linux 네이티브와 안전성 검사 통과. J의 Linux 검증은 푸시 후 확인한다.

## STD-003-K · 값으로 삭제

- remove(value)는 첫 일치 위치를 찾은 후 removeRange의 이동과 해제 경로를 사용한다. 중복, 미일치, 공유 배열, 빈 배열, 문자열 검색 키와 대여 충돌을 검사했다.
- Windows workspace에서 CLI 외 800건 통과. 진단 예제의 print 인수 타입 오류를 수정하고 CLI 전체 193건 재실행 통과. 별도 collection_ 네이티브 12건과 Map 문자열 키 네이티브 1건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-J CI](https://github.com/blackvrice/nova/actions/runs/51338015035)에서 check 및 안전성 검사 통과. 네이티브 작업은 확인 시점에 진행 중이었다.

## STD-003-L · resize

- resize(length, value)는 구간 삽입과 버퍼 확장 경로를 공유하며 축소 시 removeRange처럼 뒤부터 해제한다. 음수, uint64 최댓값, 같은 길이, 빈 배열, 공유 버퍼, 문자열과 중첩 배열, 대여 충돌 및 이동 전용 타입을 검사했다.
- Windows workspace 994건 통과. 이동 전용 원소에 대한 MIR 방어 검사 추가 후 MIR 146건, CLI 진단 1건, collection_ 네이티브 13건 재실행 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-K CI](https://github.com/blackvrice/nova/actions/runs/51339160580)의 check, 최소 Rust 버전, 소유권 검사, Miri, TSan 통과. 네이티브 결과는 확인 시점에 대기 중이었다.

## STD-003-M · retain

- 가변 배열과 List의 retain 구현. 조건 평가 순서와 횟수, 공유 배열, 빈 배열, 문자열, 사용자 소멸자, 캡처 없는 람다 및 대여 충돌을 검사했다. 캡처 람다는 미지원이다.
- Windows workspace 995건과 별도 collection_ 네이티브 14건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-L CI](https://github.com/blackvrice/nova/actions/runs/51340236676)의 check와 안전성 검사 통과. 네이티브 작업은 확인 시점에 실행 중이었다.

## STD-003-N · any, all, count

- 배열과 두 종류의 뷰에서 앞쪽부터 조건을 검사한다. 부수 효과가 있는 함수로 호출 순서를 확인했고 빈 배열, 문자열, 캡처 없는 람다 및 잘못된 타입을 검사했다.
- Windows workspace 996건과 별도 collection_ 네이티브 15건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-M CI](https://github.com/blackvrice/nova/actions/runs/51341312661)의 check, 최소 Rust, Miri, TSan 통과. 나머지 작업은 확인 시점에 실행 중이었다.

## STD-003-O · find, findLast

- 양방향 단락 검색과 길이 1의 읽기 전용 뷰 반환 구현. 빈 입력, 미일치, 문자열, 공유 대여와 쓰기 충돌, 반환 뷰 변경 거부 및 조건 함수 타입을 검사했다.
- Windows workspace 997건 통과. MIR 조건 함수 검사 통합 후 MIR 146건과 collection_ CLI 16건, 별도 네이티브 16건 재실행 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-L CI](https://github.com/blackvrice/nova/actions/runs/51340236676)의 Linux 네이티브와 [STD-003-N CI](https://github.com/blackvrice/nova/actions/runs/51342018076)의 check 및 안전성 검사 통과. N 네이티브 결과는 확인 시점에 대기 중이었다.

## STD-003-P · take, skip

- 배열과 뷰에서 원소 복사 없이 구간을 선택한다. 음수, uint64 최댓값, 빈 배열, 한 번만 평가되는 인수, 중첩 대여와 변경 가능성, take 예약어를 검사했다.
- Windows workspace 998건과 별도 collection_ 네이티브 17건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-O CI](https://github.com/blackvrice/nova/actions/runs/51343053934)의 check, 최소 Rust, Miri, TSan 통과. 나머지 결과는 확인 시점에 대기 중이었다.

## STD-003-Q · filter

- 배열과 두 종류의 뷰에서 순서를 보존하며 한 번 순회한다. 첫 일치 시 버퍼를 확보하며 빈 입력과 미일치 시 결과 저장소를 할당하지 않는다. 원본과 결과를 각각 먼저 비우는 경우, 문자열과 중첩 배열, 이동 전용 원소 거부를 검사했다.
- Windows workspace 999건과 별도 collection_ 네이티브 18건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-O CI](https://github.com/blackvrice/nova/actions/runs/51343053934)의 Linux 네이티브와 [STD-003-P CI](https://github.com/blackvrice/nova/actions/runs/51344179613)의 check, 최소 Rust, Miri 및 TSan 통과. P의 네이티브 결과는 확인 시점에 대기 중이었다.

## STD-003-R · fold와 reduce

- 초기값으로 누산 타입을 결정하고 왼쪽부터 누산한다. 빈 입력, 원소 하나, 순서가 중요한 계산, 문자열·배열·구조체 누산, 콜백 타입과 초기값 평가 중 원본 변경을 검사했다.
- 앞선 bf164fe에서 filter 결과 버퍼를 저장할 때 발생하던 중복 참조 증가를 수정했다. LLVM 출력 회귀 검사와 네이티브 실행으로 확인했다.
- Windows workspace 1,001건과 별도 collection_ 네이티브 19건 통과. fmt, Clippy 및 diff 검사 통과.
- [bf164fe CI](https://github.com/blackvrice/nova/actions/runs/51345240503)의 check, 최소 Rust 및 안전성 검사 통과. 네이티브 작업은 확인 시점에 진행 중이었다.

## STD-003-S · map

- 콜백 반환 타입에서 결과 배열 타입을 결정하고 빈 입력은 무할당으로 처리한다. 호출 순서와 연결 호출, 불리언, 문자열, 중첩 배열, 사용자 소멸자 및 잘못된 변환 함수를 검사했다.
- Windows workspace 1,002건과 별도 collection_ 네이티브 20건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-R CI](https://github.com/blackvrice/nova/actions/runs/51346328506)의 check, 최소 Rust, TSan 및 Miri 통과. 나머지 작업은 확인 시점에 진행 중이었다.

## STD-003-T · enumerate와 zip

- 배열 및 뷰에서 인덱스와 원소 또는 두 입력의 원소를 튜플로 묶는다. 길이가 다른 입력, 동일 배열, 빈 뷰, 양쪽 대여 충돌, 원본 해제 후 문자열 및 중첩 배열 접근을 검사했다.
- Windows workspace 1,003건과 별도 collection_ 네이티브 21건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-S CI](https://github.com/blackvrice/nova/actions/runs/51347285039) 완료 및 성공 확인.

## STD-003-U · iter 순회

- iter()로 읽기 전용 뷰를 만들고 for에서 직접 순회한다. 중첩 루프, break와 continue, 빈 배열, 문자열과 중첩 배열 및 원본 변경 거부를 검사했다. 이동 전용 원소 복제와 범용 지연 Iterator는 지원하지 않는다.
- Windows workspace 1,004건과 별도 collection_ 네이티브 22건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-T CI](https://github.com/blackvrice/nova/actions/runs/51509149423)는 확인 시점에 진행 중이었다.

## V3-MATH-A · math 모듈과 상수

- 내장 math의 float64 상수 6개를 추가했다. 모듈 한정 이름, 항목 및 별칭, 상수식, 프로젝트 모듈 및 의존성 우선 조회, 없는 항목 거부를 검사했다.
- Windows workspace 1,006건 및 별도 math_constants 네이티브 1건 통과. fmt, Clippy 및 diff 검사 통과.
- [STD-003-U CI](https://github.com/blackvrice/nova/actions/runs/51510369677)는 확인 시점에 진행 중이었다.

## V3-MATH-B · 기본 연산과 삼각함수

- math 함수 31개와 실수 메서드 22개를 연결했다. float32와 float64의 연산 폭을 유지하고 비정상 결과를 검사한다.
- Windows workspace 1,007건과 runtime_abi 2건 통과. 기준 런타임은 CI의 7cfc520d와 동일한 파일이다. atan2 인수명 정리 후 별도 math_ 네이티브 3건 통과. fmt, Clippy 및 diff 검사 통과.
- [V3-MATH-A CI](https://github.com/blackvrice/nova/actions/runs/51510827481) 성공 확인.

## V3-MATH-C · 추가 수학 함수와 계산기 예제

- uint64 정수 함수 3개 및 float64 보간 함수 3개를 Nova로 구현했다. 20!과 21!, 0과 uint64 최댓값, 역방향 구간, 동일 끝점, 큰 유한값 경계를 검증했다.
- Windows workspace 1,007건, math_ 네이티브 4건 및 CLI 3건 통과. 06_math_calculator의 기대 출력은 debug와 release에서 각각 일치했다. fmt, Clippy 및 diff 검사 통과.
- [V3-MATH-B CI](https://github.com/blackvrice/nova/actions/runs/51522838252)는 확인 시점에 진행 중이었다.

## Phase 9 · V3-IO-A

- 0.2 판본에 flush()를 추가했다. 기존 출력 ABI의 모드 4로 stdout과 stderr를 비운다.
- Windows에서 workspace 1,008건, Clippy, 혼합 판본 네이티브 출력(debug/release)을 통과했다. 입력 API와 EOF 처리는 V3-IO-B에서 검증한다.

## Phase 9 · V3-IO-B

- Stdin::readLine, readChar, readToEnd에 Result<Option<T>, IoError>를 적용했다. UTF-8 오류와 EOF, 빈 줄을 구분한다.
- Windows workspace 1,008건, Clippy, 런타임 ABI 2건과 추가 pure 및 인자 검사 통과. 네이티브 입력 7종을 debug와 release에서 각각 검증했다.

## Phase 9 · V3-IO-C

- File::readAllText, readAllBytes, readLines, writeAllText, writeAllBytes, append를 구현했다. 바이트 배열에 소유 원소 초기화 처리를 적용해 중단되던 문제를 수정했다.
- Windows workspace 1,009건, Clippy, ABI 2건, debug와 release 파일 왕복 및 오류 처리 검증 통과. 파일 관리와 위치 제어는 V3-IO-D에서 진행한다.

## Phase 9 · V3-IO-D

- File::create, exists, copy, move, remove와 핸들의 seek, position, size를 지원한다. :: 뒤의 exists와 후위 연산자를 파서 및 HIR에서 구분한다.
- Windows workspace 1,010건, Clippy, ABI 2건, debug/release 파일 관련 네이티브 시험 2종 통과. 같은 경로 복사 거부와 한글 경로에서의 위치 변경 및 덮어쓰기를 검증했다.

## Phase 9 · V3-IO-E

- Directory 10개 API를 구현했다. 하위 항목 이름을 정렬하고 파일과 디렉터리 목록은 링크를 따라가지 않는다.
- Windows workspace 1,011건, Clippy, CLI 오류 검사, debug/release에서 생성·목록·삭제 네이티브 시험 통과. 이전 V3-IO-D CI 51528256650은 확인 시점에 진행 중이다.

## Phase 9 · V3-IO-F

- Path 13개 연산과 두 경로 인자 및 반환 슬롯을 함께 쓰는 LLVM 호출을 구현했다.
- Windows workspace 1,011건, Clippy, 경로 및 파일 네이티브 3건, CLI 검사, productivity_examples_match_their_golden_output 통과. 12_using_file 정리 경로를 포함하며 OS 핸들 수는 측정하지 않았다. Linux 결과는 별도 확인한다.

## Phase 10 · V3-TIME-A

- Duration 생성 6종과 단위 변환 4종, Instant::now, elapsed, durationSince를 구현했다. 역순 차이는 0으로 제한한다.
- Windows workspace 1,012건, Clippy와 CLI 검사 통과. debug/release에서 단위·경과 시간과 5,124,096시간 오버플로 검증 통과.

## Phase 10 · V3-TIME-B

- time::Stopwatch를 Nova로 구현했다. 단조 시계에서 구간을 누적하고 중복 start와 stop은 상태를 유지한다. reset과 restart는 각각 정지와 실행 상태로 초기화한다.
- Windows workspace 1,013건, Clippy, CLI 접근 제어와 가져오기 검사 및 debug/release 네이티브 상태 전이 시험 통과. [Path Linux CI](https://github.com/blackvrice/nova/actions/runs/51530176225)의 native-linux 성공을 확인했다.

## Phase 10 · V3-TIME-C

- datetime 모듈에 UTC 시각, 그레고리력 필드와 요일, 윤년, Unix 밀리초 변환 및 정규 UTC 문자열 파싱을 추가했다.
- Windows workspace 1,014건, Clippy, CLI 타입·효과 검사 및 debug/release 왕복 시험 통과. int64 양 끝, 범위 밖 1ms, 1970년 이전, 1900년과 2000년 윤년 규칙을 포함한다. 시스템 지역 시각은 V3-TIME-D에서 진행한다.

## Phase 10 · V3-TIME-D

- Clock::localOffsetMinutes, datetime::now, localFromUnixTimestamp, withOffset을 추가했다. 운영체제의 시각별 오프셋과 고정 분 단위 시차를 사용하며 ±HH:MM 표기를 지원한다.
- Windows workspace 1,014건, Clippy, CLI, debug/release 날짜 2종, ABI 2건 통과. Linux의 계절별 오프셋 시험은 별도 TZ 환경으로 실행되도록 추가했으며 CI 결과를 기다린다.

## Phase 10 · V3-TIME-E

- random 모듈에서 기존 SplitMix64 상태를 사용한다. nextInt와 range는 거부 표본 방식으로 구간을 선택한다. choice와 shuffle은 제네릭 배열을 지원한다.
- Windows workspace 1,015건, Clippy, CLI 3건, debug/release 네이티브 재현성 시험 통과. 빈 구간에서 상태가 그대로 유지되며 큰 구간에서 두 값을 거부한 뒤의 수열도 확인했다.

## Phase 11 · V3-TOOLS-A

- nova lint에서 호출 반환 타입에 따라 unused-result와 unused-return을 분리한다. 구체화된 제네릭의 호출 위치를 중복 보고하지 않고 기존 밑줄 바인딩을 명시적 무시로 사용한다.
- Windows workspace 1,017건, Clippy, lint CLI 3건 통과. 모듈별 수준 조정, JSON, --fix 호출 보존, 제네릭 경고 중복 방지를 확인했다.

## Phase 11 · V3-TOOLS-B

- 타입 검사에서 가변 대여와 변경을 추적하고 블록별 첫 도달 불가능 문장을 기록한다. nova lint에서 unnecessary-var와 unreachable-code를 제공한다.
- Windows workspace 1,019건과 Clippy, lint CLI 5건 통과. 두 코드 생성 모듈의 문서 검사도 정상 종료했다.

## Phase 11 · V3-TOOLS-C

- redundant-clone은 내장 복제와 사용자 메서드를 구분한다. Windows workspace 1,020건, lint CLI 6건과 Clippy 통과. --fix가 원본을 보존함을 확인했다.

## Phase 11 · V3-TOOLS-D

- Duration과 Timestamp의 문자열 보간, toString과 직접 출력에서 ns와 ms 단위를 표시한다.
- Windows workspace 1,021건, ABI 2건, Clippy와 debug/release 네이티브 표시 시험 통과. 음수 밀리초와 경계값을 포함한다.

## Phase 12 · V3-TEST-A

- testing 모듈 함수 11개와 panicMessage, N8401 설명을 추가했다. 사용자 호출부의 행·열 표시는 남아 있다.
- Windows workspace 1,022건, Clippy, 잘못된 호출과 explain 검사, debug/release 성공·실패 네이티브 시험 통과.

## Phase 12 · V3-TEST-B

- debugPrint, debugAssert, sourceLocation을 지원한다. 직접 호출 위치는 파일명과 1부터 시작하는 행 및 유니코드 열로 표시한다.
- Windows workspace 1,022건, Clippy와 별도 네이티브 검사 2건 통과. 모듈 별칭, 한글 열, 사용자 모듈 우선순위, 두 프로필의 표준 오류와 실패 동작을 확인했다.

## Phase 12 · V3-TEST-C

- 내장 debug 모듈의 typeName, sizeOf, alignOf를 구체화된 매개변수 타입과 x64 배치로 계산한다. 문자열은 24/8, bool과 int 필드를 갖는 Sample은 8/4로 확인했다.
- Windows workspace 1,022건, 별도 debug 네이티브 2건 및 Clippy 통과. check, build, run, test, version 명령을 확인했다. bench는 미지원이며 기존 측정 도구를 유지한다. Linux 재검증 및 실패 호출 위치 개선은 남아 있다.

## Phase 12 · V3-TEST-D

- 내장 testing 및 debugAssert 직접 호출에서 사용자 파일명, 행, 유니코드 열과 바이트 범위를 전달한다. 내부 fail 호출도 원래 위치를 유지한다. 함수 포인터 간접 호출에는 사용자 위치가 없다.
- Windows workspace 1,022건, Clippy 및 별도 네이티브 4건 통과. debug와 release에서 한글 뒤의 assertEqual, 별칭으로 가져온 assertSome, debugAssert의 위치와 실패 후 실행 중단을 확인했다. Linux 재검증은 남아 있다.

## Phase 13 · PERF-020-A

- 렉서와 줄바꿈 정규화를 최적화했다. Windows와 Linux에서 각각 5회씩 세 묶음으로 전후를 비교했다. 기존 예외 14건 중 9건이 이번 측정에서 기준 이내다. 기존 초과 5건과 신규 초과가 남아 있다. 기준 및 승인 범위는 변경하지 않았다.
- Windows workspace 1,024건, fmt, Clippy 통과. Linux 렉서 25건 및 testing·debug 네이티브 4건 통과. Linux 전체 workspace는 이번에 실행하지 않았다.

## Phase 13 · PERF-020-B

- CLI에서 검증된 분석 결과를 재사용한다. 외부에서 수정 가능한 표와 MIR의 검증은 유지한다. 대형 소스 mir_validate 중앙값이 Windows 9.5995 → 4.4311 ms, Linux 3.591524 → 0.899921 ms로 감소했다. 기존 예외 14건 중 5건과 신규 초과가 남아 있다.
- Windows workspace 1,025건, fmt 및 Clippy 통과. Linux 코드 생성 경계 3건, testing·debug 네이티브 4건 통과. Linux 전체 workspace는 이번에 실행하지 않았다.

## Phase 13 · PERF-020-C

- LLVM 런타임 선언 31개 그룹의 사용 여부를 한 번에 수집한다. Windows emit-ir 76개 결과가 2cb6eae와 바이트 단위로 일치했다. 두 플랫폼 각 emission 91건, Windows workspace 1,026건 및 Clippy 통과.
- 기존 14건 중 3건과 신규 초과 지표가 남아 있다. Linux 전체 workspace는 이번에 실행하지 않았다.

## Phase 14 · V3-EX-A

- 누락된 02, 05, 13~17, 20과 기대 출력 추가. Windows 및 Linux의 debug와 release에서 번호 예제 20개와 실제 입력 5건을 각각 검증했다. 한글 콘솔 입력, CRLF와 빈 줄, 디렉터리 목록과 존재하지 않는 경로를 포함한다.
- Windows cargo check, fmt 및 Clippy 통과. 추가 프로젝트 A~D는 별도 작업이다.

## Phase 14 · V3-EX-B

- 계산기, UTF-8 텍스트 분석기, 성적 관리, 탐험 시뮬레이션을 추가했다. Windows와 Linux 모두 debug와 release에서 v03_projects_process_real_data 통과. 숫자 오류와 0 나누기, CRLF와 다국어 치환, 동점 순서 및 성적 파일 재입력, 잘못된 점수에서 기존 파일 유지, 시드 재현과 경과 시간 형식을 확인했다.
- Windows fmt 및 Clippy 통과. 번호 예제 20개와 프로젝트 4개의 검증 근거로 릴리스 체크리스트의 통합 예제 항목을 완료했다. 전체 버전 판정은 남아 있다.

## V3-COMPAT · 두 정식 태그 대조

- Windows와 Linux에서 v0.1.0, v0.2.0 및 b186f7a의 기대 출력 대조 320회, 추가 패키지 8회 통과. N2101, 잠금 파일, 캐시와 지문도 확인했다. ABI 1 기준 7cfc520과의 교차 연결 및 심볼 검사도 양쪽에서 통과했다.
- 이관 가이드와 릴리스 노트 초안을 갱신했다. 개발 바이너리는 여전히 버전 0.2.0을 표시한다. 배포용 태그 및 아카이브를 발행하지 않았다.

- V3-MEM-002 검증 완료. 중첩 뷰와 CFG 비용 회귀 검사 추가 후 workspace Windows 1,026건, Linux 1,033건 통과. Linux 초기화 및 해제 두 사례는 두 프로필에서 별도 통과. b186f7a 개발 패키지 양쪽 설치 통과, 최종 0.3.0 패키지 재검증 필요.

- STD-005 문자열과 StringBuilder 검증 완료. Windows 및 Linux에서 동일한 native_profiles 20건씩 통과. 문자열 성능과 할당량은 Windows 측정값이다.

- V3-TYPE-005 · N2101 중첩 제네릭 인수 표시와 공유 타입 확장 한도 검증. Windows CLI 221건, frontend 215건 및 두 패키지 Clippy 통과.

- V3-TYPE-005 · 복수 제약에서 실패한 중첩 인터페이스와 기존 구현 예시 표시. 조건부 구현과 열거형의 구체 인수도 검증했다. Windows CLI 221건, frontend 215건 및 두 패키지 Clippy 통과.

- V3-TYPE-005 완료. 모호한 호출에서 미결정 변수에 관련된 제약만 표시하고 두 반환 주석의 성공을 확인했다. Windows CLI 221건, frontend 215건, Clippy 및 Linux workspace 1,034건 통과.

- V3-LANG-006 · defer 다중 읽기 빌림 지원. Windows와 Linux에서 lexical_cleanup 및 productivity_examples의 debug/release 출력 대조 통과. 동일 자원 반복 읽기 허용, 양쪽 인수의 이동·수정 차단과 블록 종료 후 이동 검증.

- V3-LANG-006 완료. defer의 읽기와 take 혼용, 재초기화, 동일 자원 충돌 및 try 실패 정리를 검증했다. 예제 11 Windows·Linux debug/release 통과. Windows CLI 221건, frontend 215건, Clippy와 Linux workspace 1,034건 통과.

- V3-ERR-002 · Option 11개, Result 13개 기본 API 완료. MIR 위험 판정 변경 후 Windows workspace 1,029건, Linux 1,036건 통과. 이후 양쪽에서 예제 09 및 강제 추출 실패 5종을 debug/release로 확인했다. noPanic 선언 검사는 미완료다.

- V3-ERR-002 · 클래스 생성 및 배열 삭제의 할당 위험 누락 수정. change 인수의 인덱스 접근과 호출자 위치 구분. Windows와 Linux 각각 CLI 222건 및 MIR 148건 통과. noPanic 선언 증명은 남아 있다.

- V3-ERR-002 · 7.4 기본 API와 비제네릭 자유 함수의 noPanic 계약 검사 완료. N3302는 확인할 수 없는 호출과 재귀도 거부한다. AST/HIR 선언 필드 출력 갱신 후 Windows workspace 1,031건과 Linux 1,038건, fmt, Clippy 통과. Windows에서 두 프로필 실행 및 build 거부 위치를 확인했다.

- STD-004 완료. assert와 panic의 지역 선언 및 use 우선순위, 실패한 import, 판본 격리 검증. Windows workspace 1,032건, Linux 1,039건 및 두 플랫폼의 별도 debug/release 네이티브 시험 통과. FixedArray는 Phase 7에서 별도 추적한다.

- V3-NUM 완료. 고정 폭 정수 8개 타입에서 산술 10종의 기준 출력 1,080개 대조. Windows 및 Linux 네이티브 17건씩 두 프로필 통과. Windows에서 integer_parse와 primitives 예제도 두 프로필 통과.

- STD-003 · FixedArray<T, N> 스칼라 원소 인라인 값, 길이·타입 검사, 제네릭 전달, 인덱스 읽기·쓰기, clone 및 길이 조회 구현. Windows workspace 1,033건, Linux 1,040건과 두 플랫폼의 별도 debug/release 네이티브 시험 통과. Linux 최초 libm 링크 실패 후 새 컨테이너에서 작업 수 2, Rust 디버그 정보와 증분 빌드를 끄고 재검증했다. 나머지 공통 API는 진행 중이다.

- STD-003 · FixedArray의 contains, indexOf, lastIndexOf, binarySearch 구현. Windows workspace 1,033건과 Linux 1,040건 통과. 두 플랫폼에서 별도 debug/release 시험으로 빈 배열, 중복값, 임시 값, 실수 및 uint8 검색 확인. 고정 배열 공통 API는 계속 진행 중이다.

- STD-003 · FixedArray set, swap, fill, reverse, sort 구현. Windows workspace 1,033건, Linux 1,040건과 두 플랫폼 별도 네이티브 시험 통과. Windows 기존 컬렉션 변경·정렬 네이티브 시험 5건 통과.

- STD-003 · FixedArray copyTo를 Array, List, Span 및 다른 길이의 고정 배열과 연결했다. Windows와 Linux 각각 네이티브 시험 4건과 타입 검사 1건 통과. 대상 길이 부족, 자기 복사, 빈 입력, 공유 버퍼 보존, 범위 삽입 회귀를 확인했다. Windows fmt와 Clippy 통과.

- STD-003 · FixedArray의 get, first, last, slice, iter와 읽기·쓰기 뷰를 구현했다. N4201 충돌 및 N4202 탈출 검사 포함 Windows workspace 1,033건, Linux 1,040건과 양 플랫폼 별도 네이티브 시험 각 4건 통과. Windows debug 및 release에서 문서 예제 출력 10, 4, 2 확인. 스칼라 고정 배열에 11.1 공통 API를 제공한다.

- STD-003 · 단독 소유 배열의 용량을 네 번 조정하는 원소 2개 시험에서 불필요한 참조 유지·해제 호출이 16회에서 0회로 감소했다. Windows workspace 1,034건, Linux 1,041건 및 양 플랫폼 별도 네이티브 23건씩 통과. Windows 배열 관련 네이티브 28건 추가 통과. Linux 최초 병렬 링크 실패 후 네이티브 시험을 직렬로 재실행했다.

- STD-003 · 11.1~11.3 기본 API 46개 대조. 콜백 10종과 불변 별칭에서 N1102 안내를 검증했다. Windows workspace 1,035건, Linux 1,042건 통과. pop의 공유본과 해제 순서 시험을 추가한 뒤 두 플랫폼의 collection_ 및 fixed_array_ 네이티브 시험 24건씩 통과. 11.4 P2는 별도 범위다.

- V3-TOOLS · 15개 후보의 기능과 시험을 PRODUCTIVITY.md에 기록했다. 내장 연산 11종의 임시 값 복제 경고를 추가했다. Windows workspace 1,037건, Linux 1,044건과 별도 네이티브 각 3건, fmt 및 Clippy 통과.

- PERF-020-D · 타입 정보 표 통합 및 고정 배열 키 압축. 반복 분석에서 누적 할당 요청량 감소를 확인했다. Windows workspace 1,037건, Linux 1,044건, 양쪽 네이티브 각 2건 및 Windows fmt·Clippy 통과. 정식 성능 지표는 별도 확인한다.

- PERF-020 · 8649089 양 플랫폼 공식 3×5회 재측정. 기존 예외 중 Windows 3건과 Linux 1건이 여전히 초과했고 추가 34건도 검토 대상이다. 기준을 변경하지 않았다.

- PERF-020-E · LLVM 모듈의 참조를 기준으로 런타임 내보내기를 선택한다. Windows workspace 1,038건, Linux 1,045건, 두 플랫폼 native_profiles 각각 85건, Windows runtime_abi 2건 및 fmt와 Clippy 통과.

- PERF-020-E · c71902f 공식 기준 재측정. 네 입력 모두 컴파일·링크와 실행 파일 크기가 직전보다 낮았다. bf8d08b 대비 Windows 21건, Linux 3건이 초과해 PERF-020은 계속 진행한다.

- PERF-020-F · 토큰 수 기반 AST 예약과 HIR 생성 중 메서드 소유자·모듈·별칭·인터페이스 수집. Windows 1038건, Linux 1045건 및 각각 네이티브 3건 통과. 성능 판정은 별도 측정.

- PERF-020-F 및 V3-STR-010 후속 · 6c05c3b 양 플랫폼 49개 지표 측정. bf8d08b 대비 Windows 23개, Linux 6개 초과. Linux 문자열 기준 159건과 후보 496건 결과 검증 및 원자료 기록.

- Phase 13 · 컴파일러 패키지 0.3.0 전환. 판본 0.1·0.2와 ABI 2 유지. Windows 오프라인 설치·ZIP 검증, workspace check, 릴리스 도구 시험 9건 통과. 태그와 배포는 별도 승인 대상.

- Phase 13 · aee4c11 양 플랫폼 설치·제거·재포장·압축 해제 실행 및 소스 해시 일치. Windows workspace 1038건, Linux 1045건과 Linux 네이티브 프로필 86건 통과. PACKAGE_VERIFICATION.md에 로컬 시험 범위 기록.

- 표준 API 색인과 Map 키 소유권·File 핸들 계약 보완. Windows native_profiles 86건, LLVM emission 38건과 Node 13건 통과. 네 문서의 로컬 링크 및 절 제목 검사를 CI에 추가했다.

- 0.3.0 API 문서 · 정수 오버플로, 실수 분류와 concat 비용을 보완하고 링크 검사 4건 통과. 7cfc520과 a257542의 ABI 교차 연결은 Windows와 Linux에서 O0·O2 통과. Linux 공통 입력은 11개씩 4회 통과.

- 요구사항 20절 · STD-003~005의 검증된 기본 동작을 0.3 원장에 반영하고 0.4 작업 카드에서 회귀 검사와 확장을 구분했다. FOLLOW_UP.md에 재개 조건을 기록했다. 문서 링크 시험 6건과 상위 문서 10개 경로 68건 검사 통과.

- PERF-020-G · 미사용 Map 및 자소 처리 구간을 생략한다. Windows workspace 1039건과 네이티브 21건, Linux workspace 1046건과 네이티브 86건 통과. 두 구간을 생략한 입력은 Rust 소스 31895 B 감소. 속도는 별도 판정한다.

- PERF-020-G 측정 · fe4f4b5의 Windows 런타임 컴파일·링크 중앙값은 직전 대비 18.6~23.4% 감소. bf8d08b 초과 Windows 11건, Linux 0건. Linux는 첫 컨테이너의 CPU 점유로 재검증 필요. 변경 전 Windows native 162건은 별도로 모두 통과했다.

- PERF-020-H · 선언만 있는 런타임 함수의 내보내기를 생략하고 ABI 표식과 실제 참조를 보존했다. Windows workspace 1040건, Linux 1047건, 각 native_profiles 86건 및 Windows native 선별 7건 통과. Windows 첫 실행은 nova.exe 시작 시 OS 오류 5로 1건 실패했고 단독 및 전체 재실행 통과.

- PERF-020-I · stdout 쓰기 오류의 단락 평가와 문자열 합계의 사전 범위 검사. Windows workspace 1040건, Linux 1047건, 네이티브 프로필 각 86건과 Linux 끊어진 파이프 시험 통과. O0·O2에서 concat 할당 실패 진단 검증.

- PERF-020-H·I 측정 · 4b32992에서 기존 Windows 예외 6건은 기준 이내. 실행 시간 3건과 모듈 로딩 4건 초과. 호스트 간섭 및 Linux 재측정 필요성을 perf-020/OUTPUT.md에 기록했다.

- PERF-020-J · 한 번의 로딩에서 형제 모듈의 디렉터리 순회를 재사용하고 파일 식별과 본문 읽기에 같은 핸들을 사용한다. Windows 1041건, Linux 1048건 및 양쪽 네이티브 각 4건 통과. Linux 첫 빌드는 ld.bfd 실패 후 새 컨테이너 단일 빌드로 통과했다.

- PERF-020-J 교차 측정 · 3efba6d 대비 11e19cb 모듈 로딩 중앙값이 Windows 53.6~63.3%, Linux 34.4~50.1% 감소했다. 첫 측정과 교차 측정의 초과 지표를 모두 perf-020/DISCOVERY.md에 기록했다.

- PERF-020-K · 줄바꿈 정규화의 구분자 128개를 인라인으로 저장하고 초과분만 동적 확장한다. 127·128·129·4096단계와 복구 경계 검사 추가. Windows 1043건, Linux 1050건, 각 네이티브 4건 및 fmt·Clippy 통과.

- PERF-020-K 검증 · b449f70 Windows 및 Linux에서 각각 49개 지표 기준 충족. a9e6a71 단계별 시간과 두 플랫폼 초기화·할당 횟수는 perf-020/DELIMITERS.md에 별도 기록했다.

- Nova 0.3.0 개발 검증 완료 · a9e6a71 CI, 양 플랫폼 설치 패키지 및 PERF-020 판정을 development-v0.3/COMPLETION_REPORT.md에 기록했다. 태그 및 정식 배포는 별도다.

- [Nova 0.3.0 정식 배포](https://github.com/blackvrice/nova/releases/tag/v0.3.0) · 002ebc0 · 수동 검증 10건 성공, 양 플랫폼 복귀 및 공개 파일 체크섬 검증 완료.
