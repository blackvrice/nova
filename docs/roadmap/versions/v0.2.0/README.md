# Nova v0.2.0

[세부 사양](SPECIFICATION.md) · [원장](../../FEATURE_MATRIX.md) · [기능별 예시](../../FEATURE_CONTRACTS.md) · [결과 보고](COMPLETION_REPORT.md)

## 1. 버전 개요

생산성 수렴 · [v0.2.0 정식 릴리스](https://github.com/blackvrice/nova/releases/tag/v0.2.0)

## 2. 개발 목표

기존 프로그램 출력과 평가 순서를 지키며 판본 전환

## 3. 이전 버전 개발 결과

[직전 판본](../v0.1.0/README.md)의 목표는 “초기 파이프라인을 실행 가능한 호스트 도구로 연결”이다. 태그 bf8d08b 확인.

## 4. 선행 조건

COMP-003, ERR-001, RT-001, TOOL-001, PKG-001

## 5. 핵심 개발 기능

LANG-001, LANG-002, LANG-003, LANG-004, STD-002, TOOL-002, PKG-002, LANG-005, TEST-001

## 6. 제외 범위

P1 이하 미검증 항목과 다음 판본의 신규 계약

## 7. 상세 언어 사양

- LANG-001 정수 폭과 우선순위 → 위치 포함 panic
- LANG-002 기존 저장 위치를 한 번 계산 → 불변 쓰기 거부
- LANG-003 Copy 필드와 지연 분기 → 대체식 중복 실행 없음
- LANG-004 중괄호와 원문 보존 → 호출 순서와 원문 바이트 일치
- STD-002 스트림과 줄바꿈 → 빈 print 거부
- TOOL-002 UTF-16 심벌 검색과 추천 → 최신 버전만 제시
- PKG-002 new/init, add/remove/tree/update, watch, fix, explain → 실패 시 manifest 보존
- LANG-005 십진 최소 폭 → 부호 포함 폭과 범위 진단
- TEST-001 0.2 이관과 범위 서명 → 기존 출력과 같고 재적용 차이 없음

[보간 구현 명세](SPECIFICATION.md)

## 8. 문법 및 코드 예제

Proposed 적용 예 또는 검증 명령 `println($"값 {n:04}")`

## 9. 컴파일러 변경 사항

보간 종료 직전 폭을 해석하고 HIR과 MIR에 전달

## 10. 런타임 변경 사항

빈 폭은 기존 변환 경로 유지

## 11. 표준 라이브러리 변경 사항

정수 서식과 출력

## 12. 개발 도구 변경 사항

fix 재실행과 포맷 왕복

## 13. 기존 코드 호환성

[호환 정책](../../VERSIONING_POLICY.md)에 따라 기존 중괄호·삼항 콜론 충돌 회귀를 비교한다.

## 14. 마이그레이션 전략

기존 print는 println으로 바꾸고 연속 부호를 괄호로 분리

## 15. 성능 및 메모리 고려사항

보간마다 할당 횟수와 출력 길이 측정. 수치는 [측정 정책](../../PERFORMANCE_PLAN.md)에 기록한다.

## 16. 테스트 계획

[입력과 판정](TEST_PLAN.md)

## 17. 단계별 구현 계획

[구현 순서](IMPLEMENTATION_PLAN.md)와 [작업 카드](TASKS.md)

## 18. 위험 요소 및 대응 방안

기존 중괄호·삼항 콜론 충돌 → 중첩 깊이와 괄호 경계를 먼저 검사

## 19. 완료 체크리스트

- [x] LANG-001 위치 포함 panic
- [x] LANG-002 불변 쓰기 거부
- [x] LANG-003 대체식 중복 실행 없음
- [x] LANG-004 호출 순서와 원문 바이트 일치
- [x] STD-002 빈 print 거부
- [x] TOOL-002 최신 버전만 제시
- [x] PKG-002 실패 시 manifest 보존
- [x] LANG-005 부호 포함 폭과 범위 진단
- [x] TEST-001 기존 출력과 같고 재적용 차이 없음

## 20. 릴리스 승인 기준

[체크리스트](RELEASE_CHECKLIST.md)에서 판정한다.

## 21. 다음 버전으로 이관할 기능

[승인된 통합 시험 이관표](TEST_PLAN.md)를 함께 적용한다.

MEM-002 수명·탈출 분석, TYPE-005 제약·추론 안정화, ERR-002 오류와 정리, LANG-006 defer·using
