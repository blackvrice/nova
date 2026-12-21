# 기능 의존성

화살표는 선행에서 후속으로 향한다. 원장의 직접 간선을 모두 표시한다. 하위 ID를 한 버전에서 실험해도 선행 계약이 검증되기 전에는 기본값으로 승격하지 않는다.

```mermaid
flowchart TD
  COMP001["COMP-001 구문·AST"]
  TYPE001["TYPE-001 이름·타입"]
  TYPE002["TYPE-002 Tuple·Enum·match"]
  TYPE003["TYPE-003 Generic·Interface"]
  TYPE004["TYPE-004 함수·람다·Closure"]
  ERR001["ERR-001 Option·Result·try"]
  MEM001["MEM-001 소유권·빌림"]
  OOP001["OOP-001 struct·class·init"]
  OOP002["OOP-002 메서드 오버로딩"]
  COMP002["COMP-002 HIR·MIR·CFG"]
  COMP003["COMP-003 LLVM·AOT"]
  RT001["RT-001 런타임·panic"]
  STD001["STD-001 Array·Map·Span"]
  ASYNC001["ASYNC-001 Thread·Mutex·Atomic"]
  PKG001["PKG-001 패키지 그래프·캐시"]
  TOOL001["TOOL-001 fmt·lint·doc·test"]
  FFI001["FFI-001 C ABI"]
  LANG001["LANG-001 비트·거듭제곱"]
  LANG002["LANG-002 증감·복합대입"]
  LANG003["LANG-003 삼항·안전접근·기본값"]
  LANG004["LANG-004 명시적 보간·raw"]
  STD002["STD-002 출력·edition"]
  TOOL002["TOOL-002 LSP·빠른수정"]
  PKG002["PKG-002 CLI·의존성 편집"]
  LANG005["LANG-005 정수 포맷"]
  TEST001["TEST-001 판본 전환"]
  MEM002["MEM-002 수명·탈출 분석"]
  TYPE005["TYPE-005 제약·추론 안정화"]
  ERR002["ERR-002 오류와 정리"]
  LANG006["LANG-006 defer·using"]
  STD003["STD-003 FixedArray·Array·List"]
  STD004["STD-004 Core·Prelude"]
  STD005["STD-005 필수 표준 API"]
  OOP003["OOP-003 Property·getter/setter"]
  OOP004["OOP-004 자동 생성·값 비교"]
  OOP005["OOP-005 연산자 오버로딩"]
  OOP006["OOP-006 단일 상속·동일성"]
  OOP007["OOP-007 기본 구현·확장"]
  ASYNC002["ASYNC-002 전송·메모리 모델"]
  ASYNC003["ASYNC-003 Task·채널·취소"]
  OPT001["OPT-001 최적화 검증"]
  COMP004["COMP-004 증분·디버그 정보"]
  FFI002["FFI-002 헤더·핸들"]
  OS001["OS-001 Windows·Linux x64"]
  PKG003["PKG-003 Workspace·재현 빌드"]
  TOOL003["TOOL-003 편집·디버깅"]
  SDK001["SDK-001 외부 SDK 검증"]
  TEST002["TEST-002 실사용·RC"]
  REL001["REL-001 안정판"]
  SELF001["SELF-001 자체 호스팅"]
  ASYNC004["ASYNC-004 async·await"]
  OS002["OS-002 추가 타깃"]
  PKG004["PKG-004 공개 레지스트리"]
  COMP001 --> TYPE001
  TYPE001 --> TYPE002
  TYPE001 --> TYPE003
  TYPE001 --> TYPE004
  TYPE002 --> ERR001
  TYPE001 --> MEM001
  MEM001 --> OOP001
  OOP001 --> OOP002
  MEM001 --> COMP002
  COMP002 --> COMP003
  COMP002 --> RT001
  MEM001 --> STD001
  MEM001 --> ASYNC001
  COMP001 --> PKG001
  TYPE001 --> TOOL001
  COMP003 --> FFI001
  COMP003 --> LANG001
  LANG001 --> LANG002
  ERR001 --> LANG003
  RT001 --> LANG004
  RT001 --> STD002
  TOOL001 --> TOOL002
  PKG001 --> PKG002
  LANG004 --> LANG005
  LANG002 --> TEST001
  LANG003 --> TEST001
  LANG005 --> TEST001
  STD002 --> TEST001
  TOOL002 --> TEST001
  PKG002 --> TEST001
  TEST001 --> MEM002
  MEM001 --> MEM002
  TYPE003 --> TYPE005
  MEM002 --> TYPE005
  ERR001 --> ERR002
  MEM002 --> ERR002
  ERR002 --> LANG006
  TYPE005 --> STD003
  ERR002 --> STD003
  TYPE005 --> STD004
  STD003 --> STD005
  STD004 --> STD005
  MEM002 --> OOP003
  OOP002 --> OOP003
  STD003 --> OOP003
  OOP003 --> OOP004
  TYPE005 --> OOP004
  OOP004 --> OOP005
  OOP003 --> OOP006
  ERR002 --> OOP006
  TYPE005 --> OOP007
  OOP002 --> OOP007
  ASYNC001 --> ASYNC002
  MEM002 --> ASYNC002
  STD005 --> ASYNC002
  ASYNC002 --> ASYNC003
  ASYNC002 --> OPT001
  COMP003 --> OPT001
  RT001 --> OPT001
  OPT001 --> COMP004
  PKG001 --> COMP004
  FFI001 --> FFI002
  MEM002 --> FFI002
  FFI002 --> OS001
  COMP004 --> OS001
  PKG002 --> PKG003
  OS001 --> PKG003
  TOOL002 --> TOOL003
  COMP004 --> TOOL003
  STD004 --> TOOL003
  FFI002 --> SDK001
  PKG003 --> SDK001
  TOOL003 --> TEST002
  PKG003 --> TEST002
  OOP004 --> TEST002
  TEST002 --> REL001
  STD005 --> SELF001
  COMP004 --> SELF001
  ASYNC003 --> ASYNC004
  OS001 --> OS002
  PKG003 --> PKG004
```

MEM-002와 독립인 편집기 UI 및 ABI 시험 자료는 병행 수집할 수 있다. STD-003 저장소 교체, OOP-003 쓰기, ASYNC-002 전송은 같은 빌림 무효화 규칙을 사용한다. SELF-001은 배포 선행 간선이 없다.

[언어 확장 선행 간선과 후속 역조회](language/LANGUAGE_FEATURE_MATRIX.md) 참조. 기존 승인 범위는 유지한다.
