# 표준 API와 패키지 경계

아래는 API 제안이다. 현재 [패키지 예제](../../examples/packages/app/src/main.nova)의 use math::answer처럼 모듈과 변형은 ::, 객체 멤버는 점으로 유지한다. std::를 일괄 강제하면 기존 패키지 경로와 충돌한다. STD-004에서는 지역 → 명시 use → 선택된 core 이름 순으로 찾고 실패한 명시 import는 오류로 유지한다. 자동 열은 core의 선정 이름만 예, 나머지 전부 아니오다. 기존 내장 출력은 유지한다.

[0.3의 STD-003](../development-v0.3/COLLECTIONS.md)에서 FixedArray는 스칼라 원소와 타입 길이를 사용한다. List는 소유 동적 배열 Array의 별칭이다. 별도 인터페이스는 증설 정책이나 API 차이가 입증된 뒤 검토한다. Span은 비소유 뷰다. 고정 길이가 스택을, 동적 길이가 특정 힙 주소를 보장하지 않는다. 증설 시 활성 뷰를 무효화할 수 없다.

| 모듈·목적|타입|함수 / 메서드|의존|목표|최소 / 선택|시험 |
| ---|---|---|---|---|---|--- |
| core 기본값|Option, Result|print / unwrapOr|없음|0.4|기본 이름 / 보조 변환|가리기 |
| collections 저장|Array, Map|empty / push|core|0.4|배열·뷰 / List|재할당 중 빌림 |
| string 소유 문자열|string|fromUtf8 / bytes|core|0.4|UTF-8 / 서식 확장|잘린 시퀀스 |
| text 탐색|TextView|split / lines|string|0.4|행 / 단어|CRLF |
| unicode 경계|Scalar|isScalar / next|string|0.4|스칼라 / 정규화|결합 문자 |
| math 계산|Angle|sqrt / radians|numeric|0.4|기초 / 삼각|NaN |
| numeric 수치|Int|parse / checkedAdd|core|0.4|고정 폭 / 큰 수|최솟값 |
| random 표본|Rng|seed / next|numeric|후속|재현 난수 / 분포|같은 seed |
| time 시간|Instant|now / elapsed|os|0.4|단조 시계 / 타이머|역행 금지 |
| datetime 달력|Date|parseDate / format|time|후속|UTC / 시간대|윤년 |
| io 입출력|Reader|readAll / write|core|0.4|바이트 / 버퍼|부분 쓰기 |
| fs 파일|File|open / close|io,path|0.4|열기·닫기 / 감시|권한 실패 |
| path 경로|Path|join / parent|string|0.4|성분 / 정규화|드라이브 루트 |
| process 프로세스|Exit|run / status|os,io|0.8|종료 상태 / 파이프|비정상 종료 |
| os 호스트|Platform|platform / name|core|0.4|타깃 / 상세 정보|호스트 차이 |
| env 환경|Args|args / get|os,string|0.4|인수 / 환경 변경|빈 인수 |
| memory 저장소|Span|view / len|core|0.4|뷰 / 할당자|수명 만료 |
| sync 동기화|Mutex|lock / tryLock|memory|0.6|잠금·Atomic / RWLock|경쟁 |
| thread 작업자|Worker|spawn / join|sync|0.6|join / 풀|실패 전파 |
| async 비동기|Task|start / cancel|thread|후속|취소 / 스트림|중단 정리 |
| net 연결|Socket|connect / send|io,time|후속|TCP / UDP|시간 초과 |
| http 요청|Client|request / get|net|후속|요청 / 캐시|잘못된 응답 |
| json 자료 교환|Value|decode / encode|serialization|0.9 선택|기본값 / 스트림|깊이 제한 |
| xml 문서|Element|parse / children|text|후속|탐색 / 스키마|비정상 중첩 |
| serialization 변환|Encoder|encode / field|io|0.9 선택|기본형 / 파생|왕복 |
| regex 검색|Pattern|compile / find|text|후속|검색 / 캡처|작업량 한도 |
| encoding 인코딩|Decoder|decode / feed|string|후속|UTF-8 / 추가 문자셋|분할 입력 |
| compression 압축|Stream|compress / finish|io|후속|크기 제한 / 사전|출력 한도 |
| logging 기록|Logger|log / flush|io|0.8 선택|수준 / 회전|flush 실패 |
| testing 검증|Case|assertEq / run|core|0.4|단언 / 매개화|실패 위치 |
| diagnostics 진단|Error|report / context|string|0.4|위치 / 색상|UTF-16 |
| ffi 경계|Handle|release / valid|memory|0.7|해제 / 래퍼|중복 해제 |

목표는 최초 도입보다 공개 계약 점검 시점이다. STD-005의 필수 경로는 core·memory → string·io → path·fs → testing이다. 후속 및 선택 행은 배포 필수에서 뺀다. HTTP, JSON, XML, regex, 압축, 달력과 로깅은 독립 버전의 공식 패키지 후보로 둔다. ASYNC-002와 FFI-002가 각 경계의 소유권을 책임진다.

[기존 Array 보존과 고정 저장 실험](language/ARRAYS_AND_COLLECTIONS.md) 참조. 기존 승인 범위는 유지한다.
