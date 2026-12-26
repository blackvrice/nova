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

## 통합 프로젝트

아래 경로는 저장소 루트를 기준으로 한다. 출력 파일이 있으면 덮어쓴다. 입력과 출력에는 서로 다른 파일을 지정한다. 경로 문자열만 비교하므로 같은 파일을 가리키는 별칭이나 링크는 피한다.

### A. [한 줄 계산기](projects/calculator.nova)

`nova run examples/v03/projects/calculator.nova` 실행 후 `3 hypot 4`를 입력하면 5를 출력한다. 수와 연산자 사이는 공백 한 칸으로 구분한다. 사칙연산과 hypot을 지원하고 잘못된 숫자, 0으로 나누기, 비유한 결과를 구분한다.

### B. [텍스트 분석기](projects/text_analyzer.nova)

`nova run examples/v03/projects/text_analyzer.nova -- input.txt output.txt Nova nova`는 UTF-8 입력에서 Nova를 nova로 바꿔 저장한다. 원본의 줄 수, 줄바꿈을 포함한 유니코드 스칼라 수 및 일치 횟수를 출력한다.

### C. [성적 관리](projects/grades.nova)

`nova run examples/v03/projects/grades.nova -- scores.csv ranked.csv`는 한 줄에 학생 번호와 점수를 쉼표로 구분한 파일을 읽는다. 헤더나 따옴표 없는 두 정수만 허용한다. 학생 번호는 양수, 점수는 0~100이다. 소규모 학급용으로 삽입 정렬을 사용한다. 동점은 입력 순서를 유지한다. 출력 파일을 다음 실행의 입력으로 사용할 수 있다.

```csv
1,60
2,90
3,90
```

위 입력에서는 2, 3, 1 순으로 저장하고 학생 수 3명, 평균 80점, 최고 90점을 출력한다.

### D. [탐험 시뮬레이션](projects/expedition.nova)

`nova run examples/v03/projects/expedition.nova`는 시드 42로 이동 비용을 정하고 남은 에너지가 부족하면 배낭에서 보급품을 꺼낸다. 마지막에 이동 거리, 남은 보급품 수와 소요 시간을 출력한다. 같은 시드로 반복할 때 시간은 달라질 수 있다.

### 프로젝트 실행 검사

`cargo test --locked -p nova-cli --test native_profiles -- --ignored v03_projects_process_real_data`로 임시 폴더에서 두 빌드의 실행 결과와 저장 파일을 검사한다.
