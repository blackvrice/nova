# 개발 도구 순서

TOOL-001의 fmt, lint, test, doc과 [도구 계약](../development-v0.2/TOOLING.md)을 유지한다. 0.2 TOOL-002는 completion, hover, definition, references, rename, 심벌과 quickfix의 UTF-16, 미저장 overlay, 취소와 문서 버전을 재검증한다. 포맷 두 번의 결과와 실패 복구를 비교한다.

0.5에서는 접근자·생성 멤버의 선언 위치를 보존한다. 0.7 COMP-004 뒤에는 호스트 디버거로 첫 줄·중단점·호출 스택을 대조한다. 0.8 TOOL-003은 먼저 메서드·Property 후보와 서명 도움말, 다음으로 자동 import와 미사용 import 정리, inlay hint, 인터페이스 구현·override 생성 순이다. 이름 모호성 또는 버전 변경 시 자동 편집을 취소한다. 여러 파일 리팩터링은 전체 변경을 미리 보여 준다.

VS Code 확장은 서버 실행과 진단 전송만 담당하고 다른 IDE도 같은 프로토콜로 시험한다. 별도 IDE는 연기한다. 문서 생성기는 예제를 컴파일하며 benchmark runner는 [측정 계획](PERFORMANCE_PLAN.md)의 원자료를 내보내는 방향으로 보강한다.
