# PERF-020-K · 줄바꿈 정규화와 최종 측정

b449f70은 괄호 상태 128개를 스택에 두고 더 깊은 입력만 Vec에 저장한다. 중첩 한도를 추가하지 않았다. 경계 전후와 깊은 중첩에서 오류 복구와 잘라내기를 확인했다.

Windows에서 같은 토큰 입력을 예열 후 교대로 15묶음씩 실행했다. 16칸 시제품은 깊이 64에서 중앙값이 386 ns에서 441 ns로 늘어 제외했다. 128칸 비교에서는 같은 깊이에서 412 → 278 ns, 짧은 모듈에서 88 → 60 ns, stdout 입력에서 121 → 97 ns, 512회 반복 입력에서 19417 → 19195 ns였다. 이 소규모 실험은 용량 선택에만 사용했다.

## 판정

Windows 다음 Linux 순서로 conformance를 각각 5회씩 세 묶음 실행했다. 지표별 후보 중앙값과 기준 세 묶음의 최댓값을 비교했다. [직전 비교](DISCOVERY.md)에서 bf8d08b를 넘었던 Windows 1건 및 Linux 9건도 이번에는 기준 이내였다. 전체 차이를 괄호 처리만의 효과로 볼 수는 없다.

|후보 자료|bf8d08b 초과|3b82c4c 초과|0.2 예외 중 기준 충족|
|---|---:|---:|---:|
|[Windows](windows-delimiters.json)|0/49|0/49|6/6|
|[Linux](linux-delimiters.json)|0/49|0/49|8/8|

기준이나 예외를 변경하지 않았다. 저장소 루트에서 다음 명령의 windows를 linux로 바꾸면 Linux도 비교할 수 있다.

    node tools/tests/compare-benchmarks.mjs tools/tests/baselines/3b82c4c/windows-bf8d08b.json docs/development-v0.3/perf-020/windows-delimiters.json --observed-max

## 단계별 보조 측정

a9e6a71은 Clippy를 위해 타입 정의 위치만 테스트 모듈 앞으로 옮겼다. 이후 별도 복제본에서 [측정 도구](../../../tools/tests/phase-timing.mjs)로 Windows 5회 중앙값을 구했다. 단위는 ns다. [원자료](windows-phases.json)에 개별 표본을 보존했다. 이름 해석과 타입 검사는 특수화 반복 전체의 합이다. 잔여 시간에는 특수화 처리와 계측 비용이 들어간다. 네이티브 시험과 동시에 측정한 보조 수치는 위 판정에서 제외했다.

|입력|이름 해석|타입 검사|잔여|MIR 생성|검증|효과 분석|
|---|---:|---:|---:|---:|---:|---:|
|large_source|556600|1426000|400|992100|430300|5500|
|generic_ownership|172300|800300|177800|192800|100900|1000|
|containers|15500|78900|400|82800|40000|1000|
|stdout_loop|10300|40400|300|29300|21000|1000|

## 초기화와 할당

[실행 도구](../../../tools/tests/runtime-costs.mjs)와 [할당 계측기](../../../tools/tests/runtime-costs.rs)를 사용한다. Linux에서는 같은 순서를 셸에서 실행했다. LLVM IR은 O2, Rust 런타임은 opt-level 0이다. 입력마다 예열 한 번과 새 프로세스 15회의 표준 출력을 기대 바이트와 대조했다. 빈 main은 출력이 없다.

표준 라이브러리에는 별도 일괄 초기화 단계가 없다. 진입 직전 부동소수점 환경 초기화 시간을 ns 중앙값과 범위로 표시한다. Rust 전역 할당기의 할당 및 재할당 호출 수는 각각 중앙값이다. 진입 후 지연 초기화와 출력 비용은 본문에 포함한다. OS 로더, 프로세스 시작 전 비용과 RSS는 측정 대상에서 제외했다.

|환경|입력|초기화 ns|초기 할당|초기 재할당|본문 할당|본문 재할당|
|---|---|---:|---:|---:|---:|---:|
|[windows](windows-runtime-costs.json)|empty|0 (0–200)|0|0|0|0|
|[windows](windows-runtime-costs.json)|hello|200 (100–1100)|0|0|1|0|
|[windows](windows-runtime-costs.json)|utf8|1500 (900–2700)|0|0|64|0|
|[windows](windows-runtime-costs.json)|map|1100 (1000–1900)|0|0|64|0|
|[windows](windows-runtime-costs.json)|array_new|1200 (900–1700)|0|0|20|0|
|[linux](linux-runtime-costs.json)|empty|88 (69–181)|0|0|0|0|
|[linux](linux-runtime-costs.json)|hello|94 (80–151)|0|0|1|0|
|[linux](linux-runtime-costs.json)|utf8|91 (77–116)|0|0|64|0|
|[linux](linux-runtime-costs.json)|map|90 (79–122)|0|0|64|0|
|[linux](linux-runtime-costs.json)|array_new|212 (168–435)|0|0|20|0|

Windows의 0 ns 표본은 타이머 분해능 안에서 끝난 경우다. 초기화가 생략되었다는 의미는 아니다.
