# 표준 API 근거

## 호출 규칙 찾아보기

|목적|API 문서|확인할 제약|
|---|---|---|
|이름 해석과 판본 선택|[Core Prelude와 모듈 경로](STANDARD_LIBRARY.md#81-core-prelude-std-004-a)|기본 판본과 확장 판본, 명시적 선언과 use의 우선순위|
|정수·실수 계산|[수치 타입](STANDARD_LIBRARY.md#phase-6--수치-타입-경계), [Convert](STANDARD_LIBRARY.md#phase-6--convert-숫자-변환), [math](STANDARD_LIBRARY.md#v3-math-b--기본-연산과-삼각함수)|범위 초과, 반올림, NaN|
|텍스트 처리|[string과 StringBuilder](STRING_AND_UNICODE.md), [버퍼 공유](STRING_MEMORY_MODEL.md)|편집 위치는 스칼라 단위, 예약 용량은 바이트 단위|
|배열·뷰·콜백|[Array, List, Span, FixedArray](COLLECTIONS.md#기본-api-범위와-검증)|반환값의 소유권, 뷰의 마지막 사용, 콜백의 캡처 제한|
|키로 저장·교체·삭제|[Map](COLLECTIONS.md#map)|삽입할 때 소유권 이전, 삭제할 때 키 대여|
|실패와 값 부재 처리|[Option과 Result](#74--option과-result-개발-트리), [오류 처리](ERROR_HANDLING.md)|읽기와 이동, 강제 추출의 실패 경로|
|콘솔과 파일 시스템|[콘솔](STANDARD_LIBRARY.md#콘솔-출력), [File](STANDARD_LIBRARY.md#파일-핸들), [Directory](STANDARD_LIBRARY.md#디렉터리), [Path](STANDARD_LIBRARY.md#경로)|EOF, 경로 구분자, 오류 반환|
|시각·경과 시간·난수|[시계](STANDARD_LIBRARY.md#duration과-instant), [난수](STANDARD_LIBRARY.md#시드-기반-난수)|벽시계와 단조 시계 구분, 고정 오프셋, 시드 재현|
|검증과 진단|[testing](STANDARD_LIBRARY.md#testing), [debug](STANDARD_LIBRARY.md#debug)|실패 위치, 명령별 실행 범위|

|기능|상태|구현 경로|시험 경로와 근거|
|---|---|---|---|
|math 기본 연산과 삼각함수|Implemented|stdlib/math.nova, nova_float_math|math_operations, math_float32, runtime_abi 시험|
|math 정수 및 보간 함수|Implemented|crates/nova-driver/src/stdlib/math.nova|math_checked_integers_and_interpolation_boundaries 및 06_math_calculator|
|math 상수 6개|Implemented|crates/nova-driver/src/stdlib/math.nova|CLI 및 네이티브 math_constants 시험|
|모듈 한정 호출|Implemented|nova-driver, nova-hir, nova-resolve|nova-cli/tests/native_profiles.rs의 qualified_module_calls_use_project_definitions|
|Core Prelude 이름 해석|Implemented|crates/nova-resolve/src/lib.rs|nova-driver/tests/modules.rs와 nova-cli/tests/cli.rs의 core_prelude 시험|
|Array.asReadOnlySpan|Implemented|crates/nova-mir/src/validate.rs|crates/nova-cli/tests/cli.rs의 read_only_spans_track_last_use_across_control_flow 통과|
|Option 기본값|Implemented|crates/nova-typecheck/src/sums.rs|crates/nova-cli/tests/cli.rs의 option_defaulting_protects_owned_payloads_and_checks_mutability 통과|
|print, println|Implemented|crates/nova-cli/runtime/stage_a.rs|crates/nova-cli/tests/native_profiles.rs에서 판본별 출력 시험 통과|
|사용자 동등성|Deferred|crates/nova-typecheck/src|crates/nova-cli/tests/cli.rs에서 0.5 계약 후 검증|

그 외 후보는 [요구사항](REQUIREMENTS.md) 7~16절에 있으며 공개 여부 미판정이다.

## STD-005-A · Result 상태 조회

| 수신 타입 | 호출 | 기존 이름 | 반환 |
|---|---|---|---|
| Result<T,E> | isOk() | isSuccess() | bool |
| Result<T,E> | isErr() | isError() | bool |

crates/nova-typecheck/src/primitives.rs에서 같은 SumIsVariant로 해석한다. 읽기 전용이며 payload 이동과 할당이 없다. 시간 O(1). Option 수신자는 N2101, 인수 전달은 N2201이다. crates/nova-cli/tests/cli.rs의 sum_queries_require_a_supported_family_and_zero_arguments 및 examples/v03/09_option_result.nova에서 검사한다.

## 기능별 구현과 검증 범위

다음은 crates/nova-typecheck/src/primitives.rs에서 확인한 기존 처리다. 시험 이름은 별도 표기 외에는 crates/nova-cli/tests/cli.rs 기준이다. 함수군 전체의 검증 상태와 개별 사례를 구분한다.

| 범위 | 상태 | 기존 제공 기능과 확인 근거 | 남은 대조 |
|---|---|---|---|
| STD-005 StringBuilder | Implemented | new, append, appendLine, appendChar, reserve, length, capacity, clone, toString, insert, remove, clear. native_profiles의 unicode_string_builder 시험과 runtime_float의 builder_reuses_reserved_storage_until_shared | [두 호스트 통과](STRING_AND_UNICODE.md) |
| STD-005 문자열 | Implemented | length, byteLength, scalarLength, graphemeLength, isEmpty, isBlank, chars, scalarAt, sliceBytes, bytes, concat, contains, startsWith, endsWith, indexOf, lastIndexOf, count, toUpper, toLower, trim, trimStart, trimEnd, reverse, replace, replaceFirst, repeat, split, lines, splitOnce, join, slice, substring, padLeft, padRight, toString, toUtf8, isValidUtf8, fromUtf8, format. native_profiles의 unicode_string_format_validates_templates_and_borrows_arguments, unicode_string_utf8_owned_roundtrip_and_invalid_bytes, unicode_string_padding_counts_scalars, unicode_string_scalar_ranges_distinguish_bytes_and_counts, unicode_string_join_borrows_fields, unicode_string_split_once_returns_owned_pair, unicode_string_split_and_lines_own_their_fields, unicode_string_replacement_and_repetition, unicode_string_transforms_preserve_clusters, unicode_string_match_positions_and_counts, unicode_string_search_matches_exact_sequences, unicode_string_queries_distinguish_units_and_whitespace 및 utf8_string_methods_use_unsigned_indices_and_direct_read_calls와 tests/graphemes.rs | [두 호스트 통과](STRING_AND_UNICODE.md) |
| V3-NUM | Implemented | Convert::toX 정확 변환, 정수·실수 minValue/maxValue, abs/sign, min/max/clamp, 실수 epsilon, 정수 parseRadix/toRadix, checkedAdd/Sub/Mul/Div, saturatingAdd/Sub/Mul, wrappingAdd/Sub/Mul, countOnes/countZeros, leadingZeros/trailingZeros, rotateLeft/rotateRight, swapBytes, 실수 parse, isNaN, isInfinite, isFinite, floor, ceil, round, trunc, fract. examples/primitives.nova 및 p09_float_failures_precede_tools_and_preserve_existing_output | Windows 및 Linux 각각 네이티브 17건 통과 |
| STD-003 | Implemented | crates/nova-typecheck/src/arrays.rs의 동적 배열과 List. 배열·뷰의 isEmpty, first, last와 Map.isEmpty 및 가변 배열·Span의 set, 배열 및 뷰의 contains, indexOf, lastIndexOf 및 가변 배열·Span의 fill, reverse, sort 및 배열·뷰의 binarySearch, slice, copyTo, any, all, count, find, findLast, take, skip, filter, fold, reduce, map, enumerate, zip, iter 구현. swap은 가변 배열과 Span, push, pop, reserve, clear, shrinkToFit, removeAt, swapRemove, insert, removeRange, extend, insertRange, remove, resize, retain은 가변 배열에 제공. [FixedArray](COLLECTIONS.md)는 스칼라 원소에 11.1 공통 API를 제공하며 iter 뷰에서 함수형 연산을 지원한다. examples/v03/07_array_operations.nova와 08_dynamic_list.nova | 캡처 람다와 이동 전용 원소 순회 |
| V3-IO | Partially Implemented | File.read, write, close와 표준 스트림, flush(). edition_output_separates_streams_and_keeps_legacy_module_newlines 및 file_handles_transfer_ownership_and_report_io_effects | Stdin 텍스트 입력과 EOF는 console_input_utf8_empty_line_eof_and_errors에서 검증. file_path_text_lines_and_binary_roundtrip에서 파일 전체 읽기·쓰기와 오류를 검증. file_path_management_and_cursor에서 파일 관리와 위치 제어 검증. Directory는 directory_operations_and_sorted_entries로 검증. Path는 path_operations_native_separators_and_errors에서 검증. 12_using_file 기대 출력 일치. Linux native-linux 51530176225 통과 |
| V3-TIME | Partially Implemented | Duration 및 Instant는 duration_units_and_instant_elapsed, duration_overflow_is_checked로 검증. Stopwatch는 stopwatch_monotonic_transitions_and_resume에서 검증. UTC 달력은 datetime_utc_calendar_and_full_range_roundtrip에서 검증. 지역 시각과 고정 오프셋은 datetime_offset_roundtrip_and_local_now로 검증. Random.next와 시계 구분. seeded_random_preserves_nominal_state_and_is_pure 및 clock_types_separate_wall_time_from_elapsed_time | random_reproducible_sampling_rejection_and_shuffle에서 거부 표본과 셔플 검증. 시스템 시간대 지원 범위는 STANDARD_LIBRARY.md 참조 |
| STD-004 | Implemented | nova-resolve의 Core Prelude와 모듈 한정 호출. core_prelude_import_priority_and_errors 및 core_prelude_does_not_leak_across_editions | [판본 격리와 우선순위](STANDARD_LIBRARY.md#81-core-prelude-std-004-a) |

## 7.4 · Option과 Result 개발 트리

[자원 관리 C~G](RESOURCE_MANAGEMENT.md)의 구현 범위다. [예제 09](../../examples/v03/09_option_result.nova)와 [CLI 시험](../../crates/nova-cli/tests/cli.rs)을 함께 본다. 표의 각 행은 같은 동작을 묶으며 별칭은 추가 항목으로 세지 않는다.

|구분|Option<T> · 11개|Result<T,E> · 13개|
|---|---|---|
|조회|isSome, isNone|isOk, isErr|
|강제 추출|unwrap, expect|unwrap, unwrapErr, expect|
|기본값|unwrapOr, unwrapOrElse|unwrapOr, unwrapOrElse|
|변환|map, filter|map, mapErr|
|연속 처리|andThen, orElse|andThen, orElse|
|다른 계열로 전환|okOr|ok, err|

강제 추출 실패는 abort다. 복구에는 match나 기본값 API를 사용한다. unwrapOrElse는 두 계열 모두 인수 없는 함수를 받는다. Result.orElse는 오류를 읽는 함수를 받는다. 이 표는 개발 트리의 구현 근거이며 임의의 캡처 클로저, noPanic 보장 또는 출시 승인까지 포함하지 않는다.

## Phase 5.5 · UTF-8 문자열 편집

구현 및 네이티브 검증 완료 · [string 수정 12종, capacity, clone, toStringBuilder](STRING_AND_UNICODE.md). 기존 Builder API 유지.

## Core Prelude · 확장 모드

[assert(bool), panic(string)](STANDARD_LIBRARY.md)은 이름 탐색에서 명시적 선언과 use 뒤에 적용한다. core_prelude_import_priority_and_errors, core_prelude_does_not_leak_across_editions, panic_is_contextual_only_for_extended_sources_and_packages 및 core_assert_and_panic_report_the_original_call로 검증했다. 새 assert 실패 사유 코드 14는 동봉 런타임에서 assertion failed로 출력한다.
