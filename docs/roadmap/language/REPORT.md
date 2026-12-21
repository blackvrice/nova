# 언어 확장 검토 보고

분석 기준은 d29ca1d893e0e6e51f9d38b820459c370ef2d890이다. [현행 대조](CURRENT_SYNTAX_AUDIT.md)와 [주제 색인](TOPIC_INDEX.md)에 구현 및 설계 근거를 분리했다. 검토 계약 29개는 PARTIAL 13, DRAFT 11, DEFERRED 3, BLOCKED 2다. 같은 기능의 구문과 위험·검사를 다른 기능으로 세지 않았다.

- 현재 구현은 0.2 판본의 연산·보간·패턴·호출과 0.3 개발 트리의 제한적 using·defer, List, Result 조회를 포함한다. 전체 소유권 안전성이나 표준 API 완성을 의미하지 않는다.
- 기존 소유권·제약·접근자·파생·전송 계획을 확장했다. 새 제안은 좌표와 stride, 명목 ID, 공유 위치 평가, 상수 실행 한도와 효과 증거 체계다. 외부 조사에서 생성 결과 폐기 경고, 흐름 기반 이름 범위, 축 질의와 임시 소멸 범위를 추가했다.
- 상속, 명시 제네릭 호출, Array 의미, 속성 범위와 using의 상태는 [변경 제안](LANGUAGE_DECISIONS.md)으로 남겼다. 다중 클래스 상속·독립 테스트 문법·암시적 unwind는 제외하고 pipeline·comprehension·광범위한 메타프로그래밍은 연기한다.
- [버전 계획](LANGUAGE_VERSION_PLAN.md)의 순서는 안전성과 오류 처리 → 용기와 타입 → 객체 → 전송 → ABI → 도구 → 후보 검증 → 동결이다. 파서의 문맥 분리, HIR의 이름과 타입, MIR의 정리와 효과, LLVM의 정렬 증거가 주요 변경점이다. 뷰 무효화, 정수 초과, FFI 수명, 빌드 입력 신뢰가 우선 위험이다.
- 다음 구현은 V3-ERR-002-C다. 기존 예제 09에서 성공·실패 값을 고정하고 unwrapOr의 즉시 평가와 unwrapOrElse의 지연 평가, 선택되지 않은 소유자의 정리 횟수를 먼저 시험한다.

## 변경 목록

신규 파일은 이 디렉터리의 REPORT.md와 아래 문서다.

- [ADVANCED_OOP.md](ADVANCED_OOP.md)
- [ADVANCED_TYPE_SYSTEM.md](ADVANCED_TYPE_SYSTEM.md)
- [ARRAYS_AND_COLLECTIONS.md](ARRAYS_AND_COLLECTIONS.md)
- [COMPILER_IMPACT.md](COMPILER_IMPACT.md)
- [CONTROL_FLOW.md](CONTROL_FLOW.md)
- [CURRENT_SYNTAX_AUDIT.md](CURRENT_SYNTAX_AUDIT.md)
- [EBNF_EXTENSION.md](EBNF_EXTENSION.md)
- [ERROR_AND_RESOURCE_MANAGEMENT.md](ERROR_AND_RESOURCE_MANAGEMENT.md)
- [FUNCTION_EFFECT_SYSTEM.md](FUNCTION_EFFECT_SYSTEM.md)
- [GRAMMAR_CONFLICT_ANALYSIS.md](GRAMMAR_CONFLICT_ANALYSIS.md)
- [INVENTORY.md](INVENTORY.md)
- [LANGUAGE_ACCEPTANCE_TESTS.md](LANGUAGE_ACCEPTANCE_TESTS.md)
- [LANGUAGE_DECISIONS.md](LANGUAGE_DECISIONS.md)
- [LANGUAGE_DESIGN_PRINCIPLES.md](LANGUAGE_DESIGN_PRINCIPLES.md)
- [LANGUAGE_FEATURE_MATRIX.md](LANGUAGE_FEATURE_MATRIX.md)
- [LANGUAGE_SECURITY.md](LANGUAGE_SECURITY.md)
- [LANGUAGE_VERSION_PLAN.md](LANGUAGE_VERSION_PLAN.md)
- [MEMORY_LAYOUT.md](MEMORY_LAYOUT.md)
- [MULTIDIMENSIONAL_ARRAYS.md](MULTIDIMENSIONAL_ARRAYS.md)
- [OPERATORS.md](OPERATORS.md)
- [README.md](README.md)
- [STRUCTURED_CONCURRENCY.md](STRUCTURED_CONCURRENCY.md)
- [TOPIC_INDEX.md](TOPIC_INDEX.md)

수정한 파일은 최상위 README.md와 docs/roadmap 아래 MASTER_ROADMAP.md, FEATURE_MATRIX.md, FEATURE_DEPENDENCIES.md, FEATURE_CONTRACTS.md, TYPE_SYSTEM_PLAN.md, MEMORY_MANAGEMENT_PLAN.md, CONCURRENCY_PLAN.md, COMPILER_PLAN.md, STANDARD_LIBRARY_PLAN.md, PERFORMANCE_PLAN.md, RELEASE_CRITERIA.md, DECISIONS.md, RISK_REGISTER.md, TECHNICAL_DEBT.md, PRIORITIES.md, PROGRESS.md, README.md이다. versions 아래 v0.3.0부터 v0.9.0 및 v1.0.0의 TASKS.md와 RELEASE_CHECKLIST.md도 갱신했다. v0.1.0 및 v0.2.0 역사 파일은 변경하지 않았다.

## 검증 범위

- 자동 · 기존 validate-pack은 PASS이며 release-check.test는 2건 모두 통과했다. 검증기가 바꾼 과거 검증일은 복원했다. 추가 일회성 검사로 변경 문서 상대 경로, NX 앵커, 두 원장의 ID·직접 선행·순환·순서, EBNF 생산식 이름과 내부 참조 및 괄호, 계약별 인수 시험과 위협표를 대조했다. 최종 대조에서 수정·신규 문서 58개, 상대 링크 585건, 기존 54개와 신규 29개 ID, 증분 생산식 39개, 인수 시험 29개, 위험 33개를 확인했다. 요구 4~16절의 목록 항목 430개는 중복 출현까지 색인과 일치한다. 이는 기능 수가 아니다.
- 수동 · Canonical Decisions의 false 항목, D07·D14, R01~R06, 구판 END와 각도·점·물음표·XOR 해석, 예제 07~12와 기존 CLI·네이티브 시험의 연결을 검토했다. 문서 전체 검색과 핵심 경로 의미 대조를 구분했다.
- 미실행 · 제안 문법 파서 생성, 무모호성 증명, 새 구문 컴파일, Rust와 네이티브 회귀 시험, 성능·ABI·설치 실측. 이 결과는 출시 승인이 아니다.
