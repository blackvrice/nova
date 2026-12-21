# 컴파일러 개발 순서

COMP-001은 토큰 바이트와 END를 유지하며 긴 주석·중첩식의 스캔 시간과 AST arena 노드 수를 측정한다. 노드 ID 재배치는 source span과 snapshot 대조 후 결정한다. TYPE-001/005에서 scope별 symbol table과 제약 선택을 고정한다. COMP-002는 HIR에서 해석된 이름, MIR에서 CFG·이동·효과·data flow를 유지한다. LLVM SSA를 재사용하며 별도 전면 SSA는 분석 이득을 입증할 때만 고려한다.

COMP-003의 [LLVM IR](../../crates/nova-codegen-llvm/src/emit.rs), [객체 검증](../../crates/nova-codegen-llvm/src/object.rs), 호스트 링커와 Native AOT를 기본으로 둔다. JIT와 bytecode는 추가 실행 의미·배포 부담, 자체 backend는 타깃 검증 비용으로 연기한다. COMP-004에서는 공개 서명·내용·도구·판본·ABI·프로필 키로 의존 DAG를 무효화한다. 독립 모듈만 병렬 처리하고 진단은 원본 위치순으로 합친다. debug 정보는 인라인 호출 지점과 원래 연산 위치를 유지한다.

## OPT-001의 허용 조건

- 상수 folding과 propagation은 같은 폭과 checked 규칙을 사용한다. 미선택 분기의 실패를 앞당기지 않는다. DCE는 출력·panic·Drop이 모두 관측되지 않을 때만 허용한다.
- 인라이닝과 devirtualization은 실제 수신자와 효과가 유일해야 한다. tail call은 남은 정리가 없고 호출 규약이 맞을 때만 검토한다.
- 루프 변환과 bounds check 제거는 모든 경로에서 길이 불변과 인덱스 범위를 증명해야 한다. SIMD와 자동 벡터화는 별칭·첫 실패 위치·부동소수점 순서를 보존해야 한다.
- escape 분석과 할당 합치기는 주소 관측 및 해제 순서가 바뀌면 중단한다. LTO와 PGO는 별도 프로필에서만 시작하고 학습 입력과 검증 입력을 분리한다. 각 변환을 끄고 동일 소스의 출력·상태·위치·정리 로그를 비교한다.

[토큰과 구문 복구 경계](language/GRAMMAR_CONFLICT_ANALYSIS.md) 참조. 기존 승인 범위는 유지한다.
