# Phase 11 · 개발 생산성 검증

[요구사항 15절](REQUIREMENTS.md)의 후보별로 기존 언어 기능을 재사용한 범위와 0.3에서 추가한 진단을 함께 정리한다. 시험 이름은 [명령행 시험](../../crates/nova-cli/tests/cli.rs)과 [네이티브 시험](../../crates/nova-cli/tests/native_profiles.rs)을 기준으로 한다.

| 번호 | 지원 범위 | 검증 |
|---|---|---|
| 1 | 제네릭 타입 별칭, 선언 모듈의 이름 해석, 제약 유지 | generic_aliases_expand_in_declaration_scope_and_preserve_constraints에서 잘못된 인수와 순환도 거부 |
| 2, 3 | iter() 순회 및 enumerate()의 인덱스와 값 | productivity_alias_const_and_enumerated_destructuring, collection_iter_handles_loop_control_nested_views_and_owned_items |
| 4, 5, 6 | unused-result와 unused-return 경고, 명시적으로 무시할 때 기존 밑줄 접두사 바인딩 사용 | lint_discarded_calls_distinguishes_result_unit_and_explicit_bindings, lint_deduplicates_discarded_calls_across_generic_instances |
| 7 | 쓰기나 가변 대여가 없는 var 경고 | lint_unnecessary_var_respects_assignments_change_and_mutable_views |
| 8 | 확정적으로 종료하는 문장 뒤 첫 도달 불가능 문장 경고 | lint_unreachable_reports_first_statement_after_each_definite_exit |
| 9, 10 | 중복 패턴은 N3102와 덮는 패턴 위치, 빠진 분기는 N3101과 누락 사례를 표시 | productivity_match_diagnostics_identify_covered_and_missing_cases |
| 11, 12 | 기존 구조 분해와 컴파일 타임 상수 계산을 결합하고 산술의 경계를 검사 | productivity_alias_const_and_enumerated_destructuring, const_exponents_and_shift_bounds_are_checked, p28_const_destructuring_checks_and_invalid_guards_gate_before_native_tools |
| 13 | 임시 값의 불필요한 내장 clone을 경고한다. 모든 복사의 필요성을 추론하지는 않는다 | lint_redundant_clone_checks_builtin_collection_and_string_results, lint_redundant_clone_preserves_named_owners_and_user_methods |
| 14, 15 | Duration과 Timestamp의 보간, 직접 출력, toString | time_display_interpolation_output_and_conversion에서 ns, ms 단위와 변환 결과를 확인 |

## 실행 예제

~~~nova
// nova: 0.2
type Rows<T> = Array<T>
const (base, step) = (2*3, 1+2)
func main(){
    let rows:Rows<int> = [base, base+step]
    let indexed = rows.enumerate()
    for pair in indexed.iter(){
        let (i, value) = pair
        println($"{i}={value}")
    }
}
~~~

첫 줄은 0=6, 둘째 줄은 1=9다. enumerate는 인덱스와 값을 담은 배열을 만들고 iter는 그 배열을 읽기 전용으로 빌린다. [컬렉션 소유권](COLLECTIONS.md)과 [경고 정책](LINT.md)을 참고한다.
