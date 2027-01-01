# 진행 기록 및 갱신 규칙

88828cf 기준 저장소 대조와 Windows 검증, 0.1/0.2 결산, 원장과 버전 계획을 작성했다. 이 기록은 기능 구현 완료를 뜻하지 않는다. 다음 착수점은 [0.2 선행 시험](versions/v0.2.0/TASKS.md)의 V2-TEST-001-A다.

1. 시작 전 [원장](FEATURE_MATRIX.md)의 ID를 유지하고 설계 승인과 담당 Task를 연결한다. 분석 중에는 기존 상태를 유지하며 착수 사실을 이곳에 적는다. 구현 일부가 들어오면 PARTIAL, 코드만 완료하면 IMPLEMENTED다.
2. 같은 변경에 테스트 이름, 명령, SHA, 호스트, 결과와 미실행 범위를 남긴다. 완료 조건을 입증한 범위만 VERIFIED로 바꾸고 체크리스트를 갱신한다.
3. 설계를 바꾸면 DECISIONS에 선택지와 호환 근거를 추가한다. 이관은 원 ID의 목표를 이동하고 양쪽 버전 기록과 직접 선행·후속, Mermaid를 함께 변경한다. 새 의미에는 새 ID를 쓴다.
4. 부채는 재현 사례와 해결 커밋을 연결한다. 릴리스 때 판본별 완료 보고와 변경 이력에 추가·제거·미해결·이관·승인을 기록한다. 문서에는 ID를 참조하고 상태는 원장에서만 편집한다.
5. 병합 전 상대 링크, ID 유일성, 양방향 간선, 순환, 버전 역행, 판본별 P0와 Task 대응을 재검사한다. 기능이 바뀐 SHA와 문서만 바뀐 SHA를 구분한다.

## 작성 시점 검증

로컬에서 Markdown 상대 경로의 존재, 10개 판본의 21절, 53개 기능의 ID와 이름 유일성, 81개 직접 간선의 역참조·버전 순서·Mermaid 대응, 깊이 우선 순회의 순환 여부, 32개 주요 작업 카드와 판본별 필수 체크리스트 대응을 점검했다. 0.2의 세부 작업은 상위 카드에 포함한다. 의미 충돌은 판본 선택, 객체 소유권, 배열 구분, import 우선순위와 출시 게이트를 수동 대조했다. 외부 URL의 장기 가용성과 미래 사양의 무모순을 보장하는 검사는 아니다.

## 0575402 이후 · LANG-005, TEST-001

정수 최소 폭과 두 모듈 이관을 [실행 증거](../development-v0.2/CONFORMANCE_EVIDENCE.md)에 기록했다. 구판의 print를 바꿀 때 다른 모듈의 내장 println까지 사용자 충돌로 보던 문제를 수정했다. 변경 후 호출별 바인딩을 검증한다. 원안 통합 7·13·14·15의 증거를 보강했다. 0.2 출시 전 통합표의 미검증 조합과 플랫폼별 검증 및 성능 확인이 남았다. 다음은 [시험표](versions/v0.2.0/TEST_PLAN.md)의 배열 인덱스 전후위 갱신과 실패 경로다.

## 5fc3f26 후속 · 통합 2번과 오류 위치

인덱스 단일 평가와 실패 위치, 시프트 위치 및 출력 인수 검사를 보강했다. [증거](../development-v0.2/CONFORMANCE_EVIDENCE.md)와 [출시표](versions/v0.2.0/RELEASE_CHECKLIST.md)를 연결했다. TEST-001은 패키지 전체 자동 이관 및 원안의 이관 승인으로 확대 해석하지 않는다. 다음 검증은 LANG-004의 raw 바이트와 중첩식, 성능·플랫폼 비교다.

## dd74a91 이후 · LANG-004

[중첩 및 raw 증거](../development-v0.2/CONFORMANCE_EVIDENCE.md)와 [할당 비교](../development-v0.2/PERFORMANCE.md)를 기록했다. 0.2 일반 정수 보간에서 임시 공간을 재사용한다. TEST-001에서 기존 연속 부호와 개행을 포함한 복귀 시험을 이어 간다.

## 87557f3 후속 · TEST-001

선택한 타깃에 --include-modules 이관과 미리보기를 추가했다. [호환 검증](../development-v0.2/CONFORMANCE_EVIDENCE.md) 결과는 대상 파일 재적용 및 출력 보존에 한정한다. 남은 출시는 플랫폼별 성능 검토, 통합 15건의 미완료 항목 및 이관 결정, 공통 승인 조건에 달려 있다.

## a579a21 이후 · 실용 예제와 성능

[12개 실용 예제](../../examples/v02/README.md)를 Windows와 Linux에서 실행하고 [플랫폼별 비교](../../tools/tests/baselines/a579a21/README.md)를 기록했다. 0.1 표준 출력 전용 경로를 복원해 관측된 실행 파일 크기 증가의 주원인을 줄였다. 재검토되지 않은 시간 지표 및 Windows의 잔여 크기 차이, 기존 통합 시험 15건 중 미구현 조합은 계속 열려 있다.

## 0.2 통합 시험 8·11·14

a61650d에 [회귀 시험 3건](../development-v0.2/CONFORMANCE_EVIDENCE.md)과 list_visits 예제를 추가했다. Windows x64에서 cargo test --workspace --offline --locked --no-fail-fast 929건 통과, cargo fmt --all -- --check 및 cargo clippy --workspace --offline --locked --all-targets -- -D warnings 통과. Linux x64에서는 nova-cli의 runtime_abi runtime_preserves와 cli의 iterable_list_closures, edition_output_fallback을 선택 실행해 모두 통과했다. 양쪽에서 Clang 21.1.8로 cargo test --locked --offline -p nova-cli --test native_profiles -- --ignored 5건씩 통과했다. Linux 전체 테스트와 성능 재측정은 이번 실행에서 제외했다.

## 0.2 통합 시험 8의 순회 충돌 진단

07eee00 기반으로 내장 forEach에서 같은 변수의 change 캡처를 추적하고 중복 타입 오류 없이 N4201을 표시한다. iterable_list_closures_enforce_ownership_and_callback_boundaries에 이름 인자, 불변 별칭, 다른 컬렉션과 제네릭 전달 대조군을 추가했다. Windows x64에서 cargo test --workspace --locked --offline --no-fail-fast 929건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --locked --offline -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli iterable_list_closures 및 cargo test -p nova-typecheck --locked --offline 합계 224건 통과. Linux 전체 및 성능 시험은 실행하지 않았다.

## 0.2 통합 시험 8의 제네릭 순회 충돌 진단

d4875c3 기반으로 Iterable 제약을 확인하고 한 단계 전달되는 방문자와 수신자를 선언별로 연결했다. iterable_list_closures_enforce_ownership_and_callback_boundaries와 forwarded_visitor_requires_a_real_traversal_and_indexed_contract에서 순서가 바뀐 이름 인자, 별칭, 다른 컬렉션, 빈 본문과 별도 인터페이스를 검사했다. Windows x64에서 cargo test --workspace --locked --offline --no-fail-fast 930건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --locked --offline -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor 및 cargo test -p nova-typecheck --locked --offline 합계 225건 통과. Linux 전체와 성능 시험은 실행하지 않았다.

## 0.2 통합 시험 8의 다단계 전달

5bf883e 기반으로 제네릭 함수 사이에서 같은 호출의 순회 대상과 방문자를 함께 추적한다. forwarded_visitor_tracks_pairs_across_generic_calls_and_cycles는 3단계 전달, 재귀, 호출 간 혼동과 중복 이름 인자를 검사한다. Windows x64에서 생성한 128단계 전달 사례도 nova check로 N4201 한 건을 확인했다. cargo test --workspace --locked --offline --no-fail-fast 931건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --locked --offline -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor 및 cargo test -p nova-typecheck --locked --offline 합계 226건 통과. Linux 전체 및 성능 시험은 이번 실행에서 제외했다.

## 0.2 통합 시험 8의 중간 콜백 별칭

19e1730 기반으로 forwarded_visitor_follows_immutable_aliases_and_optional_arguments에서 기존 N1102를 재현하고 불변 방문자 별칭 및 선택 인자 생략 시 N4201을 확인했다. 캡처 없는 정상 사례는 Windows에서 별도로 실행해 1과 2의 순차 출력을 확인했다. 첫 전체 실행에서 재사용된 프로세스 번호 때문에 기존 출력과 충돌한 CLI 시험 2건은 새 폴더를 원자적으로 생성하도록 수정했다.

Windows x64 재실행에서 cargo test --workspace --locked --offline --no-fail-fast 932건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --locked --offline -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor clean_does_not_resolve emit_ir_executable 및 cargo test -p nova-typecheck --locked --offline 합계 229건 통과. Linux 전체 및 성능 시험은 이번 실행에서 제외했다.

## 0.2 통합 시험 8의 캡처 방문자 실행

13e5818 기반으로 스칼라 Array와 List의 직접 forEach를 타입이 지정된 순회 함수로 변환하고 기존 콜백 호출 검사를 적용했다. captured_array_visitors_check_callback_types_and_reject_receiver_changes에서 정상 호출과 잘못된 서명, 순회 대상 변경을 확인했다. captured_visits 예제는 외부 배수 읽기, 합계 변경, 반복 호출 및 빈 배열을 검증한다. Windows 별도 실행에서 12가지 원소 타입과 순회 대상 함수의 1회 평가를 확인했다.

Windows x64에서 cargo test --workspace --offline --locked --no-fail-fast 933건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --offline --locked -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor captured_array_visitors 및 cargo test -p nova-typecheck -p nova-hir --locked --offline 합계 284건 통과. 양쪽에서 Clang 21.1.8로 cargo test -p nova-cli --test native_profiles --offline --locked -- --ignored 5건씩 통과했다. Linux 전체와 성능 시험은 이번 실행에서 제외했다.

## 0.2 통합 시험 8의 구간 방문자 실행과 이름 인자 빌림

cb5c0c7 기반으로 스칼라 Span과 ReadOnlySpan의 직접 forEach에서 원래 구간 타입을 보존한다. 이름 인자의 변경 빌림을 기록해 마지막 호출 전 합계 읽기를 차단하고, 기존 captured_visits 예제에서도 중간 읽기를 제거했다. captured_span_visitors_keep_owner_and_named_capture_loans_live에서 위치·이름 인자 조합과 원본 변경 충돌을 검사한다. span_visits 예제는 부분 구간, 원본 변경 후 전체 순회와 빈 구간을 확인한다. Windows에서 두 구간 타입별로 12가지 스칼라 원소를 별도로 실행했다.

Windows x64에서 cargo test --workspace --offline --locked --no-fail-fast 934건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --offline --locked -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor captured_array_visitors captured_span_visitors lambda_capture_loans 및 cargo test -p nova-typecheck -p nova-hir --locked --offline 합계 286건 통과. 양쪽에서 Clang 21.1.8로 cargo test -p nova-cli --test native_profiles --offline --locked -- --ignored 5건씩 통과했다. Linux 전체 및 성능 시험은 이번 실행에서 제외했다.

## 0.2 통합 시험 8의 Map 방문자 실행

e863765 기반으로 직접 Map.forEach에서 스칼라 캡처를 키와 값 앞에 전달하고 기존 nova_map_next 순회를 유지했다. captured_map_visitors_check_types_and_loans와 map_iteration_rejects_reordered_capture_parameters로 타입·빌림과 MIR 인자 순서를 검사했다. Windows 추가 실행에서 1,000개 삽입 후 500개 삭제, 500회 방문과 합계 1,873,750을 확인했다.

Windows x64에서 cargo test --workspace --offline --locked --no-fail-fast 936건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --offline --locked -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor captured_array_visitors captured_span_visitors lambda_capture_loans captured_map_visitors 및 cargo test -p nova-typecheck -p nova-hir -p nova-mir --locked --offline 합계 425건 통과. Clang 21.1.8로 cargo test -p nova-cli --test native_profiles --offline --locked -- --ignored 실행 시 Windows 5건 통과. Linux 첫 병렬 실행에서 생성 프로그램 시험이 ld 단계에서 정체되어 중단을 요청했다. 동일 소스로 --test-threads=1 추가 시 5건 통과했다. 정체 원인은 미확인이다. Linux 전체 및 성능 시험은 실행하지 않았다.

## 0.2 통합 시험 8의 제네릭 캡처 방문자 실행

9f10a3e 기반으로 Iterable 제약에서 키와 원소 타입을 추론하고 구체화한 함수에 스칼라 캡처를 전달한다. captured_generic_visitors_recheck_signatures_and_borrows에서 실제 서명 불일치 및 빌림 위반을 검사한다. generic_visits 예제는 이름 인자 재배열, 두 단계 호출과 List, ReadOnlySpan, Span, Map 순회를 검증한다. Windows 별도 실행에서 방문자가 첫 매개변수이고 추가 인자가 있는 함수의 두 차례 순회도 확인했다.

Windows x64에서 cargo test --workspace --offline --locked --no-fail-fast 937건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --offline --locked -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor captured_array_visitors captured_span_visitors lambda_capture_loans captured_map_visitors captured_generic_visitors 및 cargo test -p nova-typecheck -p nova-hir -p nova-mir --locked --offline 합계 426건 통과. Clang 21.1.8로 cargo test -p nova-cli --test native_profiles --offline --locked -- --ignored 양쪽 5건씩 통과했다. Linux는 별도 컨테이너에서 --test-threads=1로 실행했다. Linux 전체와 성능 재측정은 이번 실행에서 제외했다.

## 0.2 통합 시험 8의 직접 재귀 방문자 실행

569d7e6 기반으로 같은 함수의 같은 매개변수에 스칼라 캡처 방문자를 전달할 때 기존 구체화 본문을 다시 호출한다. recursive_visitor_calls_its_own_lifted_body와 recursive_visitors_reuse_the_lifted_callback_and_preserve_loans에서 MIR 호출 대상과 빌림·서명 검사를 확인했다. 첫 Windows 실행에서 콜백 호출 없이 순환만 하는 코드가 허용되는 문제를 발견해 N1102를 유지하도록 수정했다. 재검사에서 lambda_calls_infer_returns_and_preserve_call_rules도 통과했다. Windows 릴리스에서 100회 순회 결과 3,600을 확인했다.

Windows x64에서 cargo test --workspace --offline --locked --no-fail-fast 939건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --offline --locked -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor captured_array_visitors captured_span_visitors lambda_capture_loans captured_map_visitors captured_generic_visitors recursive_visitors lambda_calls_infer_returns 및 cargo test -p nova-typecheck -p nova-hir -p nova-mir --locked --offline 합계 429건 통과. Clang 21.1.8로 cargo test -p nova-cli --test native_profiles --offline --locked -- --ignored 양쪽 5건씩 통과했다. Linux는 별도 컨테이너에서 --test-threads=1로 실행했다. Linux 전체와 성능 재측정은 실행하지 않았다.

## 0.2 통합 시험 8의 상호 재귀 방문자 실행

d29233f 기반으로 전달 경로에 있는 구체화 함수와 방문자 매개변수의 선언을 추적한다. mutual_visitor_cycle_reuses_each_lifted_function은 세 함수의 MIR 순환을, mutual_visitors_require_a_real_use_and_preserve_capture_loans는 사용 없는 전달 순환과 빌림·서명 위반을 검사한다. mutual_visits 예제에서 서로 다른 매개변수 순서와 이름 인자를 사용해 양쪽에서 시작한 두 순회의 합계 216을 확인했다. Windows에서 별도로 101단계 사례를 실행해 합계 1,836을 확인했다.

Windows x64에서 cargo test --workspace --offline --locked --no-fail-fast 941건, cargo fmt --all -- --check 및 cargo clippy --workspace --all-targets --offline --locked -- -D warnings 통과. Linux x64에서 cargo test --locked --offline -p nova-cli --test cli -- iterable_list_closures forwarded_visitor captured_array_visitors captured_span_visitors lambda_capture_loans captured_map_visitors captured_generic_visitors recursive_visitors lambda_calls_infer_returns mutual_visitors 및 cargo test -p nova-typecheck -p nova-hir -p nova-mir --locked --offline 합계 431건 통과. Clang 21.1.8로 cargo test -p nova-cli --test native_profiles --offline --locked -- --ignored 양쪽 5건씩 통과했다. Linux는 --test-threads=1로 실행했다. Linux 전체와 성능 재측정은 실행하지 않았다.

## 3b82c4c · 0.2.0 후보 검증

- LANG-003은 [CLI 시험](../../crates/nova-cli/tests/cli.rs)의 safe_field_requires_visible_copy_payload_and_option과 option_defaulting_protects_owned_payloads_and_checks_mutability, [네이티브 시험](../../crates/nova-cli/tests/native_profiles.rs)의 full?.x ?? mark(998)로 Copy 필드와 지연 평가를 확인했다. 메서드와 소유 필드 이동은 포함하지 않는다.
- PKG-002는 dependency_cli_validates_before_writing_and_keeps_pins_and_comments에서 자기 참조와 없는 경로를 거부할 때 원문 보존, 정상 추가와 삭제를 확인했다. 두 호스트에서 전체 시험과 native_profiles를 실행했다.
- [통합 시험 이관](versions/v0.2.0/TEST_PLAN.md)과 [후보 판정](versions/v0.2.0/COMPLETION_REPORT.md)을 연결했다.

## Nova 0.3 개발 시작

MEM-002의 뷰 자료 흐름과 분기 재초기화, STD-005-A의 Result 태그 조회를 [진행 기록](../development-v0.3/PROGRESS.md)에 연결했다. PERF-020에는 0.2 예외를 적용하지 않는다.

## 0.3 중첩 추론과 자원 정리

V3-TYPE-005-B와 V3-ERR-002-A/B의 [검증 기록](../development-v0.3/PROGRESS.md)을 추가했다. 다음 V3-LANG-006-A는 기존 Drop 경로와 판본 호환성에 의존한다.

## Nova 0.3.0 · V3-LANG-006-A

[자원 관리](../development-v0.3/RESOURCE_MANAGEMENT.md)에 using과 직접 호출 defer를 구현했다. 예제 11·12는 정리 순서와 파일 소유권 이전을 다룬다. 빌림 캡처는 V3-LANG-006-B에 남아 있다.

## Nova 0.3.0 · V3-LANG-006-B

[정리 호출의 읽기 빌림](../development-v0.3/RESOURCE_MANAGEMENT.md)을 지역 구조체 한 개에 지원한다. 예제 11은 중첩 범위와 오류 전파, 예제 12는 등록 후 읽기 실패를 다룬다. 다음은 V3-ERR-002-C의 Option과 Result API다.

[d29ca1d 기준 언어 사양 보완과 검증](language/REPORT.md) 참조. 기존 승인 범위는 유지한다.

## Nova 0.3.0 · V3-ERR-002-C

[예제 09와 기본값 계약](../development-v0.3/RESOURCE_MANAGEMENT.md)에 unwrapOr와 unwrapOrElse를 연결했다. 두 타입 모두 인수 없는 지연 함수부터 지원한다. 다음 항목은 V3-ERR-002-D의 강제 추출과 panic 진단이다.

## Nova 0.3.0 · V3-ERR-002-D

[강제 추출](../development-v0.3/RESOURCE_MANAGEMENT.md)에 unwrap, Result.unwrapErr, expect를 구현했다. 실패 시 panic 위치를 기록하며 오류 페이로드를 자동으로 출력하지 않는다. 다음은 V3-ERR-002-E의 변형별 map 호출이다.

## Nova 0.3.0 · V3-ERR-002-E

[Option.map과 Result.map·mapErr](../development-v0.3/RESOURCE_MANAGEMENT.md)를 단일 Read 콜백 범위에서 구현했다. 다음 V3-ERR-002-F는 컨테이너를 반환하는 andThen·orElse의 분기와 합류를 다룬다.

## Nova 0.3.0 · V3-ERR-002-F

[andThen과 orElse](../development-v0.3/RESOURCE_MANAGEMENT.md)의 타입 검사와 분기 합류를 구현했다. 다음 V3-ERR-002-G는 filter·okOr·ok·err의 값 이전과 정리를 다룬다.

## Nova 0.3.0 · V3-ERR-002-G

[7.4 기본 API](../development-v0.3/STDLIB_API_MATRIX.md)에 filter·okOr·ok·err를 반영했다. 다음 STD-004-A는 Core Prelude 이름 해석과 충돌 방지다.

- Nova 0.3 STD-004-A에서 Core Prelude의 판본별 기본 함수 선택과 가져오기 실패 처리를 검증했다. 다음은 STD-004-B 모듈 단위 use와 한정 호출이다.

- Nova 0.3 STD-004-B에서 프로젝트 모듈 한정 호출과 별칭을 구현하고 네이티브 출력과 편집기 이름 변경을 검증했다. 다음은 STD-005-A 문자열 기본 조회다.

- Nova 0.3 STD-005-A에서 length, isBlank, chars를 구현하고 Unicode 단위와 공백, 임시 문자열의 배열 변환을 검증했다. 다음은 STD-005-B 문자열 검색이다.

- Nova 0.3 STD-005-B에서 contains, startsWith, endsWith를 구현하고 빈 패턴과 Unicode 검색을 검증했다. 다음은 STD-005-C 위치·횟수 조회다.

- Nova 0.3 STD-005-C 문자열 위치와 횟수 조회를 구현하고 스칼라 인덱스와 빈 패턴을 검증했다. 다음은 STD-005-D 문자열 변환이다.

- Nova 0.3 STD-005-D 문자열 대소문자·공백 변환과 자소 단위 뒤집기를 구현하고 Debug·Release에서 확인했다. 다음은 STD-005-E 치환과 반복이다.

- Nova 0.3 STD-005-E에서 치환·반복을 구현하고 길이 초과와 할당 실패를 검증했다. 다음은 STD-005-F 문자열 분리다.

- Nova 0.3 STD-005-F에서 split과 lines를 구현하고 배열의 마지막 참조까지 문자열 소유권을 검증했다. 다음은 STD-005-G splitOnce다.

- Nova 0.3 STD-005-G에서 splitOnce의 선택적 튜플과 양쪽 문자열 소유권을 검증했다. 다음은 STD-005-H join이다.

- Nova 0.3 STD-005-H에서 문자열 배열 결합과 입력 배열 보존을 검증했다. 다음은 STD-005-I 부분 문자열이다.

- Nova 0.3 STD-005-I에서 스칼라 기반 slice와 substring을 구현하고 UTF-8 바이트 범위와 비교 검증했다. 다음은 STD-005-J 문자열 패딩이다.

- Nova 0.3 STD-005-J에서 문자열 패딩과 toString을 검증했다. 다음은 STD-005-K UTF-8 변환과 유효성 검사다.

- Nova 0.3 STD-005-K에서 toUtf8과 string::isValidUtf8을 구현하고 fromUtf8과의 일치 여부 및 배열 소유권을 검증했다. 다음은 STD-005-L 문자열 format이다.

- Nova 0.3 STD-005-L에서 format의 동적 자리 표시자와 오류 위치 처리를 검증했다. 다음은 9.2 StringBuilder다.

- Nova 0.3 STD-005-M에서 StringBuilder의 기본 연산, 소유권과 버퍼 재사용을 검증했다. 다음은 STD-005-N 편집 연산이다.

- Nova 0.3 STD-005-N에서 StringBuilder 편집 연산과 공유 버퍼 분리를 확인했다. 다음은 Phase 6 V3-NUM-A 정수 경계다.

- Nova 0.3 Phase 6 V3-NUM-A/B · 정수·실수 경계와 실수 epsilon 구현. Windows workspace 963건과 Debug·Release 경계 시험 2건 통과. Linux 미실행. 다음 V3-NUM-C 실수 연산.

- Nova 0.3 Phase 6 V3-NUM-C · 실수 유한성 및 반올림 구현. Windows workspace 964건과 Debug·Release 실수 시험, COFF·ELF 생성 통과. Linux 링크·실행 미검증. 다음 V3-NUM-D 정수 나눗셈 및 포화 연산.

- Nova 0.3 Phase 6 V3-NUM-D · 정수 checkedDiv와 포화 산술 구현. Windows workspace 965건, Debug·Release 각 320개 결과 및 COFF·ELF 생성 검증. Linux 실행 미검증. 다음 V3-NUM-E 정수 비트 연산.

- Nova 0.3 Phase 6 V3-NUM-E · 정수 비트 연산 7종 구현. Windows workspace 967건, Debug·Release 각 2,016개 결과와 COFF·ELF 생성 검증. Linux 실행 미검증. 다음 V3-NUM-F 절댓값과 부호.

- Nova 0.3 Phase 6 V3-NUM-F · 정수 abs 및 정수·실수 sign 구현. Windows workspace 968건, Debug·Release 실행과 COFF·ELF 생성 검증. Linux 실행 미검증. 다음 V3-NUM-G min, max, clamp.

- Nova 0.3 Phase 6 V3-NUM-G · min/max/clamp 구현. Windows workspace 970건, Debug·Release 실행과 COFF·ELF 생성 검증. Linux 실행 미검증. 다음 V3-NUM-H 정수 진법 변환.

- Nova 0.3 Phase 6 V3-NUM-H · 정수 2~36진 파싱 및 출력 구현. Windows workspace 971건, Debug·Release 각 560개 왕복, 기존 10진 동작 및 COFF·ELF 생성 검증. Linux 실행 미검증. 다음 V3-NUM-I 실수 파싱.

- Nova 0.3 Phase 6 V3-NUM-I · 실수 parse 구현. Windows workspace 972건, 출력 2,474건 왕복 및 Debug·Release, COFF·ELF 생성 검증. Linux 실행 미검증. 다음 V3-NUM-J 숫자 변환.

- Nova 0.3 Phase 6 V3-NUM-J · Convert 정확 변환 구현. Windows workspace 975건, 숫자 100개 타입 조합 및 기존 as 검증. Linux 실행 미검증. 다음 Phase 7 STD-003-A 동적 배열과 뷰 조회.

- Nova 0.3 Phase 7 STD-003-A · 배열 및 뷰 isEmpty, first, last와 Map.isEmpty 구현. Windows workspace 977건 및 Debug·Release 통과. Linux 실행 미검증. 다음 STD-003-B set.

- Nova 0.3 Phase 5.5 V3-STR-001~011 완료 · [문자열 편집, 측정과 검증 범위](../development-v0.3/PROGRESS.md). Phase 7 STD-003-B 재개 가능.

- Nova 0.3 Phase 7 STD-003-B · Array, List, Span의 set 구현과 Windows 검증 완료. 다음 STD-003-C 검색 연산.

- Nova 0.3 Phase 7 STD-003-C · 배열 및 뷰의 contains, indexOf, lastIndexOf 구현. Windows workspace 983건 통과. 다음 STD-003-D.

- Nova 0.3 Phase 7 STD-003-D · 배열과 가변 Span의 fill, reverse 구현. Windows workspace 984건 통과. 다음 STD-003-E.

- Nova 0.3 Phase 7 STD-003-E · sort와 binarySearch 구현. Windows workspace 986건 및 퍼징 69건 통과. 다음 STD-003-F.

- Nova 0.3 Phase 7 STD-003-F · copyTo, Array 및 List의 slice 구현. Windows workspace 987건 통과. 다음 STD-003-G.

- Nova 0.3 Phase 7 STD-003-G · swap, clear, shrinkToFit 구현. Windows workspace 988건 통과. 다음 STD-003-H.

- Nova 0.3 Phase 7 STD-003-H · removeAt, swapRemove 구현. Windows workspace 990건 통과. 다음 STD-003-I.

- Nova 0.3 Phase 7 STD-003-I · insert, removeRange 구현. Windows workspace 991건 통과. 다음 STD-003-J.

- Nova 0.3 Phase 7 STD-003-J · extend, insertRange 구현. Windows workspace 992건 통과. 다음 STD-003-K.

- Nova 0.3 Phase 7 STD-003-K · remove(value) 구현. Windows 800건 및 CLI 재실행 193건 통과. 다음 STD-003-L.

- Nova 0.3 Phase 7 STD-003-L · resize 구현. Windows workspace 994건 및 컬렉션 네이티브 13건 통과. 다음 STD-003-M.

- Nova 0.3 Phase 7 STD-003-M · retain 구현. Windows workspace 995건 통과. 다음 STD-003-N.

- Nova 0.3 Phase 7 STD-003-N · any, all, count 구현. Windows workspace 996건 통과. 다음 STD-003-O.

- Nova 0.3 Phase 7 STD-003-O · find, findLast 구현. Windows workspace 997건 통과. 다음 STD-003-P.

- Nova 0.3 Phase 7 STD-003-P · take, skip 구현. Windows workspace 998건 통과. 다음 STD-003-Q.

- Nova 0.3 Phase 7 STD-003-Q · filter 구현. Windows workspace 999건 통과. 다음 STD-003-R.

- Nova 0.3 Phase 7 STD-003-R · fold, reduce 구현 및 filter 참조 증가 수정. Windows workspace 1,001건 통과. 다음 STD-003-S.

- Nova 0.3 Phase 7 STD-003-S · map 구현. Windows workspace 1,002건 통과. 다음 STD-003-T.

- Nova 0.3 Phase 7 STD-003-T · enumerate, zip 구현. Windows workspace 1,003건 통과. 다음 STD-003-U.

- Nova 0.3 Phase 7 STD-003-U · iter와 for 순회 구현. Windows workspace 1,004건 통과. 다음 V3-MATH-A.

- Nova 0.3 Phase 8 V3-MATH-A · 내장 math 상수 6개 구현. Windows workspace 1,006건 통과. 다음 V3-MATH-B.

- Nova 0.3 Phase 8 V3-MATH-B · 기본 연산과 삼각함수 31개 구현. Windows workspace 1,007건 통과. 다음 V3-MATH-C.

- Nova 0.3 Phase 8 V3-MATH-C · 정수 및 보간 함수와 06_math_calculator 구현. 다음 V3-IO-A.

- Nova 0.3 Phase 9 V3-IO-A에서 flush()와 혼합 판본 출력 테스트를 추가했다.

- Nova 0.3 Phase 9 V3-IO-B에서 UTF-8 콘솔 입력 3종과 EOF 처리를 구현했다.

- Nova 0.3 Phase 9 V3-IO-C에서 파일 전체 읽기·쓰기와 줄 처리, 덧쓰기를 구현했다.

- Nova 0.3 Phase 9 V3-IO-D에서 파일 관리와 위치 제어, 한정 이름 exists 처리를 구현했다.

- Nova 0.3 Phase 9 V3-IO-E에서 Directory API 10개와 네이티브 검증을 추가했다.

- Nova 0.3 Phase 9 V3-IO-F에서 Path 연산과 Windows 예제 검증을 진행했다.

- Nova 0.3 Phase 10 V3-TIME-A에서 Duration과 Instant 연산 13개를 구현했다.

- Nova 0.3 Phase 10 V3-TIME-B에서 time::Stopwatch를 구현하고 정지와 재개 시 누적 시간 보존을 검증했다.

- Nova 0.3 Phase 10 V3-TIME-C에서 UTC DateTime과 Unix 밀리초 전체 범위 왕복을 검증했다.

- Nova 0.3 Phase 10 V3-TIME-D에서 시스템 지역 시각과 고정 UTC 오프셋의 날짜 경계 및 문자열 왕복을 검증했다.

- Nova 0.3 Phase 10에서 random 모듈의 범위 난수와 셔플을 구현하고 검증했다.

- Nova 0.3 Phase 11에서 사용하지 않는 호출 반환값 경고를 추가했다.

- Nova 0.3 Phase 11에서 불필요한 var와 도달 불가능한 코드 진단을 추가했다.

- Nova 0.3 Phase 11에서 중복 내장 복제 진단을 추가했다.

- Nova 0.3 Phase 11에서 시간 값의 표준 문자열 표현과 보간을 추가했다.

- Nova 0.3 Phase 12 testing 모듈과 실패 진단을 추가했다.

- Nova 0.3 Phase 12에서 debug 모듈과 직접 호출 위치 출력을 추가했다.

## Phase 12 · V3-TEST-C

- 내장 debug 모듈의 typeName, sizeOf, alignOf를 구체화된 매개변수 타입과 x64 배치로 계산한다. 문자열은 24/8, bool과 int 필드를 갖는 Sample은 8/4로 확인했다.
- Windows workspace 1,022건, 별도 debug 네이티브 2건 및 Clippy 통과. check, build, run, test, version 명령을 확인했다. bench는 미지원이며 기존 측정 도구를 유지한다. Linux 재검증 및 실패 호출 위치 개선은 남아 있다.

## Phase 12 · V3-TEST-D

- 내장 testing 및 debugAssert 직접 호출에서 사용자 파일명, 행, 유니코드 열과 바이트 범위를 전달한다. 내부 fail 호출도 원래 위치를 유지한다. 함수 포인터 간접 호출에는 사용자 위치가 없다.
- Windows workspace 1,022건, Clippy 및 별도 네이티브 4건 통과. debug와 release에서 한글 뒤의 assertEqual, 별칭으로 가져온 assertSome, debugAssert의 위치와 실패 후 실행 중단을 확인했다. Linux 재검증은 남아 있다.

## Phase 13 · PERF-020-A

- 렉서와 줄바꿈 정규화를 최적화했다. Windows와 Linux에서 각각 5회씩 세 묶음으로 전후를 비교했다. 기존 예외 14건 중 9건이 이번 측정에서 기준 이내다. 기존 초과 5건과 신규 초과가 남아 있다. 기준 및 승인 범위는 변경하지 않았다.
- Windows workspace 1,024건, fmt, Clippy 통과. Linux 렉서 25건 및 testing·debug 네이티브 4건 통과. Linux 전체 workspace는 이번에 실행하지 않았다.

## Phase 13 · PERF-020-B

- CLI에서 검증된 분석 결과를 재사용한다. 외부에서 수정 가능한 표와 MIR의 검증은 유지한다. 대형 소스 mir_validate 중앙값이 Windows 9.5995 → 4.4311 ms, Linux 3.591524 → 0.899921 ms로 감소했다. 기존 예외 14건 중 5건과 신규 초과가 남아 있다.
- Windows workspace 1,025건, fmt 및 Clippy 통과. Linux 코드 생성 경계 3건, testing·debug 네이티브 4건 통과. Linux 전체 workspace는 이번에 실행하지 않았다.

## Phase 13 · PERF-020-C

- LLVM 런타임 선언 31개 그룹의 사용 여부를 한 번에 수집한다. Windows emit-ir 76개 결과가 2cb6eae와 바이트 단위로 일치했다. 두 플랫폼 각 emission 91건, Windows workspace 1,026건 및 Clippy 통과.
- 기존 14건 중 3건과 신규 초과 지표가 남아 있다. Linux 전체 workspace는 이번에 실행하지 않았다.

## Phase 14 · V3-EX-A

- 누락된 02, 05, 13~17, 20과 기대 출력 추가. Windows 및 Linux의 debug와 release에서 번호 예제 20개와 실제 입력 5건을 각각 검증했다. 한글 콘솔 입력, CRLF와 빈 줄, 디렉터리 목록과 존재하지 않는 경로를 포함한다.
- Windows cargo check, fmt 및 Clippy 통과. 추가 프로젝트 A~D는 별도 작업이다.

## Phase 14 · V3-EX-B

- 계산기, UTF-8 텍스트 분석기, 성적 관리, 탐험 시뮬레이션을 추가했다. Windows와 Linux 모두 debug와 release에서 v03_projects_process_real_data 통과. 숫자 오류와 0 나누기, CRLF와 다국어 치환, 동점 순서 및 성적 파일 재입력, 잘못된 점수에서 기존 파일 유지, 시드 재현과 경과 시간 형식을 확인했다.
- Windows fmt 및 Clippy 통과. 번호 예제 20개와 프로젝트 4개의 검증 근거로 릴리스 체크리스트의 통합 예제 항목을 완료했다. 전체 버전 판정은 남아 있다.

## V3-COMPAT · 두 정식 태그 대조

- Windows와 Linux에서 v0.1.0, v0.2.0 및 b186f7a의 기대 출력 대조 320회, 추가 패키지 8회 통과. N2101, 잠금 파일, 캐시와 지문도 확인했다. ABI 1 기준 7cfc520과의 교차 연결 및 심볼 검사도 양쪽에서 통과했다.
- 이관 가이드와 릴리스 노트 초안을 갱신했다. 개발 바이너리는 여전히 버전 0.2.0을 표시한다. 배포용 태그 및 아카이브를 발행하지 않았다.

- V3-MEM-002 검증 완료. 중첩 뷰와 CFG 비용 회귀 검사 추가 후 workspace Windows 1,026건, Linux 1,033건 통과. Linux 초기화 및 해제 두 사례는 두 프로필에서 별도 통과. b186f7a 개발 패키지 양쪽 설치 통과, 최종 0.3.0 패키지 재검증 필요.

- STD-005 문자열과 StringBuilder 검증 완료. Windows 및 Linux에서 동일한 native_profiles 20건씩 통과. 문자열 성능과 할당량은 Windows 측정값이다.

- V3-TYPE-005 · N2101 중첩 제네릭 인수 표시와 공유 타입 확장 한도 검증. Windows CLI 221건, frontend 215건 및 두 패키지 Clippy 통과.

- V3-TYPE-005 · 복수 제약에서 실패한 중첩 인터페이스와 기존 구현 예시 표시. 조건부 구현과 열거형의 구체 인수도 검증했다. Windows CLI 221건, frontend 215건 및 두 패키지 Clippy 통과.

- V3-TYPE-005 완료. 모호한 호출에서 미결정 변수에 관련된 제약만 표시하고 두 반환 주석의 성공을 확인했다. Windows CLI 221건, frontend 215건, Clippy 및 Linux workspace 1,034건 통과.

- V3-LANG-006 · defer 다중 읽기 빌림 지원. Windows와 Linux에서 lexical_cleanup 및 productivity_examples의 debug/release 출력 대조 통과. 동일 자원 반복 읽기 허용, 양쪽 인수의 이동·수정 차단과 블록 종료 후 이동 검증.

- V3-LANG-006 완료. defer의 읽기와 take 혼용, 재초기화, 동일 자원 충돌 및 try 실패 정리를 검증했다. 예제 11 Windows·Linux debug/release 통과. Windows CLI 221건, frontend 215건, Clippy와 Linux workspace 1,034건 통과.

- V3-ERR-002 · Option 11개, Result 13개 기본 API 완료. MIR 위험 판정 변경 후 Windows workspace 1,029건, Linux 1,036건 통과. 이후 양쪽에서 예제 09 및 강제 추출 실패 5종을 debug/release로 확인했다. noPanic 선언 검사는 미완료다.

- V3-ERR-002 · 클래스 생성 및 배열 삭제의 할당 위험 누락 수정. change 인수의 인덱스 접근과 호출자 위치 구분. Windows와 Linux 각각 CLI 222건 및 MIR 148건 통과. noPanic 선언 증명은 남아 있다.

- V3-ERR-002 · 7.4 기본 API와 비제네릭 자유 함수의 noPanic 계약 검사 완료. N3302는 확인할 수 없는 호출과 재귀도 거부한다. AST/HIR 선언 필드 출력 갱신 후 Windows workspace 1,031건과 Linux 1,038건, fmt, Clippy 통과. Windows에서 두 프로필 실행 및 build 거부 위치를 확인했다.

- STD-004 완료. assert와 panic의 지역 선언 및 use 우선순위, 실패한 import, 판본 격리 검증. Windows workspace 1,032건, Linux 1,039건 및 두 플랫폼의 별도 debug/release 네이티브 시험 통과. FixedArray는 Phase 7에서 별도 추적한다.

- V3-NUM 완료. 고정 폭 정수 8개 타입에서 산술 10종의 기준 출력 1,080개 대조. Windows 및 Linux 네이티브 17건씩 두 프로필 통과. Windows에서 integer_parse와 primitives 예제도 두 프로필 통과.

- STD-003 · FixedArray<T, N> 스칼라 원소 인라인 값, 길이·타입 검사, 제네릭 전달, 인덱스 읽기·쓰기, clone 및 길이 조회 구현. Windows workspace 1,033건, Linux 1,040건과 두 플랫폼의 별도 debug/release 네이티브 시험 통과. Linux 최초 libm 링크 실패 후 새 컨테이너에서 작업 수 2, Rust 디버그 정보와 증분 빌드를 끄고 재검증했다. 나머지 공통 API는 진행 중이다.

- STD-003 · FixedArray의 contains, indexOf, lastIndexOf, binarySearch 구현. Windows workspace 1,033건과 Linux 1,040건 통과. 두 플랫폼에서 별도 debug/release 시험으로 빈 배열, 중복값, 임시 값, 실수 및 uint8 검색 확인. 고정 배열 공통 API는 계속 진행 중이다.

- STD-003 · FixedArray set, swap, fill, reverse, sort 구현. Windows workspace 1,033건, Linux 1,040건과 두 플랫폼 별도 네이티브 시험 통과. Windows 기존 컬렉션 변경·정렬 네이티브 시험 5건 통과.

- STD-003 · FixedArray copyTo를 Array, List, Span 및 다른 길이의 고정 배열과 연결했다. Windows와 Linux 각각 네이티브 시험 4건과 타입 검사 1건 통과. 대상 길이 부족, 자기 복사, 빈 입력, 공유 버퍼 보존, 범위 삽입 회귀를 확인했다. Windows fmt와 Clippy 통과.

- STD-003 · FixedArray의 get, first, last, slice, iter와 읽기·쓰기 뷰를 구현했다. N4201 충돌 및 N4202 탈출 검사 포함 Windows workspace 1,033건, Linux 1,040건과 양 플랫폼 별도 네이티브 시험 각 4건 통과. Windows debug 및 release에서 문서 예제 출력 10, 4, 2 확인. 스칼라 고정 배열에 11.1 공통 API를 제공한다.

- STD-003 · 단독 소유 배열의 용량을 네 번 조정하는 원소 2개 시험에서 불필요한 참조 유지·해제 호출이 16회에서 0회로 감소했다. Windows workspace 1,034건, Linux 1,041건 및 양 플랫폼 별도 네이티브 23건씩 통과. Windows 배열 관련 네이티브 28건 추가 통과. Linux 최초 병렬 링크 실패 후 네이티브 시험을 직렬로 재실행했다.

- STD-003 · 11.1~11.3 기본 API 46개 대조. 콜백 10종과 불변 별칭에서 N1102 안내를 검증했다. Windows workspace 1,035건, Linux 1,042건 통과. pop의 공유본과 해제 순서 시험을 추가한 뒤 두 플랫폼의 collection_ 및 fixed_array_ 네이티브 시험 24건씩 통과. 11.4 P2는 별도 범위다.

- V3-TOOLS · 15개 후보의 기능과 시험을 PRODUCTIVITY.md에 기록했다. 내장 연산 11종의 임시 값 복제 경고를 추가했다. Windows workspace 1,037건, Linux 1,044건과 별도 네이티브 각 3건, fmt 및 Clippy 통과.

- PERF-020-D · 타입 정보 표 통합 및 고정 배열 키 압축. 반복 분석에서 누적 할당 요청량 감소를 확인했다. Windows workspace 1,037건, Linux 1,044건, 양쪽 네이티브 각 2건 및 Windows fmt·Clippy 통과. 정식 성능 지표는 별도 확인한다.

- PERF-020 · 8649089 양 플랫폼 공식 3×5회 재측정. 기존 예외 중 Windows 3건과 Linux 1건이 여전히 초과했고 추가 34건도 검토 대상이다. 기준을 변경하지 않았다.

- PERF-020-E · LLVM 모듈의 참조를 기준으로 런타임 내보내기를 선택한다. Windows workspace 1,038건, Linux 1,045건, 두 플랫폼 native_profiles 각각 85건, Windows runtime_abi 2건 및 fmt와 Clippy 통과.

- PERF-020-E · c71902f 공식 기준 재측정. 네 입력 모두 컴파일·링크와 실행 파일 크기가 직전보다 낮았다. bf8d08b 대비 Windows 21건, Linux 3건이 초과해 PERF-020은 계속 진행한다.

- PERF-020-F · 토큰 수 기반 AST 예약과 HIR 생성 중 메서드 소유자·모듈·별칭·인터페이스 수집. Windows 1038건, Linux 1045건 및 각각 네이티브 3건 통과. 성능 판정은 별도 측정.

- PERF-020-F 및 V3-STR-010 후속 · 6c05c3b 양 플랫폼 49개 지표 측정. bf8d08b 대비 Windows 23개, Linux 6개 초과. Linux 문자열 기준 159건과 후보 496건 결과 검증 및 원자료 기록.

- Phase 13 · 컴파일러 패키지 0.3.0 전환. 판본 0.1·0.2와 ABI 2 유지. Windows 오프라인 설치·ZIP 검증, workspace check, 릴리스 도구 시험 9건 통과. 태그와 배포는 별도 승인 대상.

- Phase 13 · aee4c11 양 플랫폼 설치·제거·재포장·압축 해제 실행 및 소스 해시 일치. Windows workspace 1038건, Linux 1045건과 Linux 네이티브 프로필 86건 통과. PACKAGE_VERIFICATION.md에 로컬 시험 범위 기록.

- 표준 API 색인과 Map 키 소유권·File 핸들 계약 보완. Windows native_profiles 86건, LLVM emission 38건과 Node 13건 통과. 네 문서의 로컬 링크 및 절 제목 검사를 CI에 추가했다.

- 0.3.0 API 문서 · 정수 오버플로, 실수 분류와 concat 비용을 보완하고 링크 검사 4건 통과. 7cfc520과 a257542의 ABI 교차 연결은 Windows와 Linux에서 O0·O2 통과. Linux 공통 입력은 11개씩 4회 통과.

- 요구사항 20절 · STD-003~005의 검증된 기본 동작을 0.3 원장에 반영하고 0.4 작업 카드에서 회귀 검사와 확장을 구분했다. FOLLOW_UP.md에 재개 조건을 기록했다. 문서 링크 시험 6건과 상위 문서 10개 경로 68건 검사 통과.

- PERF-020-G · 미사용 Map 및 자소 처리 구간을 생략한다. Windows workspace 1039건과 네이티브 21건, Linux workspace 1046건과 네이티브 86건 통과. 두 구간을 생략한 입력은 Rust 소스 31895 B 감소. 속도는 별도 판정한다.

- PERF-020-G 측정 · fe4f4b5의 Windows 런타임 컴파일·링크 중앙값은 직전 대비 18.6~23.4% 감소. bf8d08b 초과 Windows 11건, Linux 0건. Linux는 첫 컨테이너의 CPU 점유로 재검증 필요. 변경 전 Windows native 162건은 별도로 모두 통과했다.

- PERF-020-H · 선언만 있는 런타임 함수의 내보내기를 생략하고 ABI 표식과 실제 참조를 보존했다. Windows workspace 1040건, Linux 1047건, 각 native_profiles 86건 및 Windows native 선별 7건 통과. Windows 첫 실행은 nova.exe 시작 시 OS 오류 5로 1건 실패했고 단독 및 전체 재실행 통과.

- PERF-020-I · stdout 쓰기 오류의 단락 평가와 문자열 합계의 사전 범위 검사. Windows workspace 1040건, Linux 1047건, 네이티브 프로필 각 86건과 Linux 끊어진 파이프 시험 통과. O0·O2에서 concat 할당 실패 진단 검증.

- PERF-020-H·I 측정 · 4b32992에서 기존 Windows 예외 6건은 기준 이내. 실행 시간 3건과 모듈 로딩 4건 초과. 호스트 간섭 및 Linux 재측정 필요성을 perf-020/OUTPUT.md에 기록했다.

- PERF-020-J · 한 번의 로딩에서 형제 모듈의 디렉터리 순회를 재사용하고 파일 식별과 본문 읽기에 같은 핸들을 사용한다. Windows 1041건, Linux 1048건 및 양쪽 네이티브 각 4건 통과. Linux 첫 빌드는 ld.bfd 실패 후 새 컨테이너 단일 빌드로 통과했다.

- PERF-020-J 교차 측정 · 3efba6d 대비 11e19cb 모듈 로딩 중앙값이 Windows 53.6~63.3%, Linux 34.4~50.1% 감소했다. 첫 측정과 교차 측정의 초과 지표를 모두 perf-020/DISCOVERY.md에 기록했다.

- PERF-020-K · 줄바꿈 정규화의 구분자 128개를 인라인으로 저장하고 초과분만 동적 확장한다. 127·128·129·4096단계와 복구 경계 검사 추가. Windows 1043건, Linux 1050건, 각 네이티브 4건 및 fmt·Clippy 통과.

- PERF-020-K 검증 · b449f70 Windows 및 Linux에서 각각 49개 지표 기준 충족. a9e6a71 단계별 시간과 두 플랫폼 초기화·할당 횟수는 perf-020/DELIMITERS.md에 별도 기록했다.

- Nova 0.3.0 개발 검증 완료 · a9e6a71 CI, 양 플랫폼 설치 패키지 및 PERF-020 판정을 development-v0.3/COMPLETION_REPORT.md에 기록했다. 태그 및 정식 배포는 별도다.

- [Nova 0.3.0 정식 배포](https://github.com/blackvrice/nova/releases/tag/v0.3.0) · 002ebc0 · 수동 검증 10건 성공, 양 플랫폼 복귀 및 공개 파일 체크섬 검증 완료.
