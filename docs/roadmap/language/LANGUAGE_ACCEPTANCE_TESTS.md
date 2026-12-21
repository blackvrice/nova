# 인수 시험과 이행 절차

각 NX의 인수 시험과 거부 조건은 함께 통과해야 한다. 아래는 구현 단계의 시험 명세다. 제안 문법을 현재 파서로 실행했다는 뜻이 아니다.

|층|입력 쌍|통과 조건|
|---|---|---|
|토큰·구문|a[i ^ j]와 a[^1], x >> y와 Array<Array<int>>, [..xs]와 a[..]|토큰 원문 복원, 트리 종류 구별, 절단 시 다음 문장 복구|
|타입|distinct A와 B의 교차 대입, guard 실패 합류, 빈 배열 문맥 유무|금지 입력에 최초 위치와 원인 표시, 오류 시 외부 도구 실행 0회|
|소유|defer inspect(x) 뒤 take, 중첩 빌림 종료 뒤 이동|첫 경우 N4201, 두 번째는 바깥 빌림이 없을 때만 성공|
|정리|기존 예제 10·11·12와 각 등록 직전·직후 실패|등록된 항목만 역순으로 한 번, panic은 별도 프로세스 종료 확인|
|위치|인덱서에 로그 함수 삽입, getter와 우변을 각각 실패시킴|접근 순서와 setter 횟수, 저장 전 원본 확인|
|결정성|타깃·CPU·실행 순서·해시 seed 하나씩 변경|약속한 수준에서만 동일 결과를 요구하고 초과 약속 거부|
|안전성|[위협표](LANGUAGE_SECURITY.md) 각 행의 최소 입력과 정상 경계|정의된 진단 또는 오류, 내부 오류와 잔여 산출물 없음|
|호환|0.1 기본, 0.2 명시, 실험 비활성·활성의 같은 파일|구판 성공 여부·출력·종료·오류 위치 보존, 새 기능은 활성에서만 허용|
|배포|깨끗한 Windows·Linux x64에서 debug와 release, 오프라인 재빌드|타깃별 헤더·ABI·심벌·설치·롤백 기록 일치|

먼저 기존 [시험 절차](../../../TESTING.md)와 예제 golden을 기준으로 동결한다. 변경은 판본 선택 → 파서 → 의미 검사 → MIR 검증 → 도구 순으로 적용한다. 이전 판본의 defer()와 변수 이름, Array 성장, generic 비교식을 자동 개명하지 않는다. 이행 도구는 후보 diff와 원본 복원 경로를 제공한다. 문제가 생기면 해당 플래그와 생성 캐시를 분리해 직전 판본으로 복귀한다.

성능은 동일 호스트에서 지표별 기준 3회 최대와 후보 3회 중앙값을 비교한다. 이전 14건의 0.2 한정 예외를 승계하지 않는다. 0.9에서 공개 문법·진단·패키지와 지원 대상 표를 동결하고 1.0은 동결 이후 차이의 승인 내역이 있어야 한다.

## 거부 입력 표본

대상 계약의 문맥을 가진 제안 조각이다. 메서드의 오류 반환과 실행 실패도 포함한다. 이름은 해당 계약의 타입으로 미리 선언하고 다른 원인의 진단은 통과로 인정하지 않는다.

- NX-01 · `guard let Option::Some(x) = v else { println("missing") }` — 실패 블록이 합류하면 바인딩 미확정
- NX-02 · `match b { true => 1 }` — 누락 arm 또는 break 값 타입 불일치
- NX-03 · `(a,a) = (1,2)` — (a,a) 대입은 목적지 중복
- NX-04 · `x |> 42` — 빈 단계와 암시적 take는 오류
- NX-05 · `"가".sliceBytes(0,2)` — 한글 중간 바이트 경계는 InvalidBoundary
- NX-06 · `let a: FixedArray<int,2> = [1]` — 길이 3을 대입하면 크기 불일치
- NX-07 · `tensor4[0,0,0]` — rank 4에 축 3개면 정적 오류
- NX-08 · `a[^0]` — 쓰기 뷰가 살아 있는 원본의 push는 충돌
- NX-09 · `[..borrowedOwners]` — 빌린 비Copy 원소의 암시 이동 금지
- NX-10 · `readonlyMatrix[0,0] += 1` — 읽기 전용 인덱서에 += 금지
- NX-11 · `class Bad : SealedBase {}` — sealed 기반 파생과 abstract 인스턴스 생성 금지
- NX-12 · `p.privateSet = 1` — required 누락 또는 init 뒤 재설정은 오류
- NX-13 · `owner with { key = 1 }` — 이동 전용 필드 보존이나 class 암시 복제 금지
- NX-14 · `@derive(Hash) struct Bad { let x: float64 }` — 수동 구현 중복 또는 Hash만 다른 필드 사용 금지
- NX-15 · `class Both(a: A,b: B) implements I by a, I by b {}` — 두 위임이 같은 서명을 제공하면 명시 구현 필요
- NX-16 · `FixedArray<int,(-1)>` — N=-1과 크기 곱 초과 거부
- NX-17 · `let u: UserId = ItemId(1)` — ItemId에서 UserId로 암시 변환 금지
- NX-18 · `same(1,true)` — 상충하는 T 또는 문맥 없는 빈 배열은 진단
- NX-19 · `return () => borrowedLocal` — 빌린 지역을 반환 클로저로 내보내면 탈출 오류
- NX-20 · `@align(3) struct Bad { let n: int }` — 비정렬 필드의 안전 참조와 해제 뒤 콜백 금지
- NX-21 · `arena.reset() 뒤 view[0]` — 살아 있는 뷰가 있으면 reset 거부
- NX-22 · `wrappingDiv(1,0)` — 0 나눗셈은 wrapping에서도 실패
- NX-23 · `comptime assert false` — 네트워크 호출 또는 무한 평가 거부
- NX-24 · `@noAlloc func build() { let a = List::new() }` — 숨은 보간 할당이나 미상 호출은 보장 실패
- NX-25 · `requires mutate(change x)` — requires가 상태를 바꾸면 오류
- NX-26 · `defer inspect(t) 뒤 finish(take t)` — 등록 뒤 take는 N4201
- NX-27 · `spawn consume(localView)` — 스택 빌림을 분리 작업에 넘기면 오류
- NX-28 · `기대 stdout 끝에 한 바이트 추가` — 기대 출력 차이 또는 시간 초과는 실패
- NX-29 · `잠금의 원천만 변경하고 기존 이름 유지` — 같은 이름의 출처 교체와 순환 의존성 거부
