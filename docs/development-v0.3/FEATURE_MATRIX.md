# 구현 상태

경로는 crates/ 아래다. 미검증은 지원을 뜻하지 않는다.

|ID|상태|소스|시험|근거|
|---|---|---|---|---|
|MEM-002|Partially Implemented|nova-mir/src/validate.rs|nova-cli/tests/cli.rs|마지막 사용과 반환 검사 및 [분석 비용](PERFORMANCE.md) 확인. [캡처·부분 이동 경계](MEMORY_SAFETY.md) 검증, 부분 생성 정리 심사 중|
|TYPE-005|Partially Implemented|nova-typecheck/src/generics.rs|nova-cli/tests/cli.rs|구체 타입 추론 시험 통과, [제약 순환 경로](TYPE_SYSTEM.md) 확인, 문맥 추론 검토 중|
|ERR-002|Partially Implemented|nova-mir/src/lower.rs|nova-cli/tests/cli.rs|반복문 역순 해제 시험 통과|
|LANG-006|Missing|nova-parser/src|nova-mir/tests/mir.rs|정리 등록 구문과 경로 시험 필요|
|PERF-020|Partially Implemented|nova-mir/src/validate.rs|nova-cli/benches/conformance.rs|두 플랫폼 후보 측정 필요|
