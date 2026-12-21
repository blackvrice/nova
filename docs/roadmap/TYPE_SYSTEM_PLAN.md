# 타입·표현식·객체 설계

TYPE-001~004의 지역 추론, alias, 명시 변환, tuple, enum, 구조 분해, match, 함수 타입·람다·closure와 Generic 특수화를 유지한다. TYPE-005에서 공개 서명과 제약을 먼저 수집하고 문맥 후보가 하나일 때만 생략을 허용한다. Interface를 유일한 명목 제약으로 삼는다. 별도 Trait, 구조적 Union과 독립 Nullable은 제외한다. Enum과 Option이 같은 역할을 맡는다. Associated Type은 제약 정규화·순환 진단 후 1.0 이후 검토한다. 가변 인수는 타입 있는 컬렉션으로 대신한다.

ERR-001/002는 Option을 부재, Result를 복구 가능 실패에 쓴다. try는 오류 분기에서 정리 후 반환한다. 오류 문맥은 원인과 위치를 보존하는 라이브러리 값이다. 복구 불가 위반은 panic 중단으로 유지한다. 예외 전파 및 암시적 unwind는 채택하지 않는다. noPanic은 호출 그래프와 외부 효과 증명 전까지 연기한다.

## 객체 · Proposed

- OOP-003은 public 읽기와 private 쓰기를 따로 검사한다. p.count += f()는 수신자, getter, f, checked 연산, setter 순이다. setter가 없으면 쓰기 위치에서 거부하며 임시 소유자의 뷰 반환도 금지한다.
- OOP-004는 Data Class 키워드 대신 명시적 파생을 제안한다. 모든 필드가 연산을 제공해야 한다. 수동 선언 충돌은 요청 위치에 표시한다. 값 equals와 hashCode는 같은 필드를 같은 순서로 쓰며 객체 동일성은 살아 있는 같은 인스턴스에 한정한다. toString 재귀에는 깊이 제한이 필요하다. 암시적 class 복사는 없다.
- OOP-005는 로컬 타입이 참여한 기존 산술 기호에 한정한다. 우선순위와 단락 연산자는 바꾸지 않는다. OOP-006은 [단일 상속안](../development-v0.2/OOP.md)을 따른다. 다중 클래스 상속 제외, 여러 인터페이스 허용 제안. 기본 정적 호출, 명시 virtual/override, final·sealed 중 sealed 하나로 통일한다. abstract 미구현 생성 금지. static은 모듈 함수와 중복되어 보류한다. OOP-007은 실제 멤버 우선, 기본 구현 충돌 시 명시 해결이다.

## 표현식과 컴파일 시간

LANG-003의 소유 안전 접근은 MEM-002 뒤 0.5에서 소비 여부가 명시된 경우만 검토한다. 기존 named/default, range, for 순회와 배열 리터럴을 유지한다. 별도 foreach는 제외한다. LANG-006은 defer로 정리하고 using은 별도 문법 대신 라이브러리 조합으로 평가한다. pipeline, comprehension, 전면 표현식화는 순서·진단 비용으로 연기한다. TOOL-001 문서 주석과 테스트 수집을 재사용한다. 독자 테스트 문법은 제외한다.

기존 const_eval과 Generic 특수화를 유지한다. TYPE-005에서 예산 있는 상수 assertion과 순환 경로를 검토한다. 조건 컴파일은 COMP-004에서 타깃 키가 정착된 후 실험한다. Attribute는 생성 요청에 한정한다. const 함수, 런타임·컴파일 타임 reflection, macro와 범용 source generator는 증분 재현성 검증 후로 보류한다.

[상수 매개변수와 명목 타입 제안](language/ADVANCED_TYPE_SYSTEM.md) 참조. 기존 승인 범위는 유지한다.
