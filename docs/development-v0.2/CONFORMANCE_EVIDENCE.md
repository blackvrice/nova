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
