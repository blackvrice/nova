# Nova 0.2 실용 예제

저장소 루트에서 빌드한 nova로 실행한다. 0.2 선택은 각 파일 첫 줄에 있다. 예제별 기대 출력은 같은 이름의 .stdout.txt다. 파일 처리기와 C 연동을 제외한 계산은 외부 데이터나 별도 SDK 없이 동작한다.

~~~sh
nova run examples/v02/game_simulation.nova
nova test examples/v02/calculator.nova examples/v02/collections.nova --profile release
nova run examples/v02/file_processor.nova -- examples/v02/vector_math.nova
nova run --manifest-path examples/v02/package/nova.toml --offline
~~~

| 주제 | 실행할 파일 | 확인할 동작 |
|---|---|---|
| 계산기 | [calculator](calculator.nova) | 제곱, 나눗셈, 0으로 나눌 때 Option으로 분기 |
| 할 일 관리 | [todo_list](todo_list.nova) | 완료 상태 변경, 문자열이 있는 항목 이동 및 순회 |
| 학생 관리 | [student_management](student_management.nova) | 점수별 합격 여부, 평균, 학생 번호 폭 지정 |
| 재고 | [inventory_system](inventory_system.nova) | 정상 주문을 차감하고 재고를 초과한 주문은 거절 |
| 벡터 | [vector_math](vector_math.nova) | 행렬 회전 및 내적 |
| 상호 재귀 순회 | [mutual_visits](mutual_visits.nova) | 두 함수 사이에서 방문자의 인자 위치를 바꾸고 같은 합계에 누적해 216을 출력 |
| 재귀 순회 | [recursive_visits](recursive_visits.nova) | 횟수가 0이면 즉시 반환하고 같은 콜백으로 세 번 순회해 합계 108을 출력 |
| 제네릭 순회 | [generic_visits](generic_visits.nova) | walk와 relay에 캡처 방문자를 넘겨 List, 부분 구간, 전체 구간과 Map의 합계를 계산 |
| Map 순회 | [map_visits](map_visits.nova) | 항목 삭제와 교체 뒤 배수를 적용해 합계를 구하고 문자열 키와 값을 출력 |
| 구간 순회 | [span_visits](span_visits.nova) | ReadOnlySpan 부분 구간과 Span 전체를 같은 방문자로 순회하고 빈 구간과 원본 변경 시점을 확인 |
| 캡처 방문자 | [captured_visits](captured_visits.nova) | 외부 배수를 읽고 합계를 변경하며 빈 List와 반복 호출을 확인 |
| 반복과 소유권 | [list_visits](list_visits.nova) | List를 소유한 클로저가 두 번 순회한 뒤 원소를 역순으로 한 번씩 해제 |
| 컬렉션 | [collections](collections.nova) | 주사위 빈도를 Map에 집계하고 없는 키는 0으로 출력 |
| 파일 처리 | [file_processor](file_processor.nova) | 첫 인수 경로를 읽기 전용으로 열어 8바이트씩 읽고 전체 바이트 수 출력 |
| 게임 시뮬레이션 | [game_simulation](game_simulation.nova) | 세 번의 이동과 전투에서 위치와 체력 확인 |
| 객체 | [object_oriented](object_oriented.nova) | class 초기화, 변경 메서드와 읽기 메서드 분리 |
| 제네릭 | [generic_library](generic_library.nova) | 인터페이스를 구현하는 두 값의 경기 점수 비교 |
| 패키지 | [checkout](package/nova.toml) | 별도 모듈의 할인 계산을 오프라인 타깃에서 호출 |
| C 연동 | [Windows](c_interop/windows.nova) · [Linux](c_interop/linux.nova) | 두 int16의 차이를 int32로 계산한 뒤 C abs 호출 |

## 시뮬레이션 읽기

Vector2 속도에 Matrix를 적용하고 Transform의 Vector3 위치를 갱신한다. Player와 Enemy의 힘은 Component 제약이 있는 strength로 읽는다. 보너스 배열은 Inventory로 이동한다. DamageSystem은 Entity를 변경해 체력을 22 → 15 → 7 → 0으로 줄인다. 연산자 오버로딩, Property 및 클래스 상속은 이 예제의 검증 범위에서 제외한다.

## 자동 확인

Clang 21.1.8과 호스트 링커가 있는 환경에서 아래 명령을 사용한다. 파일 읽기는 인수 없는 경로와 임시 UTF-8 파일 경로를 각각 검사한다. 패키지 예제는 임시 복사본에서 빌드한다.

~~~sh
cargo test -p nova-cli --test native_profiles productivity_examples --locked --offline -- --ignored
~~~
