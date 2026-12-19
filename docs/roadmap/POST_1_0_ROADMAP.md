# 출시 이후의 경계

- 언어·컴파일러 연구는 SELF-001, ASYNC-004, 연관 타입과 고급 메타프로그래밍이다. 빌드 재현성과 수명 보존이 선행한다. 고급 PGO와 자체 backend는 LLVM 대비 유지 비용과 실제 병목이 확인될 때만 착수한다.
- OS-002는 추가 CPU, WebAssembly, embedded 및 OS 개발용 최소 런타임을 각각 분리한다. JVM과 .NET backend는 네이티브 binding으로 해결되지 않는 수요와 GC 경계 실험을 요구한다.
- GPU Programming·Compute Shader는 별도 컴파일 대상과 SDK로 평가한다. 게임 개발·GUI·웹 프레임워크, AI/ML과 분산 컴퓨팅은 라이브러리나 외부 프레임워크다. 언어 내장 도메인 타입을 요구하지 않는다.
- PKG-004 공식 레지스트리, 전용 IDE와 Hot Reload는 별도 서비스·도구다. 회수·오프라인 복구, LSP 한계, 실행 중 상태 이전 계약을 각각 선행 조건으로 둔다.
