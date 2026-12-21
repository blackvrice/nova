# Nova 언어 확장 설계

기준 d29ca1d · 2026-12-21 · 한국어 설계 검토안. 실행 가능한 예제는 저장소 파일을 연결한다. 문서의 제안 표기와 거부 예는 현재 컴파일러의 지원 약속이 아니다.

1. [현행 조사](CURRENT_SYNTAX_AUDIT.md)와 [변경 제안](LANGUAGE_DECISIONS.md)을 먼저 확인한다.
2. [주제별 판정](TOPIC_INDEX.md)과 [계약 원장](LANGUAGE_FEATURE_MATRIX.md)의 ID에서 해당 항목으로 이동한다. 주제별로 묶어 같은 사실을 한 번만 관리한다. [버전 계획](LANGUAGE_VERSION_PLAN.md)과 [외부 근거](LANGUAGE_DESIGN_PRINCIPLES.md)를 함께 본다.
3. [연산자](OPERATORS.md), [증분 EBNF](EBNF_EXTENSION.md), [충돌 분석](GRAMMAR_CONFLICT_ANALYSIS.md), [좌표와 인덱서](MULTIDIMENSIONAL_ARRAYS.md), [효과](FUNCTION_EFFECT_SYSTEM.md), [작업 범위](STRUCTURED_CONCURRENCY.md)를 적용한다.
4. [컴파일러 공통 계약](COMPILER_IMPACT.md), [보안 검증표](LANGUAGE_SECURITY.md), [인수 시험·이행](LANGUAGE_ACCEPTANCE_TESTS.md)을 통과해야 한다. [조사 결과와 검증](REPORT.md)을 별도로 기록한다.

우선 구현 후보는 V3-ERR-002-C의 Option과 Result 추출·기본값 평가다. 이 설계는 진행 중인 0.3 작업 순서를 바꾸지 않는다.
