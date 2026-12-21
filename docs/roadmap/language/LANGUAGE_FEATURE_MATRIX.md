# 언어 확장 계약 원장

NX는 기존 기능을 세는 단위가 아니라 검토 계약이다. 기준 ID는 [기존 원장](../FEATURE_MATRIX.md)의 관련 근거이며 선행과 구별한다. 상태는 계약 안의 현재 기반에 한정한다. PARTIAL은 제안 구문 전체가 동작한다는 뜻이 아니다. 일정은 설계·실험·안정화의 검토 시점이다. 후속은 선행 열의 역방향이며 말단은 0.9 후보 심사 또는 차기 연구로 연결한다.

|계약|대상|근거|상태|선행|설계 → 실험 → 안정|우선·난도|차단|
|---|---|---|---|---|---|---|---|
|[NX-01](CONTROL_FLOW.md#nx-01)|조건 바인딩|TYPE-002|DRAFT|MEM-002|0.3 → 0.3 → 후보 0.9|P1·상|선택|
|[NX-02](CONTROL_FLOW.md#nx-02)|값 분기와 루프|TYPE-002|DEFERRED|NX-01|0.5 → 0.6 → 미정|P2·상|선택|
|[NX-03](CONTROL_FLOW.md#nx-03)|선언과 분해|TYPE-001|PARTIAL|TYPE-005|0.3 → 0.3 → 0.9|P0·중|기존 보장|
|[NX-04](CONTROL_FLOW.md#nx-04)|기호와 파이프|LANG-001|DEFERRED|TYPE-005|0.5 → 0.6 → 미정|P2·상|선택|
|[NX-05](CONTROL_FLOW.md#nx-05)|텍스트와 리터럴|LANG-004|PARTIAL|MEM-002|0.3 → 0.4 → 후보 0.9|P1·중|선택|
|[NX-06](ARRAYS_AND_COLLECTIONS.md#nx-06)|고정 저장과 컬렉션|STD-003|PARTIAL|NX-16|0.3 → 0.4 → 후보 0.9|P1·상|선택|
|[NX-07](ARRAYS_AND_COLLECTIONS.md#nx-07)|직사각 배열|STD-003|DRAFT|NX-06|0.3 → 0.4 → 후보 0.9|P1·상|선택|
|[NX-08](ARRAYS_AND_COLLECTIONS.md#nx-08)|구간과 뷰|MEM-002|PARTIAL|NX-07|0.3 → 0.4 → 0.9|P0·상|기존 보장|
|[NX-09](ARRAYS_AND_COLLECTIONS.md#nx-09)|컬렉션 생성|STD-003|PARTIAL|NX-06|0.3 → 0.4 → 후보 0.9|P1·중|선택|
|[NX-10](ARRAYS_AND_COLLECTIONS.md#nx-10)|인덱서|OOP-003|DRAFT|NX-08|0.4 → 0.5 → 후보 0.9|P1·상|선택|
|[NX-11](ADVANCED_OOP.md#nx-11)|객체 계층|OOP-006|BLOCKED|NX-12|0.4 → 0.5 → 미정|P2·상|선택|
|[NX-12](ADVANCED_OOP.md#nx-12)|프로퍼티와 초기화|OOP-003|DRAFT|NX-06|0.4 → 0.5 → 후보 0.9|P1·상|선택|
|[NX-13](ADVANCED_OOP.md#nx-13)|불변 갱신|OOP-004|DRAFT|NX-12|0.4 → 0.5 → 후보 0.9|P1·상|선택|
|[NX-14](ADVANCED_OOP.md#nx-14)|파생과 비교|OOP-004|DRAFT|NX-12|0.4 → 0.5 → 후보 0.9|P1·상|선택|
|[NX-15](ADVANCED_OOP.md#nx-15)|인터페이스 위임|OOP-007|DRAFT|NX-12|0.4 → 0.5 → 후보 0.9|P1·상|선택|
|[NX-16](ADVANCED_TYPE_SYSTEM.md#nx-16)|상수 매개변수|TYPE-005|DRAFT|TYPE-005|0.3 → 0.4 → 후보 0.9|P1·상|선택|
|[NX-17](ADVANCED_TYPE_SYSTEM.md#nx-17)|명목 별칭과 단위|TYPE-005|DRAFT|TYPE-005|0.3 → 0.4 → 후보 0.9|P1·중|선택|
|[NX-18](ADVANCED_TYPE_SYSTEM.md#nx-18)|제약과 추론|TYPE-005|PARTIAL|TYPE-003|0.3 → 0.4 → 0.9|P0·상|기존 보장|
|[NX-19](ADVANCED_TYPE_SYSTEM.md#nx-19)|함수와 캡처|TYPE-004|PARTIAL|MEM-002|0.5 → 0.6 → 후보 0.9|P1·상|선택|
|[NX-20](ADVANCED_TYPE_SYSTEM.md#nx-20)|배치와 외부 경계|FFI-002|PARTIAL|FFI-001|0.6 → 0.7 → 0.9|P0·상|기존 보장|
|[NX-21](MEMORY_LAYOUT.md#nx-21)|할당자|MEM-002|DRAFT|NX-20|0.6 → 0.7 → 후보 0.9|P1·상|선택|
|[NX-22](MEMORY_LAYOUT.md#nx-22)|산술 정책|LANG-001|PARTIAL|TYPE-001|0.3 → 0.3 → 0.9|P0·상|기존 보장|
|[NX-23](MEMORY_LAYOUT.md#nx-23)|상수 실행|COMP-004|DRAFT|NX-16|0.6 → 0.7 → 후보 0.9|P1·상|선택|
|[NX-24](MEMORY_LAYOUT.md#nx-24)|효과 요약|COMP-002|PARTIAL|NX-22|0.6 → 0.7 → 후보 0.9|P1·상|선택|
|[NX-25](MEMORY_LAYOUT.md#nx-25)|계약|TYPE-005|DEFERRED|NX-24|1.0 이후 → 미정 → 미정|P2·상|선택|
|[NX-26](ERROR_AND_RESOURCE_MANAGEMENT.md#nx-26)|실패와 정리|ERR-002|PARTIAL|MEM-002|0.3 → 0.3 → 0.9|P0·상|기존 보장|
|[NX-27](ERROR_AND_RESOURCE_MANAGEMENT.md#nx-27)|작업 범위와 전송|ASYNC-003|BLOCKED|ASYNC-002|0.5 → 0.6 → 미정|P2·상|선택|
|[NX-28](ERROR_AND_RESOURCE_MANAGEMENT.md#nx-28)|시험 수집|TOOL-001|PARTIAL|TOOL-001|0.7 → 0.8 → 0.9|P0·중|기존 보장|
|[NX-29](ERROR_AND_RESOURCE_MANAGEMENT.md#nx-29)|빌드 입력 검증|PKG-003|PARTIAL|PKG-001|0.7 → 0.8 → 0.9|P0·상|기존 보장|

기존 보장 열은 이미 제공하는 안전성·호환성의 회귀만 차단한다. 선택 기능은 선행 미충족, 성능 예산 초과, 진단 불안정 또는 판본 충돌 시 비활성화하고 다음 심사로 이월한다. 공개한 실험 기능의 안전 결함은 기능을 끄거나 출시를 막는다. 실험 시점은 승인일이 아니다.
