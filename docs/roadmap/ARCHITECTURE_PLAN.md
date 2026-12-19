# 컴파일 경계와 변경 순서

[17개 crate](../../crates)는 Rust workspace다. nova-source와 nova-diagnostics가 파일·위치·오류를 공유하고 nova-syntax와 nova-core-ids가 구문과 공용 식별자를 제공한다. nova-lexer → nova-parser → nova-ast → nova-hir → nova-resolve → nova-types/nova-typecheck → nova-mir → nova-codegen/nova-codegen-llvm 순으로 책임을 나눈다. nova-driver는 모듈·캐시를, nova-cli는 명령과 편집기 연동을, nova-runtime은 실행 지원을 맡는다.

COMP-001의 원문 span은 편집기까지 보존한다. TYPE-001은 이름과 DefId를 한 번 연결하고 타입 검사 후 호출 대상을 고정한다. COMP-002에서는 CFG의 값, 이동, Drop, 효과를 검증한다. COMP-003 이후에서 이름을 다시 선택하지 않는다. 런타임 ABI 변경은 객체·캐시 키와 헤더를 동시에 검토한다.

0.2에는 구판 소스 fixture, 0.3에는 합류 검증, 0.4~6에는 저장소와 전송 경계, 0.7에는 ABI·증분 키, 0.8에는 도구별 동일 분석 결과를 대조한다.
