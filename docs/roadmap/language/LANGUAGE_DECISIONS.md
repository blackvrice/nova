# 기준 변경 제안서

모든 행은 미승인이다. 기준은 [Canonical Decisions](../../canonical_decisions.json), [검토 범위](../../development-v0.1/RELEASE_REVIEW.md), [설계 결정](../DECISIONS.md), [타입 계획](../TYPE_SYSTEM_PLAN.md)이다. 과거 도입 버전이나 승인 기록은 재작성하지 않는다.

|변경 대상|현행과 충돌|권고·승인 증거·거절 시 동작|
|---|---|---|
|LANG-006|기존 계획은 using 라이브러리 검토, 실제는 구문 지원|현행 제한 구문을 개발 판본 계약으로 명문화할지 심사한다. 구판 식별자와 정리 로그 대조 전 확대하지 않는다. 거절해도 이미 존재하는 파서를 이 문서로 삭제하지 않는다.|
|R02·R05|0.2 이관 대기 문구와 후속 릴리스 기록, Array의 실제 사용과 고정 길이 요구가 다르다|[출시 기록](../../development-v0.2/RELEASE_NOTES.md)을 우선 대조한다. Array 변경은 별도 판본 및 변환 도구, 두 호스트 비용 측정 없이는 금지한다. FixedArray와 List를 이용한다.|
|R04·NX-11|class_inheritance=false, interface_dispatch=static, dynamic_interface_objects=false|단일 상속만 격리 실험한다. 슬롯·소멸·다운캐스트 안전 증거와 명시 승인 전 합성으로 유지한다. 다중 클래스 상속은 제외한다.|
|NX-13·18|partial_moves=false, explicit_generic_call_arguments=false|부분 이동과 호출부 꺾쇠 인수는 추가하지 않는다. 전체 이동·반환 문맥으로 해결한다. 명시 호출은 비교 파싱 자료와 변경 승인 필요|
|R01·D14|pure와 위험 보고 한정, 속성은 생성 요청 중심|효과 표기는 별도 심사다. 전이 호출, 외부 증거, 알려지지 않은 간접 호출의 거부 증거 전 noPanic 보장 금지|
|NX-23·27|상수 함수와 async 공개 보류|예산·재현성 및 전송·취소 검증을 각각 요구한다. 거절 시 const 식과 Worker 유지|
|NX-04·09·28|pipeline과 comprehension은 순서 및 진단 비용, 독립 test는 수집 중복|비교 실험 전 연기한다. 별도 test 블록은 제외한다. 가변 인수는 타입 있는 컬렉션과 spread로 대체하여 호출 규약을 하나로 유지한다.|

불변 경계는 UTF-8, END, Read/change/take, T?와 Option 일치, 생략 반환 Unit, panic abort, 단형화, foreign이다. 변경 제안은 구판 입력·신판 AST·진단·성능·철회 절차와 함께 별도 승인하며 승인 전에는 제안 표기 예제를 배포하지 않는다.
