# Nova 0.1.0 릴리스 검증 기록

2026-12-18 [릴리스 대상 커밋 bf8d08b](https://github.com/blackvrice/nova/commit/bf8d08be1027f04ba1efd5fa8ac15e5d3955ed29)의 [수동 검증 10개 작업](https://github.com/blackvrice/nova/actions/runs/50235550104)이 모두 성공했다. 아래 기록은 해당 커밋에서 만든 파일에만 적용한다. 이후 검증 문서와 측정 자료를 추가한 커밋으로 빌드 대상을 바꾸지 않는다. GitHub Release 게시와 태그 생성은 수행하지 않았다.

## 설치 아카이브

| 대상 | 바이트 | SHA-256 |
|---|---:|---|
| [nova-linux-x64-gnu.tar.gz](https://github.com/blackvrice/nova/actions/runs/50235550104/artifacts/17200241110) | 2552034 | `d27ce891d16c59fd5f7f44b40d5a5572d8d11100900213d781880bbbee028da4` |
| [nova-windows-x64-msvc.zip](https://github.com/blackvrice/nova/actions/runs/50235550104/artifacts/17200605677) | 2321390 | `0ddb64faacf81d345cc4f7fd4bcd0860af3ce670067f696213b3caae381e8ddd` |

링크는 보관 기간이 14일인 CI 아티팩트다. 바깥 ZIP을 풀어 설치 아카이브를 꺼낸 뒤 [SHA256SUMS](SHA256SUMS)와 비교한다. 두 파일을 다시 내려받아 해시를 재계산했고 [후보 검사 기록](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154939902076)의 버전, 체크섬과 빌드 ID를 대조했다. 공통 소스 해시는 `ce13fb3d9cee439c3f0148249734c09c1ed38e049a159e3ebcfd3d2b327bdf33`이다.

| 호스트 | 컴파일러 빌드 ID | 새 러너 검사 |
|---|---|---|
| Linux x64 GNU | `91caf48ed43a4815493ef4f46e49d721a70b44b3fd4a14b776e81b3877e78816` | [소스·네트워크 없이 실행](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154939990275) |
| Windows x64 MSVC | `628ef11034da85a4ec113da72ee8097933c7e7a4454107bbe644978b58fee1d7` | [소스 없이 실행](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154939990261) |

## 실행 결과와 검토 사항

- [워크스페이스 검사](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154935572971)에서 Rust 테스트 905개가 통과했다. 포맷, Clippy, 전체 기능 빌드 검사, 문서 검증, 고정 시드 421031의 변형 입력 69개를 확인했다. [최소 Rust 검사](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154935572997)는 Rust 1.80.0을 사용했다.
- [Windows 네이티브 검사](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154935573022)에서 일반 검사로 실행하지 않는 LLVM 테스트 38개와 네이티브 테스트 162개가 통과했다. [Linux 네이티브 검사](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154935572929)는 두 프로필의 예제와 오류 경로를 확인했다. 양쪽에서 설치·제거, 아카이브 재포장, 압축 해제, ABI 교차 연결과 [이전 후보](https://github.com/blackvrice/nova/commit/7cfc520dff623b75d17685c08c17a7b6472d4ad5) 호환성을 검사했다.
- [Miri](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154935572764), [ThreadSanitizer](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154935572888), [소유권 검사](https://github.com/blackvrice/nova/actions/runs/50235550104/job/154935572575)가 통과했다. 검증 범위는 [수용 항목별 근거](CONFORMANCE_EVIDENCE.md)와 [승인한 사양](RELEASE_REVIEW.md)을 따른다.
- [성능 재검토](../../tools/tests/baselines/bf8d08b/README.md)에 기준 초과 지표와 실행 순서를 바꾼 추가 측정 결과를 보존했다. 초과 원인은 미확정이며 성능 통과로 집계하지 않는다.
- 검사한 범위에서 릴리스를 차단할 오동작이나 안전성 결함은 확인되지 않았다. AArch64, 호스팅 어댑터, 동적 인터페이스 객체, 레지스트리 서버, 자기 호스팅과 `noPanic` 선언은 0.1에 포함되지 않는다. 설치와 호환성 주의 사항은 [릴리스 노트](RELEASE_NOTES.md)에 기록했다.

## 단계별 근거

[원본 구현 로드맵](../00_IMPLEMENTATION_ROADMAP.md)의 Phase 0~7과 [수용 계획](CONFORMANCE.md)의 연결을 아래에 기록한다. 전체 테스트의 세부 범위는 [수용 근거](CONFORMANCE_EVIDENCE.md)를 따른다.

| Phase | 확인한 동작 | 재현 근거 |
|---|---|---|
| 0 | 워크스페이스, UTF-8 위치, 진단과 스냅샷 | T002·T035·T044, `diagnostic_snapshot`과 `hello_ir_snapshot_is_stable` |
| 1 | 어휘 분석, END 정규화, 구문 우선순위, AST 출력 | T001~T007, [syntax.nova](../../examples/syntax.nova)와 [단계별 출력 명령](../../TESTING.md#컴파일-단계별-출력) |
| 2 | 모듈과 이름, HIR과 타입 검사 | T008·T009·T011·T014~T016, `roadmap_emit_modes_validate_before_writing_without_native_tools` |
| 3 | MIR, LLVM, 런타임 진입점, Hello 실행 | T010·T012·T013·T046, 두 독립 러너에서 debug와 release의 Hello 출력을 비교했다. |
| 4 | 열거형, match, Option, Result, try | T016·T017·T047, 패턴 도달 가능성과 오류 반환 시 소유값 정리 |
| 5 | 소유권 이동, 변경과 빌림, 소멸 순서와 뷰 | T019~T022·T041·T048·T053, 정적 오류 검사와 실제 실행 및 메모리 검사 |
| 6 | 클래스, 인터페이스, 제네릭 단형화와 클로저 | T023~T025·T029, `generic_functions_infer_concrete_types_and_reuse_specializations`와 `lambda_scopes_capture_identity_modes_and_escape_diagnostics` |
| 7 | 패키지, 캐시, 포맷, C ABI, 두 호스트의 설치 파일 | T026·T027·T031~T034·T038·T039·T045·T051·T058~T060, 위 아카이브와 체크섬 |

[릴리스 체크리스트](specs/NOVA-146.md)의 검증 근거를 모았다. 아래 표는 현재 실행 가능한 범위를 요약한다.

| Stage | 실행 가능한 범위 | 검증 근거 |
|---|---|---|
| A | UTF-8 소스, 토큰·구문·이름 해석, 진단, LLVM 네이티브 실행 | [입력 변형 검사](../../TESTING.md#제한과-변형-입력-검사) · [Linux 네이티브 검증](../../TESTING.md#linux-x64-네이티브-검증) |
| B | 기본 타입과 제어 흐름, 배열·합 타입·패턴, 모듈, 이름·기본 인자 | [수용 테스트 계획](CONFORMANCE.md) · [직접 실행 테스트](../../TESTING.md) |
| C | 이동, 단일 소유권, 배열·문자열 뷰, 정리와 런타임 오류 | [안전성 수용 검사](../../TESTING.md#stage-c-안전성-수용-검사) |
| D | 제네릭 단형화와 인터페이스, 정적 클로저, Shared·Weak | [제네릭 함수](../../TESTING.md#제네릭-함수) · [람다와 캡처 분석](../../TESTING.md#람다와-캡처-분석) · [Shared와 Weak의 수명](../../TESTING.md#shared와-weak의-수명) |
| E | 오프라인 패키지, Windows·Linux x64 C 연동, 표준 입출력, 포맷·LSP·API 문서 | [오프라인 패키지 잠금](../../TESTING.md#로컬-패키지-잠금) · [C 호출 규약](../../TESTING.md#c-호출-규약-대조) · [표준 입력·출력](../../TESTING.md#표준-입력출력) · [편집기 언어 서버](../../TESTING.md#편집기-언어-서버) |

릴리스 검증은 Windows x64 MSVC와 Linux x64 GNU에서 LLVM 21.1.8을 사용한다. Rust 1.80.0으로 최소 버전의 빌드를 검사한다. `nova version --format json`에 컴파일러 빌드, 언어 버전, 런타임 ABI 2와 호스트를 기록한다. 패키지 잠금과 오브젝트 메타데이터는 스키마 버전을 가진다. [릴리스 설치 검증](../../TESTING.md#릴리스-설치-검증) · [컴파일러 호환성 비교](../../TESTING.md#컴파일러-호환성-비교)

## 후보 커밋별 검사 기록

[CI](../../.github/workflows/ci.yml)의 `candidate-evidence` 작업은 두 네이티브 작업과
회귀·최소 Rust·메모리 안전성 검사가 모두 성공한 뒤 실행한다. 각 호스트에서 아카이브의
SHA-256을 다시 계산해 파일명까지 대조한다. 두 결과의 커밋, 지원 대상, 컴파일러·언어·LLVM
버전, 최소 Rust 버전과 런타임 ABI를 검사하고 실행 요약에 커밋과 양쪽 체크섬을 남긴다.
컴파일러 빌드 식별자는 호스트별 Rust 정보가 포함되므로 따로 기록한다.
`nova version --format json`의 `source_digest`는 호스트별 빌드 옵션을 추가하기 전의 SHA-256이다.
최상위 Cargo.toml, Cargo.lock, .cargo/config.toml과 crates·vendor 아래 Rust 소스, TOML, .cargo-checksum.json의 경로와 내용을 포함한다.
요약 작업은 새 체크아웃에서 Git 추적 파일 목록으로 이 값을 다시 계산한다. 양쪽 소스 해시가 모두 일치해야 하고, 두 호스트가 같은 값을 보고하더라도 [버전과 ABI 기준](../../tools/tests/release-evidence.mjs)을 벗어나면 실패한다.
이 검사는 빌드 입력의 일관성을 확인한다. 바이너리 서명이나 전체 저장소의 무결성을 보증하지 않는다.
각 호스트는 같은 실행 파일과 메타데이터를 다른 디렉터리에 복사하고 수정 시각을 바꿔 다시 포장한다.
Windows는 두 ZIP의 SHA-256을 비교하고, Linux는 입력 파일 권한도 변경한 뒤 포장 시 권한을 정규화해 두 tar.gz를 바이트 단위로 비교한다.
이 검사는 동일한 입력의 패키징 재현성을 다룬다. 소스에서 다시 빌드한 실행 파일의 동일성은 별도 검증이 필요하다.
이 기록은 해당 CI 실행의 임시 아카이브에만 적용된다. 배포 파일을 다시 만들면 체크섬을
다시 확인해야 한다. CI에서 정식 릴리스를 게시하지 않는다.

## 정식 릴리스 전 확인

저장소 루트에서 `node tools/docs/validate-pack.mjs --release-check`를 실행한다. 이 명령은 `VALIDATION.md`를 변경하지 않고 JSON으로 초안별 수용 항목과 추가 확인이 필요한 행을 출력한다. 종료 코드 2는 문서 검증 오류, 1은 남은 초안이나 확인 사항, 0은 문서상 미해결 항목이 없다는 뜻이다. 수용 근거의 마지막 열에서 빈칸과 `—`는 추가 확인이 없다는 의미다.

일반 CI는 문서 검증 오류가 있으면 실패하고 실행 요약에 초안과 추가 확인 번호를 표시한다. 문서 검사는 승인 기록과 매니페스트의 일치 여부를 점검한다. 실제 승인 여부와 해당 커밋의 실행 결과는 별도로 확인한다.

[0.1 승인 범위](RELEASE_REVIEW.md)에 결정별 수용 항목과 후속 버전으로 보류한 경계를 기록했다.

- 릴리스 커밋에서 60개 수용 묶음의 현재 검증 근거를 재확인하고, 실패와 남은 검증을 기록한다. [수용 테스트 근거](CONFORMANCE_EVIDENCE.md)
- 릴리스 범위에 포함할 문법과 API의 결정 상태를 확인한다. 함수 값 전달과 컬렉션 순회는 승인된 범위로 제한한다. `noPanic` 선언은 후속 버전으로 보류했다. [로드맵](ROADMAP.md) · [결정 기록](DECISIONS.md) · [표준 라이브러리 API 계획](STDLIB_API.md)
- 배포할 커밋에서 Windows ZIP과 Linux tar.gz를 생성한다. 체크섬, 압축 해제 후 실행, 오프라인 설치·제거, 이전 릴리스 후보와의 호환성 결과를 확인한다. [릴리스 설치 검증](../../TESTING.md#릴리스-설치-검증) · [컴파일러 호환성 비교](../../TESTING.md#컴파일러-호환성-비교)
