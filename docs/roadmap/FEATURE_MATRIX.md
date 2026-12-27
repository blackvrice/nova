# 기능 원장 · 변경 근거는 PROGRESS 참조

상태는 명시된 동작에 한한다. 0.1 행은 도입 계열이며 현재 트리의 관측이다. PARTIAL은 이름 전체를 지원한다는 뜻이 아니다. 목표는 권장 검증 시점이며 승인이나 실제 출시일을 의미하지 않는다. 설계·실행 증거는 [현황](CURRENT_STATUS.md)에서 별도 관리한다.

VERIFIED 구현과 해당 증거 확인, IMPLEMENTED 코드 확인·독립 검증 부족, PARTIAL 일부만 동작, SPECIFIED 승인 후 미구현, DRAFT 설계안, PLANNED 계획, DEFERRED 연기, BLOCKED 선행 조건 미충족, UNKNOWN 외부 근거 부족. 승인된 미구현 근거가 없으면 SPECIFIED를 쓰지 않는다.

STD-003~005의 검증 범위는 [0.3 구현 근거](../development-v0.3/FOLLOW_UP.md)에 한정한다. [0.4의 확장 과제](versions/v0.4.0/TASKS.md)는 같은 ID로 추적한다.

| ID|기능|상태|목표|우선|선행|후속|난도/규모/위험|호환 영향|검사 입력 → 완료 조건 |
| ---|---|---|---|---|---|---|---|---|--- |
| COMP-001|구문·AST|VERIFIED|0.1.0|P0|—|TYPE-001, PKG-001|중/M/중|ABI·산출물|닫히지 않은 식 → 오류 span 복구 |
| TYPE-001|이름·타입|IMPLEMENTED|0.1.0|P0|COMP-001|TYPE-002, TYPE-003, TYPE-004, MEM-001, TOOL-001|상/L/상|기존 소스|let x=x → 초기화 전 이름 거부 |
| TYPE-002|Tuple·Enum·match|IMPLEMENTED|0.1.0|P0|TYPE-001|ERR-001|상/L/상|기존 소스|누락된 변형 → 비포괄 패턴 거부 |
| TYPE-003|Generic·Interface|PARTIAL|0.1.0|P0|TYPE-001|TYPE-005|상/L/상|기존 소스|필수 메서드 누락 → 제약 위치 진단 |
| TYPE-004|함수·람다·Closure|PARTIAL|0.1.0|P0|TYPE-001|—|상/L/상|기존 소스|모호한 오버로드 → 후보 동률 거부 |
| ERR-001|Option·Result·try|IMPLEMENTED|0.1.0|P0|TYPE-002|LANG-003, ERR-002|중/M/중|기존 소스|다른 오류 타입 → 오류 경로에 성공값 접근 없음 |
| MEM-001|소유권·빌림|PARTIAL|0.1.0|P0|TYPE-001|OOP-001, COMP-002, STD-001, ASYNC-001, MEM-002|상/XL/상|기존 소스|이동 후 읽기 → 두 번째 읽기 거부 |
| OOP-001|struct·class·init|PARTIAL|0.1.0|P0|MEM-001|OOP-002|상/L/상|기존 소스|외부 private 접근 → 비공개 후보 제외 |
| OOP-002|메서드 오버로딩|VERIFIED|0.1.0|P0|OOP-001|OOP-003, OOP-007|중/M/중|기존 소스|동일 비용 후보 → 선언 순서와 무관한 진단 |
| COMP-002|HIR·MIR·CFG|IMPLEMENTED|0.1.0|P0|MEM-001|COMP-003, RT-001|상/L/상|ABI·산출물|깨진 블록 참조 → 검증기에서 거부 |
| COMP-003|LLVM·AOT|IMPLEMENTED|0.1.0|P0|COMP-002|FFI-001, LANG-001, OPT-001|상/XL/상|ABI·산출물|잘못된 도구 버전 → 실행 전 도구 오류 |
| RT-001|런타임·panic|IMPLEMENTED|0.1.0|P0|COMP-002|LANG-004, STD-002, OPT-001|상/L/상|ABI·산출물|최댓값 초과 → 원래 연산 위치에서 중단 |
| STD-001|Array·Map·Span|PARTIAL|0.1.0|P0|MEM-001|—|상/L/상|기존 소스|범위 밖 인덱스 → 잘못된 접근 중단 |
| ASYNC-001|Thread·Mutex·Atomic|PARTIAL|0.1.0|P0|MEM-001|ASYNC-002|상/L/상|기존 소스|Release 읽기 → 잘못된 순서 오류 |
| PKG-001|패키지 그래프·캐시|IMPLEMENTED|0.1.0|P0|COMP-001|PKG-002, COMP-004|상/L/상|lock·캐시|오프라인 미보유 → 네트워크 없이 실패 |
| TOOL-001|fmt·lint·doc·test|IMPLEMENTED|0.1.0|P0|TYPE-001|TOOL-002|중/M/중|편집·출력|파싱 실패 → 실패한 파일 보존 |
| FFI-001|C ABI|PARTIAL|0.1.0|P0|COMP-003|FFI-002|상/L/상|ABI·산출물|관리 객체 직접 노출 → ABI 검사 거부 |
| LANG-001|비트·거듭제곱|VERIFIED|0.2.0|P0|COMP-003|LANG-002|중/M/중|소스·의미|폭 이상의 이동 → 위치 포함 panic |
| LANG-002|증감·복합대입|VERIFIED|0.2.0|P0|LANG-001|TEST-001|중/M/중|소스·의미|let에 ++ → 불변 쓰기 거부 |
| LANG-003|삼항·Copy 필드 안전접근·기본값|VERIFIED|0.2.0|P0|ERR-001|TEST-001|중/M/중|소스·의미|소유 필드 이동 → 대체식 중복 실행 없음 |
| LANG-004|명시적 보간·raw|VERIFIED|0.2.0|P0|RT-001|LANG-005|중/M/중|소스·의미|미종결 raw → 호출 순서와 원문 바이트 일치 |
| STD-002|출력·edition|VERIFIED|0.2.0|P0|RT-001|TEST-001|하/S/중|소스·의미|print() → 빈 print 거부 |
| TOOL-002|LSP·빠른수정|VERIFIED|0.2.0|P0|TOOL-001|TEST-001, TOOL-003|중/M/중|편집·출력|오래된 버전 편집 → 최신 버전만 제시 |
| PKG-002|CLI·의존성 편집|VERIFIED|0.2.0|P0|PKG-001|TEST-001, PKG-003|중/M/중|lock·캐시|순환 추가 → 실패 시 manifest 보존 |
| LANG-005|정수 포맷|VERIFIED|0.2.0|P0|LANG-004|TEST-001|중/M/중|소스·의미|{n:00} → 부호 포함 폭과 범위 진단 |
| TEST-001|판본 전환|VERIFIED|0.2.0|P0|LANG-002, LANG-003, LANG-005, STD-002, TOOL-002, PKG-002|MEM-002|상/L/상|소스·의미|판본 충돌 → 기존 출력과 같고 재적용 차이 없음 |
| MEM-002|수명·탈출 분석|PARTIAL|0.3.0|P0|TEST-001, MEM-001|TYPE-005, ERR-002, OOP-003, ASYNC-002, FFI-002|상/XL/상|소스·의미|뷰 사용 전 재할당 → 탈출과 무효화 차단 |
| TYPE-005|제약·추론 안정화|PARTIAL|0.3.0|P0|TYPE-003, MEM-002|STD-003, STD-004, OOP-004, OOP-007|상/L/상|소스·의미|순환 제약 → 순환 경로 진단 |
| ERR-002|오류와 정리|PARTIAL|0.3.0|P0|ERR-001, MEM-002|LANG-006, STD-003, OOP-006|중/M/중|소스·의미|이미 이동한 자원 정리 → 각 생존 자원 역순 한 번 |
| LANG-006|defer·using|DRAFT|0.3.0|P1|ERR-002|—|중/M/중|소스·의미|등록 뒤 소유권 이동 → 중복 정리 거부 |
| STD-003|스칼라 FixedArray·Array·List 기본 연산|VERIFIED|0.3.0|P0|TYPE-005, ERR-002|STD-005, OOP-003|상/L/상|소스·의미|길이 불일치 → 고정 크기 불일치 정적 거부 |
| STD-004|Core·Prelude 이름 탐색|VERIFIED|0.3.0|P0|TYPE-005|STD-005, TOOL-003|중/M/중|소스·의미|실패한 use → 내장으로 오류 은폐 금지 |
| STD-005-A|Result 상태 조회 별칭|VERIFIED|0.3.0|P1|ERR-001|STD-005|하/S/하|소스|Option에 사용 거부 → 기존 Result와 같은 판정 |
| STD-005|UTF-8과 파일 오류 처리|VERIFIED|0.3.0|P0|STD-003, STD-004|ASYNC-002, SELF-001|상/L/상|소스·의미|손상된 바이트 → 오류와 자원 반환 |
| OOP-003|Property·getter/setter|DRAFT|0.5.0|P0|MEM-002, OOP-002, STD-003|OOP-004, OOP-006|상/L/상|소스·의미|읽기 전용 증가 → 쓰기 권한 진단 |
| OOP-004|자동 생성·값 비교|DRAFT|0.5.0|P0|OOP-003, TYPE-005|OOP-005, TEST-002|상/L/상|소스·의미|비교 불가 필드 → 동등한 값의 해시 일치 |
| OOP-005|연산자 오버로딩|DRAFT|0.5.0|P1|OOP-004|—|상/L/상|소스·의미|양쪽 동률 → 모호성 진단 |
| OOP-006|단일 상속·동일성|DRAFT|0.5.0|P1|OOP-003, ERR-002|—|상/XL/상|소스·의미|sealed 재정의 → 실제 타입 정리 한 번 |
| OOP-007|기본 구현·확장|DRAFT|0.5.0|P2|TYPE-005, OOP-002|—|상/L/상|소스·의미|기본 구현 둘 → 구현 요구 진단 |
| ASYNC-002|전송·메모리 모델|PLANNED|0.6.0|P0|ASYNC-001, MEM-002, STD-005|ASYNC-003, OPT-001|상/L/상|소스·의미|지역 뷰 전송 → 경쟁 가능한 캡처 거부 |
| ASYNC-003|Task·채널·취소|DRAFT|0.6.0|P1|ASYNC-002|ASYNC-004|상/XL/상|소스·의미|취소된 대기 → 자원과 작업자 잔류 없음 |
| OPT-001|최적화 검증|PLANNED|0.7.0|P0|ASYNC-002, COMP-003, RT-001|COMP-004|상/L/상|소스·의미|미선택 분기 overflow → O0와 O2 관측 일치 |
| COMP-004|증분·디버그 정보|PLANNED|0.7.0|P0|OPT-001, PKG-001|OS-001, TOOL-003, SELF-001|상/L/상|ABI·산출물|타깃 변경 후 캐시 재사용 → 깨끗한 빌드와 의미 일치 |
| FFI-002|헤더·핸들|PLANNED|0.7.0|P0|FFI-001, MEM-002|OS-001, SDK-001|상/L/상|ABI·산출물|폐기한 핸들 → 오류 코드로 차단 |
| OS-001|Windows·Linux x64|PLANNED|0.7.0|P0|FFI-002, COMP-004|PKG-003, OS-002|상/L/상|ABI·산출물|타깃 혼용 → 링크 전 오류 |
| PKG-003|Workspace·재현 빌드|PLANNED|0.8.0|P0|PKG-002, OS-001|SDK-001, TEST-002, PKG-004|상/L/상|lock·캐시|서로 충돌하는 버전 → 결정적 충돌 경로 |
| TOOL-003|편집·디버깅|PLANNED|0.8.0|P0|TOOL-002, COMP-004, STD-004|TEST-002|상/L/상|편집·출력|모호한 후보 자동 선택 → 선택 강제 없이 후보 표시 |
| SDK-001|외부 SDK 검증|UNKNOWN|0.9.0|P1|FFI-002, PKG-003|—|상/L/상|소스·의미|ABI 버전 불일치 → 실행 전 불일치 검출 |
| TEST-002|실사용·RC|PLANNED|0.9.0|P0|TOOL-003, PKG-003, OOP-004|REL-001|상/L/상|소스·의미|손상된 산출물 → 배포 중단과 복구 |
| REL-001|안정판|BLOCKED|1.0.0|P0|TEST-002|—|중/M/중|소스·의미|무통지 삭제 → 호환성 검사 차단 |
| SELF-001|자체 호스팅|DEFERRED|1.0 이후|P3|STD-005, COMP-004|—|상/XL/상|실험 격리|진단 불일치 → Rust 기준 유지 |
| ASYNC-004|async·await|DEFERRED|1.0 이후|P3|ASYNC-003|—|상/XL/상|실험 격리|일시 뷰 보존 → 중단 경계 진단 |
| OS-002|추가 타깃|DEFERRED|1.0 이후|P3|OS-001|—|상/XL/상|ABI·산출물|잘못된 sysroot → 지원 승격 보류 |
| PKG-004|공개 레지스트리|DEFERRED|1.0 이후|P3|PKG-003|—|상/XL/상|lock·캐시|변조된 패키지 → 설치 거부 |

난도는 변경 경계 수, 위험은 오류가 전파되는 범위의 보수적 추정이다. XS 문서 단독, S 단일 경로, M 같은 계층의 복수 경로, L 계층 간, XL 런타임·호스트 또는 부트스트랩까지의 변경이다. [개별 계약](FEATURE_CONTRACTS.md)과 함께 사용한다.

[NX 계약과 현행 구현의 대응표](language/LANGUAGE_FEATURE_MATRIX.md) 참조. 기존 승인 범위는 유지한다.
