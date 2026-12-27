# 판본 대조

[0.2 배포 기록](../roadmap/versions/v0.2.0/COMPLETION_REPORT.md)과 tools/tests/compatibility.sh를 기준으로 출력, 오류 위치, 잠금 파일, 캐시를 비교한다. 기존 출력 함수 동작을 판본별로 고정한다. 아래 결과는 b186f7a 개발 빌드와 두 정식 태그를 대조한 기록이다.

## 0.1.0 및 0.2.0 정식 태그 대조

Windows x64 MSVC와 네트워크를 끈 Linux x64 GNU 컨테이너에서 각 리비전을 별도 디렉터리에 풀어 cargo build --locked --offline -p nova-cli로 빌드했다. 두 환경 모두 LLVM 21.1.8을 사용했다. Windows는 Git Bash로 [호환성 검사](../../tools/tests/compatibility.sh)를 실행했다.

| 비교 대상 | Windows | Linux | 한 컴파일러 및 프로필의 입력 |
| --- | --- | --- | --- |
| v0.1.0 · bf8d08b | PASS | PASS | 공통 11개 |
| v0.2.0 · 4ba18c0 | PASS | PASS | 공통 11개와 0.2 전용 18개, 별도 패키지 1개 |

모든 조합에서 구판과 개발판의 debug 및 release를 실행했다. 공통 입력은 stage-d 8개와 utf8, primitives, sums다. 0.2에서는 examples/v02의 단일 파일 17개, 호스트별 C 연동 예제와 checkout 패키지의 출력을 추가로 검사했다. 두 플랫폼 전체에서 기대 출력 파일 대조 320회와 0.2 패키지 대조 8회가 통과했다. 이 횟수에는 같은 예제를 여러 조합에서 실행한 결과가 포함된다.

각 대조에서 잘못된 반환 타입의 N2101 진단 JSON과 종료 코드, 잠금 파일 유지, 오프라인 패키지 result42 출력, 두 컴파일러의 개별 캐시 miss와 hit, clean 이후 잠금 파일 보존 및 빌드 지문 변경을 확인했다. Windows에서 단일 파일의 --migrate --dry-run 전후 해시가 같았고 이관한 파일은 0.2 정식 및 개발 빌드 모두에서 one과 two를 한 줄씩 출력했다.

### 런타임 경계

두 정식 태그는 모두 ABI 2다. Linux에서 v0.1.0을 ABI 1 기준으로 사용한 첫 실행은 버전 전제 검사에서 실패했다. [CI](../../.github/workflows/ci.yml)가 지정한 7cfc520으로 다시 빌드해 [runtime_abi](../../crates/nova-cli/tests/runtime_abi.rs)의 심볼과 교차 연결 검사 2건을 Windows와 Linux에서 각각 통과했다. 기존 버전과의 소스 호환성이 새 런타임 함수를 구판 런타임에서 쓸 수 있음을 뜻하지 않는다.

### 재현

각 태그를 별도 경로에서 빌드한 후 저장소 루트에서 실행한다. NOVA_CLANG은 LLVM 21.1.8의 clang 경로다. ABI 검사는 정식 태그와 별개로 7cfc520 빌드를 지정한다.

```sh
sh tools/tests/compatibility.sh "$NOVA_01" "$NOVA_CURRENT"
sh tools/tests/compatibility.sh "$NOVA_02" "$NOVA_CURRENT"
NOVA_ABI_BASELINE_COMPILER="$ABI1/target/debug/nova" \
NOVA_ABI_BASELINE_RUNTIME="$ABI1/crates/nova-cli/runtime/stage_a.rs" \
cargo test --locked --offline -p nova-cli --test runtime_abi -- --include-ignored
```

## e7c6cb2 이후 중첩 추론 변경 검증

Windows x64에서 이전 0.1.0과 0.2.0의 release 실행 파일, 이번 개발 빌드로 각 입력의 기대 출력을 debug와 release에서 대조했다. 6개 입력 × 해당 구판과 개발판 × 2개 프로필의 24회가 통과했다. Linux x64 GNU에서는 개발 빌드로 같은 입력을 실행했다.

- 0.1 · tools/tests/fixtures/stage-d/generics.nova, examples/utf8.nova, examples/sums.nova
- 0.2 · examples/v02/generic_library.nova, examples/v02/collections.nova, examples/v02/generic_visits.nova

새로운 타입 근거가 없는 [[], []]는 계속 거부한다. 두 판본의 기본 문법과 기존 출력 함수에 변경이 없다. 이 표본만으로 전체 구판 호환성이나 설치를 승인하지 않는다.

## Phase 5.5 · UTF-8 문자열 편집

기존 3필드 string 레이아웃과 C FFI 허용 타입을 유지한다. 새 내부 심볼을 사용하는 코드는 컴파일러와 런타임을 함께 갱신한다. 기존 concat 및 보간과 StringBuilder를 유지한다.

## STD-003-E · 정렬 런타임

sort와 binarySearch는 내부 심볼 nova_collection_order를 사용한다. 기존 Array와 Span의 필드와 공개 FFI 타입은 유지한다. 새 메서드를 사용하는 프로그램은 같은 빌드의 런타임과 연결한다.

## b186f7a 개발 패키지 설치 검증

Windows의 tools/tests/windows-release.ps1과 네트워크를 끈 Linux LLVM 21.1.8 환경의 tools/tests/linux/native.sh에서 오프라인 설치, 제거, 반복 패키징, SHA-256 대조, 압축 해제 후 버전과 hello 실행을 확인했다.

| 패키지 | SHA-256 |
|---|---|
| nova-windows-x64-msvc.zip | 323ac00f4dd4c8fc2f8718f3ba5ce77ca35df2eb39a7972c42f6d98c32511b3a |
| nova-linux-x64-gnu.tar.gz | 0251d6a2b9f7f3f4e45cb56274bde17be86d76c9b0c54f506ba9772d63dbbbdf |

공통 source_digest는 63a1eb3e5da1001f76cb49b87fe35876cc60a962aef7a7cc0bd0fe73a6d4fd9f다. 컴파일러 0.2.0, 언어 0.2, 기본 edition 0.1, 지원 edition 0.1과 0.2, ABI 2다. 배포 후보에서 다시 검사한다.

Linux 초기 실행 중 링크 실패와 Docker 연결 종료가 있었다. 원인은 확정하지 못했다. 새 환경에서 두 실패 사례를 개별 재검증하고 전체 native_profiles 80건, LSP 20건, broken_pipe 1건을 통과했다. 위 패키지는 Linux 검사에 초기화와 해제 순서 두 사례를 추가하기 전에 만들었다.

## 0.3.0 패키지 소스의 ABI 교차 연결

a257542의 컴파일러 입력은 [검증한 패키지](PACKAGE_VERIFICATION.md)와 같다. Windows x64 MSVC와 Linux x64 GNU에서 7cfc520의 ABI 1과 현재 ABI 2를 runtime_abi_cross_links_only_supported_directions로 검사했다. 두 플랫폼 모두 O0과 O2에서 이전 코드와 이전 런타임, 현재 코드와 현재 런타임, 이전 코드와 현재 런타임의 실행 출력이 일치했다. 현재 코드와 이전 런타임의 조합은 링크가 거부되고 실행 파일이 남지 않았다.

Linux에서 tools/tests/compatibility.sh의 공통 입력 11개도 두 컴파일러의 debug와 release에서 각각 통과했다. 이 비교는 CI의 ABI 기준 커밋을 사용하며 위 두 정식 태그와의 대조는 별도 기록이다.
