# 0.1.0 완료 보고

**승인 범위 내 출시 완료.** bf8d08b의 v0.1.0 [공개 릴리스](https://github.com/blackvrice/nova/releases/tag/v0.1.0). 목표는 Rust 기반 네이티브 기반선과 정적 검사였다. [최초 계획](../../../00_IMPLEMENTATION_ROADMAP.md)의 구문·이름·실행 외에도 오버로드, Iterable, 효과 위험 보고, LSP rename과 파일 복구가 [릴리스 노트](../../../development-v0.1/RELEASE_NOTES.md)에 포함됐다.

COMP-001~003, TYPE-001~004, MEM-001, ERR-001, OOP-001/002의 제한된 계약이 기준이다. D06~D30은 [검토표](../../../development-v0.1/RELEASE_REVIEW.md)의 범위만 승인됐다. D14 pure와 MIR 위험 분석은 패닉 부재 증명이 아니다. noPanic 선언, 확장 제약과 새 타깃은 포함하지 않는다. 성능 재검토 규칙은 [측정 계획](../../PERFORMANCE_PLAN.md)을 따른다.

[과거 검증](../../../development-v0.1/CONFORMANCE_EVIDENCE.md)은 태그 시점의 자료다. 현재 920건을 소급하지 않는다. 승인 범위에서 알려진 미해결 출시 차단은 확인하지 못했다. 과거 단계별 README 불일치와 구판 print/부호 해석은 TEST-001로 이관한다. 재배포라면 별도 재빌드와 ABI 점검이 필요하다.
