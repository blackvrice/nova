# 0.3 개발 시험용 예제

기본 문법은 0.2다. 09와 10은 개발 중인 컴파일러의 Result 조회 별칭을 사용한다. 저장소 루트에서 cargo build -p nova-cli --locked --offline 실행 후 target/debug/nova test examples/v03/19_memory_safety.nova 명령으로 기대 출력을 비교한다. 네이티브 실행에는 저장소에서 지정한 Clang과 링커가 필요하다.

- [01_hello_world.nova](01_hello_world.nova)
- [03_string_processing.nova](03_string_processing.nova)
- [04_unicode_korean.nova](04_unicode_korean.nova)
- [06_math_calculator.nova](06_math_calculator.nova)
- [07_array_operations.nova](07_array_operations.nova)
- [08_dynamic_list.nova](08_dynamic_list.nova)
- [09_option_result.nova](09_option_result.nova)
- [10_error_propagation.nova](10_error_propagation.nova)
- [18_generic_collection.nova](18_generic_collection.nova)
- [19_memory_safety.nova](19_memory_safety.nova)
