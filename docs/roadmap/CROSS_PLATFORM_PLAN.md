# 지원 표와 승격

OS-001은 [platform 판정](../../crates/nova-cli/src/version.rs)의 Windows x86-64 MSVC와 Linux x86-64 GNU를 1.0 후보로 유지한다. 호스트별 clean build, 실행, C 호출, 경로·개행·유니코드·링커 오류, 설치·제거를 필수로 한다. COFF와 ELF 혼용은 차단한다. Windows의 DLL과 Linux의 SO는 각각 별도 검증한다.

OS-002는 macOS ARM64와 x86-64에서 Mach-O, dylib 로딩 및 서명 경계를 먼저 조사한다. 다음은 Linux ARM64, Android NDK와 iOS 기기, RISC-V 실기기다. cross compilation은 target triple, sysroot, 링커와 런타임을 함께 지정한다. 객체 생성만으로 실행 지원을 표기하지 않는다. WebAssembly는 브라우저와 독립 실행 환경의 파일·스레드·호출 제약을 따로 평가한다.
