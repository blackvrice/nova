# SDK-001 · 외부 적용

Genesyra / Sandbox, Graphoryta, Graphics UI, Axiontela, Serivexa, Nexoryta, Cytoryta, Dynamoryta, Thesoryta, Sonoryta, Semantoryta, Navoryta, Cognoryta, Computoryta 및 기타 독립 SDK는 모두 UNKNOWN이다. 이름만으로 언어, 기능, 의존 관계, 사용 허가를 추론하지 않는다. 외부 프로젝트 변경은 이 계획의 범위 밖이다.

1. 공개 헤더와 사용 권한이 확인된 후보에서 C/C++ 함수 하나를 별도 소비 프로젝트로 호출한다. 기준 출력과 소유자를 기록한다.
2. FFI-002로 binding을 생성하고 수동 호출과 크기·오류·해제 순서를 대조한다.
3. Nova 앱에서 초기화 → 정상 처리 → 실패 복구 → 종료를 재생한다.
4. 독립 Nova SDK로 추출하고 빈 캐시에서 설치한 소비자 테스트를 만든다.
5. 별도 승인 후 순수 모듈 하나를 병행 구현해 같은 입력을 재생한다. 실패하면 기존 경로로 전환한다.
6. 다중 패키지 빌드에서 전이 의존성과 증분 영향, 편집기 응답을 측정한다.
7. 처리량·최대 메모리·반복 생성 해제·장시간 오류를 기준선과 비교한다. 외부 자료가 없으면 독립 실사용 프로젝트로 TEST-002를 검증하되 해당 SDK 지원을 주장하지 않는다.
