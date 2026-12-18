# Nova 0.1.0 릴리스 노트

언어 버전은 0.1, 런타임 ABI는 2다. [릴리스 검증 기록](RELEASE_STATUS.md)에 커밋 bf8d08b의 설치 파일과 SHA-256, 성능 재검토 결과가 있다. 지원 기능은 [0.1 승인 범위](RELEASE_REVIEW.md)를 따른다.

## 주요 변경과 사용 예

- [단계별 출력](../../TESTING.md#컴파일-단계별-출력)에서 `nova check examples/syntax.nova --emit=ast`로 구문 트리를 확인한다. `--emit=typed-hir`로 특수화된 타입 정보를, `nova build examples/syntax.nova --emit=llvm`으로 호스트용 LLVM IR을 출력한다.
- [함수 오버로드](../../examples/overloads.nova)에서 일반 함수와 인스턴스 메서드는 인수별 변환 비용을 비교한다. 이름 인수, 기본값, 전달 방식과 다른 인수의 타입으로 콜백 후보를 좁힌다. 후보가 여전히 모호하면 함수 포인터의 타입을 명시한다.
- [컬렉션 순회](../../examples/iterable.nova)는 배열과 뷰에서 구간 내 인덱스와 원소를, Map에서 키와 값을 빌려 준다. Map 순서는 보장하지 않는다. 내장 컬렉션에 적용할 Iterable의 콜백 매개변수 이름은 `visit`이다.
- `nova mir main.nova --format panic-risks`는 패닉 가능성이 있는 연산이나 호출 위치를 함수별로 한 곳씩 표시한다. 위험이 보고되지 않아도 패닉이 없다고 보장하지 않는다. `pure`는 외부 효과를 검사한다. `noPanic` 선언은 후속 버전으로 보류했다.
- 편집기에서 선택한 오버로드의 정의와 참조를 찾을 수 있다. 일반 함수 이름 변경은 가져오기 경로를 공유하는 오버로드 전체에 적용된다. 인스턴스 메서드는 선택한 선언에 연결된 호출만 바꾼다.
- `nova fmt`는 여러 파일의 변경본을 미리 준비한다. 저장 실패 시 앞서 교체한 파일의 복구를 시도한다. 외부 변경으로 복구에 실패하면 표준 오류의 백업 경로를 확인한다.

## 설치와 확인

Windows x64 MSVC와 Linux x64 GNU가 검증 대상이다. 소스 빌드에는 Rust 1.80 이상과 Cargo가 필요하다. 네이티브 실행에는 Rust 도구 체인과 플랫폼 링커, Clang 21.1.8이 필요하다. Clang이 기본 경로에 없으면 `NOVA_CLANG`에 실행 파일 경로를 지정한다.

저장소 루트에서 다음 명령으로 잠긴 의존성을 사용해 오프라인 빌드와 실행을 확인한다.

```sh
cargo build --locked --offline -p nova-cli --release
cargo run --locked --offline -p nova-cli --release -- version --format json
cargo run --locked --offline -p nova-cli --release -- check examples/hello.nova
cargo run --locked --offline -p nova-cli --release -- run examples/hello.nova --profile release
```

마지막 명령의 예상 출력은 `Hello, Nova`다. CI의 `candidate-evidence` 요약에서 해당 커밋의 아카이브 이름과 SHA-256을 확인할 수 있다. 이 값은 그 실행에서 검사한 ZIP과 tar.gz에만 적용된다. 직접 빌드한 파일은 다른 해시를 가질 수 있다. CI는 정식 배포 파일을 게시하지 않는다.

## 이전 후보에서 전환

1. `nova version --format json`으로 `runtime_abi`와 `compiler_build`를 확인한다. `source_digest`는 호스트별 빌드 옵션을 제외한 공통 소스 입력을 식별한다.
2. 런타임과 네이티브 오브젝트를 함께 갱신한다. ABI 2 오브젝트를 ABI 1 런타임에 연결하면 필요한 심벌이 없다. 역방향 조합은 [교차 연결 테스트](../../crates/nova-cli/tests/runtime_abi.rs)의 예제에서 검증한다.
3. 기존 `nova.lock`을 유지하고 `nova check --manifest-path examples/packages/app/nova.toml --locked --offline`으로 패키지를 확인한다. 경로는 실제 매니페스트로 바꾼다. 빌드 식별자가 바뀌면 오브젝트를 다시 생성한다. `NOVA_OBJECT_CACHE`는 본인만 관리하는 절대 경로를 사용한다.
4. 소스 묶음이나 포맷 입력이 현재 한도인 64 MiB를 넘으면 `N8901`을 보고한다. 포맷은 파일을 나누어 실행할 수 있다. 컴파일 시에는 가져온 모듈도 합산한다.

이전 후보와 비교한 예제, 오류 진단, 잠금 파일과 캐시의 검사 범위는 [호환성 검사](../../TESTING.md#컴파일러-호환성-비교)에 정리했다. [수용 테스트 근거](CONFORMANCE_EVIDENCE.md)에서 항목별 추가 확인 사항을 확인할 수 있다.
