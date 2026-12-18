# 직접 실행하는 Nova 테스트

Windows 테스트 명령은 저장소 루트의 PowerShell에서 실행한다. Rust/MSVC와 Native용 LLVM 21.1.8이 필요하다.

## 컴파일 단계별 출력

[구현 로드맵](docs/00_IMPLEMENTATION_ROADMAP.md)의 구문 예제와 [NOVA-068](docs/07_Compiler_Frontend/NOVA-068_Compiler_전체_아키텍처_사양서.md)의 출력 명령을 저장소 루트에서 실행한다.

```sh
nova check examples/syntax.nova --emit=tokens
nova check examples/syntax.nova --emit=ast
nova check examples/syntax.nova --emit=hir
nova check examples/syntax.nova --emit=typed-hir
nova check examples/syntax.nova --emit=mir
nova build examples/syntax.nova --emit=llvm
nova run examples/hello.nova
```

`check`는 전체 검사가 성공한 뒤 한 가지 형식을 표준 출력에 쓴다. 토큰과 AST는 진입 파일만, HIR과 MIR은 불러온 모듈도 포함한다. `typed-hir`는 제네릭 특수화 후의 HIR과 노드별 타입·상수·호출 대상 정보를 함께 표시한다. 구문 오류가 있는 파일의 복구 결과는 `nova ast`로 볼 수 있다.

`build --emit=llvm`은 현재 호스트의 실행 진입점을 검증해 LLVM IR을 출력한다. `-o`로 새 파일에 저장할 수 있다. 오브젝트 생성, 외부 도구 호출과 링크는 수행하지 않는다.

## 제한과 변형 입력 검사

`fmt`와 `fmt --check`는 한 번에 지정한 파일들의 크기를 합산한다. 정규화한 경로가 같은 파일은 한 번만 계산한다. 64 MiB를 넘거나 수정 대상에 읽기 전용 파일이 있으면 저장을 시작하지 않는다. `--check`는 읽기 전용 파일도 검사한다. 저장 직전에는 각 파일을 8 KiB씩 다시 읽어 외부 변경을 확인한다. 저장 중 오류가 나면 이미 교체한 파일을 역순으로 복구한다.

소스 로더는 진입 파일과 불러온 모듈의 UTF-8 입력을 합산해 64 MiB(67,108,864바이트)까지 읽는다. 편집 중인 문서는 디스크 파일 대신 편집기의 내용을 계산한다. 단일 파일을 읽는 명령에도 같은 한도를 적용한다. 초과하면 `N8901`을 보고하고 종료 코드 1을 반환한다. 이 값은 D30 검토용 구현 기준이며 컴파일러 전체 메모리 한도와는 별개다.

```powershell
cargo build --locked --offline -p nova-cli
node tools/tests/fuzz.mjs target/debug/nova.exe 421031 64
cargo test --locked --offline -p nova-mir --test mir structured_mir_mutations
```

고정 시드로 UTF-8과 줄바꿈이 섞인 정상 프로그램, 잘린 입력, 손상된 UTF-8, 닫히지 않은 주석과 과도한 중첩을 만든다.
같은 바이트를 두 번 검사해 종료 코드와 진단을 비교한다. 정상 프로그램의 포맷 반복 결과도 비교한다.
초과 중첩은 컴파일러 진단으로 처리하고, 실행 시간 초과나 비정상 종료는 검사 실패로 처리한다.
lexer와 parser는 각 파일에서 상세 오류를 단계별로 처음 100건까지 보존한다.
101번째 오류 위치에 N8901을 보고하며 이후 오류까지 합산한다. 토큰 변환과 파싱 복구는 계속 진행한다.
실패하면 `target/fuzz`에 소스와 입력 종류·시드·컴파일러 버전을 보존한다. 같은 실패가 재현되는 범위에서 입력을 줄인다.
MIR 테스트는 실제 제어 흐름을 포함한 모듈을 256번 변형해 잘못된 블록, 호출과 피연산자의 거부 결과가 일관적인지 검사한다.

네이티브 비교는 고정 시드로 정수 입력과 호출 순서가 다른 32개 사례를 생성한다. 원본과 포맷한 소스를
Debug와 Release에서 실행해 이름 인자의 평가, 단락 평가, `try`의 조기 반환과 Drop 순서를 계산한 결과와 대조한다.
실패하면 `target/native-profile-tests`에 두 소스와 기대 출력을 남긴다.

```powershell
cargo test --locked --offline -p nova-cli --test native_profiles -- --ignored
```

## 컴파일러 호환성 비교

같은 언어 버전에서도 컴파일러의 소스, 빌드 설정 또는 Rust 도구가 바뀌면 빌드 식별자가 달라진다.
`nova version --format json`과 패키지 오브젝트 메타데이터에 `compiler_build`를 기록한다.
빌드 식별자가 없거나 다른 캐시 기록은 새로 빌드한다.

```sh
sh tools/tests/compatibility.sh /path/to/old/nova /path/to/new/nova
```

두 실행 파일 모두 Clang 21.1.8을 사용하는 x86_64 Linux GNU 빌드다.
비교는 디버그·릴리스의 정상 예제 출력과 정리 순서, 거부된 프로그램의 진단 코드·바이트 범위,
이전 잠금 파일의 수용 및 유지, 새 오브젝트 생성과 같은 빌드에서의 재사용을 확인한다.
두 버전에서 실행할 예제 목록은 이전 컴파일러 기준으로 고정한다. 검증은 새 임시 작업 디렉터리 안의 패키지 사본에서 실행한다.
컴파일러 식별자 검사에서는 크레이트의 `target`에 네이티브 실행 파일이나 생성한 Rust 소스를 두어도 식별자가 유지되고, 실제 Rust 소스를 바꾸면 식별자가 달라지는지 확인한다.

Windows와 Linux의 [런타임 ABI 검사](crates/nova-cli/tests/runtime_abi.rs)는 두 컴파일러가 만든 오브젝트를 ABI 1·2 런타임과 교차 연결한다. ABI 1 오브젝트는 두 런타임에서 실행된다. ABI 2 오브젝트는 ABI 2 심벌을 참조하므로 ABI 1 런타임으로 연결하면 해당 심벌에서 오류가 발생한다. 이 네 가지 조합을 최적화 수준 0과 2에서 검사한다.

```sh
NOVA_ABI_BASELINE_COMPILER=/path/to/abi1/nova \
NOVA_ABI_BASELINE_RUNTIME=/path/to/abi1/crates/nova-cli/runtime/stage_a.rs \
cargo test --locked --offline -p nova-cli --test runtime_abi -- --ignored
```

## 릴리스 설치 검증

`nova version`은 컴파일러와 언어 버전, 런타임 ABI, LLVM, 최소 Rust 버전과 네이티브 대상을 표시한다.
`nova version --format json`은 같은 정보를 자동 검사에서 읽을 수 있게 출력한다.

```powershell
nova version --format json
./tools/tests/windows-release.ps1
```

Windows 스크립트와 [Linux 검증](#linux-x64-네이티브-검증)은 각각 새 경로에 `cargo install --locked --offline`으로 Nova를 설치한다.
설치된 바이너리로 예제를 실행하고 복사한 바이너리와 `version.json`의 SHA-256을 `SHA256SUMS`에 기록한다.
`cargo uninstall --offline` 뒤 설치 파일이 사라지고 검증용 사본과 체크섬이 일치하는지 확인한다.
Windows는 `target/windows-release-*/nova-windows-x64-msvc.zip`을, Linux는 검증 컨테이너의 `target/linux-install.*/nova-linux-x64-gnu.tar.gz`를 생성한다. 압축 파일 옆에 SHA-256 파일을 만들고, 새 디렉터리에 압축을 풀어 내부 파일의 체크섬과 버전 정보를 확인한 뒤 Hello 예제를 실행한다.
Rust 1.80.0에서는 `cargo check --locked --offline --workspace --all-features`를 별도 검사한다.

`Rust checks`를 수동 실행하면 `linux-candidate-*`와 `windows-candidate-*` 아티팩트에 각 설치 아카이브, 외부 SHA-256 파일, `version.json`을 14일간 보관한다. `candidate-evidence` 작업은 각 네이티브 작업에서 받은 아티팩트 ID로 다시 내려받아 SHA-256과 버전 정보를 원래 검사 기록과 대조한다. 전체 실행이 성공했는지 확인하고, 아티팩트의 바깥쪽 ZIP을 푼 뒤 내부 설치 아카이브의 SHA-256을 실행 요약과 비교한다. 이 절차는 릴리스 승인이나 서명을 대신하지 않는다.

수동 실행의 `clean-linux`와 `clean-windows` 작업은 후보 검증 뒤 새 러너에서 설치 아카이브를 다시 받는다. 각 작업은 원래 네이티브 작업의 SHA-256과 버전 정보를 대조하고, 소스 트리 없이 별도 디렉터리에서 Hello 프로그램을 debug와 release로 실행한 뒤 설치 파일을 제거한다. Linux는 네트워크를 끈 검증 컨테이너를 사용한다. 두 환경 모두 네이티브 빌드에 필요한 Rust와 LLVM 도구 체인을 준비한다.

[릴리스 준비 상태](docs/development-v0.1/RELEASE_STATUS.md)

## 린트 규칙

```powershell
nova lint examples/hello.nova
nova lint src/main.nova --deny unused-local --allow helper::unused-import
nova lint src/main.nova --fix
```

`nova lint`는 소스와 패키지 대상으로 동작한다. `unused-local`과 `unused-import`는 기본 경고이고
`shadow`는 명시해 켠다. 규칙 이름 또는 `all`을 `--allow`, `--warn`, `--deny`에 전달한다.
`모듈경로::규칙`으로 범위를 지정하면 전역 설정보다 우선한다. 같은 범위에서는 개별 규칙이 `all`보다 우선하며,
같은 선택자를 반복하면 마지막 값을 사용한다. 경고와 오류는 표준 오류로 전달하고, 오류가 있으면 종료 코드 1을 반환한다.
컴파일 오류는 린트 수준과 관계없이 보고한다.

`--fix`는 진입 파일의 미사용 지역 변수 이름에 밑줄을 붙일 수 있다. 초기화식은 그대로 실행된다.
새 이름이 기존 이름과 충돌하거나 수정이 가져오기와 다른 모듈에 영향을 줄 수 있으면 그대로 둔다.
변경된 소스를 이름·타입·소유권 검사에 다시 통과시킨 뒤 파일을 교체한다.

## 소스 분석 캐시

편집기 세션은 경로, 파일 번호와 소스 바이트가 같은 파일의 파싱과 HIR 변환 결과를 재사용한다.
모듈 검색, 패키지 의존성, 이름과 타입 검사는 현재 입력으로 계산한다.
초기화 요청에서 `initializationOptions.disableSourceCache`를 `true`로 지정하면 소스 분석을 매번 새로 수행한다.
캐시를 켠 경우와 끈 경우에 의존성 변경, 구문 오류 복구와 편집기 응답이 같은지 비교한다.

```powershell
cargo test --offline --locked -p nova-driver --lib --test modules cache
cargo test --offline --locked -p nova-cli --test lsp
```

## 편집기 언어 서버

편집기의 LSP 실행 명령에 `nova lsp`를 등록한다. 서버가 표준 입출력에서 LSP 3.17 메시지를 주고받는다.
위치는 0부터 시작하는 줄과 UTF-16 오프셋을 사용한다. 진단과 포맷은 `nova check`와 `nova fmt`의 구현을 공유한다.
보내는 진단에 문서 버전을 넣고, 이전 버전이 도착하면 무시한다. 열려 있는 Nova 파일은 저장 전에도 같은 모듈 검색에 사용한다.
기본 모듈 기준은 현재 문서의 디렉터리다. 다른 기준이 필요하면 초기화 요청의 `initializationOptions.sourceRootUri`에
로컬 디렉터리의 `file://` URI를 입력한다. 패키지 문서는 가장 가까운 `nova.toml`을 찾아 오프라인으로 의존성을 해석한다.
편집기 분석에도 패키지 별칭과 미저장 의존 모듈이 적용된다.
[Microsoft의 LSP 3.17 명세](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/)

이름 해석이 가능한 소스에서 자동 완성, 커서 위치의 정의 이동과 참조 조회, 기호 종류와 이름 표시를 지원한다.
파싱 오류가 있어도 편집 중인 파일을 복구할 수 있으면 현재 버퍼의 기호로 부분 자동 완성을 제공한다.
편집기가 다음 입력에 후보를 다시 요청할 수 있도록 `isIncomplete`를 설정한다. 지역 바인딩은 초기화를 포함한
선언 전체가 끝난 위치부터 후보에 들어간다. CRLF와 이모지가 포함된 미저장 버퍼를 연이어 편집하며 이 동작을 검증한다.
[Microsoft의 LSP 자동 완성 명세](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/language/completion.md)

편집기의 `$/cancelRequest`는 진행 중인 요청 ID에만 적용된다. 대기 중이면 분석을 건너뛰고, 분석 중이면
응답을 보내기 전에 결과를 폐기한다. 해당 요청에는 LSP 오류 `-32800`을 한 번 반환한다.
[Microsoft의 LSP 요청 취소 명세](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/specification.md#cancellation-support)

지역 변수의 이름을 바꾸면 람다의 캡처 목록과 본문에서 같은 변수를 가리키는 참조도 갱신한다. 캡처의 `take`와 `change` 표기는 유지한다. 편집 요청에 현재 문서 버전을 넣으며, 새 이름이 다른 지역 변수를
가리키게 하거나 기존 참조를 가리면 거부한다.

최상위 함수는 선언, 가져오기 이름 또는 참조에서 이름을 바꿀 수 있다. 작업공간의 함수 선언, 파일 간 가져오기와 호출을 함께 갱신하고, `as`로 지정한 별칭과 별칭 사용은 보존한다. 선언이나 호출 위치에서 새 이름이 충돌하면 변경 전체를 거부한다. 열린 문서는 버전이 있는 미저장 내용으로, 닫힌 문서는 버전 없이 디스크 내용으로 편집 범위를 반환한다. [Microsoft의 LSP 문서 편집 명세](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/types/textDocumentEdit.md)

편집기의 `workspaceFolders` 또는 `rootUri`를 사용한다. 편집기가 작업공간을 지정하지 않으면 설정한 소스 루트, 가까운 패키지 디렉터리, 현재 파일의 디렉터리 순서로 사용한다. 빌드 및 캐시 디렉터리는 검색에서 제외하며, 파일 수나 크기 한도에 도달하거나 후보를 해석할 수 없으면 편집 요청이 실패한다. 최상위 함수 매개변수는 선언, 본문, 캡처 또는 호출의 이름 인자에서 이름을 바꿀 수 있다. 별칭으로 호출한 경우도 해당 함수의 인자 이름을 함께 갱신한다. 지역 람다 매개변수는 중첩 캡처와 직접 호출의 이름 인자도 함께 갱신한다. 여러 분기에서 반환한 람다는 첫 번째 반환 지점의 매개변수를 바꾸면 다른 모듈의 호출에도 새 이름을 적용한다. 다른 반환 지점의 매개변수는 그 람다 안에서만 바뀐다. 구조체·열거형·인터페이스·타입 별칭의 이름을 바꾸면 타입 표기, 생성자, 패턴, 제약과 가져오기를 함께 수정한다. 명시한 가져오기 별칭과 같은 이름의 제네릭 매개변수는 보존한다. 인터페이스 메서드 선언에서 이름을 바꾸면 타입 검사기가 연결한 구현과 제네릭 제약을 통한 호출까지 함께 갱신한다. 한 구현이 다른 인터페이스의 같은 이름도 충족하면 변경을 거부한다. 인스턴스 메서드의 이름을 바꾸면 타입 검사기가 같은 선언으로 연결한 호출만 수정한다. 필드나 메서드와 충돌하거나 인터페이스가 요구하는 이름을 구현 하나에서만 바꾸려 하면 변경을 거부한다.

```powershell
cargo build --locked --offline -p nova-cli
cargo test --locked --offline -p nova-cli --test lsp
```

## Option과 Result 상태 조회

`Option<T>`에 `isSome()`과 `isNone()`을, `Result<T, E>`에 `isSuccess()`와 `isError()`를 호출한다.
모두 인수 없이 `bool`을 반환한다. `pure` 함수에서 사용할 수 있으며 상태만 읽고 내부 값의 소유권을 유지한다.
[예제](examples/sums.nova)는 문자열을 담은 `Option`과 `Result`를 조회한 후 문자열을 출력하고, 배열을 담은 `Option`을 두 번 조회한 후 배열을 꺼낸다.

```powershell
nova test examples/sums.nova
nova test examples/sums.nova --profile release
```

## 기본 타입 메서드

```powershell
nova test examples/primitives.nova
nova test examples/primitives.nova --profile release
```

[예제](examples/primitives.nova)에는 정수 경계, NaN·무한대·음수 0, 한글이 포함된다.
아래 메서드는 모두 값을 읽으며 `pure` 함수에서도 호출할 수 있다.

| 수신자 | 호출 | 결과 |
|---|---|---|
| 부호 있는 정수와 없는 정수 8·16·32·64비트 | `checkedAdd`, `checkedSub`, `checkedMul` | 같은 폭의 계산 결과를 담은 `Option`, 오버플로면 `none` |
| 같은 정수형 | `wrappingAdd`, `wrappingSub`, `wrappingMul` | 수신자 비트 폭에서 순환한 같은 타입의 정수 |
| `float32`, `float64` | `isNaN()`, `isInfinite()`, `abs()` | NaN 여부, 양·음의 무한대 여부, 부호 비트를 지운 절댓값 |
| `char` | `isAscii()` | 스칼라 값이 0~127이면 `true` |
| 정수·실수·문자·불리언 | `toString()` | 문자열 보간과 동일한 표기의 소유 문자열 |

산술 메서드는 수신자 타입에 맞는 위치 인자 하나를 받는다. 일반 연산자 `+`, `-`, `*`의 정수 오버플로 중단 동작은 유지한다.
산술과 분류는 O(1)이며 문자열 변환은 출력 길이에 비례한다.
Windows 네이티브 테스트 `primitive_methods_match_wrapping_and_checked_integer_boundaries`는 128비트 정수로 계산한 결과와 48개 입력의 두 방식 출력을 비교한다.

### 고정 폭 정수 파싱

`int8::parse(text)`와 다른 고정 폭 정수의 `parse`는 `Result<T, ParseError>`를 반환한다.
입력 전체가 선택적인 `+` 또는 `-`와 하나 이상의 ASCII 10진 숫자로 이루어져야 한다.
공백, 밑줄, NUL, 다른 숫자 문자나 접미사가 있으면 `ParseError::InvalidInput`이다.
형식이 올바르지만 값이 대상 타입의 범위를 벗어나면 `ParseError::OutOfRange`다.
`-0`은 부호 없는 타입에서도 0이다. 입력 문자열은 빌려 읽고, 처리 시간은 바이트 수에 비례한다.

```powershell
nova test examples/integer_parse.nova
nova test examples/integer_parse.nova --profile release
```

## UTF-8 문자열 조회와 연결

```powershell
nova test examples/utf8.nova
nova test examples/utf8.nova --profile release
nova test examples/graphemes.nova
cargo test --locked --offline -p nova-cli --test graphemes
```

[예제](examples/utf8.nova)는 한글·이모지·결합 문자·NUL을 포함한다.
표의 메서드는 모두 읽기 전용이며 `pure` 함수에서도 쓸 수 있다.

| 호출 | 반환값 | 비용 |
|---|---|---|
| `s.byteLength()` | UTF-8 바이트 수 `uint64` | O(1) |
| `s.scalarLength()` | 유니코드 스칼라 수 `uint64` | O(바이트 수) |
| `s.graphemeLength()` | 확장 그래핌 클러스터 수 `uint64` | O(바이트 수) |
| `s.isEmpty()` | 빈 문자열 여부 `bool` | O(1) |
| `s.scalarAt(i)` | 0부터 시작하는 `uint64` 위치의 `Option<char>`, 범위 밖은 `none` | O(바이트 수) |
| `s.concat(t)` | 두 원본을 유지하고 연결한 소유 문자열 | O(두 문자열의 총 바이트 수) |
| `s.sliceBytes(start, end)` | 두 `uint64` 바이트 위치 사이의 복사본 또는 `BoundaryError` | O(복사한 바이트 수) |

`"A한🙂é"`는 11바이트, 유니코드 스칼라 5개다. 마지막 `e`와 결합 악센트 U+0301을 각각 3번과 4번에서 읽는다.
같은 문자열의 그래핌 수는 4다. `graphemeLength()`는 [Unicode 18.0.0 UAX #29](https://www.unicode.org/reports/tr29/tr29-49.html)의 기본 확장 그래핌 경계를 사용한다. 정규화나 지역별 조정 없이 한 번 순회하며 별도 버퍼를 할당하지 않는다. [예제](examples/graphemes.nova)는 한글 자모, 국기, 이모지 조합과 CRLF를 검사한다. 화면 표시 폭은 계산하지 않는다.
`s[i]` 형식의 문자열 인덱스도 지원하지 않는다.

### 문자열의 바이트 뷰

`s.bytes()`는 지역 변수나 매개변수에 저장된 문자열에서 `ReadOnlySpan<uint8>`을 O(1)에 빌린다.
바이트 복사 없이 인덱스, `slice`, `splitAt`으로 읽을 수 있다.
`"한🙂"`의 인덱스 0과 3에서 각각 한글과 이모지의 첫 바이트 237과 240을 읽는다.
뷰를 마지막으로 읽기 전에 원본을 변경하면 `N4201`이 발생한다. 마지막 사용이 끝나면 원본을 다시 변경할 수 있다.

```powershell
nova test examples/string_bytes.nova
nova test examples/string_bytes.nova --profile release
```

### UTF-8 바이트 범위 복사

`sliceBytes`는 끝 위치를 제외한다. `start > end` 또는 `end > byteLength()`이면
`Result::Error(BoundaryError::InvalidRange)`를 반환한다. 범위 안에서도 UTF-8 문자의
중간을 가리키는 위치가 있으면 `BoundaryError::NotCharBoundary`를 반환한다.
올바른 경계의 빈 범위는 빈 문자열이다. 성공 시 복사본을 소유하므로 원본을 바꾼 뒤에도 사용할 수 있다.

```powershell
nova test examples/string_slice.nova
nova test examples/string_slice.nova --profile release
```

### UTF-8 바이트 배열 변환

`string::fromUtf8(take data)`는 `Array<uint8>`의 전체 내용을 검사한다.
성공하면 별도 저장소를 소유하는 문자열을 반환한다. 실패하면
`Utf8Error::InvalidBytes(offset, original)`에 첫 잘못된 UTF-8 시퀀스의 바이트 위치와 원래 배열을 담는다.
`match take`로 배열을 꺼내 수정하고 다시 변환할 수 있다.
빈 배열, NUL, 한글·이모지, 잘렸거나 허용 범위를 벗어난 시퀀스를 예제에서 검증한다.

```powershell
nova test examples/string_from_utf8.nova
nova test examples/string_from_utf8.nova --profile release
```

## 성능 기준 측정

Windows와 Linux x64에서 Clang 21.1.8을 사용한다. 마지막 인수는 반복 횟수이며 기본값은 5다.

```sh
cargo bench --locked --offline -p nova-cli --bench conformance -- 5
```

벤치마크는 생성한 함수 512개와 제네릭·소유권 예제를 실행한다.
컨테이너 예제는 배열과 Map에 2만 건을 저장한 후 배열의 키로 Map 항목을 삭제해
합계와 남은 항목 수를 확인한다. 출력 예제에서는 1,024줄을 바이트 단위로 검사한다.
lexer, END 정규화, parser, HIR, 타입 검사와 단형화, MIR 검증, IR 생성 시간을 각각 기록한다.
오브젝트 빌드에는 IR 생성과 LLVM 검증이 포함된다. 런타임 컴파일·링크와 실행 시간, 실행 파일 크기도 기록한다.
모든 실행에서 표준 출력과 종료 코드를 확인한다.

모듈 33개를 새 세션, 재사용 세션, 캐시 비활성 상태에서 읽고 분석 결과가 같은지 확인한다.
이후 파일 크기를 유지하며 의존 모듈 한 개의 반환값을 바꾸고, 수정 전과 결과가 다르며
캐시를 끈 재분석과 일치하는지 확인한다. 파일 탐색과 모듈 구성 양쪽의 조회를 집계하므로
`cache_lookups`의 적중·누락·우회 횟수 합은 파일 수와 다를 수 있다.
비교 도구는 수정본의 해시도 대조하며 횟수가 누락되거나 서로 모순되면 비교를 거부한다.
양쪽 운영체제의 CI는 각 예제를 한 번 실행해 정확성을 검사한다. 성능 판정에는 별도의
반복 측정과 아래의 지표별 기준을 사용한다.
JSON 보고서에 표본, 중앙값, 표준편차, 대상, 도구 버전과 CPU 정보를 담는다.
벤치마크 프로세스의 최대 메모리 사용량을 Linux에서는 `VmHWM`, Windows에서는 `PeakWorkingSet64`로 읽어 KiB로 기록한다. 외부 컴파일러와 실행한 프로그램의 메모리는 포함하지 않는다. Windows에서는 시간 측정이 끝난 뒤 Windows PowerShell로 조회한다.

`cpu_governor`에는 Linux의 CPU 주파수 정책 또는 Windows의 활성 전원 구성표 GUID를 기록한다. 조회할 수 없으면 `null`이다. 전원 정책이 다르거나 한쪽에서만 최대 메모리를 측정했다면 비교를 거부한다. 두 보고서 모두 정책이 비어 있으면 같은 전원 설정인지 별도로 확인한다.
새 세션 측정에는 파일 시스템 캐시가 남아 있다. 하드웨어와 도구 버전별로 보고서를 보관한다.

### 0.1 릴리스 성능 판정

2026-12-18 사용자 승인에 따라 각 지표에서 **후보 3회의 중앙값이 기준 3회의 최댓값을 초과하면 재검토**한다. 같으면 통과한다. 시간과 크기는 실행별 5회 표본의 중앙값을 먼저 구하며, 최대 메모리는 실행별 측정값을 사용한다. 초과는 원인 조사 대상이며 성능 회귀 확정이나 자동 배포 승인을 뜻하지 않는다.

[기준 커밋 a7c1d25](https://github.com/blackvrice/nova/commit/a7c1d25f17cc81fd0e34599592bfc08af25f795e)의 [측정 실행](https://github.com/blackvrice/nova/actions/runs/50199857008)에서 수집한 원본을 저장했다. 각 파일에 시간 44개, 실행 파일 크기 4개, 최대 메모리 1개와 환경 정보가 있다. [Linux 기준](tools/tests/baselines/a7c1d25/linux.json)은 Xeon 6975P-C, [Windows 기준](tools/tests/baselines/a7c1d25/windows.json)은 EPYC 9V74에서 측정했다. Linux 전원 정책은 수집되지 않았다. 환경이 다르면 같은 러너에서 기준 커밋과 후보를 다시 측정한다.

```sh
node tools/tests/compare-benchmarks.mjs --calibrate target/new1.json target/new2.json target/new3.json > target/candidate-set.json
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/a7c1d25/linux.json target/candidate-set.json --observed-max
```

Windows에서는 `windows.json`을 사용한다. 종료 코드 0은 전부 통과, 1은 `exceeded`인 지표 재검토, 2는 비교 불가다. 기준 중앙값이 0이고 후보가 양수이면 증가율은 `null`이지만 실제 측정값과 최댓값을 비교한다.

### 별도 백분율 비교

같은 머신과 도구로 기준 빌드와 후보 빌드의 JSON을 각각 저장한다. 비교 도구는 CPU, 도구 버전, 반복 수, 최적화 옵션과 입력의 SHA-256이 일치하는 보고서에서 단계별 중앙값, 실행 파일 크기와 측정 가능한 최대 RSS를 비교한다. 마지막 인수로 허용할 증가율을 백분율로 지정한다.

```sh
cargo bench --locked --offline -p nova-cli --bench conformance -- 5 > target/benchmark-candidate.json
node tools/tests/compare-benchmarks.mjs target/benchmark-baseline.json target/benchmark-candidate.json "$NOVA_MAX_REGRESSION_PERCENT"
```

종료 코드는 모든 지표 통과 시 0, 지정한 증가율보다 큰 지표가 있으면 1, 입력 보고서를 비교할 수 없으면 2다.

허용 증가율을 결정하기 전에 같은 컴파일러 빌드와 환경에서 독립적으로 세 번 이상 측정한다. 각 실행의 반복 횟수도 같아야 한다.

GitHub Actions에서 `Rust checks`를 수동 실행하면 Linux와 Windows가 각각 같은 러너에서 5회 반복 측정을 세 번 수행한다. 실행 결과의 `linux-calibration-*`, `windows-calibration-*` 아티팩트에서 각 환경의 `baseline.json`을 받을 수 있다. 호스팅 러너는 실행마다 하드웨어가 달라질 수 있으므로 이 자료는 변동 폭을 조사하는 용도로 사용한다. 일반 푸시와 PR은 기존 단일 실행 검사만 수행한다.

```sh
node tools/tests/compare-benchmarks.mjs --calibrate target/run1.json target/run2.json target/run3.json > target/baseline.json
node tools/tests/compare-benchmarks.mjs target/baseline.json target/candidate.json "$NOVA_MAX_REGRESSION_PERCENT"
```

각 실행의 중앙값(최대 RSS는 실행별 측정값)을 모아 최솟값, 중앙값, 최댓값, 중앙 절대 편차를 계산한다. `max_increase_percent`는 중앙값 대비 최댓값의 증가율이며 중앙값이 0이면 `null`이다. 짧은 단계에서는 작은 시간 차이도 큰 비율로 나타나므로 절대 편차를 함께 확인한다. 이 결과는 비교 허용치를 자동으로 변경하지 않는다.

저장한 기준 파일에는 요약과 각 실행의 입력 및 측정값이 포함된다. 다시 읽을 때 각 보고서를 검증하고 요약을 재계산해 저장값과 다르면 종료 코드 2를 반환한다. 이 검사는 파일 출처를 인증하지 않는다. Clang의 `InstalledDir`은 제거하지만 CPU와 도구 버전 등 환경 정보는 남으므로 공유 전에 확인한다.

후보도 독립적으로 세 번 이상 측정했다면 양쪽 실행별 중앙값의 중앙값을 비교할 수 있다. 수동 CI 실행 두 건에서 같은 플랫폼의 기준 파일을 각각 받아 아래 두 파일명으로 저장해도 된다.

```sh
node tools/tests/compare-benchmarks.mjs --calibrate target/new1.json target/new2.json target/new3.json > target/candidate-set.json
node tools/tests/compare-benchmarks.mjs target/baseline.json target/candidate-set.json "$NOVA_MAX_REGRESSION_PERCENT"
```

`candidate_runs`는 후보 실행 횟수다. 지표별 `candidate_min`, `candidate_max`, `candidate_median_absolute_deviation`으로 후보 측정의 분산 정도를 확인한다. 실행별 극단값은 판정 기준에 더하지 않는다. 양쪽 빌드 식별자는 달라도 되지만 CPU, 도구 체인, 반복 횟수와 입력 조건은 같아야 한다. 같은 운영체제라도 CPU가 다르면 비교를 거부한다.

기준 파일을 따로 저장하지 않고 비교하려면 아래처럼 후보 파일과 허용률을 먼저 지정한다. 기준 보고서는 같은 빌드에서 세 번 이상 독립 실행한 결과여야 한다. 후보 파일을 기준 목록에 다시 넣을 수 없다.

```sh
node tools/tests/compare-benchmarks.mjs --baseline-set target/candidate.json "$NOVA_MAX_REGRESSION_PERCENT" target/run1.json target/run2.json target/run3.json
```

각 지표의 기준은 실행별 중앙값의 중앙값이다. 후보가 기준 실행의 최솟값과 최댓값 사이에 있는지는 `within_observed_range`에 표시한다. 그 범위에 들어도 지정한 허용률을 초과하면 종료 코드는 1이다. 기준이 0이고 후보가 양수이면 증가율을 구할 수 없어 2로 종료한다.

## 환경 변수 조회

`Env::get(name)`은 현재 프로세스의 환경을 읽어 `Result<Option<string>, EnvError>`를 반환한다.
이름이 없으면 `Success(none)`이고 값이 빈 문자열이면 `Success(Some(""))`이다.
빈 이름, `=` 또는 NUL이 포함된 이름은 `EnvError::InvalidName`이다.
유니코드로 변환할 수 없는 값은 데이터를 출력하지 않고 `EnvError::InvalidEncoding`을 반환한다.
`pure` 함수에서 직접 또는 간접 호출하면 `N3301`이 발생한다.

Windows 네이티브 회귀 검사와 Linux 오프라인 검증 스크립트가 테스트 전용 환경 변수를 설정한다.
두 프로필에서 빈 값과 미설정, 한글·이모지, 잘못된 OS 인코딩을 검증한다.

## 시계와 경과 시간

| 호출 | 반환값 |
|---|---|
| `Clock::monotonicNow()` | 현재 프로세스에서 경과 시간을 잴 때 쓰는 `Instant` |
| `Clock::elapsed(start)` | `Duration::Nanoseconds(uint64)` |
| `Clock::wallNow()` | Unix 기준 시각을 나타내는 `Timestamp::UnixMilliseconds(int64)` |

경과 시간 계산은 단조 시계만 사용한다. `Instant`의 내부 값은 프로그램에서 직접 만들거나 읽을 수 없다.
시스템 시각은 조정될 수 있으며 Unix 기준 이전의 시각은 음수 밀리초로 표현한다.
세 호출은 외부 상태를 읽으므로 `pure` 함수에서 사용할 수 없다. [Rust 단조 시계](https://doc.rust-lang.org/std/time/struct.Instant.html)·[Rust 시스템 시계](https://doc.rust-lang.org/std/time/struct.SystemTime.html)

```sh
nova test examples/clock.nova
nova test examples/clock.nova --profile release
```

Linux 네이티브 검사는 테스트 프로세스의 벽시계를 1,000.123초에서 900.123초로 되돌린다.
Debug와 Release에서 `Clock::wallNow()`가 바뀐 시각을 반환하고 `Clock::elapsed(start)`가 계속 증가하는지 확인한다.

## 운영체제 난수

`Random::fillSecure(buffer)`는 빌린 `Span<uint8>`만 채우고 `Result<(), RandomError>`를 반환한다.
실패하면 `RandomError::OsFailure(int32)`에 OS 오류를 담고 원래 바이트를 보존한다.
임시 버퍼의 시간과 메모리 비용은 뷰의 길이에 비례한다. 길이가 0이면 운영체제를 호출하지 않는다.
`pure` 함수와 읽기 전용 뷰에서는 사용할 수 없다. [Linux getrandom](https://man7.org/linux/man-pages/man2/getrandom.2.html)·[Windows BCryptGenRandom](https://learn.microsoft.com/en-us/windows/win32/api/bcrypt/nf-bcrypt-bcryptgenrandom)

```sh
nova test examples/random_secure.nova
nova test examples/random_secure.nova --profile release
```

### 시드 기반 난수

`Random::seeded(seed: uint64)`는 `RandomState`를 만든다.
`Random::next(state)`는 `(uint64, RandomState)`로 다음 값과 새 상태를 돌려준다.
두 함수는 `pure`에서 사용할 수 있다. 동일한 시드는 Windows와 Linux에서 같은 수열을 만든다.
상태를 따라가며 재현 가능한 테스트와 시뮬레이션에서 사용한다. [SplitMix64 기준 구현](https://prng.di.unimi.it/splitmix.c)

```sh
nova test examples/random_seeded.nova
nova test examples/random_seeded.nova --profile release
```

## 파일 열기와 닫기

`File::open(path, mode)`는 `Result<File, IoError>`를 반환한다. `FileMode::Read`는
기존 파일을 열고, `Write`는 새 파일을 만들거나 기존 파일을 비운다. `Append`는
새 파일을 만들거나 기존 내용을 보존한다.

`File`은 이동하는 소유 타입이다. `File::close(take handle)`은 파일을 소비하고
닫기 오류를 반환한다. 스코프가 끝날 때도 남아 있는 파일을 닫는다.
`IoError`는 실패한 연산을 variant로, 오류 분류와 OS 코드를 페이로드로 담는다.
운영체제 호출 전에 거부한 빈 경로나 NUL이 든 경로의 OS 코드는 0이다.
파일을 여는 함수와 파일 정리로 I/O가 일어나는 함수는 `pure`에 사용할 수 없다. [Rust 파일 열기 옵션](https://doc.rust-lang.org/std/fs/struct.OpenOptions.html)·[Linux close](https://man7.org/linux/man-pages/man2/close.2.html)·[Windows CloseHandle](https://learn.microsoft.com/en-us/windows/win32/api/handleapi/nf-handleapi-closehandle)

네이티브 회귀 검사는 임시 경로를 전달해 디버그·릴리스에서 한글 경로, 미존재 파일, 명시적 닫기와 스코프 정리를 검증한다.
예제는 인수로 받은 경로에 파일을 만든다.

### 파일 바이트 읽기와 쓰기

| 호출 | 결과 |
|---|---|
| `file.read(buffer: Span<uint8>)` | 읽은 바이트 수 또는 `IoError::ReadFailed` |
| `file.write(buffer: ReadOnlySpan<uint8>)` | 기록한 바이트 수 또는 `IoError::WriteFailed` |
| `file.flush()` | 파일 내용을 동기화한 결과 또는 `IoError::FlushFailed` |

읽기와 쓰기는 한 번에 처리한 바이트 수를 반환한다. 길이가 있는 버퍼의 읽기가 0을 반환하면 파일 끝이다.
오류는 분류와 OS 코드로 보고하며 파일 경로나 바이트 내용을 오류에 담지 않는다.
검증에서는 NUL과 한글·이모지가 포함된 파일, 부분 읽기와 EOF, 읽기 전용 파일에 대한 쓰기 실패를 검사한다.
Linux에서는 비차단 소켓을 이용한 부분 쓰기와 낮은 권한으로 파일을 열 때의 `PermissionDenied`를 확인한다.

### 표준 입력·출력

`Stdin::read`는 가변 바이트 뷰에 읽고 실제 바이트 수를 반환한다.
`Stdout::write`와 `Stderr::write`는 읽기 전용 바이트 뷰를 각각의 스트림에 전달한다.
각 출력의 `flush()`는 버퍼를 비운 결과를 반환한다.
읽기·쓰기·플러시의 오류에는 파일과 같은 `IoError` 분류를 사용한다.
Linux의 닫힌 파이프 검사에서는 `BrokenPipe`를 받은 프로그램이 표준 오류에 결과를 출력하고 정상 종료한다.

```sh
printf 'A\000한\n' | nova run examples/streams.nova
```

## Linux x64 네이티브 검증

Linux x86_64 GNU 환경에서 Rust, 시스템 링커와 Clang 21.1.8로 빌드한다. `NOVA_CLANG`은 실행 파일 경로나 명령 이름이다.
`build`, `run`과 `test`는 호스트에 맞는 대상을 선택한다. Linux에서는 ELF 오브젝트 `module.o`와 `nova-program`을 만든다.
`build -o`는 새 파일에 복사하고 읽기 권한이 있는 사용자에게 실행 권한을 추가한다.
`emit-ir`의 기본 대상은 기존 Windows x64 MSVC다. Linux용 IR만 필요할 때는 `--target x86_64-unknown-linux-gnu`를 지정한다.

```sh
export NOVA_CLANG=clang-21
cargo build --locked --offline -p nova-cli
target/debug/nova run examples/hello.nova
target/debug/nova test --manifest-path examples/packages/verify/nova.toml --offline --jobs 2
```

Docker가 있는 x86_64 호스트에서는 저장소 루트에서 다음 명령으로 현재 커밋을 검증할 수 있다.
첫 명령은 Ubuntu 26.04 환경에 도구를 설치한다. 두 번째 명령은 네트워크를 끄고 소스 사본을 빌드한다.
[검증 스크립트](tools/tests/linux/native.sh)는 두 프로필에서 Stage D와 C 수학 함수 호출을 비교하며,
유니코드 경로와 인수, 잠긴 패키지, 캐시 재사용, 빌드 정리도 검사한다.

```sh
docker build --tag nova-verify:llvm-21.1.8 tools/tests/linux
git archive HEAD .cargo Cargo.toml Cargo.lock crates vendor examples tools/tests/fixtures tools/tests/linux |
  docker run --rm -i --network none nova-verify:llvm-21.1.8 sh -ec 'tar -xf - && sh tools/tests/linux/native.sh'
```

## 테스트 실행

```powershell
nova test tools/tests/fixtures/stage-d/generics.nova tools/tests/fixtures/stage-d/interfaces.nova --check
nova test --manifest-path examples/packages/verify/nova.toml --offline --jobs 2
nova test --manifest-path examples/packages/verify/nova.toml --package-target arithmetic --profile release --timeout-ms 5000
```

파일을 여러 개 주거나 [예제](examples/packages/verify/nova.toml)처럼 `kind = "test"`인 실행 대상을 선언한다.
패키지에서 `nova test`는 테스트 대상만 선택한다. `run`과 `build`는 계속 `bin`을 사용한다.
모든 대상의 기대 결과와 소스, `main()` 진입점을 먼저 검사한다. `--check`는 여기에서 종료한다.

`name.nova` 옆의 `name.stdout.txt`와 `name.stderr.txt`는 줄바꿈을 포함한 바이트 단위로 비교한다.
파일이 없으면 표준 출력은 비교하지 않으며 표준 오류는 빈 값으로 기대한다.
`name.exit.txt`에는 0~255의 종료 코드를 적는다. 기본값은 0이다.
잘못된 기대 파일은 종료 코드 2로 거부한다. 소스 오류나 테스트 실패는 1, 도구·링크 실패는 3이다.

Windows x64 MSVC 또는 Linux x64 GNU에서 LLVM 21.1.8을 사용한다. 모든 프로그램을 빌드한 뒤 각 빌드 디렉터리에서 별도 프로세스를 시작한다.
테스트에는 표준 입력을 연결하지 않는다. 각 출력 스트림과 기대 파일은 최대 8 MiB다.
기본 실행 제한은 대상마다 30초이며 빌드 시간은 포함하지 않는다. `--jobs`로 동시에 실행할 수를 1~64 사이에서 정한다.
기본값은 1이다. 시간 초과 시 직접 실행한 프로그램을 종료하고, 나머지 결과도 입력 순서로 보고한다.
별도 프로세스는 파일 접근이나 네트워크 권한을 제한하지 않으므로 신뢰하는 소스만 실행한다.

## 공개 API 문서

```powershell
nova doc examples/api.nova -o api.html
nova doc examples/api.nova --format json | ConvertFrom-Json
nova doc --manifest-path examples/packages/arithmetic/nova.toml --offline
```

`nova doc`은 소스와 도달 가능한 모듈을 검사하고 선택한 패키지의 공개 API만 출력한다.
기본은 HTML 표준 출력이다. `-o`는 새 파일만 만든다. `--format json`은 검색용 색인으로,
스키마 버전 1과 언어 버전, 항목별 경로·시그니처·문서 원문·HTML 앵커·모듈 내 UTF-8 바이트 범위 [start, end)를 담는다.
JSON 문서 원문을 HTML에 삽입할 때는 호출자가 이스케이프한다.

공개 선언 바로 위에 단독 행으로 이어진 `///` 주석이 붙는다. 빈 줄은 연결을 끊는다.
예제의 [`Counter::add`]처럼 대괄호 안에 백틱으로 경로를 쓰면 해당 공개 항목에 연결된다.
해결할 수 없거나 모호한 참조는 N8301이다. HTML은 주석과 시그니처를 이스케이프한다.
기본값 식·상수 초기값·함수 본문·비공개 멤버는 싣지 않는다. 공개 시그니처의 비공개 타입 이름과 기본값은 `…`로 표시한다.

[예제](examples/api.nova)의 Nova 코드 블록처럼 백틱 세 개와 `nova`로 시작하는 예제마다 별도 외부 모듈을 만든다.
각 예제는 완전한 선언으로 작성하며 `use api::identity`처럼 현재 패키지에서 읽은 모듈의 공개 항목을 가져올 수 있다.
프런트엔드와 MIR 검증을 수행하며 링크하거나 실행하지 않는다. 오류가 있으면 출력 전에 종료한다.
진단 경로 끝의 `#example-L숫자.nova`는 원본에서 코드 블록이 시작된 행이며 세부 행·열은 예제 기준이다.

## 소스 포맷

```powershell
nova fmt examples/arguments.nova --check
'func main(){let x=1+2;print("{x}")}' | nova fmt -
nova fmt src/main.nova src/helper.nova
```

`nova fmt`은 지정한 UTF-8 파일을 네 칸 들여쓰기와 LF 줄바꿈으로 정리한다. 기본 줄 너비는 100자다. 긴 식은 쉼표와 연산자 뒤에서 나누며 문자열과 주석의 내용은 그대로 둔다. 분리할 수 없는 토큰은 100자를 넘을 수 있다. `-`는 표준 입력을 받아 결과를 표준 출력에 쓴다.

`--check`는 파일에 쓰지 않는다. 변경이 필요하면 첫 차이가 난 줄을 표준 오류에 표시하고 1을 반환한다. 모든 입력이 이미 정리돼 있으면 0을 반환한다. 여러 파일을 받으면 쓰기 전에 전부 파싱한다. 변경할 결과의 구문 트리 구조, 토큰과 주석, 재포맷 결과를 검사한다. 인코딩이나 구문 오류가 있으면 원본을 보존한다. 저장은 각 파일과 같은 디렉터리의 임시 파일로 수행하며 파일별로 교체한다. 모든 변경본과 복구에 필요한 원본 사본을 첫 교체 전에 준비한다. 뒤쪽 파일을 저장하지 못하면 앞서 교체한 파일을 역순으로 복구하고 코드 3으로 종료한다. 복구할 파일이 포맷 결과와 달라졌다면 덮어쓰지 않는다. 복구 실패 시 표준 오류에 표시된 임시 백업 경로에서 원본을 확인할 수 있다. 프로세스 강제 종료나 검사 직후의 동시 변경까지 보호하는 일괄 트랜잭션은 아니다.

## 패키지 빌드 정리

패키지의 `build`와 `run`은 매니페스트가 있는 디렉터리 아래 `target/nova-build-v1/`에 실행별 디렉터리를 만든다. 링크가 끝나면 생성 파일 목록과 SHA-256 체크섬을 `.nova-build-v1`에 기록한다.

```powershell
nova build --manifest-path examples/hello-package/nova.toml --locked --offline
nova clean --manifest-path examples/hello-package/nova.toml --dry-run
nova clean --manifest-path examples/hello-package/nova.toml
cargo test --offline -p nova-driver --test clean
```

`--dry-run`은 지울 빌드 수와 건너뛸 항목 수만 출력한다. `clean`은 지정한 패키지의 완료 기록과 파일 목록, 체크섬이 일치하는 빌드만 정리한다. 파일이 바뀌었거나 추가된 디렉터리와 미완성 빌드는 보존한다. 심볼릭 링크와 Windows 정션을 따라가지 않는다. 별도 `-o` 출력, 소스, 잠금 파일, Git 소스 캐시와 공유 오브젝트 캐시도 보존한다. 단일 파일로 만든 기존 `target/nova-stage-a` 빌드는 정리 대상에서 제외한다.

## 프로그램 인수

`nova run`에서 첫 번째 `--` 뒤에 놓인 문자열은 모두 프로그램에 전달된다. `args()`는 실행 파일 이름을 제외한 인수를 순서대로 담은 `Array<string>`을 반환한다. 인수가 없으면 빈 배열이다. [예제](examples/arguments.nova)는 인수의 개수를 출력한 뒤 각 값을 한 줄씩 출력한다.

```powershell
nova run examples/arguments.nova -- "두 단어" --profile "가나다"
# 3
# 두 단어
# --profile
# 가나다
```

컴파일러 옵션은 구분자 앞에 쓴다. 구분자 뒤의 옵션 모양 문자열과 두 번째 `--`도 일반 인수다. 셸을 거치지 않고 자식 프로세스를 시작한다. 인수는 빌드 캐시 키에 포함되지 않는다. 매니페스트에서는 `nova run --manifest-path nova.toml -- 인수`로 실행한다.

`args()`는 호출마다 독립적인 배열을 반환하고, 문자열을 인덱스로 읽으면 원래 배열을 바꾸거나 해제한 뒤에도 그 값이 유지된다. 프로세스 환경을 읽으므로 `pure` 함수에서는 호출할 수 없다. 유니코드로 변환할 수 없는 OS 인수는 값을 노출하지 않고 호출 위치에서 런타임 오류로 보고한다. `main()`의 매개변수와 반환 형식은 그대로 유지된다.

## 로컬 패키지 잠금

[세 패키지 예제](examples/packages/app/nova.toml)에서 앱은 `use math::answer`로 `arithmetic` 라이브러리의 공개 함수를 가져온다. `math`는 앱이 선언한 별칭이다. 라이브러리가 선언한 `base`는 앱에서 직접 사용할 수 없다. 각 패키지의 `helper` 모듈은 독립적이다. 같은 이름의 로컬 모듈과 의존성이 있으면 직접 가져오기에서 의존성 별칭이 우선한다.

`public` 항목만 다른 패키지에 공개된다. `internal`과 접근 지정자를 생략한 항목은 같은 패키지에서, `private` 항목은 해당 파일에서만 사용할 수 있다. 필드, 생성자, 메서드에도 이 규칙이 적용된다.

```powershell
nova run --manifest-path examples/packages/app/nova.toml --locked --offline
# result42
```

```powershell
nova lock --manifest-path examples/hello-package/nova.toml --offline
nova check --manifest-path examples/hello-package/nova.toml --package-target hello --locked --offline
cargo test --offline -p nova-driver --test lock
```

`nova lock`은 매니페스트 옆에 [nova.lock](examples/hello-package/nova.lock)을 만든다. 같은 디렉터리에 임시 파일을 쓰고 디스크에 반영한 뒤 이름을 바꾼다. `--locked`는 누락·손상·변경을 종료 코드 2로 보고하고 잠금 파일을 쓰지 않는다. `--offline`은 로컬 경로와 이미 저장한 Git 소스만 사용한다. 로컬 경로 의존성은 `[dependencies]` 아래의 `math = { path = "../math" }` 형태다. 하나의 라이브러리 대상을 가진 패키지만 의존성으로 지정할 수 있다.

그래프는 같은 패키지를 한 번만 기록한다. 순환, 한 패키지에서 같은 소스를 두 이름으로 참조하는 경우, 한 이름에 서로 다른 출처가 있는 경우를 거부한다. 한 그래프의 한도는 패키지 256개, 의존 관계 4,096개, 깊이 64다.

`sha256-tree-v1`은 매니페스트와 `.nova` 파일을 슬래시로 구분한 상대 경로의 UTF-8 바이트 순으로 정렬한다. 각 파일의 경로 길이, 경로, 내용 길이, 원본 바이트를 차례로 해시한다. 두 길이는 리틀 엔디언 64비트 정수다. `.git`, `target`, `.nova-cache` 디렉터리는 제외한다. 심볼릭 링크와 대소문자만 다른 소스 경로는 거부한다. 체크섬은 파일 변경을 검출하며 배포자의 신원을 인증하지 않는다.

## Git 의존성과 오프라인 캐시

`[dependencies]`에서 로컬 Git 저장소는 `git = "../math"`, 공개 원격 저장소는 `git = "https://example.org/owner/math.git"`으로 가리킨다. `rev`에는 전체 40자리 커밋 ID가 필요하다. 아래 PowerShell은 로컬 라이브러리의 현재 커밋을 고정할 매니페스트 한 줄을 출력한다.

```powershell
$rev = git -C ../math rev-parse HEAD
"math = { git = '../math', rev = '$rev' }"
```

```powershell
nova lock --manifest-path nova.toml
nova check --manifest-path nova.toml --locked --offline
cargo test --offline -p nova-driver --test git
```

첫 조회에는 Git이 필요하다. 저장소 루트의 `nova.toml`과 `.nova` 파일만 커밋에서 읽는다. 브랜치, 태그, 짧은 ID, 인증 정보가 포함된 URL, 심볼릭 링크와 서브모듈은 허용하지 않는다. 로컬 저장소는 `.git/objects` 디렉터리가 있어야 한다. Git 패키지 안에서는 커밋을 고정한 HTTPS 의존성만 선언할 수 있다. 추출 한도는 패키지당 파일 1,024개, 총 64 MiB, Git 트리 목록 8 MiB다.

`nova.lock`에 출처와 커밋 ID, 소스의 SHA-256 체크섬을 기록한다. `.nova-cache/git-v1`에는 출처와 커밋별로 완성된 소스 디렉터리를 저장한다. 동시 쓰기는 각각 새 디렉터리에서 진행하며 검증과 디스크 쓰기를 마친 뒤 현재 디렉터리를 가리키는 파일을 원자적으로 교체한다. 중단된 쓰기와 이전 디렉터리는 자동으로 삭제하지 않는다. 캐시가 없거나 손상되면 다시 가져온다. `--offline`은 Git을 실행하거나 캐시를 고치지 않고 종료 코드 2를 반환한다. 신뢰할 수 있는 잠금 파일과 `--locked`를 함께 사용하면 캐시와 그 안의 체크섬이 함께 바뀌어도 변경을 검출한다.

## 패키지 오브젝트 캐시

캐시 경로에는 `..`이나 심볼릭 링크, Windows 정션 등 재분석 지점을 포함하지 않는다. 상위 경로도 검사하며, 슬롯 선택 뒤 읽기와 쓰기 직전에 다시 검사한다. 경로 검사가 실패하면 오브젝트를 재사용하지 않는다. 검사와 파일 접근 사이의 동시 교체까지 막지는 못하므로 다른 사용자가 경로를 교체할 수 없는 위치를 선택한다.

Windows x64에서 패키지의 `build`와 `run`은 빌드 디렉터리에 `module.obj`와 `module.metadata.json`을 함께 쓴다. 컴파일러·런타임 ABI·대상·프로필·도구 정보와 옵션, 전체 의존성의 소스 지문, LLVM IR, 공개 C 심벌과 ABI 서명, 오브젝트 체크섬이 기록된다. 명시한 `-o` 경로로는 실행 파일만 복사한다.

오브젝트 재사용은 기본적으로 꺼져 있다. `NOVA_OBJECT_CACHE`에 기존 디렉터리의 절대 경로를 지정하면 활성화된다. **본인만 쓸 수 있는 신뢰할 수 있는 디렉터리를 사용한다.** 체크섬은 손상을 감지하지만 오브젝트와 메타데이터를 함께 바꿀 수 있는 작성자를 인증하지 않는다. `--no-cache`는 해당 빌드의 오브젝트 캐시 읽기와 쓰기를 모두 끈다. Git 소스 캐시에는 영향을 주지 않는다.

특정 빌드의 캐시만 허용하려면 신뢰하는 환경에서 `--no-cache`로 빌드한 뒤 해당 프로필의 `module.metadata.json` 전체를 마지막 줄바꿈까지 포함해 SHA-256으로 해시한다. 이 값을 캐시와 별도로 보관하고 재사용할 때 `NOVA_OBJECT_CACHE_PIN`에 64자리 16진수로 지정한다. PowerShell에서는 `(Get-FileHash -Algorithm SHA256 -LiteralPath $metadataPath).Hash`로 구할 수 있다. 검증하려는 캐시에서 기준 해시를 가져오면 위조를 구별할 수 없다.

이 변수가 설정되면 오브젝트 캐시는 읽기 전용이다. 기록의 메타데이터가 외부 해시와 일치하고, 현재 빌드 입력과 실제 오브젝트 체크섬도 일치해야 재사용한다. 빈 값, 잘못된 형식, 다른 프로필 또는 해시 불일치 시 로컬에서 다시 컴파일한다. 새 빌드 결과 자체를 고정하거나 서명을 검증하는 기능은 아니다. 일반적인 캐시 쓰기를 다시 사용하려면 환경 변수를 제거한다.

Linux에서는 캐시 루트나 nova-objects-v1 디렉터리에 그룹 또는 기타 사용자 쓰기 권한이 있으면 캐시를 비활성화한다. 같은 권한이 있는 개별 기록이나 하드 링크가 여러 개인 기록은 무시한다. 새 디렉터리와 기록의 권한 상한은 각각 0700과 0600이다. 소유자 신원과 상위 경로는 사용자가 확인해야 한다. Windows에서는 사용자별 접근 권한을 직접 제한해야 한다.

Linux x64에서는 경로 구성 요소를 링크를 따라가지 않고 열며, 슬롯이 보유한 디렉터리 파일 디스크립터를 통해 기록을 읽고 게시한다. 원래 경로가 다른 디렉터리를 가리키면 기존 슬롯의 재사용을 거부한다. `/proc/self/fd`를 사용할 수 없으면 캐시를 건너뛴다. Windows와 Linux 모두 파일을 연 뒤 종류와 크기를 다시 검사한다.

Windows에서는 캐시 디렉터리를 만들거나 기록을 열고 게시할 때 경로의 각 폴더를 정션을 따라가지 않고 연다. 삭제 공유를 허용하지 않는 핸들을 유지해 일반적인 이름 변경과 삭제를 막는다. 핸들을 확보할 수 없으면 해당 캐시 작업을 건너뛴다. 읽기는 파일을 열면, 쓰기는 게시가 끝나면 폴더 핸들을 해제한다. 작업 사이의 폴더 교체나 권한 있는 작성자의 변조까지 방지하지는 않는다.

컴파일러는 캐시의 Windows x64 COFF와 Linux x64 ELF 오브젝트에서 헤더 형식과 섹션 범위를 검사한다.
COFF의 심볼·재배치 테이블도 파일 범위 안에 있어야 한다. 체크섬이 맞아도 오브젝트가 잘렸으면 새로 컴파일한다.
[Microsoft COFF 형식](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format) · [ELF 헤더](https://gabi.xinuos.com/elf/02-eheader.html) · [ELF 섹션](https://gabi.xinuos.com/elf/03-sheader.html)

```powershell
$env:NOVA_OBJECT_CACHE = (New-Item -ItemType Directory -Force "$env:LOCALAPPDATA/Nova/Cache").FullName
nova run --manifest-path examples/packages/app/nova.toml --locked --offline -v
nova run --manifest-path examples/packages/app/nova.toml --locked --offline -v
nova run --manifest-path examples/packages/app/nova.toml --locked --offline -v --no-cache
cargo test --offline -p nova-driver --test artifact
cargo test --offline -p nova-cli --test native -- --ignored manifest_object_cache
cargo test --locked --offline -p nova-cli --test native_profiles pinned_cache -- --ignored
```

`-v`는 표준 오류에 `miss`, `hit`, `disabled`를 표시한다. 적중해도 소스 분석과 IR 생성, Clang 버전 확인, 런타임 링크는 수행한다. 캐시에는 최대 256개 기록을 두고 같은 슬롯의 기록은 원자적으로 교체한다. 메타데이터는 최대 1 MiB, 오브젝트는 최대 16 MiB다. 키 전체와 메타데이터, 체크섬 또는 대상이 일치하지 않으면 다시 컴파일한다. 캐시 쓰기 실패는 빌드의 성공 여부에 영향을 주지 않는다.

## 패키지 매니페스트

[예제 패키지](examples/hello-package/nova.toml)에는 실행 대상 `hello`와 라이브러리 대상 `greeting`이 있다. 대상이 여러 개면 `--package-target`으로 하나를 선택한다. 실행할 수 있는 대상이 하나면 `run`과 `build`는 해당 대상을 선택한다. `check`는 실행 대상의 진입점까지 검증한다. 각 대상 파일이 있는 디렉터리를 모듈의 기준으로 사용한다.

```powershell
nova check --manifest-path examples/hello-package/nova.toml --package-target greeting
nova run --manifest-path examples/hello-package/nova.toml --profile release
cargo test --offline -p nova-driver --test manifest
```

지원하는 TOML 범위는 한 줄에 하나의 키와 값, 작은따옴표나 큰따옴표로 감싼 문자열, 주석, 예제의 테이블과 불리언이다. 큰따옴표 안에서는 따옴표와 역슬래시 이스케이프를 허용한다. 매니페스트는 최대 1 MiB, 대상은 최대 1,024개다. `schema-version = 1`, 소문자로 시작하는 패키지와 대상 이름, 의미적 버전, `edition = "0.1"`을 요구한다. 대상 경로에는 슬래시를 사용한다. 절대 경로, 상위 디렉터리, 심볼릭 링크, 대소문자만 다른 중복 대상 경로는 거부한다.

`opt-level`은 Nova 코드 최적화 수준 `"0"` 또는 `"2"`를 선택한다. `debug-info`는 현재 Rust 런타임의 디버그 정보에 적용한다. 알 수 없는 키와 중복 키는 종료 코드 2로 거부한다. 단일 `.nova` 파일에는 매니페스트가 필요하지 않다.

## Stage C 안전성 수용 검사

| 기준 | 회귀 검사 |
| --- | --- |
| T020 | `owned_moves_reject_reads_after_moves_and_allow_reinitialization`, `partial_take_reports_the_owner_without_masking_invalid_accesses` |
| T021 | `read_only_spans_track_last_use_across_control_flow`, `mutable_spans_exclude_owner_access_until_their_last_use`, `change_arguments_require_exclusive_mutable_places` |
| T022 | `user_drop_runs_once_in_ownership_and_reverse_field_order`, `arrays_transfer_and_drop_user_owned_elements_with_retained_read_snapshots` |
| T029 타입 판정 | `thread_safety_predicates_follow_fields_of_checked_types`, `thread_safety_predicates_preserve_type_recovery` |
| T041 | `array_span_split_supports_disjoint_writes_and_endpoints`, `span_split_keeps_the_parent_suspended_until_both_halves_end`, `span_returns_extend_the_source_loan_and_reject_local_escapes`, `read_only_spans_borrow_owned_elements_without_moving_them`, `owned_array_views_read_elements_without_running_their_destructors` |
| T048 | `explicit_initializers_check_field_initialization_and_self_escapes`, `explicit_initializers_preserve_import_aliases_and_visibility`, `explicit_initializers_drop_only_completed_fields_on_failure` |

Linux x86-64의 AddressSanitizer 검사는 Windows 네이티브 테스트와 같은 소유권 예제를 실행한다. 생성된 Nova 코드와 Rust 런타임을 각각 계측하고, `-O0`과 `-O2`에서 출력이 일치하고 sanitizer 진단이 없는지 확인한다. Clang과 해당 버전의 AddressSanitizer 런타임, binutils, Rust stable과 nightly를 사용한다. 실행 기록은 `target/stage-c-asan`에 남는다.

```bash
rustup toolchain install nightly --profile minimal
cargo +stable build --locked -p nova-cli
bash tools/tests/stage-c-asan.sh
```

### 런타임 할당 실패와 중단

[독립 실행 테스트](crates/nova-cli/tests/runtime_faults.rs)는 [테스트용 할당기](crates/nova-cli/tests/support/fault_probe.rs)를 포함한 자식 프로세스에서 지정한 할당 한 건만 실패시킨다. 실제 시스템 메모리를 소진하지 않는다. 일반 Nova 프로그램에는 테스트용 할당기가 들어가지 않는다.

배열 생성·확장·공유 해제용 복사, 클래스와 Shared 생성, 문자열 버퍼와 소유자 할당, 실수 출력 버퍼를 검사한다. 용량 곱셈 오버플로, 인덱스 범위 오류, 오류 보고 중 재진입도 검사한다. 각 경로를 최적화 수준 0과 2에서 실행한다. 첫 오류는 원인과 파일 번호·바이트 범위를 남긴다. 보고 중 재진입하면 두 번째 메시지를 쓰지 않고 즉시 중단한다.

Linux x86-64에서 Rust nightly의 rust-src와 miri 구성 요소를 설치한 후 `bash tools/tests/runtime-safety.sh miri`로 배열의 포인터 보존과 Shared의 동시 해제 및 약한 참조 승격 경합을 검사한다. `bash tools/tests/runtime-safety.sh tsan`은 표준 라이브러리까지 다시 빌드해 nova-runtime의 작업 스레드, 잠금, 원자 연산을 검사한다. 두 명령은 임시 디렉터리에서 실행되며 nightly 표준 라이브러리의 의존성을 내려받을 수 있다.

C 콜백과 C++ 예외 변환을 검사하는 호스트는 ASan과 UBSan을 함께 사용한다. 두 최적화 수준에서 각 호스트 오브젝트에 중단형 UBSan 검사 심볼이 있는지 확인하고, 정의되지 않은 동작이 감지되면 실행을 중단한다. 이 UBSan 검사는 Nova IR과 Rust 런타임에는 적용되지 않는다.

클래스와 Shared가 지원하지 않는 정렬은 할당이나 콜백 호출 전에 거부한다. ASan 검사는 배열을 복사해 분리하고 용량을 늘린 뒤에도 초기화된 포인터 값이 정렬된 슬롯에 보존되고, 원본의 다른 소유자가 기존 값을 계속 읽을 수 있는지 확인한다.

```powershell
cargo test --offline -p nova-cli --test runtime_faults
cargo test --offline -p nova-cli --test native runtime_abort -- --ignored
```

Windows 네이티브 테스트는 두 함수에 정리할 값이 남은 상태로 범위 오류를 발생시킨다. 실패 뒤의 출력과 각 값의 `drop` 출력은 모두 없어야 한다.

### 외부 예외와 Result

[C++ 어댑터](tools/tests/fixtures/stage-e/bridge.cpp)는 C로 공개한 `noexcept` 함수 안에서 예외를 잡는다. 성공 시 42를 반환하고, 알려진 오류와 그 밖의 예외는 각각 -7과 -9로 변환한다. 이 숫자는 예제의 계약이다. [Nova 래퍼](tools/tests/fixtures/stage-e/bridge.nova)는 음수 상태를 `Result::Error`로 바꾸고 `try`로 호출자에게 전달한다. 외부 예외가 Nova 호출 스택으로 넘어오면 안 된다.

[호스트 검사](tools/tests/fixtures/stage-e/bridge.c)는 세 경로 모두에서 C++ 지역 객체와 Nova 소유 핸들이 한 번씩 정리되는지 확인한다. 오류 경로에서는 성공 값을 읽지 않는다. 이 검증은 C++17 예외를 지원하는 Clang과 플랫폼 C++ 런타임을 사용한다.

```powershell
cargo test --offline -p nova-cli --test native foreign_c_round_trip -- --ignored
```

### C 콜백과 컨텍스트

`foreign c`의 매개변수에 함수 타입을 쓰면 해당 위치에 C 함수 포인터를 전달한다. 인자는 `@symbol`이 있는 공개 함수의 이름이어야 한다. 정수의 부호·폭과 포인터의 변경 권한까지 매개변수와 반환 타입이 정확히 일치해야 한다. 일반 Nova 함수, 람다, 정수와 데이터 포인터는 콜백으로 사용할 수 없다.

```nova
foreign c Host {
    library "bridge"
    func host_apply(step: int8, callback: func(*change void, int8) -> int32, ctx: *change void) -> int32
}
```

[콜백 예제](tools/tests/fixtures/stage-e/bridge.nova)는 `unsafe { return Host::host_apply(-3, visit, self.raw) }`로 C에 콜백과 컨텍스트를 함께 넘긴다. [C 호스트](tools/tests/fixtures/stage-e/bridge.c)는 호출 중에만 컨텍스트를 빌려 두 번 사용한다. 두 번째 호출이 끝나기 전에는 컨텍스트를 해제할 수 없다. C 코드가 주소를 저장하거나 다른 스레드로 넘기지 않는다는 계약은 호출자가 확인해야 한다.

```powershell
cargo test --offline -p nova-cli --test cli foreign_callbacks
cargo test --offline -p nova-codegen-llvm --test emission foreign_callbacks
cargo test --offline -p nova-cli --test native foreign_c_round_trip -- --ignored
```

### C 포인터와 불투명 핸들

`*T`는 읽기 전용, `*change T`는 변경 가능한 C 포인터다. 대상 타입은 고정 폭 정수·실수 또는 `void`다. 포인터는 주소만 복사하며 소유권이나 스레드 안전성을 보장하지 않는다. 정수와 주소 사이의 변환, 포인터 산술, 인덱싱, 암묵적인 대상 타입 또는 변경 권한 변환은 거부한다.

```nova
@symbol("bridge_first")
public func first(buffer: *int32, bytes: int32) -> int32 {
    if buffer.isNull() { return -1 }
    if bytes < 4 { return -2 }
    unsafe { return Host::host_first(buffer) }
}
```

`isNull()`은 주소가 널인지만 검사한다. 호출자는 버퍼 크기를 바이트 단위로 정확히 제공하고 호출이 끝날 때까지 읽을 수 있는 정렬된 메모리를 유지해야 한다. 컴파일러 검사는 `unsafe` 안에서도 정수를 포인터로 바꾸거나 포인터의 대상 타입을 바꾸는 캐스트를 거부하는지 확인한다. [왕복 예제](tools/tests/fixtures/stage-e/bridge.nova)의 `Resource`는 생성에 성공한 핸들만 보관한다. `take`로 소유권을 넘기고 `drop`에서 해당 C 라이브러리의 해제 함수를 호출한다. [C 호스트](tools/tests/fixtures/stage-e/bridge.c)는 널 반환 시 해제가 없는지, 정상·조기 반환 시에는 해제가 한 번씩 일어나는지 검사한다.

### C 함수 내보내기

공개 함수에 `@symbol`을 지정하면 해당 이름의 C 호출 진입점을 생성한다. 내부 호출은 Nova의 호출 규약을 유지한다. 외부 심벌은 전체 컴파일 단위에서 유일해야 하며 가져온 C 함수나 런타임 심벌과 충돌할 수 없다.

```nova
@symbol("bridge_i8")
public func signedByte(value: int8) -> int8 { return value }
```

[호스트 C 코드](tools/tests/fixtures/stage-e/bridge.c)는 [Nova 함수](tools/tests/fixtures/stage-e/bridge.nova)를 호출해 부호 있는 8비트 최솟값, 부호 없는 16비트 최댓값, 실수와 인자 순서를 확인한다. 반환값이 없는 Nova 함수는 다시 C 함수에 값을 전달한다. Windows와 Linux에서 각각 최적화를 끄고 켠 상태로 실행한다.

```powershell
cargo test --offline -p nova-cli --test native foreign_c_round_trip -- --ignored
cargo test --offline -p nova-codegen-llvm --test emission foreign_exports
```

### C 함수 가져오기

`foreign c` 블록 안에서 라이브러리와 함수 서명을 지정한다. `@symbol`을 생략하면 Nova에서 선언한 함수 이름이 C 심벌이 된다. [Windows 실행 예제](tools/tests/fixtures/stage-e/foreign-math.nova)는 `ucrt`의 `abs`와 `sqrt`를 호출한다. 다음 래퍼는 입력을 `int16`으로 제한하므로 C의 `abs`에 `INT_MIN`이 전달되지 않는다.

```nova
foreign c NativeMath {
    library "ucrt"
    @symbol("abs")
    func magnitude(value: int32) -> int32
}

func absolute(value: int16) -> int32 {
    unsafe { return NativeMath::magnitude(value) }
}
```

원시 호출은 선언한 파일의 `unsafe` 블록 안에서만 허용한다. 다른 파일은 공개 Nova 래퍼를 가져올 수 있다. 호출은 위치 인자를 사용하며 정수·실수·원시 포인터를 값으로 넘긴다. 반환 위치에는 `void`도 허용한다. 라이브러리 검색은 호스트 링커에 맡긴다. `nova check`로 라이브러리 설치 여부나 실제 C 함수의 서명까지 확인할 수는 없다.

잘못된 ABI 선언에는 `N5101`, 허용 범위를 벗어난 호출에는 `N5102`가 발생한다. `pure` 함수가 래퍼를 통해 C를 호출해도 `N3301`이 발생한다. Linux 메모리 검사는 같은 소스에서 생성한 IR을 시스템 수학 및 C 런타임에 연결한다. Windows 라이브러리 검색은 Windows 네이티브 검사가 담당한다.

```powershell
cargo test --offline -p nova-cli -p nova-codegen-llvm -p nova-mir foreign_
cargo test --offline -p nova-cli --test native foreign_c_ -- --ignored
```

### C 호출 규약 대조

`TargetSpec::c_signature`는 x64 Windows MSVC와 Linux GNU에서 고정 폭 정수·실수·원시 포인터의 C 인자 및 반환값을 분류한다. Unit은 반환 위치에서만 C의 `void`에 대응한다. Linux에서는 8비트와 16비트 정수의 부호에 따라 `signext` 또는 `zeroext`를 사용한다. Windows에서는 해당 속성을 붙이지 않는다.

`NOVA_CLANG`이 가리키는 Clang으로 [C 기준 예제](tools/tests/fixtures/stage-e/c-abi.c)를 두 Target의 LLVM IR로 컴파일한다. 각 함수의 인자와 반환값을 대조하고, 혼합 필드의 크기·정렬·오프셋과 큰 구조체의 반환 주소 및 인자 전달 방식도 확인한다. 이 검사는 Nova 구조체를 C 함수에 직접 넘길 수 있다는 보장이 아니다.

```powershell
cargo test -p nova-codegen --offline c_abi
cargo test -p nova-codegen-llvm --offline --test emission c_abi -- --ignored
```

### 클래스의 이동과 정리

`class` 인스턴스는 힙에 저장된다. 지역 변수와 필드에는 객체를 가리키는 핸들이 들어간다. `let b = a`는 핸들을 옮기고, 이후 `a`를 읽으면 `N4101`이 발생한다. 읽기용 `self`는 필드를 수정할 수 없다. `change self`는 호출 동안 독점 접근하며 `take self`는 소유권을 넘겨받는다.

```nova
class Counter {
    var n: int
    func add(change self, amount: int) { self.n = self.n + amount }
    func read(self) -> int { return self.n }
    drop { print("drop{self.n}") }
}

func main() {
    var first = Counter(3)
    first.add(4)
    let second = first
    print("{second.read()}")
}
```

위 예제는 `7`과 `drop7`을 차례로 출력한다. 사용자 `drop`이 끝나면 필드를 선언 역순으로 정리하고 객체 저장소를 해제한다. [클래스 실행 예제](tools/tests/fixtures/stage-d/classes.nova)는 명시적 초기화, 정적 인터페이스 호출, 재귀 연결 구조, 제네릭 필드, 배열 원소 이동과 `Shared::new(take item)`을 함께 검사한다. 구현 상속과 암묵적 복제를 지원하지 않는다. 현재 읽기용 임시 참조는 한 스레드 안에서만 관리한다.

```powershell
cargo test -p nova-types -p nova-mir -p nova-cli --offline class_
cargo test -p nova-cli --test native --offline class_handles -- --ignored
```

Linux의 `bash tools/tests/stage-c-asan.sh tools/tests/fixtures/stage-d/classes.nova`는 런타임 테스트와 실행 예제를 두 최적화 수준에서 검사한다.

### Shared와 Weak의 수명

`shared T`와 `weak T`는 대입할 때 이동한다. 별도의 참조를 유지하려면 `clone()`을 호출한다. `Shared::new(42)`는 Copy 값을 저장한다. 배열이나 사용자 `drop`이 있는 값은 지역 변수에 바인딩한 뒤 `Shared::new(take item)`으로 넘긴다. `get()`은 Copy 값만 반환하며 공유 저장소를 변경하는 뷰는 제공하지 않는다.

```nova
func main() {
    let owner: shared int = Shared::new(42)
    let observer: weak int = owner.downgrade()
    let result: shared int? = observer.upgrade()
    match take result {
        Option::Some(value) => { print("{value.get()}") },
        Option::None => { print("expired") },
    }
}
```

[실행 예제](tools/tests/fixtures/stage-d/shared.nova)는 마지막 강한 참조를 함수에 넘긴 직후의 승격 실패, 살아 있는 참조의 승격 성공, 제네릭 매개변수, 튜플 읽기와 배열 원소의 역순 정리를 확인한다. 읽기용 임시 참조는 호출이 끝나면 해제한다.

T025의 내부 런타임은 마지막 강한 참조가 사라지면 값을 한 번 정리하고, 명시적인 약한 참조와 소멸 중 유지하는 내부 참조가 모두 사라진 뒤 제어 블록을 해제한다. `Weak` 승격과 마지막 강한 참조 해제를 512회 경쟁시키고, 여덟 스레드에서 강한 참조와 약한 참조를 다른 순서로 해제한다. 카운터 한도 초과는 별도 프로세스에서 소스 위치와 함께 중단되는지 확인한다.

```powershell
cargo test -p nova-cli --test cli --offline shared_handles
cargo test -p nova-cli --test native --offline shared_handles -- --ignored
cargo test -p nova-cli --test runtime_float --offline shared_tests
rustc --edition 2021 --test -Copt-level=2 crates/nova-cli/runtime/stage_a.rs -o target/nova-shared-tests.exe
target/nova-shared-tests.exe shared_tests
```

Linux에서는 `bash tools/tests/stage-c-asan.sh tools/tests/fixtures/stage-d/shared.nova`로 런타임 검사와 실행 예제를 AddressSanitizer의 `-O0`과 `-O2`에서 확인한다. 참조 횟수의 원자적 갱신은 공유값 자체의 변경을 동기화하지 않는다. 강한 참조로 만든 순환은 자동으로 수집하지 않는다.

### 스레드 런타임

T029의 [플랫폼 런타임](crates/nova-runtime/src/lib.rs)은 작업을 한 번 실행하고 종료 대기에 사용한 핸들을 소비한다. 잠금 안에서 작업이 조기 반환해도 잠금을 해제한다. 빌린 데이터나 원시 주소를 작업으로 넘기거나 잠금에 종속된 참조를 밖으로 반환하는 Rust 예제는 컴파일에 실패해야 한다.

`Thread::spawn(take work)`는 인자가 없고 `()`을 반환하는 작업의 소유권을 넘겨받아 `Result<ThreadHandle, ThreadError>`를 반환한다. 인라인 람다 또는 스레드 생성에 사용하는 불변 `let` 람다를 넘길 수 있다. 캡처가 있다면 각 값을 `take`로 옮겨야 하고, 컴파일러의 `Sendable` 판정을 통과해야 한다.

`Thread::join(take handle)`은 작업 종료와 정리를 기다리고 `Result<(), ThreadError>`를 반환한다. 작업과 핸들은 각 실행 경로에서 한 번만 소비할 수 있다. OS가 스레드 생성을 거부하면 `ThreadError::SpawnFailed(int32)`에 OS 오류를 담는다. 스레드 종료 대기가 실패하면 `ThreadError::JoinFailed`를 반환한다. 대기 전 핸들을 정리하면 작업이 분리되며, 프로세스 종료 시 분리된 작업도 끝난다. 두 호출은 `pure` 함수에서 거부된다. [Rust 스레드 생성](https://doc.rust-lang.org/std/thread/struct.Builder.html#method.spawn) · [Rust 종료 대기](https://doc.rust-lang.org/std/thread/struct.JoinHandle.html#method.join)

[스레드 예제](examples/threads.nova)는 공유 정수와 원자 값을 스레드로 옮기고, 캡처가 없는 작업도 실행한다. 컴파일 실패 검사는 빌린 캡처, 스레드로 옮길 수 없는 값, 작업과 핸들의 재사용을 확인한다.

```powershell
cargo test --locked --offline -p nova-cli --test cli thread_calls
cargo test --locked --offline -p nova-cli --test native thread_native -- --ignored
nova test examples/threads.nova --profile release
```

[네이티브 런타임 검사](crates/nova-cli/runtime/thread_tests.rs)는 작업이 끝나고 캡처 정리까지 마친 뒤 종료 대기가 반환되는지 확인한다. OS 스레드 생성 실패를 주입하면 실행 없이 캡처를 정리한다. 대기하지 않은 핸들을 놓으면 작업은 계속 실행되며, 현재 스레드에 대한 대기는 오류를 반환한다.

[내부 Mutex 검사](crates/nova-cli/runtime/mutex_tests.rs)는 네 스레드의 독점 갱신, 같은 스레드의 재잠금 오류, 가드가 잠금과 값의 수명을 유지하는지 확인한다. 해제 대기 스레드는 조건 변수가 깨어날 때 소유자를 다시 확인한다. 할당 실패 주입은 값 저장소와 제어 블록을 각각 검사한다. [Rust 조건 변수](https://doc.rust-lang.org/std/sync/struct.Condvar.html#method.wait_while)

`Mutex::new(value)`는 스레드 사이에 옮길 수 있는 값을 보관한다. 소유형 인수에는 `take`가 필요하다. `clone()`으로 같은 잠금을 공유하고 `lock()`으로 `Result<Guard<T>, MutexError>`를 받는다. 같은 스레드에서 잠금을 다시 요청하면 `MutexError::AlreadyLocked`를 반환한다.

가드는 정리될 때 잠금을 해제하며 보관한 잠금의 수명을 유지한다. `asReadOnlySpan()`은 값 하나를 읽기 전용으로 빌린다. 가변 가드의 `asSpan()`은 복사 가능한 값 하나를 독점으로 빌린다. 뷰가 사용되는 동안 가드를 옮기거나 정리할 수 없으며, 가드는 획득한 스레드 안에서 사용한다. 잠금 획득, 뷰 접근과 가드 해제는 `pure` 함수에서 거부된다.

[Mutex 예제](examples/mutex.nova)는 조기 반환 뒤 재잠금, 재잠금 오류, 소유 값의 읽기, 두 스레드의 배타적 갱신을 확인한다. 두 작업이 종료되면 최종값은 1,025다.

```powershell
cargo test --locked --offline -p nova-cli --test cli mutex_checks
cargo test --locked --offline -p nova-cli --test native mutex_native -- --ignored
nova test examples/mutex.nova --profile release
```

[원자 연산](crates/nova-runtime/src/atomic.rs)은 부호 있는 정수와 부호 없는 정수의 8·16·32·64비트 폭을 지원한다. 읽기에는 Relaxed·Acquire·SeqCst, 쓰기에는 Relaxed·Release·SeqCst만 허용한다. 비교 교환이 실패했을 때의 메모리 순서는 읽기에 유효해야 하며 성공했을 때보다 강할 수 없다. 잘못된 순서는 값을 변경하기 전에 거부한다.

`Atomic::new(value)`는 원소 타입이 고정 폭 정수인 `Atomic<T>`를 만든다. `clone()`은 같은 저장소를 공유하는 새 소유 핸들을 반환한다. `load(order)`와 `store(value, order)`는 각각 `Result<T, AtomicOrderError>`와 `Result<(), AtomicOrderError>`를 반환한다. `compareExchange(expected, desired, success, failure)`의 성공 페이로드는 `(교환 여부, 관측한 이전 값)`이다. 순서 오류는 연산별 `AtomicOrderError` 변형으로 반환하며 값을 유지한다. 핸들은 이동할 수 있고 읽기 매개변수로 받은 핸들에서 원자 연산을 호출할 수 있다. 읽기·쓰기·비교 교환은 `pure` 함수에서 거부된다.

[원자 연산 예제](examples/atomics.nova)는 정수 8종의 경계, 제네릭 인수, 비교 교환과 순서 오류를 검사한다. [스레드 예제](examples/threads.nova)는 두 Nova 작업에 복제한 핸들을 넘겨 같은 카운터를 각각 512번 갱신하고, 두 작업이 끝난 뒤 값 1,024를 확인한다. 런타임 테스트는 순서 조합 전체와 여덟 스레드의 갱신도 검증한다. [Rust의 메모리 순서](https://doc.rust-lang.org/std/sync/atomic/enum.Ordering.html)

```powershell
cargo test --locked --offline -p nova-cli --test cli atomics_validate
cargo test --locked --offline -p nova-cli --test native -- --ignored atomics_observe
```

[네이티브 호스트](tools/tests/fixtures/stage-e/bridge.rs)는 정수만 받는 [Nova 콜백](tools/tests/fixtures/stage-e/bridge.nova)을 8개 스레드에서 호출한다. 각 스레드는 잠금 안에서 제곱값을 합계에 더하고 Release로 완료를 알린다. 종료 대기 후 Acquire로 각 완료 표시와 합계 204를 확인한다. 이 예제에서 작업 스레드로 전달하는 함수는 공유 상태를 읽거나 변경하지 않는다.

```powershell
cargo test --offline -p nova-runtime
cargo test --offline -p nova-runtime --release
cargo test --offline -p nova-cli --test native foreign_c_round_trip -- --ignored
```

### 스레드 타입 판정

컴파일러 내부의 `Checked::thread_safety`는 소유권 이전(`Sendable`)과 읽기 빌림의 공유(`Shareable`) 가능성을 각각 계산한다. 스칼라에서 시작해 구조체·튜플의 필드와 열거형의 모든 페이로드를 검사한다. 여기에는 `Option`과 `Result`도 포함된다. `var` 필드의 변경은 독점 접근을 요구하므로 읽기 공유가 가능하다. 사용자 `drop`이 있는 값은 소멸자 실행 위치를 분석하기 전까지 소유권 이전을 거부하고, 필드가 허용하면 읽기 공유를 허용한다.

현재 `Array`와 `String`은 원자적이지 않은 참조 카운트를 쓰므로 두 판정에서 모두 거부한다. 빌린 뷰와 원시 포인터, 현재의 함수 타입도 두 판정에서 거부한다. 오류 타입은 안전성 거부와 구분된다. 스레드 실행·잠금·원자 연산은 [스레드 런타임](#스레드-런타임)에서 별도로 검증한다.

```powershell
cargo test -p nova-typecheck --offline --test frontend thread_safety_predicates
```

### 소유형 배열의 읽기 뷰

[조건부 원소 조회](examples/array_get.nova)에서 `a.get(i)`는 길이 1인 `ReadOnlySpan<T>`를, `a.getChange(i)`는 길이 1인 `Span<T>`를 `Option::Some`에 담는다. 음수와 배열 길이 이상의 인덱스에서는 둘 다 `none`을 반환한다. 위치 인자로 정수 하나를 받는다. 배열과 `List` 외에 기존 뷰에서도 사용할 수 있으며, 읽기 전용 뷰는 `get`만 제공한다.

```nova
var numbers = [21]
let result = numbers.getChange(0)
match result {
    Option::Some(slot) => { slot[0] = 42 }
    none => { numbers.push(42) }
}
```

조건부 뷰는 바로 `match`하거나 불변 지역 변수에 바인딩한 뒤 검사한다. 값이 들어 있는 경우 마지막 사용까지 배열의 이동·변경을 제한하며, 가변 뷰는 원본 읽기도 제한한다. 조건부 뷰 자체를 튜플이나 필드에 저장할 수 없다. `nova test examples/array_get.nova`로 경계와 복제본 분리, 원소 정리 시점을 확인한다.

`asReadOnlySpan()`과 `readAt()`은 `string`, 중첩 배열, 사용자 `drop`이 있는 원소도 읽기 전용으로 빌린다. 뷰를 매개변수로 넘기거나 원본 뷰에서 파생한 뷰를 반환할 수 있다. 필드·인덱스 접근과 문자열 보간에서 원소를 읽어도 원소의 정리 책임은 배열에 남는다. 배열의 변경과 이동은 뷰의 마지막 사용 이후에 가능하다. 가변 `Span<T>`는 Copy 원소에 적용된다.

```powershell
cargo test -p nova-cli --offline --test cli read_only_spans_borrow_owned_elements_without_moving_them
cargo test -p nova-cli --offline --test native owned_array_views_read_elements_without_running_their_destructors -- --ignored
```

P41 float literal 패턴, Copy struct 필드 패턴 축약, 페이로드 없는 변형의 빈 괄호 표기를 지원한다.

### 명시적 생성자

구조체에 `init(...)`를 정의하면 타입 이름으로 호출할 때 `init`의 매개변수·이름 인수·기본값을 사용한다. `self.field`에 대입해 각 필드를 초기화한다. `let` 필드는 모든 정상 경로에서 정확히 한 번 초기화해야 하고, `var` 필드는 초기화 후에도 다시 대입할 수 있다. 초기화되지 않은 필드 읽기, `self` 전체의 전달과 메서드 호출은 거부한다. 본문 끝이나 인자 없는 `return`은 완성된 값을 반환한다. P12의 `user-init.nova`는 이 기능의 이전 상태를 기록하며 현재는 통과 사례다.

`init(...) -> Result<구조체, E>`에서는 정상 완료 시 `Result::Success`로 값을 반환한다. `try`로 오류를 전파하거나 `return Result::Error(...)`를 실행하면 이미 초기화된 필드만 선언의 역순으로 정리한다. 생성이 완료된 경우에는 구조체의 `drop` 블록이 실행된 뒤 필드가 정리된다. 공용 예제를 Windows와 Linux AddressSanitizer에서 실행한다.

```powershell
cargo test -p nova-cli --offline --test cli explicit_initializers
cargo test -p nova-cli --offline --test native explicit_initializers -- --ignored
```

## 함수 오버로드

[실행 예제](examples/overloads.nova)는 최상위 함수의 직접 호출에서 같은 이름의 후보를 비교한다.
현재 D11 초안 구현은 호출 위치에서 볼 수 있는 후보 중 인자 수, 이름, 전달 방식과 제네릭 제약이
맞는 선언을 검사한다. 매개변수 이름이 다르면 이름 인자로 후보를 구분할 수 있다.
제공된 인자를 소스 순서대로 비교해 타입 일치는 0, 손실 없는 숫자 확장은 1로 계산한다.
모든 위치에서 최저 비용을 달성한 후보가 정확히 하나여야 한다. 예를 들어 (0,1)과 (1,0)은
모호하지만 (0,0)이 추가되면 그 선언을 선택한다. 반환 타입, 선언 순서, 생략된 기본 인자의 수,
제네릭 여부로 동률을 해소하지 않는다. 잘못된 인자에서 이미 오류가 발생했다면 중복 진단을 피한다.

```text
cargo test --locked --offline -p nova-typecheck --test frontend overload_
nova run examples/overloads.nova
```

오버로드된 함수의 포인터를 만들려면 기대 함수 타입이 필요하다. 매개변수 타입과 전달 방식,
반환 타입이 모두 같은 후보가 하나여야 하며 숫자 확장이나 기본 인자 생략은 허용하지 않는다.
제네릭 함수의 타입 인자는 함수 포인터 시그니처에서 추론한다. 호출 대상도 오버로드되어
있다면 호출 가능한 범위, 인자 이름과 순서, 전달 방식, 필수 인자와 기본값을 먼저 검사한다.
남은 후보들이 같은 콜백 타입을 요구하면 이를 기대 타입으로 사용한다.
예를 들어 `dispatch(select, small:a)`에서 `small` 매개변수가 없는 후보는
`select`의 함수 포인터 타입을 결정할 때 제외한다. 후보의 선언 순서는 결과에 영향을 주지 않는다.
함수 이름이나 람다의 기대 타입이 아직 정해지지 않으면 다른 인수의 타입을 먼저 검사한다.
예를 들어 `r.apply(identity, 42)`에서 두 번째 인수가 bool이어야 하는 후보는 제외한다.
[오버로드 예제](examples/overloads.nova)의 `combine(select,wide)`에서는 `wide`의 고정된
`func(int64)->int` 시그니처로 후보를 좁혀 `select`의 64비트 버전을 선택한다.
이름 인자로 순서를 바꾸고 기본 인자를 생략해도 결과는 같다. 두 함수 값 모두 여러
후보가 남아 문맥을 결정할 수 없으면 N2201을 보고한다.
숫자 확대가 가능한 후보는 남겨 두며, 남은 후보가 서로 다른 콜백 타입을 요구하면 임의로 선택하지 않는다.
타입 검사 순서와 관계없이 실행 시 인수는 소스 순서대로 평가한다.
후보별로 다른 기대 타입이 필요한 표현식은 타입을 명시한 지역 변수로 전달한다.

[순회 예제](examples/iterable.nova)의 `walk<C,K,V>`처럼 `C implements Iterable<K,V>` 제약이 있으면
컬렉션에서 확인한 키와 값 타입으로 오버로드된 콜백을 선택할 수 있다. 배열과 Span은
`uint64` 인덱스와 원소 타입을, Map은 키와 값 타입을 제공한다. 사용자 정의 컬렉션은
읽기 전용 순회 계약의 구현이 하나일 때만 해당 구현의 콜백 타입을 사용한다.
콜백을 먼저 적어도 같은 규칙이 적용되며 최종 타입 인자와 인터페이스 제약을 다시 검사한다.

인스턴스 메서드도 같은 규칙으로 비교한다. 선택된 메서드의 `change self`는 변경 가능한
수신자를 요구하며, `take self`는 수신자의 소유권을 이전한다. 인터페이스 제약을 통한
호출은 해당 인터페이스 구현으로 검증된 메서드만 사용한다. 초기화 메서드와 소멸자는
오버로드할 수 없다.

언어 서버는 인스턴스 메서드 호출에서 수신 타입과 인수를 확인한 뒤 선택된 선언으로 이동한다. 참조 목록은 다른 수신 타입이나 다른 오버로드의 호출을 제외한다. 호버 범위는 메서드 이름에 한정하며, 동률로 선택할 수 없는 호출에는 선언 위치나 호버 정보를 제공하지 않는다.

이름 변경 시 일반 함수는 하나의 `use` 경로를 공유하는 오버로드 전체를 함께 바꾼다. 가져오는 경로와 직접 호출, 함수 포인터 참조를 갱신하며 `as`로 지정한 별칭과 그 사용은 유지한다. 인스턴스 메서드는 선택한 선언과 그 메서드로 해석된 호출만 바꾼다.

## 제네릭 함수

`func identity<T>(value: T) -> T { return value }`에서 `T`는 주어진 인수와 결과의 기대 타입으로 추론한다. 배열·뷰·튜플·`Option`·`Result` 안쪽 타입도 추론에 사용하며 이름 인수와 기본값은 기존 호출 규칙을 따른다. 같은 타입을 가리키는 별칭은 한 구체 본문을 공유하며 모듈 경계를 넘어도 명목 타입의 선언이 보존된다. 같은 타입으로 재귀 호출하면 기존 본문을 사용한다.

T023의 추론·단형화 검사는 서로 다른 타입 추론, 타입을 정할 단서가 없는 호출, 끝없이 새 타입을 만드는 재귀를 포함한다. 호출 여부와 관계없이 선언의 서명을 검사하며, 사용하지 않은 제네릭 선언의 본문 생성 여부도 확인한다. 인터페이스 제약은 별도 실행 예제로 검증한다. [인터페이스와 제네릭 제약](#인터페이스와-제네릭-제약)

Windows 실행과 Linux AddressSanitizer는 같은 예제 출력 및 소유 인수의 `drop` 순서를 확인한다.

```powershell
cargo test -p nova-cli --offline --test cli generic
cargo test -p nova-cli --offline --test native generic_functions -- --ignored
```

```bash
bash tools/tests/stage-c-asan.sh tools/tests/fixtures/stage-d/generics.nova
```

## 제네릭 구조체

`struct Box<T> { let value: T }`를 선언하면 `Box(7)`은 인수에서 타입을 추론한다. `let value: Box<int64> = Box(7)`은 결과 타입을 먼저 적용한다. 같은 선언과 정규 타입 인자 조합은 하나의 구체 구조체를 공유한다. 서로 다른 모듈에서 같은 이름으로 선언한 구조체는 각 선언을 기준으로 구별한다.

실행 예제는 중첩 구조체, 이름 있는 인수, 명시적 초기화, 인터페이스 메서드, 구조 분해와 소유 필드 정리 순서를 검사한다. CLI 검사에는 사용하지 않은 선언의 서명, 구현 중복과 잠재적 충돌, 재귀 레이아웃과 단형화 한도가 포함된다.

```powershell
cargo test -p nova-cli --offline --test cli generic_structs
cargo test -p nova-cli --offline --test native generic_structs -- --ignored
```

```bash
bash tools/tests/stage-c-asan.sh tools/tests/fixtures/stage-d/generic-structs.nova
```

## 람다와 캡처 분석

`nova ast`와 `nova hir`은 식 본문과 블록 본문을 구분한다. `nova resolve`는 람다별로 캡처 모드, 이름, 바인딩의 정의 번호를 출력한다. 예를 들어 아래 `add`는 `base`를 읽고 `total`을 변경한다.

```nova
func example(base: int) {
    var total = 0
    let add = lambda [base, change total](n: int) => { total = total + base + n }
}
```

목록을 생략하면 바깥 지역 변수와 매개변수의 읽기를 추론한다. 변경과 이동은 `change`, `take`로 명시한다. 명시한 목록의 중복·누락과 불변 바인딩의 변경을 검사한다. 중첩 람다는 바깥 람다의 환경을 통해서만 필요한 캡처를 전달받는다.

`change` 캡처는 람다를 만들 때부터 각 실행 경로의 마지막 호출까지 원본을 독점으로 빌린다. 그동안 다른 코드에서 같은 변수를 읽거나 변경하면 `N4201`을 보고한다. 읽기 캡처가 살아 있는 동안에는 다른 읽기만 허용한다. 반복문에서 다음 호출이 가능하면 빌림이 유지되고, 람다를 더 호출하지 않는 분기에서는 원본을 다시 사용할 수 있다.

람다의 매개변수에 타입을 명시하면 즉시 호출하거나 `let`으로 이름을 붙여 호출할 수 있다. `let add: func(int) -> int = lambda (y) => base + y`처럼 지역 변수에 함수 타입을 적으면 `y`의 타입과 반환값의 기대 타입을 그 선언에서 가져온다. 매개변수 개수와 `change`·`take` 모드, 양쪽에 쓴 타입은 일치해야 한다. 지역 변수와 매개변수는 기본적으로 읽기 전용으로 빌린다. 호출 위치에서 같은 이름을 다시 선언해도 처음 캡처한 변수를 읽는다. 캡처하기 전에 값을 이동했거나 마지막 호출 전에 이동하면 `N4101`을 보고한다. 식 본문에서는 식의 타입을, 블록 본문에서는 각 `return`의 일치하는 타입을 사용한다. 값을 반환하는 람다는 모든 정상 경로에서 반환해야 한다.

```nova
func main() {
    let base = 4
    let add = lambda [base](y: int) => base + y
    let result = add(5)
    print("{result}")
}
```

`lambda [take items]() => take items`는 람다를 만들 때 `items`를 넘겨받는다. 호출하지 않으면 스코프를 벗어날 때 값을 정리한다. 본문이 소유한 값을 꺼내면 호출 시점에 소유권을 넘기므로 같은 실행 경로에서 다시 호출하면 `N4101`이다. 서로 다른 분기에서 한 번씩 호출할 수 있다. `lambda [take items]() => items[0]`처럼 읽기만 하면 여러 번 호출할 수 있다.

일반 함수에서 반환 타입을 `func`로 선언하고 마지막 문장에서 람다를 직접 반환할 수 있다. 아래 예제의 `read`는 `makeReader`가 끝난 뒤에도 배열을 소유하고, 호출자 스코프가 끝날 때 배열을 정리한다.

```nova
func makeReader(take items: Array<int>) -> func(int) -> int {
    return lambda [take items](i) => items[i]
}

func main() {
    let values = [3, 5]
    let read = makeReader(take values)
    print("{read(0) + read(1)}")
}
```

제네릭이 아닌 자유 함수는 여러 `return`에서 같은 함수 타입의 람다를 반환할 수 있다. 각 람다는 캡처가 없거나 모든 캡처를 `take`로 소유한다. 반환값은 타입을 생략한 `let`에 바인딩해 직접 호출한다. 이름 인자는 소스의 첫 번째 반환 지점에 선언한 매개변수 이름을 사용한다.

컴파일러는 선택된 분기와 그 분기의 값만 환경에 담는다. 모든 분기가 소유값을 읽기만 하면 반복 호출할 수 있다. 소유값을 꺼내는 분기가 있으면 해당 함수 값은 실행 경로당 한 번 호출할 수 있으며, 남은 값은 호출에서 정리한다. [분기 선택 예제](tools/tests/fixtures/stage-d/closure-choices.nova)는 캡처 개수가 다른 분기, `change` 인자, 반복 호출과 호출하지 않은 환경의 정리 순서를 확인한다.

`nova check`는 빌린 값을 포함한 람다를 직접 반환하거나 불변 별칭·튜플·배열에 담아 반환하면 `N4202`를 보고한다. 매개변수 타입을 추론할 문맥이 없으면 `N2103`을 보고한다. 뷰를 캡처하는 람다와 캡처 환경을 일반 `func` 인수로 넘기는 경우는 `N1102`로 진단한다.

캡처가 있는 람다 식을 자유 함수의 `func` 매개변수에 직접 전달할 수 있다. 받는 함수에서 이 매개변수를 호출에만 사용하는 경우 컴파일러가 함수 포인터와 환경을 나란히 넘긴다. 예를 들어 `apply(lambda(x) => x + base, 2)`에서 `base`는 호출 동안 읽기 전용으로 빌린다. 서로 다른 환경을 가진 여러 콜백과 순서를 바꾼 이름 인자도 지원한다.

`lambda[change calls]`가 변경한 값은 함수가 끝나면 호출자에게 보인다. `lambda[take items]`는 인자를 평가할 때 소유권을 넘긴다. 본문이 배열을 읽기만 하면 반복 호출할 수 있고, 배열을 꺼낸 뒤 다시 호출하면 `N4101`이다. 같은 호출의 다른 인자와 충돌하는 빌림은 `N4201`이다. 불변 지역 변수에 저장한 클로저도 직접 호출과 콜백 전달을 섞어 사용할 수 있다. 캡처 환경은 선언 시점에 한 번 만든다. 읽기만 하는 소유 필드는 전달할 때마다 빌리고, 본문이 소유값을 꺼내면 콜백 전달 시 환경을 이동한다. 변경 캡처는 마지막 사용까지 원래 바인딩에 대한 배타적 빌림을 유지한다. 받은 콜백을 다른 자유 함수에 재전달할 수도 있다. 호출 경로 전체에서 매개변수가 호출 또는 재전달에만 쓰이는지 확인하고, 각 단계는 바로 앞 단계의 캡처 필드를 빌리거나 이동한다. 한 번이라도 저장하거나 반환하는 경로가 있으면 전달을 거부한다. 현재 재전달 대상에 다른 람다가 포함된 경우와 재귀 전달은 지원하지 않는다. 첫 수신 함수를 포함해 최대 32단계까지 분석한다.

이름 있는 자유 함수와 캡처 없는 람다는 `func(매개변수 타입) -> 반환 타입` 값으로 다른 함수에 전달하거나 반환할 수 있다. 예를 들어 `apply(lambda (value) => value * 2, 21)`에서 `apply`의 매개변수 타입으로 `value`를 추론한다. 함수 값은 구조체 필드와 배열에 저장하거나 제네릭 타입 인자로 사용할 수도 있다. 이 값으로 호출하면 호출 대상을 먼저 평가한 다음 인자를 왼쪽에서 오른쪽으로 평가한다. 호출에는 위치 인자를 모두 쓰고 `take`와 `change`를 타입에 맞게 표시한다. 호출 대상을 정적으로 증명할 수 없으므로 `pure` 함수 안의 간접 호출은 `N3301`이다. [함수 값 예제](tools/tests/fixtures/stage-d/function-values.nova)는 Windows와 Linux의 Debug 및 Release에서 확인한다.

```powershell
cargo test -p nova-parser -p nova-hir -p nova-cli --test parser --test lowering --test cli --offline lambda_
cargo test -p nova-cli --offline --test native lambda_calls -- --ignored
```

```bash
bash tools/tests/stage-c-asan.sh tools/tests/fixtures/stage-d/lambdas.nova
```

## pure 함수와 외부 상태

검증된 MIR의 `Module::panic_risks()`는 `pure`와 별개로 함수별 패닉 위험 위치를 한 곳씩 반환한다. 진입 블록에서 도달 가능한 산술 연산과 배열 접근 등을 검사하고 직접 호출자는 호출 위치를 받는다. 간접 호출, 본문이 없는 호출과 미분류 연산은 위험으로 처리한다. 재귀 자체는 위험으로 분류하지 않는다. MIR에서 정리할 수 있는 소유값은 중첩된 필드의 사용자 소멸자까지 추적한다. 빌린 값과 반환으로 소유권을 넘긴 값은 해당 경로의 정리 대상에서 제외한다. 스택 고갈과 백엔드에서만 발생하는 오류는 분석 범위 밖이다. 이 분석만으로 `noPanic`을 보장하거나 새 문법을 허용하지 않는다.

`pure func`는 자유 함수, 제네릭 함수, 메서드와 인터페이스 요구 사항에 쓸 수 있다. 인터페이스가 `pure`를 요구하면 구현 메서드에도 표시한다. 검사기는 구체화된 함수의 호출을 따라 출력과 쓰기를 전파한다. 호출자가 소유한 `change` 인수, `change self` 또는 `Span`을 수정하거나 직접 또는 간접적으로 출력하면 `N3301`이 발생한다. 진단에는 원인이 된 연산 또는 호출과 `pure` 선언 위치가 함께 나온다.

함수 안에서 생성한 값은 지역 변수로 수정하거나 다른 함수에 빌려줄 수 있다. 소유값의 정리 경로는 사용자 `drop` 호출까지 검사한다. 읽기 인수와 반환을 위해 소유권을 옮긴 값은 정리 대상에서 뺀다. 분기 합류 지점에서는 한 경로에서라도 정리될 수 있는 값과 그 타입에 포함된 소유 필드를 보수적으로 검사한다. 타입 인자에 의존하는 본문은 구체화된 조합별로 검사한다. 산술 오버플로와 배열 범위 검사 등 실행 중 실패 가능성은 `pure`의 검사 대상에서 제외한다.

```powershell
cargo test -p nova-cli --offline --test cli pure_functions
cargo test -p nova-cli --offline --test native pure_functions -- --ignored
```

```bash
bash tools/tests/stage-c-asan.sh tools/tests/fixtures/stage-d/pure.nova
```

## 제네릭 열거형

`enum Event<T> { Idle; Data(T) }`에서 `Event::Data(42)`는 값에서 타입을 추론한다. `let e: Event<int64> = Event::Idle`과 같이 값이 없는 경우에는 결과 타입이 필요하다. 함수의 반환 타입이나 다른 인수로 결정한 매개변수 타입도 사용할 수 있다. 두 타입 인자 중 하나만 페이로드에 등장한다면 나머지는 문맥에서 정해야 한다.

회귀 검사는 모듈 별칭, 타입별 인터페이스 제약, 중첩 패턴, 잘못된 인자와 재귀 레이아웃을 다룬다. 네이티브 예제는 같은 타입 조합에 대한 함수 재사용과 `match take` 및 값 교체 시 소유 페이로드의 정리를 확인한다.

```powershell
cargo test -p nova-cli --offline --test cli generic_enums
cargo test -p nova-cli --offline --test native generic_enums -- --ignored
```

```bash
bash tools/tests/stage-c-asan.sh tools/tests/fixtures/stage-d/generic-enums.nova
```

## 인터페이스와 제네릭 제약

`interface`는 메서드 이름, 인수 이름과 타입, 반환 타입, `self`·`change self`·`take self` 수신자 방식을 선언한다. `struct ... implements ...`는 선언한 인터페이스마다 구조체 메서드와 요구 서명을 대조한다. 인터페이스 서명의 `Self`는 구현 구조체의 타입으로 검사한다. 호출할 때 필요한 인수를 명시하며, 구현 메서드는 모듈 경계를 넘어 호출할 수 있어야 한다.

`where T implements Readable + Changeable`은 `T`에 두 구현을 요구한다. 제네릭 매개변수에서 출발한 지역 별칭, 배열·튜플 접근, 구조 분해와 `match`의 바인딩을 따라 인터페이스에 선언된 메서드인지 확인한다. `generic_pattern_binders` 검사는 `..` 뒤의 필드와 이름으로 선택한 필드, `Option`·`Result` 및 사용자 열거형의 페이로드를 구분한다. 공용 예제는 패턴 가드와 본문에서 메서드를 호출하고 소유 수신자의 정리 순서를 확인한다.

`interface Decoder<T>`의 메서드 서명은 `T`를 사용할 수 있다. `implements Decoder<int>`는 `T`를 `int`로 대입해 요구 서명을 검사한다. `where S implements Decoder<T>`는 인수와 결과 타입으로 `S`와 `T`를 정한 뒤 같은 구현을 요구한다. 타입 별칭과 중첩 타입은 정규 타입으로 비교한다. 테스트는 서로 다른 타입 인자의 구현 선택, 타입 인자 개수와 메서드 서명의 불일치, 별칭을 통한 중복 구현 및 제약을 검증한다.

`type WithCount<T> = (T, int)`처럼 타입 매개변수가 있는 별칭은 선언 모듈에서 오른쪽 타입을 해석한다. `WithCount<bool>`은 `(bool, int)`로 정규화된다. 제네릭 함수 서명과 인터페이스 제약에서도 별칭의 오른쪽 타입을 기준으로 추론하고 검사한다. 테스트는 모듈 간 이름 충돌, 별칭 순환, 인자 개수, 전개 한도를 검증한다.

열거형은 메서드가 없는 인터페이스를 `implements`로 선언할 수 있다. 실행 예제는 타입 인자가 있는 열거형 제약을 검사하고, 제네릭 함수를 거친 열거형을 `match`로 분해해 페이로드를 확인한다.

`struct Layer<T> implements Readable where T implements Readable`에서 `T`가 `Readable`을 구현하면 `Layer<T>`의 `read` 메서드가 활성화된다. 모든 조건을 충족해야 하며, 중첩된 `Layer`는 안쪽 구현부터 증명한다. 조건을 충족하지 않은 타입도 구조체를 생성하고 일반 필드와 독립적인 메서드를 사용할 수 있다. 실행 예제와 모듈 간 검사에서 두 경우를 모두 확인한다.

패키지를 넘는 제네릭 호출은 제약이 가리키는 인터페이스의 구현을 선택한다. 구현 메서드가 `internal`이어도 인터페이스를 경유해 호출할 수 있다. 구체 타입의 메서드를 직접 호출할 때는 해당 선언의 패키지 가시성을 검사한다. 같은 이름의 인터페이스를 다른 패키지에 선언하면 별개로 판정하며, 하나의 인터페이스를 두 별칭으로 나열한 구현에는 중복 진단을 보고한다.

```powershell
cargo test -p nova-cli --offline --test cli interface
cargo test -p nova-cli --offline --test cli generic_aliases
cargo test -p nova-cli --offline --test cli conditional_implementations
cargo test --locked --offline -p nova-cli --test cli package_interface_witnesses
cargo test -p nova-cli --offline --test native interfaces_ -- --ignored
```

```bash
bash tools/tests/stage-c-asan.sh tools/tests/fixtures/stage-d/interfaces.nova
```

## 배열 이동

`take values`는 지역 배열이나 배열 인자의 값을 옮긴다. 분기나 반복 경로 중 하나에서 이동한 값을 다시 쓰면 `N4101`을 보고한다. 가변 지역 변수는 새 배열로 초기화한 뒤 다시 사용할 수 있다.

컴파일러가 정수 경계를 비교해 한 번 이상 실행됨을 확인한 `for`에서 모든 종료 경로가 값을 다시 초기화하면, 반복문 뒤에서 그 값을 사용할 수 있다.

```powershell
cargo test -p nova-cli --offline --test cli array_take
cargo test -p nova-cli --offline --test native array_take -- --ignored
cargo run -p nova-cli --offline -- run examples/array_take.nova
```

## Map 런타임 저장소

`cargo test --locked --offline -p nova-cli --test runtime_float map_tests`는 런타임의 키·값 소유권과 충돌 처리를 검사한다. 해시가 같은 키를 동등성 콜백으로 구분한다. 교체하면 원래 키를 정리하고 이전 값은 호출자에게 넘긴다. 삭제에 사용하는 검색 키는 빌린다. 남은 항목은 슬롯의 역순으로 값과 키를 정리한다. 이 순서는 내부 구현이며 공개 순회 순서를 보장하지 않는다.

## 배열 구문과 타입 검사

`[]`, `[a, b,]`, `items[index]`는 AST와 HIR에 나타난다. 인덱스는 호출과 필드 접근과 같은 후위 우선순위를 갖는다. `nova check`는 `Array<T>` 문맥으로 리터럴의 원소를 검사하고, 문맥이 없는 비어 있지 않은 리터럴은 동일하거나 손실 없이 승격할 수 있는 원소 타입을 추론한다. 빈 배열은 기대 타입이 필요하다. 인덱스는 정수여야 하며 현재 읽기 타입 검사는 Copy 원소에 적용된다.

`Array::new()`는 기대 `Array<T>` 타입으로 길이와 용량이 0인 배열을 생성한다. 초기 호출은 메모리를 할당하지 않으며 `pure` 함수에서도 사용할 수 있다. [생성 예제](examples/array_new.nova)는 반환 타입, 제네릭 인수, 소유 원소의 이동과 크기가 0인 원소의 추가를 검사한다.

`List<T>`는 `Array<T>`의 별칭이다. 함수 인자, 반환 타입과 제네릭에서 두 표기를 함께 사용할 수 있고, `List::new()`는 같은 빈 배열 생성 경로를 사용한다. 현재 모듈에 정의하거나 가져온 `List` 타입이 있으면 그 타입을 사용한다.

`nova mir`에서 배열 생성과 검사된 인덱스 읽기·갱신을 확인할 수 있다. 배열은 함수 인자나 반환값으로 사용할 수 있다. `var` 지역 배열의 `values[index] = value`는 인덱스, 우변, 경계 검사, 저장 순으로 진행한다. 여러 값이 같은 저장소를 참조하는 경우 갱신 전에 복사한다. 잘못된 인덱스는 인덱스 식을 가리켜 실행을 중단한다.

`length()`와 `capacity()`는 `uint64`를 반환한다. 가변 지역 배열의 `push(value)`는 Copy 원소를, `push(take value)`는 소유 원소를 끝에 추가하며 `Unit`을 반환한다. 초기화된 원소는 용량 증가 후에도 유지된다.
`reserve(additional)`은 `uint64` 인자를 받아 현재 길이에 인자를 더한 용량을 확보하고 `Unit`을 반환한다. 충분한 공간이 있으면 할당 없이 반환한다. 길이 덧셈과 필요한 저장소 크기에서 오버플로가 발생하면 호출 위치를 가리키는 런타임 오류를 보고한다.

```powershell
cargo test --workspace --offline array_
cargo test -p nova-cli --offline --test native array_ -- --ignored
cargo run -p nova-cli --offline -- run examples/arrays.nova
cargo run -p nova-cli --offline -- run examples/array_new.nova
cargo run -p nova-cli --offline -- run examples/array_growth.nova
cargo run -p nova-cli --offline -- run examples/array_reserve.nova
cargo run -p nova-cli --offline -- run examples/array_pop.nova
```

## 배열을 담은 Result

`Result`의 성공값과 오류값에 각각 배열을 넣고, `take` 인자와 `try` 오류 반환을 통해 소유권을 전달한다. Windows 네이티브 테스트는 Debug와 Release에서 성공·오류 양쪽과 기존 `Result`를 덮어쓰는 경우를 실행한다.

```powershell
cargo test -p nova-cli --offline --test cli array_result
cargo test -p nova-cli --offline --test native array_result -- --ignored
```

## 배열을 소유하는 구조체와 튜플

배열을 구조체와 튜플에 넣고, 이름 인자와 `take`, 반환으로 소유권을 전달한다. 필드 전체를 교체하는 경로와 `try` 오류로 생성 도중 반환하는 경로에서 배열이 정리된다. 소유 필드를 부분 이동하려 하면 `N4103`을 보고한다.

```powershell
cargo test -p nova-cli --offline --test cli array_fields
cargo test -p nova-cli --offline --test native array_products -- --ignored
```

## 배열 인덱스와 필드를 섞은 대입

구조체·튜플 필드와 배열 인덱스를 같은 경로에서 갱신한다. 지역 변수와 구조체 필드의 가변성을 검사하며, 대상 배열을 가리키는 살아 있는 뷰가 있으면 `N4201`을 보고한다. Windows Debug와 Release에서 인덱스 및 오른쪽 값의 평가 순서, 각 인덱스의 경계 오류 위치, 복제한 배열이 기존 문자열과 내부 배열을 보존하는지 확인한다.

```powershell
cargo test -p nova-cli --offline --test cli indexed_field
cargo test -p nova-cli --offline --test native indexed_field -- --ignored
```

## `change` 매개변수

함수가 `change` 매개변수로 호출자의 가변 지역 변수, 구조체·튜플 필드, 배열 원소를 갱신한다. 위치·이름 인자로 전달하거나 다른 함수에 다시 빌려줄 수 있다. 빌리는 위치의 타입은 매개변수와 일치해야 한다. 겹치는 인자 빌림, 살아 있는 Span과의 충돌, 소유값 탈취를 검사한다. Windows Debug와 Release에서 배열 경계 검사 순서와 복제본 보존, 문자열과 배열의 교체를 실행한다.

```powershell
cargo test -p nova-cli --offline --test cli change_arguments
cargo test -p nova-cli --offline --test native change_arguments -- --ignored
```

## 메서드 수신자 소유권

`change self`는 가변 지역 변수나 필드·배열 원소를 빌린다. 수신자의 위치를 일반 인자보다 먼저 평가하고, 인자와의 빌림 충돌을 검사한다. `take self`는 소유 구조체 전체를 이전하며 Copy 구조체는 복사한다. Windows Debug와 Release에서 인자 평가 순서, 경계 오류 위치, 배열 복제본 보존, 소유값 이동과 재초기화를 확인한다.

```powershell
cargo test -p nova-cli --offline --test cli method_receiver_modes
cargo test -p nova-cli --offline --test native method_receiver_modes -- --ignored
```

## 사용자 정의 `drop`

구조체의 `drop { ... }`는 소유값이 스코프를 벗어나거나 교체될 때 실행된다. 블록이 끝나면 필드를 선언의 역순으로 정리한다. Windows Debug와 Release에서 이름 인자로 생성한 값, 이동, 읽기 인자, 조기 반환과 `try` 오류 반환, 필드 및 열거형 값 교체, 빈 구조체를 검증한다. 사용자 정리 블록이 64단계를 넘겨 재귀 호출되면 해당 블록의 소스 위치를 보고하고 실행을 중단한다.

```powershell
cargo test -p nova-cli --offline --test cli user_drop
cargo test -p nova-cli --offline --test native user_drop -- --ignored
```

## `drop` 페이로드 이동

`try`로 `Result`의 성공값을 꺼내거나 오류값을 반환할 때 페이로드 소유권을 옮긴다. 소비한 열거형의 패턴 바인딩과 구조 분해도 활성 페이로드를 옮긴다. 가드가 실패하면 다음 가드와 분기가 원래 값을 읽을 수 있으며, 가드가 성공하면 분기에 소유권이 넘어간다. Windows Debug와 Release에서 이동한 페이로드와 꺼내지 않은 페이로드가 각각 한 번씩 정리되는지 확인한다.

```powershell
cargo test -p nova-cli --offline --test cli drop_payload
cargo test -p nova-cli --offline --test native drop_payload -- --ignored
```

## 사용자 `drop` 배열 원소

사용자 `drop`이 있는 원소를 배열 생성, 인덱스 대입, `push(take value)`로 옮기고 `pop()`으로 꺼낸다. 읽기 인자의 임시 참조가 살아 있는 동안 용량을 늘리거나 `pop()`을 호출해도 Drop의 소유권이 새 저장소로 옮겨진다. 실제 소유자가 스코프를 벗어나면 남은 원소를 역순으로 정리한다. Debug와 Release에서 중첩 배열, `capacity()` 값, 재귀 정리 한도를 검증한다. 컴파일러 테스트는 사용자 Drop 원소를 담은 배열의 `clone()` 거부를 확인한다.

```powershell
cargo test -p nova-cli --offline --test cli arrays_store_user_drop
cargo test -p nova-cli --offline --test native arrays_transfer_and_drop -- --ignored
```

## Move 원소를 담은 배열

배열이 소유권을 갖는 구조체·튜플·`Option`·`Result`를 담을 수 있다. 리터럴, 인덱스 대입, `push(take value)`로 원소를 옮기고 `pop()`으로 전체 원소를 꺼낸다. 전체 원소를 인덱스로 꺼내려 하면 `N1102`를 보고한다. 복제와 용량 증가를 거친 배열은 활성 페이로드의 소유권을 보존하며, 해제 시 초기화된 원소를 역순으로 정리한다.

```powershell
cargo test -p nova-cli --offline --test cli array_owned_elements
cargo test -p nova-cli --offline --test native array_owned_elements -- --ignored
rustc --edition 2021 --test crates/nova-cli/runtime/stage_a.rs -o target/nova-runtime-tests.exe
./target/nova-runtime-tests.exe
```

## 배열을 소유하는 열거형

사용자 정의 열거형의 생성자는 배열을 직접 담거나 배열을 소유하는 구조체·튜플·내장 합 타입을 페이로드로 받는다. `match take value`와 `let MyEnum::Variant(payload) = take value`로 열거형 전체를 이동해 활성 페이로드를 꺼낸다. 함수의 반환값도 매칭할 수 있다. 가드가 실패하면 다음 분기에서 같은 페이로드를 검사할 수 있다. 이미 이름 붙은 열거형에서 전체를 이동하지 않고 소유 페이로드를 바인딩하면 `N4103`을 보고한다.

```powershell
cargo test -p nova-cli --offline --test cli user_enum_owned_payloads
cargo test -p nova-cli --offline --test native user_enum_owned_payloads -- --ignored
```

## 문자열 소유권과 정리

보간으로 만든 문자열은 마지막 소유자가 해제할 때 메모리가 정리된다. 보간에 사용된 임시 형식화 문자열도 보간이 끝나면 해제된다. 문자열은 배열·구조체·튜플·사용자 정의 열거형·내장 합 타입에 들어갈 수 있다. `Read` 문자열 인자와 `take` 인자의 기존 동작을 각각 검증한다. P12~P15와 P21의 문자열 필드·페이로드 fixture는 당시 제안의 거부 사례를 기록하며, 현재 테스트에서는 해당 소스가 통과한다.

```powershell
cargo test -p nova-cli --offline --test cli string_owners
cargo test -p nova-cli --offline --test native string_ -- --ignored
rustc --edition 2021 --test crates/nova-cli/runtime/stage_a.rs -o target/nova-runtime-tests.exe
./target/nova-runtime-tests.exe
```

## 정수 범위 패턴

`low through high`의 양 끝은 부호가 선택적인 정수 리터럴이다. 끝값은 대상 정수 타입에 들어가야 하며 시작값은 끝값 이하여야 한다.
`match`는 중첩 범위 패턴과 가드를 지원한다. 구조 분해에는 해당 타입의 모든 값에 매칭되는 패턴만 허용된다.

```powershell
cargo test --workspace --offline integer_range_patterns
cargo run -p nova-cli --offline -- check examples/integer_range_patterns.nova
cargo test -p nova-cli --offline --test native integer_range_patterns -- --ignored
```

## CLI 토큰 출력

`nova tokens`는 입력 파일만 읽고 토큰을 stdout에 출력한다. 토큰화 중 오류가 발생하면 오류 토큰을 포함한 출력을 유지하고, 진단은 stderr에 쓰고 1로 종료한다.

```powershell
cargo test -p nova-cli --offline --test cli tokens_shows
cargo run -p nova-cli --offline -- tokens examples/grouped_patterns.nova --normalized
```

## CLI 구문 트리 출력

`nova ast`는 입력 파일을 토큰화하고 파싱해 트리를 stdout에 출력한다. 어휘·구문 오류가 있으면 복구된 트리와 함께 stderr에 진단을 출력하고 1로 종료한다.

```powershell
cargo test -p nova-cli --offline --test cli ast_shows
cargo run -p nova-cli --offline -- ast examples/grouped_patterns.nova
```

## CLI HIR 출력

`nova hir`는 입력 파일과 사용 모듈을 읽어 HIR을 stdout에 출력한다. `--source-root`로 모듈 검색 기준을 지정할 수 있다. 구문이나 모듈 로딩 오류가 있으면 진단을 stderr에 쓰고 1로 종료한다.

```powershell
cargo test -p nova-cli --offline --test cli hir_shows
cargo run -p nova-cli --offline -- hir examples/grouped_patterns.nova
```

## CLI 이름 해석 출력

`nova resolve`는 HIR을 읽어 스코프 관계와 선언·참조를 stdout에 출력한다. 이름 해석 오류 시 남은 결과를 출력하고 진단은 stderr에 쓰며 1로 종료한다. 타입 검사는 `nova check`에서 수행한다.

```powershell
cargo test -p nova-cli --offline --test cli resolve_shows
cargo run -p nova-cli --offline -- resolve examples/grouped_patterns.nova
```

## CLI MIR 출력

`nova mir`는 입력 파일과 사용 모듈의 검증된 MIR을 stdout에 출력한다. 소스 오류가 있으면 진단을 stderr에 쓰고 1로 종료한다. LLVM과 링커 없이 실행할 수 있다.
`--format dot`은 함수별 기본 블록과 제어 흐름 연결을 DOT로 출력한다. 기본값과 `--format text`는 기존 텍스트 덤프를 출력한다.
`--format panic-risks`는 모듈 전체에서 [패닉 위험](#pure-함수와-외부-상태)을 분석한 뒤 선택한 함수별로 위험 위치를 한 곳씩 표시한다. 파일 경로 뒤에 1부터 세는 줄과 유니코드 문자 열, 함수명과 현재 MIR의 함수 번호가 나온다. 다른 함수에서 전파된 위험은 호출 위치에 표시한다. 기본적으로 위험이 있어도 분석에 성공하면 종료 코드는 0이다. 위험을 찾지 못했다는 메시지는 패닉이 없다는 보장이 아니다.

CI에서 `nova mir main.nova --function main --deny-panic-risks`를 실행하면 `main`에 직접 또는 호출을 통해 전파된 위험이 있을 때 같은 보고서를 표준 출력에 쓰고 종료 코드 1을 반환한다. 선택한 함수에서 위험을 찾지 못하면 0이다. `--function`을 생략하면 모든 MIR 본문을 검사한다. 이 옵션은 `--format panic-risks`를 암시하며 `text`나 `dot`을 명시하면 사용 오류로 2를 반환한다.
`--function <name>`은 타입 검사를 완료한 모듈에서 정확한 이름으로 함수 하나를 선택한다. `module::name`이나 `lib::helper::name`으로 모듈을 지정할 수 있다. 모듈 또는 함수를 찾을 수 없거나 여러 본문이 일치하면 종료 코드 2를 반환한다.

```powershell
cargo test -p nova-cli --offline --test cli mir_shows
cargo test -p nova-cli --offline --test cli mir_dot
cargo test -p nova-cli --offline --test cli mir_function
cargo test -p nova-cli --offline --test cli mir_panic_risks
cargo run -p nova-cli --offline -- mir examples/primitives.nova --format panic-risks
cargo run -p nova-cli --offline -- mir examples/grouped_patterns.nova
```

## CLI JSON 진단

`check`, `tokens`, `ast`, `hir`, `resolve`, `mir`, `build`, `run`, `emit-ir`의 `--diagnostic-format json`은 소스 진단을 stderr에 한 줄당 JSON 객체 하나로 출력한다. 소스나 실행 진입점 오류 시 종료 코드는 1이고, `check` 성공 시 출력 없이 0으로 종료한다. 사용법 오류, 소스 위치가 없는 파일 읽기 오류, 외부 도구 오류는 일반 텍스트로 출력한다.

```powershell
cargo test -p nova-cli --offline --test cli json_diagnostics
```

## CLI LLVM IR 출력

`emit-ir`은 소스 검사에 성공하면 LLVM IR을 stdout으로 출력한다. `--target`을 생략하면 `x86_64-pc-windows-msvc`를 사용한다.
`--executable`은 인자 없이 Unit을 반환하는 `main`을 검사하고 시작 코드를 포함한다. `-o`는 검사를 통과한 IR을 새 파일에만 저장한다.

```powershell
cargo test -p nova-cli --offline --test cli emit_ir
cargo run -p nova-cli --offline -- emit-ir examples/hello.nova --target x86_64-unknown-linux-gnu
```

## 괄호로 묶은 패턴

`(p)`는 매칭, 바인딩, 타입 검사에서 내부 패턴 `p`와 같은 의미다. 괄호 안의 끝 쉼표는 원소가 하나인 튜플을 나타낸다.
`match`와 `let`, `var`, `const`의 패턴에서 사용할 수 있다.

```powershell
cargo test --workspace --offline grouped_patterns
cargo test -p nova-mir --offline wrapped_discard_patterns
cargo run -p nova-cli --offline -- check examples/grouped_patterns.nova
```

## Unit rest 패턴

Unit 값에 대한 `(..)`와 `(..,)`는 `()` 패턴과 동일하다. 구조 분해는 초기화 식을 평가하고, 매칭에서 두 표기를 중복 사용하면 `N3102`를 보고한다.

```powershell
cargo test --workspace --offline unit_rest
cargo run -p nova-cli --offline -- check examples/unit_rest_patterns.nova
```

## 페이로드 없는 변형의 빈 괄호 표기

`Event::Idle()` 패턴은 `Event::Idle` 패턴과 같은 태그에 매칭된다. 두 표기는 도달 가능성과 완전성 검사에서 동일하다.
P41 EBNF에서 `pattern`과 `destructuring_pattern`의 변형 경로 뒤 괄호는 내용이 비어 있을 수 있다.
생성식에서도 `Event::Idle()`과 `Event::Idle`은 같은 값을 만든다. `Option::None()`은 완전한 기대 Option 타입이 필요하다.
페이로드가 있는 변형은 필드 수가 맞아야 하며, 구조 분해 바인딩의 패턴은 해당 타입의 모든 값에 매칭되어야 한다.
`Event::Idle(..)` 같은 rest 패턴은 필드가 없는 변형에서도 같은 태그에 매칭된다. 생략할 필드가 0개이며 새 바인딩도 생기지 않는다.

```powershell
cargo test --workspace --offline variant_patterns
cargo test --workspace --offline nullary_constructor
cargo test --workspace --offline nullary_rest_patterns
cargo run -p nova-cli --offline -- check examples/nullary_variant_patterns.nova
cargo test -p nova-cli --offline --test native nullary_constructors -- --ignored
```

## Struct 필드 패턴 축약

`field:` 뒤에 쉼표나 닫는 괄호가 오면 `field: field`와 같은 바인딩을 만든다.
P41 EBNF의 `struct_pattern_argument`는 `"IDENT", ":", [ pattern ] | pattern`으로 확장된다.
`_`는 축약의 바인딩 이름으로 사용할 수 없다.
일반 이름 필드와 동일한 필드 대응 규칙을 적용하며 `..`와 함께 쓸 수 있다.

```powershell
cargo test -p nova-cli --offline --test cli struct_pattern_shorthand
cargo run -p nova-cli --offline -- check examples/struct_pattern_shorthand.nova
```

## P41 float literal 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/float_patterns.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/float_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/float_patterns.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
literal=1
zero=2
nan=3
```

[두 파일 fixture](docs/development-v0.1/float-pattern-proposal-fixtures/README.md)는 float 직접 반올림·signed zero·NaN/Infinity·nested/guard/try·single snapshot·checked Abort를 추가 관측한다.
[승인 계약](docs/development-v0.1/FLOAT_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/FLOAT_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p41_
cargo test -p nova-codegen-llvm --test emission --offline p41_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p41_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/float-pattern-proposal-fixtures/duplicate_zero.nova
node tools/docs/validate-pack.mjs
```

새 기본 18·실제 LLVM 1·Native 3개다. duplicate_zero check는 N3102·exit 1이다.
P40 이하 계약은 당시 기록이며 float literal pattern의 현재 의미는 P41이 우선한다. P32 float_pattern.nova의 당시 거부 metadata는 P41 historical override로 보완한다.

## P40 Copy struct 중간 rest 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/struct_middle_rest.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/struct_middle_rest.nova --profile debug
cargo run -p nova-cli --offline -- run examples/struct_middle_rest.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
first=3/true
mutable=5/true
match=7
```

[두 파일 fixture](docs/development-v0.1/struct-middle-rest-proposal-fixtures/README.md)는 prefix/suffix·중첩·const/default·생략 middle 효과/Abort·initializer 1회·guard/try를 추가 관측한다.
[승인 계약](docs/development-v0.1/STRUCT_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/STRUCT_MIDDLE_REST_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p40_
cargo test -p nova-codegen-llvm --test emission --offline p40_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p40_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/struct-middle-rest-proposal-fixtures/overlap.nova
node tools/docs/validate-pack.mjs
```

새 기본 16·실제 LLVM 1·Native 2개다. overlap check는 N2201·exit 1이다.
P39 이하 계약은 당시 기록이며 struct middle rest의 현재 의미는 P40이 우선한다. P35 middle_rest.nova와 P38/P39 struct_middle.nova의 당시 거부 metadata는 P40 historical overrides로 보완한다.

## P39 Copy Enum·sum payload 중간 rest 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/payload_middle_rest.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/payload_middle_rest.nova --profile debug
cargo run -p nova-cli --offline -- run examples/payload_middle_rest.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
first=3
mutable=5
match=7
```

[두 파일 fixture](docs/development-v0.1/payload-middle-rest-proposal-fixtures/README.md)는 prefix/suffix·중첩·const/default·생략 middle 효과/Abort·initializer 1회·guard/try를 추가 관측한다.
[승인 계약](docs/development-v0.1/PAYLOAD_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/PAYLOAD_MIDDLE_REST_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p39_
cargo test -p nova-codegen-llvm --test emission --offline p39_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p39_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/payload-middle-rest-proposal-fixtures/too_many.nova
node tools/docs/validate-pack.mjs
```

새 기본 16·실제 LLVM 1·Native 2개다. too_many check는 N2201·exit 1이다.
P38 이하 계약은 당시 기록이며 Enum·sum payload middle rest의 현재 의미는 P39가 우선한다. P37 middle_rest.nova와 P38 payload_middle.nova의 당시 거부 metadata는 P39 historical overrides로 보완한다.

## P38 Copy Tuple 중간 rest 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/tuple_middle_rest.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/tuple_middle_rest.nova --profile debug
cargo run -p nova-cli --offline -- run examples/tuple_middle_rest.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
first=3
mutable=5
match=7
```

[두 파일 fixture](docs/development-v0.1/tuple-middle-rest-proposal-fixtures/README.md)는 prefix/suffix·중첩·const/default·생략 middle 효과/Abort·initializer 1회·guard/try를 추가 관측한다.
[승인 계약](docs/development-v0.1/TUPLE_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/TUPLE_MIDDLE_REST_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p38_
cargo test -p nova-codegen-llvm --test emission --offline p38_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p38_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/tuple-middle-rest-proposal-fixtures/too_many.nova
node tools/docs/validate-pack.mjs
```

새 기본 16·실제 LLVM 1·Native 2개다. too_many check는 N2201·exit 1이다.
P37 이하 계약은 당시 기록이며 Tuple middle rest의 현재 의미는 P38이 우선한다. P36 middle_rest.nova의 당시 거부 metadata는 P38 historical override로 보완한다.

## P37 Copy Enum·sum payload trailing rest 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/payload_rest_patterns.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/payload_rest_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/payload_rest_patterns.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
first=3
mutable=5
match=7
```

[두 파일 fixture](docs/development-v0.1/payload-rest-pattern-proposal-fixtures/README.md)는 payload prefix·중첩·const/default·생략 payload 효과/Abort·tag/initializer 1회·guard/try를 추가 관측한다.
[승인 계약](docs/development-v0.1/PAYLOAD_REST_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/PAYLOAD_REST_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p37_
cargo test -p nova-codegen-llvm --test emission --offline p37_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p37_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/payload-rest-pattern-proposal-fixtures/nullary_rest.nova
node tools/docs/validate-pack.mjs
```

새 기본 16·실제 LLVM 1·Native 2개다. nullary_rest check는 N2201·exit 1이다.
P36 이하 계약은 당시 기록이며 Enum/sum payload rest의 현재 의미는 P37이 우선한다. P36 enum_rest.nova의 당시 거부 metadata는 P37 historical override로 보완한다.

## P36 Copy Tuple trailing rest 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/tuple_rest_patterns.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/tuple_rest_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/tuple_rest_patterns.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
first=3
mutable=5
match=7
```

[두 파일 fixture](docs/development-v0.1/tuple-rest-pattern-proposal-fixtures/README.md)는 prefix·중첩·const/default·생략 요소 효과/Abort·initializer 1회·guard/try를 추가 관측한다.
[승인 계약](docs/development-v0.1/TUPLE_REST_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/TUPLE_REST_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p36_
cargo test -p nova-codegen-llvm --test emission --offline p36_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p36_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/tuple-rest-pattern-proposal-fixtures/unit_wrong.nova
node tools/docs/validate-pack.mjs
```

새 기본 16·실제 LLVM 1·Native 2개다. unit_wrong check는 N2101·exit 1이다.
P35 이하 계약은 당시 기록이며 Tuple rest의 현재 의미는 P36이 우선한다. P35 tuple_rest.nova의 당시 거부 metadata는 P36 historical override로 보완한다.

## P35 Copy struct trailing rest 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/struct_rest_patterns.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/struct_rest_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/struct_rest_patterns.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
flag=true
mutable=5
match=7
```

[두 파일 fixture](docs/development-v0.1/struct-rest-pattern-proposal-fixtures/README.md)는 부분 field·중첩·const/default·생략 field 효과/Abort·initializer 1회·guard/try를 추가 관측한다.
[승인 계약](docs/development-v0.1/STRUCT_REST_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/STRUCT_REST_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p35_
cargo test -p nova-codegen-llvm --test emission --offline p35_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p35_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/struct-rest-pattern-proposal-fixtures/private.nova
node tools/docs/validate-pack.mjs
```

새 기본 14·실제 LLVM 1·Native 2개다. private check는 N2004·exit 1이다.
P34 이하 계약은 당시 기록이며 struct rest·부분 필드 패턴의 현재 의미는 P35가 우선한다.

## P34 Copy struct 이름 필드 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/struct_named_patterns.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/struct_named_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/struct_named_patterns.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
point=3/true
mutable=5/true
match=7
```

[두 파일 fixture](docs/development-v0.1/struct-named-pattern-proposal-fixtures/README.md)는 역순/혼합·중첩·const/default·initializer 1회·guard 순서/생략·try/Abort를 추가 관측한다.
[승인 계약](docs/development-v0.1/STRUCT_NAMED_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/STRUCT_NAMED_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p34_
cargo test -p nova-codegen-llvm --test emission --offline p34_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p34_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/struct-named-pattern-proposal-fixtures/duplicate_label.nova
node tools/docs/validate-pack.mjs
```

새 기본 15·실제 LLVM 1·Native 2개다. duplicate_label check는 N2201·exit 1이다.
P33 이하 계약은 당시 기록이며 struct 이름 필드 패턴의 현재 의미는 P34가 우선한다.

## P33 Copy struct 위치 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/struct_patterns.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/struct_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/struct_patterns.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 세 줄/LF·빈 stderr·exit 0이다.

```text
point=3/true
mutable=5/true
match=7
```

[두 파일 fixture](docs/development-v0.1/struct-pattern-proposal-fixtures/README.md)는 중첩·type import alias·Empty·const/default·guard 순서/생략·try/Abort를 추가 관측한다.
[승인 계약](docs/development-v0.1/STRUCT_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/STRUCT_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p33_
cargo test -p nova-codegen-llvm --test emission --offline p33_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p33_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/struct-pattern-proposal-fixtures/private.nova
node tools/docs/validate-pack.mjs
```

새 기본 14·실제 LLVM 1·Native 2개다. private check는 N2004·exit 1이다.
P32 이하 계약은 당시 기록이며 struct 위치 패턴의 현재 의미는 P33이 우선한다.

## P32 고정 폭 정수 literal 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/integer_patterns.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/integer_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/integer_patterns.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 두 줄/LF·빈 stderr·exit 0이다.

```text
negative
nested=true
```

[두 파일 fixture](docs/development-v0.1/integer-pattern-proposal-fixtures/README.md)는 경계/radix·full UInt8·guard 순서/생략·try/Abort를 추가 관측한다.
[승인 계약](docs/development-v0.1/INTEGER_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/INTEGER_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p32_
cargo test -p nova-codegen-llvm --test emission --offline p32_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p32_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/integer-pattern-proposal-fixtures/duplicate_radix.nova
node tools/docs/validate-pack.mjs
```

새 기본 12·실제 LLVM 1·Native 2개다. duplicate_radix check는 N3102·exit 1이다.
P31 이하 계약은 당시 기록이며 정수 literal 패턴의 현재 의미는 P32가 우선한다.

## P31 Unicode char literal 패턴

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/char_patterns.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/char_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/char_patterns.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 두 줄/LF·빈 stderr·exit 0이다.

```text
emoji
nested=true
```

[두 파일 fixture](docs/development-v0.1/char-pattern-proposal-fixtures/README.md)는 Unicode/escape·nested pattern·guard 순서/생략·try/Abort를 추가 관측한다.
[승인 계약](docs/development-v0.1/CHAR_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/CHAR_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p31_
cargo test -p nova-codegen-llvm --test emission --offline p31_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p31_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/char-pattern-proposal-fixtures/duplicate_escape.nova
node tools/docs/validate-pack.mjs
```

새 기본 13·실제 LLVM 1·Native 2개다. duplicate_escape check는 N3102·exit 1이다.
P30 이하 계약은 당시 기록이며 char literal 패턴의 현재 의미는 P31이 우선한다.

## P30 숫자·char·Copy struct statement match

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/copy_value_match.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/copy_value_match.nova --profile debug
cargo run -p nova-cli --offline -- run examples/copy_value_match.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 두 줄/LF·빈 stderr·exit 0이다.

```text
snapshot=-2/current=4
char=🙂
```

[두 파일 fixture](docs/development-v0.1/copy-value-match-proposal-fixtures/README.md)는 guard 순서·single scrutinee·numeric/char/IEEE·import/alias/private whole Copy·try/loop를 추가 관측한다.
[승인 계약](docs/development-v0.1/COPY_VALUE_MATCH_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/COPY_VALUE_MATCH_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p30_
cargo test -p nova-codegen-llvm --test emission --offline p30_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p30_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/copy-value-match-proposal-fixtures/guard_only.nova
node tools/docs/validate-pack.mjs
```

새 기본 10·실제 LLVM 1·Native 2개다. guarded-only check는 N3101·exit 1이다.
P29 이하 계약/명령은 당시 기록이며 숫자·char·Copy struct root match의 현재 의미는 P30이 우선한다.

## P29 전역 Copy const 구조 분해

```powershell
$env:CARGO_INCREMENTAL='0'
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/global_const_destructuring.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/global_const_destructuring.nova --profile debug
cargo run -p nova-cli --offline -- run examples/global_const_destructuring.nova --profile release
```

check exit 0. 두 profile의 출력은 아래 1줄/LF·빈 stderr·exit 0이다.

```text
global=8/true/🙂
```

[두 파일 fixture](docs/development-v0.1/global-const-destructuring-proposal-fixtures/README.md)는 component import/default/local const를 추가 관측한다.
[승인 계약](docs/development-v0.1/GLOBAL_CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/GLOBAL_CONST_DESTRUCTURING_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p29_
cargo test -p nova-codegen-llvm --test emission --offline p29_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p29_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/global-const-destructuring-proposal-fixtures/cycle.nova
node tools/docs/validate-pack.mjs
```

새 기본 10·실제 LLVM 1·Native 1개다. cycle check는 N3202·exit 1이다.
P28 이하의 계약/명령은 당시 단계 기록이며 전역 구조 분해의 현재 의미는 P29가 우선한다.

## P28 함수 내부 Copy const 구조 분해

```powershell
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/const_destructuring.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/const_destructuring.nova --profile debug
cargo run -p nova-cli --offline -- run examples/const_destructuring.nova --profile release
```

check exit 0, debug/release는 다음 2줄/LF·빈 stderr·exit 0이다. initializer를 compile-time에 한 번 평가하고 binder를 뒤 상수에서 참조할 수 있다.

```text
8/false/🙂
const=7/copy=9
```

[두 파일 수용 예제](docs/development-v0.1/const-destructuring-proposal-fixtures/README.md)의 10줄은 imported const·struct·sum·projection·scope·loop를 추가 검증한다.
[계약](docs/development-v0.1/CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/CONST_DESTRUCTURING_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p28_
cargo test -p nova-codegen-llvm --test emission --offline p28_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p28_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/const-destructuring-proposal-fixtures/overflow_const.nova
node tools/docs/validate-pack.mjs
```

새 기본 17·실제 LLVM 1·Native 2개다. 부정 예제 check는 compile-time N3201·exit 1이다.
initializer 예산 10,000과 pattern/matrix 예산은 독립이며 실패·discard·unreachable const도 검사한다.
전역 구조 분해·const 함수·String/Move component·Array·일반 Move/Drop은 후속 계약이다.

## P27 가변 Copy var 구조 분해

```powershell
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/var_destructuring.nova
$env:NOVA_CLANG=(Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/var_destructuring.nova --profile debug
cargo run -p nova-cli --offline -- run examples/var_destructuring.nova --profile release
```

check exit 0, debug/release는 다음 3줄/LF·빈 stderr·exit 0이다. 각 var binder를 변경할 수 있으며 원 Tuple과는 독립이다.

```text
initializer
8/false
copy=5/original=9
```

[두 파일 수용 예제](docs/development-v0.1/var-destructuring-proposal-fixtures/README.md)의 13줄은 nested paths·Unit/discard·scope·loop·try를 추가 검증한다.
[계약](docs/development-v0.1/VAR_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/VAR_DESTRUCTURING_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p27_
cargo test -p nova-codegen-llvm --test emission --offline p27_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p27_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/var-destructuring-proposal-fixtures/refutable_bool.nova
node tools/docs/validate-pack.mjs
```

새 기본 13·실제 LLVM 1·Native 2개다. 부정 예제 check는 N3103·exit 1이다.
let/match binder·let field는 계속 immutable이며 private field 접근 규칙을 유지한다. const 구조 분해·Array·일반 Move/Drop은 후속 계약이다.

## P26 irrefutable Copy let 구조 분해

```powershell
cargo fmt --check
cargo test --workspace --offline
cargo run -p nova-cli --offline -- check examples/let_destructuring.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/let_destructuring.nova --profile debug
cargo run -p nova-cli --offline -- run examples/let_destructuring.nova --profile release
```

check exit 0, debug/release는 다음 3줄/LF·빈 stderr·exit 0이다. initializer는 한 번 호출되며 Copy binder는 원 Tuple 변경의 영향을 받지 않는다.

```text
initializer
7/true/🙂
copy=3/original=9
```

[두 파일 수용 예제](docs/development-v0.1/destructuring-proposal-fixtures/README.md)는 17줄로 shadow·기존 `_`·private struct·loop·try를 추가 검증한다.
[계약](docs/development-v0.1/DESTRUCTURING_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/DESTRUCTURING_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p26_
cargo test -p nova-codegen-llvm --test emission --offline p26_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p26_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/destructuring-proposal-fixtures/refutable_bool.nova
node tools/docs/validate-pack.mjs
node tools/tests/destructuring-oracle.mjs
```

새 기본 16개·실제 LLVM 1개·Native 2개다. 부정 예제는 N3103·exit 1이다.
initializer가 알려진 값이어도 타입 전체 domain을 덮어야 한다. Bool literal·Option/Result constructor·다중 variant Enum은 refutable이다.
var/const/parameter/for/assignment 구조 분해·Array·일반 Move/Drop은 후속 계약이다.

## P25 Copy match guard

```powershell
cargo run -p nova-cli --offline -- check examples/match_guards.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/match_guards.nova --profile debug
cargo run -p nova-cli --offline -- run examples/match_guards.nova --profile release
```

check는 exit 0, debug/release는 다음 7줄/LF·빈 stderr·exit 0이다. none에서는 guard 호출이 없다.

```text
guard=first
guard=positive
some=7
guard=first
guard=positive
fallback=0
none=-2
```

[두 파일 수용 예제](docs/development-v0.1/guard-proposal-fixtures/README.md)의 16줄은 snapshot·try·loop를 추가로 검증한다.
[계약](docs/development-v0.1/GUARD_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/GUARD_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p25_
cargo test -p nova-codegen-llvm --test emission --offline p25_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p25_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/guard-proposal-fixtures/guarded_wildcard.nova
node tools/docs/validate-pack.mjs
node tools/tests/guard-oracle.mjs
```

새 기본 12개·실제 LLVM 1개·Native 2개다. 부정 예제 check는 N3101·exit 1이다.
guard가 literal true여도 완전성 증명에는 사용하지 않는다. 독립 finite reference 2,916개·예산 경계·Source/Checked/MIR 변조를 검사한다.
Array·Move/Drop·guard truth/refinement 증명은 후속 계약이다.

## P24 중첩 Copy 패턴·Tuple match

```powershell
cargo run -p nova-cli --offline -- check examples/nested_patterns.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/nested_patterns.nova --profile debug
cargo run -p nova-cli --offline -- run examples/nested_patterns.nova --profile release
```

check는 exit 0, debug/release는 다음 4줄/LF·빈 stderr·exit 0이다.

```text
nested=7
classify=-1
singleton=true
unit
```

[두 파일 수용 예제](docs/development-v0.1/nested-pattern-proposal-fixtures/README.md)는 추가로 12줄 출력과 snapshot·try·loop를 검증한다.
[계약](docs/development-v0.1/NESTED_PATTERN_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/NESTED_PATTERN_IMPLEMENTATION.md)을 제공한다.

```powershell
cargo test --workspace --offline p24_
cargo test -p nova-codegen-llvm --test emission --offline p24_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p24_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/nested-pattern-proposal-fixtures/union_unreachable.nova
node tools/docs/validate-pack.mjs
node tools/tests/nested-pattern-oracle.mjs
```

새 기본 20개·실제 LLVM 1개·Native 2개다. 부정 예제 check는 N3102·exit 1이다.
729개 Bool-pair 패턴 조합을 독립 유한 값 열거와 대조하며 node/task/cell 예산과 손상된 Source/Checked/MIR 입력을 검사한다.
guard·or/range·일반 literal·struct destructuring·Array·Move/Drop은 후속 계약이다.

## 현재 기능 실행 — Copy struct Read 메서드

```powershell
cargo run -p nova-cli --offline -- check examples/methods.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/methods.nova --profile debug
cargo run -p nova-cli --offline -- run examples/methods.nova --profile release
```

check는 출력 없이 exit 0, debug/release는 다음 15줄/LF·빈 stderr·exit 0이다.

```text
sum=8
alias=7
copy=3/5
text=3/4
private=3
member-main=4
tuple=7
receiver
arg
order=9
fetch
after
ok=11
fetch
error=-1
```

`func sum(self,bias:Small=SHIFT)`의 self는 immutable Read Copy receiver다. 기본 인수는 선언 module에서 해석한다.
receiver를 한 번 먼저 복사하고 일반 인수는 source order로 평가한다. var copy=self로 지역 복사본을 갱신할 수 있다.
[계약](docs/development-v0.1/METHOD_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/METHOD_IMPLEMENTATION.md)·[두 파일 fixture](docs/development-v0.1/method-proposal-fixtures/README.md)를 제공한다.

```powershell
cargo test --workspace --offline p22_
cargo test -p nova-codegen-llvm --test emission --offline p22_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p22_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/method-proposal-fixtures/mutate_self.nova
```

P22 기본 11개·실제 LLVM 1개·Native 2개를 검증한다. 마지막 명령은 self 위치의 N3004·exit 1이다.
change/take·bound method value·Enum method·init·Array·일반 Move/Drop은 후속이다.

## 기존 기능 실행 — 비제네릭 Type Alias

```powershell
cargo run -p nova-cli --offline -- check examples/type_aliases.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/type_aliases.nova --profile debug
cargo run -p nova-cli --offline -- run examples/type_aliases.nova --profile release
```

check는 출력 없이 exit 0, debug/release는 다음 8줄/LF·빈 stderr·exit 0이다.

```text
small=7
pair=7/2
exists=true
flag=on
cast=7
text=한글
try=true
error=-1
```

`type Small=int8`은 같은 canonical 타입에 대한 transparent 별칭이다. 선언 module scope에서 forward/import를 해석한다.
alias는 새 value binding을 만들지 않는다. struct/Enum 생성은 원 이름으로 쓰며 alias head 생성은 N1102다.
[계약](docs/development-v0.1/ALIAS_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/ALIAS_IMPLEMENTATION.md)·[두 파일 예제](docs/development-v0.1/alias-proposal-fixtures/README.md)를 제공한다.

```powershell
cargo test --workspace --offline p21_
cargo test -p nova-codegen-llvm --test emission --offline p21_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p21_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/alias-proposal-fixtures/self_cycle.nova
```

P21 기본 12개·실제 LLVM 1개·Native 2개를 검증한다. 마지막 명령은 N2103·exit 1이다.
1,024개의 flat alias chain을 허용하고 1,025번째 이름은 N8901이다. generic alias·newtype·Array는 후속이다.

## 기존 기능 실행 — Copy Option exists

```powershell
cargo run -p nova-cli --offline -- check examples/exists.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/exists.nova --profile debug
cargo run -p nova-cli --offline -- run examples/exists.nova --profile release
```

check는 출력 없이 exit 0이며 debug/release는 다음 18줄/LF·빈 stderr·exit 0이다.

```text
basic=true/false
payload=true/true
nested=true/true
const=true/true
default=true
once
once=true
short=false/true
snapshot=true/false
tuple=true
negate=true
second
first
order=false
try
try-ok=true
try
try-error=-1
```

Some(false)·Some(0)·Some(())·Some(None)은 true, None은 false다. payload 값은 검사하지 않는다.
operand는 한 번 평가하며 기존 &&/|| short-circuit·try·named/default 순서를 유지한다.
괄호 없이 try f() exists는 try (f() exists)이며, Result<Option<T>,E>의 성공 Option을 검사하려면 (try f()) exists를 쓴다.
[P20 계약](docs/development-v0.1/EXISTS_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/EXISTS_IMPLEMENTATION.md)·
[두 파일 예제](docs/development-v0.1/exists-proposal-fixtures/README.md)를 제공한다.

```powershell
cargo test --workspace --offline p20_
cargo test -p nova-codegen-llvm --test emission --offline p20_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p20_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/exists-proposal-fixtures/undefined_operand.nova
```

집중 검사는 기본 10개·LLVM 1개·Native 2개다. 마지막 명령은 N2001·exit 1과 파생 N2101 억제가 예상된다.
Result exists·flow narrowing·unwrap·String/Move payload·Array는 후속이다.

## 기존 기능 실행 — loop·정수 범위 for

```powershell
cargo run -p nova-cli --offline -- check examples/range_loops.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/range_loops.nova --profile debug
cargo run -p nova-cli --offline -- run examples/range_loops.nova --profile release
```

check는 출력 없이 exit 0이며 debug/release는 다음 18줄/LF·빈 stderr·exit 0이다.

```text
range=8
start
end
bounds=23
empty-start
empty-end
empty=0
maximum=2/255
mixed=0
shadow=99/3
nested=4
loop=3
try-start
try-end
try-ok=3
try-start
try-end
try-error=-1
```

[P19 계약](docs/development-v0.1/RANGE_LOOP_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/RANGE_LOOP_IMPLEMENTATION.md)·[두 파일 수용 예제](docs/development-v0.1/range-loop-proposal-fixtures/README.md)를 제공한다.
until은 끝 제외, through는 끝 포함이고 step +1이다. 양 끝 값은 시작할 때 소스 순서로 한 번씩 저장한다.
for binder는 불변이고 continue는 advance로 이동한다. through 마지막 값은 증가하지 않으므로 최댓값도 정상 종료한다.

```powershell
cargo test --workspace --offline p19_
cargo test -p nova-codegen-llvm --test emission --offline p19_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p19_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/range-loop-proposal-fixtures/immutable_binder.nova
```

집중 검사는 기본 10개·LLVM 1개·Native 2개다. 마지막 명령은 binder 대입 N3004·exit 1이 예상된다.
Array/일반 iterable·Range 값·step/descending·일반 Move/Drop은 후속이다.

## 기존 기능 실행 — 함수 기본 인수

```powershell
cargo run -p nova-cli --offline -- check examples/default_arguments.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/default_arguments.nova --profile debug
cargo run -p nova-cli --offline -- run examples/default_arguments.nova --profile release
```

check는 출력 없이 exit 0이며 두 Native 실행은 다음 20줄과 각 LF, stderr 없음·exit 0이다.

```text
defaults=620
right
named=602
left
positional=120
second
first
reverse=702
holes=456
text=default/provided
unit=3
copy=4/🙂
option=none
result=7
leaf
after
success=602
leaf
error=-1
short=false
```

[P18 계약](docs/development-v0.1/DEFAULT_ARGUMENTS_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/DEFAULT_ARGUMENTS_IMPLEMENTATION.md)·[두 파일 수용 예제](docs/development-v0.1/default-arguments-proposal-fixtures/README.md)를 제공한다.
기본값은 선언 module의 상수 표현식이다. caller local로 다시 해석하지 않으며 parameter/runtime 값 의존 default는 지원하지 않는다.
제공 인수를 source order로 평가한 뒤 생략 default를 declaration order로 caller에서 채운다.

```powershell
cargo test --workspace --offline p18_
cargo test -p nova-codegen-llvm --test emission --offline p18_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p18_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/default-arguments-proposal-fixtures/unused_overflow.nova
```

집중 검사는 기본 10개·LLVM 1개·Native 2개다. 마지막 명령은 사용하지 않는 default의 `127+1`에서도 N3201·exit 1이 예상된다.
문서 metadata 검사는 `node tools/docs/validate-pack.mjs`로 실행하며 기대 결과는 PASS다. 실제 Compiler/Native 실행과 구분한다.

## 기존 기능 실행 — 함수 이름 인수

```powershell
cargo run -p nova-cli --offline -- check examples/named_arguments.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/named_arguments.nova --profile debug
cargo run -p nova-cli --offline -- run examples/named_arguments.nova --profile release
```

check는 출력 없이 exit 0이며 두 Native 실행은 다음 24줄과 각 LF, stderr 없음·exit 0이다.

```text
right
left
reverse=702
positional
named
mixed=102
second
first
text=first/second
unit=3
unicode=304
minimum=-12500
copy=4/5
option=7
leaf
later
after
success=102
leaf
error=-1
before
leaf
prior-error=-1
short=false
```

[P17 계약](docs/development-v0.1/NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/NAMED_ARGUMENTS_IMPLEMENTATION.md)·[두 파일 수용 예제](docs/development-v0.1/named-arguments-proposal-fixtures/README.md)를 제공한다.
이름은 원 함수 parameter와 대응하며 label과 value 이름 공간은 별개다. source-order 평가 후 parameter-order로 전달한다.
상수 표현식 기본 인수는 P18에서 추가했다. named constructor·overload는 지원하지 않는다.

```powershell
cargo test --workspace --offline p17_
cargo test -p nova-codegen-llvm --test emission --offline p17_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p17_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/named-arguments-proposal-fixtures/unknown_label.nova
```

집중 검사는 기본 9개·LLVM 1개·Native 2개다. 마지막 명령은 unknown label `other`에 N2201·exit 1이 예상된다.
문서 metadata 검사는 `node tools/docs/validate-pack.mjs`로 실행하며 기대 결과는 PASS다.
Compiler/Native 실행 검증과 구분한다.

## 기존 기능 실행 — Copy try·Result 오류 전파

```powershell
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- check examples/try_result.nova
cargo run -p nova-cli --offline -- run examples/try_result.nova --profile debug
cargo run -p nova-cli --offline -- run examples/try_result.nova --profile release
```

check는 출력 없이 exit 0이다. debug/release는 다음 19줄과 각 LF, stderr 없음·exit 0이다.

```text
start
leaf
second
after
ok=8
start
leaf
error=-1
leaf
nested=7
leaf
nested-error=-1
ping
unit=success
snapshot=9
short=false
leaf
leaf
loop=7
```

[계약](docs/development-v0.1/TRY_STAGE_B_PROPOSAL.md)·[구현 기록](docs/development-v0.1/TRY_IMPLEMENTATION.md)·
[두 파일 import/alias fixture](docs/development-v0.1/try-proposal-fixtures/README.md)를 제공한다.
P16 집중 검사는 기본 10개·실제 LLVM 1개·Native 2개이며 opt-in 검사는 O0/O2를 포함한다.

```powershell
cargo test --workspace --offline p16_
cargo test -p nova-codegen-llvm --test emission --offline p16_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p16_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/try-proposal-fixtures/error_width.nova
```

마지막 check는 int8/Int16 Error 타입이 정확히 같지 않아 try keyword의 **N2101·exit 1**이다.

## 현재 기능 실행 — Copy Option·Result·nullable

```powershell
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- check examples/option_result.nova
cargo run -p nova-cli --offline -- run examples/option_result.nova --profile debug
cargo run -p nova-cli --offline -- run examples/option_result.nova --profile release
```

check는 성공 시 출력 없이 exit 0, 두 실행은 다음 8줄과 각 LF, stderr 없음·exit 0이다.

```text
maybe
some=7
original=none
success=8, flag=true
error=-1
nested=none
private=9
unit=success
```

[계약](docs/development-v0.1/OPTION_RESULT_STAGE_B_PROPOSAL.md),
[구현 기록](docs/development-v0.1/OPTION_RESULT_IMPLEMENTATION.md),
[두 파일 import·private factory fixture 실행](docs/development-v0.1/option-result-proposal-fixtures/README.md)을 제공한다.
P15의 빠른 검증은 기본 회귀 11개, 실제 LLVM 1개, Native 2개다. O0/O2는 opt-in 테스트 안에서 검사한다.

```powershell
cargo test --workspace --offline p15_
cargo test -p nova-codegen-llvm --test emission --offline p15_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p15_ -- --ignored --test-threads=1
cargo run -p nova-cli --offline -- check docs/development-v0.1/option-result-proposal-fixtures/untyped_none.nova
```

마지막 명령은 `none`의 타입 문맥 부족으로 N2103·exit 1이 예상된다.
문맥 없이 `Option::Some(7)`은 Option<int32>지만 `none` 및 Result 생성자는 완성된 기대 타입이 필요하다.
`let x:int8?=Option::Some(7)`처럼 타입을 지정할 수 있다. String/Move payload·사용자 Generic은 후속이다. try는 P16을 따른다.

## 기존 기능 실행 — Copy Enum·match

LLVM이 PATH에 없다면 저장소 로컬 toolchain의 clang 경로를 먼저 설정한다.

```powershell
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- check examples/enums.nova
cargo run -p nova-cli --offline -- run examples/enums.nova --profile debug
cargo run -p nova-cli --offline -- run examples/enums.nova --profile release
```

두 실행의 예상 출력은 다음 네 줄과 각 LF이며 stderr 없음, exit 0이다.

```text
make
sum=30, code=7, flag=true
original=empty
ok
```

[Enum·match 계약](docs/development-v0.1/ENUM_STAGE_B_PROPOSAL.md),
[구현·검증 기록](docs/development-v0.1/ENUM_IMPLEMENTATION.md),
[import alias·private factory의 두 파일 실행 명령](docs/development-v0.1/enum-proposal-fixtures/README.md)을 제공한다.
기존 Copy Tuple/struct 예제는 `examples/tuples.nova`, `examples/structs.nova`로 실행할 수 있다.
Tuple 예상 출력은 `original=21, snapshot=20, shifted=21, one=7, tag=🙂` 한 줄과 LF다.

자신의 파일은 예제 경로를 `.nova` 파일 경로로 바꾸면 된다. 예를 들어 기존 `examples/function.nova`를
`cargo run -p nova-cli --offline -- check examples/function.nova`로 검사할 수 있다. 파일의 동작/통과 여부는 별도로 확인한다.

## 자동 테스트와 품질 검사

```powershell
cargo fmt --check
rustfmt --check --edition 2021 crates/nova-cli/runtime/stage_a.rs
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo test --workspace --offline
cargo check --workspace --all-features --offline
```

P22 기준 기본 tests 359개가 성공하고 실제 LLVM/Native tests 70개는 ignored로 표시된다.
이 70개(LLVM 18개·Native 52개)를 실제 실행하려면 LLVM/Rust/MSVC 환경에서 다음을 별도로 실행한다.

```powershell
cargo test -p nova-codegen-llvm --test emission --offline -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline -- --ignored --test-threads=1
```

P14만 빠르게 확인하려면 다음 명령을 사용한다. LLVM 1개·Native 2개 테스트 안에서 O0/O2를 함께 검사한다.

```powershell
cargo test --workspace --offline p14_
cargo test -p nova-codegen-llvm --test emission --offline p14_ -- --ignored --test-threads=1
cargo test -p nova-cli --test native --offline p14_ -- --ignored --test-threads=1
```

누락 variant 검사를 직접 확인하면 `N3101`과 exit 1이 나온다.

```powershell
cargo run -p nova-cli --offline -- check docs/development-v0.1/enum-proposal-fixtures/missing_variant.nova
```

Native tests는 격리된 target 경로에 실행 파일을 만들고 실행한다. ELF object 검증은 Linux Native host 실행 검증이 아니다.
앞으로 기능 구현 완료 보고에는 새 예제의 check/debug/release 명령·예상 출력·기능별 테스트 명령을 함께 제공한다.


## P23 Copy struct 생성자 이름 인수

독립 예제는 [struct_named_arguments.nova](examples/struct_named_arguments.nova)다. 저장소 루트 PowerShell에서 실행한다.

```powershell
cargo run -p nova-cli --offline -- check examples/struct_named_arguments.nova
$env:NOVA_CLANG = (Resolve-Path target/toolchains/llvm-21.1.8/bin/clang.exe).Path
cargo run -p nova-cli --offline -- run examples/struct_named_arguments.nova --profile debug
cargo run -p nova-cli --offline -- run examples/struct_named_arguments.nova --profile release
```

check는 출력 없이 exit 0, debug/release는 다음 8줄·각 LF·빈 stderr·exit 0이다.

```text
y
x
point=1/2
mixed=3/300
const=4/20
default=5/6
copy=1/7
sum=3
```

[두 파일 수용 fixture/20줄](docs/development-v0.1/struct-named-arguments-proposal-fixtures/README.md)도 직접 실행할 수 있다.
현재 P23 구현은 생성된 Copy struct constructor의 이름 인수를 지원한다. Enum/Option/Result named payload·field default·explicit init은 범위 밖이다.

```powershell
cargo fmt --check
cargo check --workspace --all-features --offline
cargo clippy --workspace --all-targets --all-features --offline -- -D warnings
cargo test --workspace --offline
node tools/docs/validate-pack.mjs
```

LLVM/Native opt-in을 직접 검증하려면 앞의 NOVA_CLANG을 설정한 뒤 실행한다.

```powershell
cargo test -p nova-codegen-llvm --test emission --offline -- --ignored
cargo test -p nova-cli --test native --offline -- --ignored
```

2026-10-08 실제 결과: 기본 372 PASS / 0 FAIL / 73 ignored, LLVM 전체 19 PASS, Native 전체 54 PASS.
기본 test에서 제외된 73개는 별도 opt-in으로 모두 통과했다. P23 신규 회귀는 16개(기본 13+LLVM 1+Native 2)다.
