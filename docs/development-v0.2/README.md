# Nova 0.2 개발 기록

[요구사항 원문](REQUIREMENTS.md) · [단계별 진행](ROADMAP.md) · [연산자](OPERATORS.md) · [검증](CONFORMANCE_EVIDENCE.md)

기준 태그 v0.1.0은 bf8d08b다. 시작 HEAD 8d218af는 문서 5개와 성능 자료 9개만 다르다. 이전 승인 및 검사 기록은 [0.1](../development-v0.1/RELEASE_STATUS.md)에 보존한다. 저장소 내 AGENTS.md는 발견되지 않았다.

## 구조와 재사용 범위

Cargo 워크스페이스 17개 크레이트에서 source와 core-ids가 위치와 식별자를, diagnostics가 오류를 관리한다. driver의 SourceCache가 lexer와 END 정규화, parser를 연결한다. syntax의 Symbol은 AST와 HIR을 거쳐 resolve와 types/typecheck에서 검사된다. MIR 검증 및 효과 분석 후 codegen과 codegen-llvm이 호스트 코드를 만든다. runtime과 cli/runtime의 네이티브 구현을 함께 확인해야 한다. nova-cli에 명령, 포매터, LSP와 패키지 처리가 있다. .cargo와 vendor로 잠긴 의존성을 오프라인에서 검사한다.

| 분류 | 근거와 후속 조치 |
|---|---|
| 구현 및 기존 검증 | [T001–T060](../development-v0.1/CONFORMANCE_EVIDENCE.md)의 고정 폭 정수, 숫자 구분자, 모듈, 구조체 패턴, 소유권, C ABI와 잠금 파일을 재사용한다. |
| 일부 구현 | 문자열 보간, 클래스, 명시적 인터페이스 제약, Iterable, 오버로드, 편집기 기능을 새 조합으로 검증한다. |
| 설계 단계 | 다중 클래스 상속은 배치와 소멸 순서를 검토한다. |
| 추가 구현 필요 | 안전 접근, 자동 프로퍼티, 가상 호출, 자동 메서드와 고정 길이 인라인 배열 등은 별도 수용 근거가 필요하다. |
| 충돌 | D23의 List 별칭과 print의 LF, 제네릭 닫기와 시프트, 기존 ?와 새 분기 기호를 구분한다. |
| 변경 필요 | 버전 선택, 패키지 메타데이터, 진단과 캐시 키를 함께 검사한다. |
| 후속 검토 | D27의 레지스트리와 자체 호스팅은 이번 패키지 명령의 전제가 아니다. |

0.2의 컴파일러 버전 확정 및 배포는 아직 진행하지 않았다.

[설계 결정](DECISIONS.md) · [상속 검토](OOP.md) · [문자열](LANGUAGE_SPEC.md) · [호환성](MIGRATION_GUIDE.md) · [성능](PERFORMANCE.md)
