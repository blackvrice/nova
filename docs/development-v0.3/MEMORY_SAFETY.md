# MEMORY SAFETY

Span은 소유자를 연장하지 않는다. 분기 합류에서 생존 집합은 합집합이다. 반복문 역방향 간선은 다음 회차의 읽기도 보존한다. 검증 위치는 crates/nova-mir/src/validate.rs다.

## 목표 범위

5. Phase 1 — 메모리 안전성 강화

기존 V3-MEM-002를 완성한다.

주요 구현 대상

- 소유권 이동 추적
- 마지막 사용 지점 분석
- 지역 변수 수명 분석
- 반환값 탈출 분석
- 참조 및 뷰 탈출 검사
- 가변 참조 충돌 검사
- 분기별 초기화 상태 분석
- 반복문 내부 소유권 분석
- 재할당 이후 기존 뷰 무효화 방지
- 함수 인수의 소유권 전달
- 구조체 필드 이동 추적
- 클로저 캡처 수명 분석
- 조기 반환 시 자원 상태 분석
- 부분 초기화와 부분 이동 처리

특히 다음 사례를 검증한다.

1. 마지막 읽기 이후 원본 수정 허용
2. 활성 뷰가 존재하는 상태에서 저장소 교체 방지
3. 지역 변수의 참조 반환 방지
4. 이동된 객체 재사용 방지
5. 중복 해제 방지
6. 분기별 재초기화가 정상적인 경우 허용
7. 반복문마다 생성되는 자원의 정상 해제
8. 중첩 스코프에서의 소유권 처리

잘못된 프로그램을 거부하는 것과 함께
정상적인 프로그램을 과도하게 거부하지 않는 것도 검증한다.

CFG 분석 반복 횟수, 최대 활성 뷰 수,
컴파일 시간 증가량을 측정한다.

## 분석 비용과 검증 경계

[검증기](../../crates/nova-mir/src/validate.rs)는 기존의 뷰 없는 함수 생략 조건을 유지한다. 소유자 초기화 분석은 순방향이고 뷰 생존 분석은 역방향이다. 도달 가능한 블록을 역순으로 큐에 넣고 진입 집합이 바뀔 때만 선행 블록을 다시 예약한다. 종료 집합은 후속 블록의 진입 집합을 합쳐 계산한다. 고정점 뒤에는 진단 순서 보존을 위해 원래 블록 순서로 다시 읽는다.

validate_with_stats의 block_visits는 고정점 큐에서 꺼낸 횟수다. peak_live_views는 프로그램 지점별 생존 MIR 지역 변수 수의 최댓값이며 별칭이 같은 저장소를 가리켜도 별도 지역 변수로 센다. 실제 메모리 할당 수 또는 소유자 수를 뜻하지 않는다.

| [회귀 입력](../../crates/nova-mir/tests/mir.rs) | 방문 | 최대 생존 |
|---|---:|---:|
| 스칼라 | 0 | 0 |
| 앞선 읽기 종료 후 교체 | 1 | 1 |
| 두 읽기 범위 중첩 | 1 | 2 |
| 반복문 | 5 | 1 |

crates/nova-cli/tests/cli.rs에서 read_only_spans_track_last_use_across_control_flow는 교체 후 break를 허용하고 다음 읽기로 이어지는 continue는 N4201로 거부한다. owned_moves_reject_reads_after_moves_and_allow_reinitialization은 모든 생존 경로의 재초기화를 요구한다. 부분 필드 이동을 새로 허용하는 변경은 없다.

## V3-MEM-002-B · 캡처와 부분 이동

[캡처 검사](../../crates/nova-mir/src/captures.rs)는 블록 안에서 처음 등록하기 전에 사용하는 캡처만 진입 시점에 필요하다고 본다. 선행 블록의 종료 집합에 새로 추가된 빌림만 전파하며 등록 지점에서 멈춘다. 반복문 안에서 매번 생성되는 캡처와 루프 밖에서 만들어 다음 회차에도 필요한 캡처를 구분한다. 진단은 기존처럼 역순으로 이벤트를 읽고 선언 위치와 충돌 위치를 연결한다.

[CLI 회귀 시험](../../crates/nova-cli/tests/cli.rs)의 lambda_capture_loans_follow_branches_loops_and_reborrows는 캡처를 사용하지 않고 조기 반환하는 경로의 쓰기와 전체 소유자 이동을 허용한다. 변경 후 continue로 다음 회차에서 다시 읽으면 N4201이다. array_fields_move_with_their_owner_and_reject_partial_moves는 전체를 이동한 뒤 한 필드만 쓰는 경우 N4101, 캡처한 구조체의 배열 필드만 꺼내는 경우 N4103을 확인한다. 부분 이동 자체는 계속 금지한다.

Windows release 실행 파일로 캡처 선언 위치 2종, 분기 안의 쓰기·읽기·호출 3종, break·continue·return 3종, 추가 호출 유무 2종을 조합했다. 동일 경로에서 검사한 36건 모두 기존 종료 코드와 JSON 진단이 같았다. 허용 30건, N4201 거부 6건이다.

## Phase 5.5 · UTF-8 문자열 편집

string.bytes() 뷰의 마지막 사용 전 원본 변경은 N4201이다. 이후에는 원본을 수정할 수 있다. 이전 버퍼 주소를 보관하려면 뷰 대신 clone으로 값을 유지한다. [소유권과 해제](STRING_MEMORY_MODEL.md)

## V3-MEM-002 최종 회귀 검사

| 검사 대상 | 회귀 테스트와 판정 |
|---|---|
| 마지막 읽기와 저장소 교체 | read_only_spans_track_last_use_across_control_flow에 두 단계 slice 추가. break와 조기 반환 경로 허용, continue와 후속 읽기 경로 N4201 |
| 반환과 가변 별칭 | span_returns_extend_the_source_loan_and_reject_local_escapes, span_parameters_reborrow_only_for_the_call_and_reject_overlaps, span_split_keeps_the_parent_suspended_until_both_halves_end |
| 분기별 이동과 재초기화 | owned_moves_reject_reads_after_moves_and_allow_reinitialization, array_fields_move_with_their_owner_and_reject_partial_moves. 필드만 이동하는 코드는 거부 |
| 캡처와 반복 범위 | lambda_capture_loans_follow_branches_loops_and_reborrows, mir_drops_loop_arrays_in_reverse_order_on_each_scope_exit |
| 부분 초기화와 중복 해제 | stage-c/initializers와 drop-order의 출력 대조. Linux에서도 debug와 release 모두 두 사례 통과 |

loan_dataflow_tracks_overlaps_without_charging_scalar_bodies에서 순차, 중첩, 반복의 블록 방문 상한을 각각 1, 1, 5로 고정했다. 최대 활성 뷰는 각각 1, 2, 1이다. 스칼라 전용 본문은 두 값 모두 0이다. 이 한도는 해당 입력에만 적용한다. 컴파일 시간은 [기존 비교 측정](PERFORMANCE.md)을 참조한다.
