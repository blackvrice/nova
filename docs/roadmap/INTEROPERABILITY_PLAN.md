# 네이티브 연동과 타깃

FFI-001에서 [외부 함수 검사](../../crates/nova-typecheck/src/foreign.rs)를 출발점으로 삼는다. FFI-002는 고정 폭 인수와 호출 규약을 하나의 표로 만들고 이 표에서 C header 및 wrapper를 생성하는 방안이다. 정적 archive와 DLL/SO, 이후 dylib마다 C 호출자와 Nova 호출자를 반대로 연결한다. 크기·정렬·심벌·반환 코드의 golden을 비교한다.

객체는 불투명 Handle로 넘긴다. 생성 주체의 release와 짝지으며 빌린 버퍼에는 길이와 만료를 요구한다. callback에는 등록·해지·실행 스레드와 해지 중 대기 규칙을 붙인다. 해지 후 호출과 중복 해제는 금지한다. 오류는 상태 코드와 명시적 out 값으로 전달하며 C++ 예외와 Nova panic을 외부 프레임으로 풀지 않는다.

C++은 extern C 어댑터, Rust는 C 호환 레이아웃, C#/.NET은 네이티브 호출, Java/JVM은 JNI, Python은 확장 모듈, JavaScript·TypeScript는 호스트 어댑터와 선언 파일을 후보로 둔다. SDK-001에서 하나를 정해 대조한다. JVM bytecode, .NET IL과 Python 전용 컴파일은 별도 GC·예외·디버깅 계약이 필요하므로 보류한다.
