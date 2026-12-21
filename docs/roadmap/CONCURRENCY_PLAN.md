# 동시성 승격 조건

[실행 예](../../examples/threads.nova)는 ASYNC-001의 Atomic 및 순서 오류 처리를 보여 준다. 런타임 Worker와 Locked의 존재가 공개 async 문법 지원을 뜻하지 않는다.

ASYNC-002에서 spawn은 소유권을 이전하거나 검증된 공유 값만 받는다. 빌린 지역·잠금 밖 mutable alias는 거부한다. unlock과 후속 lock, release를 읽은 acquire, 작업 종료와 join 사이의 가시성을 명세한다. Relaxed는 다른 데이터의 공개 수단이 아니다. 잘못된 load/store 순서와 compareExchange 실패 순서를 시험한다.

ASYNC-003은 유한 큐, 닫힌 채널, 부모 범위 join과 협력 취소부터 시작한다. 대기 중 취소와 중복 취소를 재현한다. Thread Pool은 포화 시 역압을 정의한 뒤 도입한다. Semaphore·Read Write Lock·병렬 Iterator는 기아와 순서 규칙 검증 후 선택한다. ASYNC-004의 Future는 결과 소비자, Promise는 내부 완료 수단으로 두고 중복 공개 API를 피한다. async/await 상태 머신은 중단점 너머 참조와 취소 Drop 검증 후로 연기한다.

[작업 종료 및 취소의 검증 순서](language/STRUCTURED_CONCURRENCY.md) 참조. 기존 승인 범위는 유지한다.
