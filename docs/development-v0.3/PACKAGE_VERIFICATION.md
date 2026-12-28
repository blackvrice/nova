# Nova 0.3.0 개발 패키지 검증

aee4c112d3d3feb3e602049c140a627d46966197의 컴파일러 입력을 검증했다. Linux 설치 시험은 6461c80에 변경된 Cargo.toml과 Cargo.lock을 덮어 실행했고 Windows는 커밋 전 작업 트리에서 빌드했다. 두 실행 파일의 source_digest가 커밋 이후 release-evidence.mjs로 계산한 381d9aca2c054a81de568737b00f61a76b85950c3089b480c946c63836defbfd와 일치했다.

|로컬 시험 파일|SHA-256|
|---|---|
|nova-linux-x64-gnu.tar.gz|b7301db518e463803ad61bb2d02f5fd851923bccef6db9961bc1e04351ff1c85|
|nova-windows-x64-msvc.zip|ccb7ce768a441e386885406036f290d39c84e11a9bfbaaa639b211f227ed2f16|

두 호스트의 compiler_version은 0.3.0, language_version은 0.2, 기본 판본은 0.1이다. 지원 판본은 0.1과 0.2, LLVM은 21.1.8, 런타임 ABI는 2다.

- [Windows](../../tools/tests/windows-release.ps1)와 [Linux](../../tools/tests/linux/native.sh)에서 오프라인 설치와 제거, 동일 파일 재포장, 체크섬, 압축 해제 후 버전 및 hello 실행을 확인했다. Linux는 네트워크를 끈 nova-verify:llvm-21.1.8 컨테이너에서 실행했다.
- [검증 도구](../../tools/tests/release-evidence.mjs)의 collect, verifyDownload, summary로 로컬 아카이브를 재검사했다. GitHub 배포 파일 다운로드나 별도 ABI 교차 연결은 이번 시험에 포함하지 않았다.
- cargo test --workspace --locked --offline --no-fail-fast 결과는 Windows 1,038건, Linux 1,045건 통과다. Linux native.sh의 별도 native_profiles 86건도 통과했다. Windows에서는 이번 패키지 검증 중 전체 ignored 프로필을 재실행하지 않았다.
- Windows에서 cargo fmt --all -- --check, workspace check, Clippy 경고 금지, 릴리스 도구 Node 시험 9건이 통과했다.

위 해시는 로컬 시험 산출물에만 적용된다. 배포용 빌드에서는 같은 절차로 새 해시를 검증한다.

## 최종 로컬 검증 · a9e6a71

두 환경의 설치·제거와 압축 해제 실행을 확인한 후 [증거 검증기](../../tools/tests/release-evidence.mjs)의 collect와 verifyDownload로 다시 대조했다. 두 빌드의 source_digest는 cb28bb5e8932c440bb3a6cb7ed8bcfc3ffe77f506c52ee12f1b9d51d90426c2d다. 컴파일러 0.3.0, LLVM 21.1.8, ABI 2를 확인했다.

|로컬 시험 파일|SHA-256|
|---|---|
|nova-linux-x64-gnu.tar.gz|76088e4f9cf2d69f536442c913bd8ed52cfc54174d9f1caa3d3d746ec7dcf519|
|nova-windows-x64-msvc.zip|756d0e18ae9996d30d4d0b386c6e558961e2314d41d69ddcd19dd3260302d9ae|

이 체크섬은 로컬에서 시험한 두 파일만 식별한다. 배포용 아카이브를 생성하면 해당 파일의 체크섬을 새로 확인해야 한다.
