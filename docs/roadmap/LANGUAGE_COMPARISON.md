# 언어별 채택 판단

각 링크는 비교한 언어의 근거다. 채택과 제외는 Nova 설계 제안이다. 평가는 생산성·실행·컴파일·안전·구현 부담·유지 부담·일관성·중복·호환·확장 순이다. + 유리, − 불리, = 영향 작음, ? 실측 필요. 부담과 중복은 적을수록 유리하다.

| 자료|참고할 기능과 이유|제외 또는 제한하는 이유|정성 평가 |
| ---|---|---|--- |
| [C](https://en.cppreference.com/w/c/language/struct.html)|struct 경계는 헤더 검증이 쉽다|가변 포인터 직접 공개는 수명 추적을 잃는다|= ? + − + = + + + = |
| [C++](https://isocpp.github.io/CppCoreGuidelines/CppCoreGuidelines)|RAII로 조기 반환 정리 통일|다중 상속은 부모별 파괴 책임이 겹친다|+ ? = + − = + + + + |
| [C#](https://learn.microsoft.com/en-us/dotnet/csharp/programming-guide/classes-and-structs/properties)|접근자별 권한으로 불변식 보호|모든 필드 자동 변환은 호출 비용을 숨긴다|+ ? − + − − + = = + |
| [Rust](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html)|이동·빌림으로 해제 책임 결정|공개 수명 표기 전면 도입은 초기 진입 비용이 크다|= ? − + − = + + + + |
| [Go](https://go.dev/ref/spec)|defer의 지역 정리 의도|함수 끝까지 반복 자원을 묶으면 피크가 커진다|+ ? = + = = + − + = |
| [Java](https://docs.oracle.com/javase/specs/jls/se21/html/jls-9.html)|인터페이스 기본 구현으로 진화 지원|충돌 자동 선택은 의도하지 않은 호출을 만든다|+ ? − = − − = − = + |
| [Kotlin](https://kotlinlang.org/docs/null-safety.html)|안전 접근으로 실패 경로 명시|별도 null 계층은 Option과 중복된다|+ ? = + = + + + + = |
| [Swift](https://docs.swift.org/swift-book/documentation/the-swift-programming-language/properties/)|계산 프로퍼티의 읽기와 쓰기 분리|암시적 공유 관리는 Drop 시점을 복잡하게 한다|+ ? − + − = + = = + |
| [Python](https://docs.python.org/3/reference/expressions.html)|표현식 우선순위와 결합 규칙|무제한 정수 기본값은 고정 폭 계약과 충돌한다|+ ? = = + + + + + = |
| [TypeScript](https://www.typescriptlang.org/docs/handbook/type-inference.html)|문맥 추론으로 람다 중복 축소|전역 구조적 대입은 명목 제약을 흔든다|+ ? − = − = + + = + |
| [Zig](https://ziglang.org/documentation/master/)|길이 포함 배열로 크기 오류 조기 검출|모든 API의 할당자 매개변수는 표면을 늘린다|= ? − + − = + = + + |
| [D](https://dlang.org/spec/function.html)|scope 계약으로 참조 탈출 제한|여러 안전 모드의 묵시적 전환은 감사가 어렵다|= ? − + − − = = = + |
| [Nim](https://nim-lang.org/docs/manual.html)|컴파일 시 계산으로 상수 중복 제거|무제한 AST 매크로는 증분 키와 진단을 어렵게 한다|+ ? − = − − = = + + |

성능 열의 물음표는 측정 전이라는 뜻이다. 후보마다 코드 크기·빌드 시간·할당을 같은 입력으로 비교한다.
