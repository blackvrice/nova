# 0.3 개발 시험용 예제

기본 문법은 0.2다. 09와 10은 개발 중인 컴파일러의 Result 조회 별칭을 사용한다. 저장소 루트에서 cargo build -p nova-cli --locked --offline 실행 후 target/debug/nova test examples/v03/19_memory_safety.nova 명령으로 기대 출력을 비교한다. 네이티브 실행에는 저장소에서 지정한 Clang과 링커가 필요하다.

- [01_hello_world.nova](01_hello_world.nova)
- [02_console_input.nova](02_console_input.nova)
- [03_string_processing.nova](03_string_processing.nova)
- [04_unicode_korean.nova](04_unicode_korean.nova)
- [05_numeric_conversion.nova](05_numeric_conversion.nova)
- [06_math_calculator.nova](06_math_calculator.nova)
- [07_array_operations.nova](07_array_operations.nova)
- [08_dynamic_list.nova](08_dynamic_list.nova)
- [09_option_result.nova](09_option_result.nova)
- [10_error_propagation.nova](10_error_propagation.nova)
- [11_defer_cleanup.nova](11_defer_cleanup.nova)
- [12_using_file.nova](12_using_file.nova)
- [13_file_reader.nova](13_file_reader.nova)
- [14_directory_browser.nova](14_directory_browser.nova)
- [15_path_handling.nova](15_path_handling.nova)
- [16_stopwatch.nova](16_stopwatch.nova)
- [17_random_numbers.nova](17_random_numbers.nova)
- [18_generic_collection.nova](18_generic_collection.nova)
- [19_memory_safety.nova](19_memory_safety.nova)
- [20_unit_testing.nova](20_unit_testing.nova)

## 입력을 받는 예제

저장소 루트에서 실행한다. 02는 이름 한 줄을 읽는다. 입력이 끝났으면 guest를 사용한다. 13은 UTF-8 파일을 줄 단위로 읽고 14는 지정한 디렉터리의 항목을 출력한다. 파일이나 디렉터리 인자를 생략하면 사용 안내를 출력한다.

```sh
nova run examples/v03/02_console_input.nova
nova run examples/v03/13_file_reader.nova -- examples/v03/01_hello_world.nova
nova run examples/v03/14_directory_browser.nova -- examples/v03
```

16은 스톱워치를 멈춘 후 값이 유지되는지 확인한다. 17은 같은 시드로 주사위 결과가 재현되는지 확인한다. 20은 기본 제공 testing 모듈로 정수 연산과 변환의 성공 및 실패를 검사한다.

## 전체 검사

Clang과 네이티브 링커를 준비한 뒤 다음 명령으로 debug 및 release 프로필의 출력과 실제 입력 처리를 확인한다.

```sh
cargo test --locked -p nova-cli --test native_profiles -- --ignored v03_examples_match_fixtures_and_real_input
```
