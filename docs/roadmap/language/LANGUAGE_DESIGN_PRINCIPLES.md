# 설계 기준과 외부 근거

기존 [비교](../LANGUAGE_COMPARISON.md)에 대한 보충이다. 2026-12-21에 아래 공식 사양·언어 문서·위원회 초안을 확인했다. C와 C++ 자료는 당시 초안 및 제안이다. 채택은 설계 권고이며 Nova 승인이 아니다. 하위 아이디어는 별도 기능으로 합산하지 않는다.

|참고|검토한 아이디어|판정|Nova에 미치는 영향|비용군|
|---|---|---|---|---|
|[C N1570](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n1570.pdf)|정렬 정적 단언|조건부 채택|헤더와 Nova의 크기 차이를 빌드에서 찾는다. 타깃별 검증기 필요|B|
|[C++ WG21 P1771R1](https://www.open-std.org/jtc1/sc22/wg21/docs/papers/2019/p1771r1.pdf)|생성 결과 폐기 경고|채택 제안|mustUse를 생성자 결과까지 연결하면 실패 분실을 줄인다. 기존 경고와 중복 제거|A|
|[C#](https://learn.microsoft.com/en-us/dotnet/csharp/language-reference/operators/member-access-operators)|끝 기준 Index와 Range 값|조건부 채택|재사용 가능한 구간 인수는 접근자와 맞지만 XOR 구분이 필요하다|B|
|[Rust](https://doc.rust-lang.org/reference/destructors.html)|임시 값의 소멸 범위|채택 제안|접근자 임시를 문장 끝까지 유지하고 반환 탈출은 거부한다. CFG 검사 증가|A|
|[Zig](https://ziglang.org/documentation/master/)|컴파일 시간 분기 예산|채택 제안|실행 비용 없이 자기 호스팅 빌드의 종료를 제어한다. 한도 진단 필요|A|
|[Swift](https://docs.swift.org/swift-book/documentation/the-swift-programming-language/statements/)|guard 실패 이탈|조건부 채택|입력 검증 중첩을 줄이나 기존 match와 겹친다|B|
|[Kotlin](https://kotlinlang.org/docs/delegation.html)|위임 내부 self 유지|조건부 채택|SDK 어댑터를 줄이나 전달 메서드 충돌을 검사해야 한다|B|
|[Go](https://go.dev/ref/mem)|데이터 경쟁 없는 실행의 순서 계약|채택 제안|작업자 공개 시점을 단순화한다. 저수준 동기화 시험 필요|B|
|[Java JLS 14](https://docs.oracle.com/javase/specs/jls/se21/html/jls-14.html)|패턴 변수의 흐름 범위|채택 제안|조건 성공 경로에만 이름을 노출한다. CFG를 공유한다|A|
|[Python](https://docs.python.org/3/reference/expressions.html)|연쇄 비교|제외|중간값 평가 규칙을 추가하고 비교 비결합과 충돌한다. 지역 변수 사용|C|
|[TypeScript](https://www.typescriptlang.org/docs/handbook/2/narrowing.html)|도달성 기반 타입 좁히기|조건부 채택|Option 판정 후 불변 지역에만 적용하고 변경 시 사실을 폐기한다|B|
|[D](https://dlang.org/spec/contracts.html)|계약 상속|보류|사전·사후관계 증명이 필요하고 실행 검사 비용이 있다|C|
|[Nim](https://nim-lang.org/docs/manual.html)|효과 목록과 추론|조건부 채택|명시 효과 누락 진단은 유용하나 외부 함수의 미상 상태가 남는다|B|
|[Julia](https://docs.julialang.org/en/v1/manual/arrays/)|축 범위 질의와 인덱스 순회|채택 제안|비연속 뷰에서도 안전한 axes와 eachIndex 라이브러리를 제공한다. 별도 인덱스 원점은 제외한다|A|

비용은 측정 전 상대 평가다. 각 행의 개별 근거가 군의 일반 경향보다 우선한다.

|군|생산성·가독성·학습|실행·안전|컴파일·구현|ABI·일관성·유지|중복·자체 호스팅·SDK|
|---|---|---|---|---|---|
|A|반복 감소, 국소 규칙, 낮은 학습비|추가 경로 적음, 오용 예방|기존 분석·API 재사용, 낮음~중간|기존 표현 유지, 회귀 시험 중심|낮은 중복, 컴파일러·소비자 모두 유용|
|B|표현 단축, 흐름 지식 필요|간접 비용 검증 필요, 전제 충족 시 안전|후보·수명·대상 분석 추가, 중간~높음|명시 모드 필요, 공개 서명 심사|일부 중복, 자체 도입 전 SDK 실험|
|C|편의가 있으나 예외 규칙 증가|실행 검사 또는 임시 증가, 증명 부담|새 추론·제어 흐름, 높음|호환 검토와 장기 유지 부담|기존 식·검사로 대체, 부트스트랩과 SDK에 비필수|

GUI와 게임은 수신자 단일 평가와 프레임 할당, 웹과 서버는 취소·역압력, 시스템·임베디드는 정렬과 한도, 이미지·과학·AI는 stride와 수치 재현성, 네이티브 SDK는 경계 소유권, 자체 호스팅은 제한된 특수화와 재현 빌드를 우선한다. 지원 플랫폼 승격이나 C/C++ 대비 성능 보장은 별도 측정 사항이다.
