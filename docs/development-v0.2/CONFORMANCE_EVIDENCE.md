# 0.2 검사 근거

## 정수 비트 연산

Windows x64에서 cargo test --workspace --locked --offline --no-fail-fast 실행 결과 901건 통과. 최초 권한 제한으로 하드 링크와 정션 검사 3건이 실패해 권한을 갖춘 환경에서 전체 재실행했다. 이후 포매터의 시프트 공백 수정을 포함한 nova-cli format 테스트 6건과 cargo clippy --workspace --all-targets --locked --offline -- -D warnings 통과.

- cli의 integer_masks_are_checked_in_constants_and_runtime_expressions는 상수, 줄바꿈, 혼합 우선순위 및 부적합한 피연산자 진단을 검사한다.
- native_profiles의 generated_programs_preserve_observable_behavior_across_formatting_and_profiles는 Windows LLVM 21.1.8에서 원본과 포맷 결과, 두 프로필, uint8 비트 절단, signed 오른쪽 이동, 중첩 제네릭, -1과 32의 양방향 int 시프트 차단을 확인했다. 재실행은 NOVA_CLANG 설정 후 cargo test -p nova-cli --test native_profiles generated_programs -- --ignored.
- Linux, 전체 네이티브, 안전성 도구, 성능 비교, 설치 및 §17의 15개 통합 조건은 이 기록에서 통과로 처리하지 않는다.
## 원시 문자열

nova-lexer의 raw_multiline_strings_preserve_bytes_and_delimiter_depth는 경로, CRLF, 유니코드, 구분자 깊이와 닫기 오류를 확인했다. Windows native_profiles의 원본 및 포맷 후 Debug와 Release 실행에서 역슬래시, 중괄호, 여러 줄 JSON과 CRLF 출력을 대조했다.

## 복합 대입

Windows 네이티브 두 프로필에서 mark(0), mark(4)의 호출 순서와 횟수, 산술 및 비트 복합 대입 10종의 결과를 확인했다. CLI의 compound_assignments_enforce_type_and_exclusive_access에서 불변 대상, 불리언 및 타입 불일치, 분리된 기호, 변수와 배열 원소의 재변경을 거부했다.

## 거듭제곱

const_exponents_and_shift_bounds_are_checked 8개 입력과 Windows native_profiles 두 프로필에서 오른쪽 결합, 전위 부호, 0의 0제곱, **=, 음수 실수 지수, 불법 지수, 정수 오버플로를 검사했다. Clippy 통과.

## 증감

Windows에서 update_edition_preserves_legacy_unary_and_rejects_invalid_places와 native_profiles 통과. 인덱스 호출 한 번, 배열 전후위 및 지역 변수 증감, 이전 소스의 중첩 단항 호환성을 검사했다. 추가로 필드, 2차원 배열과 i++ + ++i를 조합한 로컬 프로그램에서 두 프로필 모두 5 6 5 5 8 5를 출력했다.

## 조건식

conditional_values_check_both_arms_and_track_possible_moves에서 조건 타입, 분기 타입, 누락된 식과 배열 이동을 검사했다. Windows native_profiles의 원본 및 포맷 후 두 프로필에서 상수식의 미선택 0 나누기, 중첩 분기의 호출 횟수와 문자열 값을 검사했다.

## Option 기본값

Windows native_profiles에서 Some과 None, 연속 ??= 및 오른쪽 결합 시 호출 횟수를 확인했다. option_defaulting_protects_owned_payloads_and_checks_mutability는 잘못된 대상 및 타입, 배열 원소 갱신과 소유 Option 재사용을 검사한다. 로컬 두 프로필에서 Option<Array<int>>와 Option<string>의 결과를 확인했다.

## 안전한 필드 접근과 파서 호환성

Windows x64 MSVC에서 전체 워크스페이스 909건, native_profiles 2건과 Clippy를 통과했다. safe_field_requires_visible_copy_payload_and_option과 네이티브 Some/None → ?.x → ?? 조합에서 미선택 함수 호출 부재를 검사했다. 이전 CI의 x+=1 오류 회귀를 해소하기 위해 0.1 parse와 0.2 parse_v02를 분리했다. unsupported_assignment_and_jump_forms_preserve_later_functions 원본 테스트도 통과했다.

## 출력 스트림

Windows native_profiles 3건 및 Clippy 통과. edition_output_separates_streams_and_keeps_legacy_module_newlines에서 같은 실행 파일 안의 0.1 모듈과 0.2 소스를 조합했다. Debug와 Release 모두 stdout과 stderr를 각각 UTF-8 바이트로 대조했다.

## 프로젝트 생성 및 버전 선택

edition_change_invalidates_cached_tokens_and_lowered_module에서 동일 파일의 0.1과 0.2 분석 결과를 분리했다. scaffold_templates_check_offline_and_never_overwrite_sources는 5개 템플릿의 오프라인 검사와 기존 파일 보존을 검사한다. Windows에서 생성된 console 실행과 test 및 package 테스트가 통과했다. c-abi는 소스 검사까지 실행했다.

## 자동 수정

fix_previews_and_migrates_only_resolved_print_calls에서 파일 미변경, 미리보기와 실제 결과 일치, 반복 실행, 이름 충돌 시 원본 보존 및 기존 단항 부호의 의미 보존을 검사했다. Clippy 통과.

## 의존성 관리

dependency_cli_validates_before_writing_and_keeps_pins_and_comments와 removing_dependency_preserves_comment_and_newline_style에서 오프라인 경로 추가, 잘못된 리비전, 순환, 중복, 제거, 주석, 잠금 파일 재검증을 확인했다. Clippy 통과. 새 CLI로 원격 Git을 내려받는 검사는 미실행이다.

## 변경 감지

watch_recovers_after_a_source_edit_and_ignores_build_outputs는 생성 파일 무시와 첫 오류 이후 편집에 따른 재검사를 확인했다. Windows에서 새 콘솔 프로젝트로 watch --runs 1 build, run, test를 실행했다. Clippy 통과.

## 오류 설명

explain_covers_diagnostic_registry_and_all_examples_compile에서 0.1 진단 목록 45개와 제공 예제 32개를 검사했다. typo_suggestions_are_scoped_unambiguous_and_not_machine_applicable에서 한글, 삽입, 삭제, 인접 전치, 후보 중복과 가시 범위를 검증했다. Clippy 통과.

## 편집기 심벌과 빠른 수정

0697a49 Windows 전체 테스트 917개 통과. 심벌 및 빠른 수정 추가 후 nova-cli LSP 테스트 20개와 전체 Clippy 통과. symbols_search_open_buffers_and_closed_files_in_utf16은 미저장 편집과 닫힌 파일, quick_fix_is_versioned_range_scoped_and_requires_selection은 UTF-16, 버전과 종류 필터를 검증한다.


## 명시적 문자열 보간

explicit_interpolation_is_lossless_and_versioned에서 중첩, 이스케이프, 원문 보존 및 0.1 거부를 확인했다. Windows Clang 21.1.8 native_profiles 3건과 전체 Clippy 통과. generated_programs_preserve_observable_behavior_across_formatting_and_profiles에서 mark(8), mark(9) 출력 후 {9} 9와 {ok}를 확인한다.

## LANG-005 및 TEST-001 · Windows x64

0575402 이후 정수 포맷과 이관 변경을 함께 검증했다. cargo test --workspace --locked --offline --no-fail-fast 기본 922건, cargo clippy --workspace --locked --offline --all-targets -- -D warnings 통과. Clang 21.1.8에서 cargo test -p nova-cli --test native_profiles -- --ignored 4건과 cargo test -p nova-cli --test native foreign_c_ -- --ignored 2건 통과.

- explicit_integer_format_follows_the_complete_expression은 삼항·이름 인수 콜론과 잘못된 폭 뒤 복구를, padded_interpolation_checks_edition_type_and_width는 판본·타입 오류와 raw 보존을 확인한다.
- generated_programs_preserve_observable_behavior_across_formatting_and_profiles에서 int8 음수, uint8, int64 최솟값, uint64 최댓값, 64자리 0, 부작용 호출과 선택 분기를 비교했다. 할당 횟수의 실측은 별도다.
- manifest_edition_cache_and_migration_preserve_program_output은 두 모듈의 구판 개행, 판본 변경 시 캐시 miss, 파일별 이관 두 번과 이관 전후 출력 일치, manifest 내 포맷을 확인한다. fix_previews_and_migrates_only_resolved_print_calls는 별도 함수 안의 동명 변수와 실제 호출 가로채기를 구별한다.
- 로컬 bench-bf8d08b의 Nova 0.1.0 ABI 2로 int64 최솟값을 출력하는 IR을 만들고 Clang O0/O2 객체를 새 stage_a.rs와 연결했다. 두 번 모두 old -9223372036854775808 출력과 정상 종료를 확인했다. 역방향 링크나 모든 심벌, Linux까지 검증한 것은 아니다.

## 5fc3f26 이후 · 판본별 회귀 조건

Windows x64, Clang 21.1.8에서 cargo test -p nova-cli --test native_profiles -- --ignored 4건을 다시 통과했다. generated_programs_preserve_observable_behavior_across_formatting_and_profiles의 debug/release 실행에서 배열 전후위 인덱스 함수별 출력 1회, 이전 값 및 갱신 값, 음수와 배열 길이 인덱스의 접근 범위, 최대 int 증감의 오버플로 위치를 확인했다. 시프트 양방향에 대해 -1 및 32의 오류 span을 검사했다. Option 기본값과 ??=의 부작용 출력도 같은 시험에서 비교한다.

cargo test -p nova-cli --test cli only_line_output 신규 1건에서 빈 print/eprint의 N2201과 println/eprintln 성공을 확인했다. 전체 Clippy 통과. 앞선 기본 회귀에 포함된 update_edition_preserves_legacy_unary_and_rejects_invalid_places, quick_fix_is_versioned_range_scoped_and_requires_selection, dependency_cli_validates_before_writing_and_keeps_pins_and_comments에서 불변 갱신 거부·버전 있는 편집·실패 시 manifest 보존을 각각 확인했다. 체크리스트의 체크는 해당 한정 조건만 나타낸다.

## LANG-004 · 중첩 보간과 할당 검증

Windows x64에서 cargo test --workspace --locked --offline --no-fail-fast 925건, 전체 Clippy, cargo test -p nova-cli --test native_profiles --locked --offline -- --ignored 4건 통과. explicit_interpolation_has_bounded_nesting_with_widths는 3단계 정상, 2,000단계 제한 진단과 span을 확인한다. generated_programs_preserve_observable_behavior_across_formatting_and_profiles는 중첩 보간에서 mark(5), mark(6), mark(7) 순서 및 한글, 이모지, CRLF와 LF, 줄 끝 공백과 따옴표가 섞인 raw 출력 바이트를 포맷 전후와 debug/release에서 대조한다. 한 식에 정수 18개와 폭 지정을 섞어 예산 초과 경로도 실행한다. integer_interpolation_reuses_only_non_overlapping_digit_slots는 0.2에서 5회 변환에 2칸 재사용, 구판에서 기존 호출 유지를 검사한다. [측정 결과](PERFORMANCE.md)를 참고한다.

## TEST-001 · 87557f3 이후 모듈 이관

Windows x64 전체 오프라인 테스트 926건, Clippy, Clang 21.1.8 native_profiles 4건 통과. module_migration_preflights_all_calls_and_leaves_dependencies_untouched는 충돌 시 두 파일 모두 유지, BOM·CRLF, 미리보기, 재적용, 미사용 모듈과 외부 의존 보존을 검사한다. manifest_edition_cache_and_migration_preserve_program_output에서 ++x와 --x의 구판 단항식, print의 LF가 유지되고 두 번 적용한 소스가 일치한다. 0.2 실행 뒤 기존 소스 및 manifest 스냅샷을 복원해 구판 결과도 대조했다. batch_recovers_earlier_files_and_preserves_external_edits는 저장 도중 실패 복구를 검사한다. 임의의 다른 타깃이나 모든 하위 의존 패키지의 자동 이관은 지원 범위에 포함하지 않는다.

## 실용 예제와 출력 호환 · a579a21 후속

Windows x64 MSVC와 네트워크를 차단한 Linux x64 GNU 컨테이너에서 Clang 21.1.8로 cargo test --locked --offline -p nova-cli --test native_profiles -- --ignored 5건을 각각 통과했다. productivity_examples_match_their_golden_output은 [실용 예제 19개](../../examples/v02/README.md)를 debug/release에서 실행한다. C 연동은 각 호스트의 C 런타임, 패키지는 임시 복사본의 실제 manifest를 사용한다. 파일 처리기는 여러 번 읽어야 하는 UTF-8 입력의 바이트 수를 비교한다.

게임 시뮬레이션에서 Component 제약과 strength 특수화, Inventory로의 배열 소유권 이동, Entity 변경과 종료 상태를 대조했다. 객체 연산자·상속·Property는 지원 근거로 삼지 않는다. [성능 비교](PERFORMANCE.md)와 실행 파일 크기 재연결 시험을 별도 기록했다.

## 통합 시험 8·11·14

- iterable_list_closures_enforce_ownership_and_callback_boundaries는 이동한 List 재사용(N4101)과 비캡처 방문자를 검사한다. 내장 forEach가 순회하는 변수와 방문자가 change로 캡처한 변수의 선언이 같으면 N4201 한 건으로 순회 위치와 빌림 시작 위치를 표시한다. visit 이름 인자, 괄호와 불변 콜백 별칭을 추적한다. 제네릭 walk가 인자로 받은 컬렉션과 방문자를 직접 forEach에 전달할 때도 호출부 인자를 선언에 맞춰 검사한다. 다른 컬렉션을 change로 캡처하면 N4201을 내지 않으며 해당 변경 캡처는 N1102로 거부된다.
- captured_array_visitors_check_callback_types_and_reject_receiver_changes와 [실행 예제](../../examples/v02/captured_visits.nova)는 스칼라 원소의 Array와 List에 직접 호출하는 forEach를 다룬다. 일반 클로저 호출로 변환해 컬렉션을 한 번만 평가하고 순회 동안 빌린다. 외부 값 읽기와 별도 스칼라 변수의 change를 지원한다. 잘못된 키 타입과 반환형은 N2101, 순회 대상의 change는 N4201이다. 빈 배열은 방문자를 호출하지 않는다. 이 경로는 take 캡처를 지원하지 않는다.
- captured_generic_visitors_recheck_signatures_and_borrows와 [제네릭 순회 예제](../../examples/v02/generic_visits.nova)는 Iterable 제약이 있는 walk와 relay를 통해 스칼라 읽기·변경 캡처를 전달한다. 컬렉션에서 키와 값 타입을 추론해 구체화한 뒤, 실제 콜백의 인자와 결과를 다시 검사한다. List, ReadOnlySpan 부분 구간, Span과 Map에서 실행하며 이름 인자 순서 변경, 두 단계 전달, 같은 함수의 서로 다른 캡처도 검사한다. 키·결과 타입 불일치는 N2101, 변경 빌림 중 읽기와 순회 대상 변경은 N4201이다. 중간 별칭의 충돌 진단이 해당 경로의 실행 지원을 뜻하지는 않는다.
- [재귀 순회](../../examples/v02/recursive_visits.nova)는 같은 구체화 함수의 같은 매개변수로 방문자를 다시 넘긴다. 호출마다 현재 함수가 받은 스칼라 값을 읽거나 변경할 수 있도록 다시 빌린다. recursive_visitor_calls_its_own_lifted_body는 MIR에서 최초 호출과 재귀 호출의 대상이 같은지 검사한다. recursive_visitors_reuse_the_lifted_callback_and_preserve_loans는 위치 인자, 순서가 바뀐 이름 인자 및 N2101과 N4201을 확인한다. 호출이나 순회 없이 자기 자신에게 콜백을 넘기기만 하는 경우는 기존 N1102를 유지한다. 이 검사는 재귀 종료를 증명하지 않는다. 처음 방문한 함수의 다른 매개변수로 돌아가는 전달과 take 캡처는 지원하지 않는다.
- [상호 재귀 순회](../../examples/v02/mutual_visits.nova)는 서로 다른 두 함수에 스칼라 읽기·변경 캡처를 전달한다. 중간 매개변수의 이름과 위치가 달라도 처음 방문한 구체화 함수의 같은 매개변수로 돌아오면 기존 본문을 다시 호출한다. mutual_visitor_cycle_reuses_each_lifted_function은 세 함수의 MIR 호출 대상이 A → B → C → A로 연결되는지 확인한다. mutual_visitors_require_a_real_use_and_preserve_capture_loans는 실제 사용 없는 순환(N1102), 서명 불일치(N2101), 순회 대상 변경과 빌림 중 읽기(N4201)를 검사한다. 새 본문을 따라가는 분석 깊이 제한 32는 유지한다.
- captured_map_visitors_check_types_and_loans와 [Map 예제](../../examples/v02/map_visits.nova)는 직접 forEach 호출에서 스칼라 값을 읽고 별도 스칼라 변수를 변경한다. 키와 값은 Map에서 허용하는 스칼라 또는 문자열이다. 기존 nova_map_next로 순회하며 키와 값은 빌려서 전달한다. 순서에 의존하지 않는 합계로 빈 Map, 삭제, 교체, 반복 호출을 검사한다. 순회 대상 변경과 변경 캡처의 중간 읽기는 N4201이고, 잘못된 키 타입은 N2101이다. map_iteration_rejects_reordered_capture_parameters는 같은 타입인 두 캡처의 순서를 바꾼 MIR도 거부하는지 확인한다.
- captured_span_visitors_keep_owner_and_named_capture_loans_live와 [구간 예제](../../examples/v02/span_visits.nova)는 스칼라 원소의 Span과 ReadOnlySpan에서도 직접 forEach에 캡처 방문자를 전달한다. 부분 구간의 인덱스는 0부터 시작하고 빈 구간에서는 방문자를 호출하지 않는다. 방문자가 change로 빌린 합계는 마지막 호출 뒤에 읽는다. 위치 인자와 visit 이름 인자를 섞어도 방문자의 마지막 사용 전 합계를 읽거나 구간의 마지막 사용 전 원본을 변경하면 N4201을 보고한다.
- forwarded_visitor_requires_a_real_traversal_and_indexed_contract는 함수 이름을 scan으로 바꿔도 같은 충돌을 찾는지 확인한다. 본문에 순회가 없거나 별도 Custom 인터페이스를 사용하면 충돌로 분류하지 않는다. 이 검사는 타입 추론 실패 시 진단만 구체화한다.
- forwarded_visitor_tracks_pairs_across_generic_calls_and_cycles는 chain → relay → walk → forEach 경로를 검사한다. 각 제네릭 함수가 Iterable 제약을 가진 읽기 매개변수와 방문자 매개변수를 직접 전달하면, 인자 순서가 달라도 같은 호출의 두 인자만 연결한다. 재귀 경로에서 이미 방문한 쌍은 건너뛴다. 서로 다른 호출의 인자를 결합하거나 중복 이름 인자를 유효한 전달로 해석하지 않는다. 전달 관계 탐색은 262,144회까지 수행하며 한도에 도달하면 미확인 경로에는 기존 오류가 남는다.
- forwarded_visitor_follows_immutable_aliases_and_optional_arguments는 중간 함수와 forEach 호출부에서 방문자를 let에 담아 전달하는 경우를 검사한다. 괄호와 연속된 불변 별칭은 원래 방문자 매개변수까지 추적한다. 기본값이 있는 인자는 생략할 수 있다. 필수 인자 누락, 다른 방문자 전달, 재할당 가능한 var는 같은 충돌로 분류하지 않는다. 캡처가 없는 정상 호출도 확인한다. 컬렉션을 지역 변수에 복사하면 원래 컬렉션과 같다고 가정하지 않는다.
- edition_output_fallback_respects_package_aliases_and_failed_imports는 0.2 패키지의 명시 import 우선순위, 별칭, 지역 가림(N2101), 실패한 import(N2001)를 검사한다. 자동 제공 범위는 print와 println이다.
- runtime_preserves_v01_exports_and_only_declared_additions는 v0.1.0(bf8d08b)의 crates/nova-cli/runtime/stage_a.rs를 rustc --edition=2021 --crate-type=lib --emit=llvm-ir -Cpanic=abort -Copt-level=0 으로 컴파일한 nova_* 함수 정의 97개의 반환형과 인자형을 기준으로 삼는다. 추가 허용 함수는 nova_output과 nova_format_padded다. 포인터가 가리키는 데이터의 배치와 호출 동작은 이 비교로 확인할 수 없다.
