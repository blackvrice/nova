# Phase 5.5 문자열 개선 결과

1. **기존 구조와 비용** — bafafe0에서 concat은 연결 때마다 전체 결과를 복사했다. 길이가 일정한 조각을 계속 붙이면 총 복사량이 조각 수의 제곱에 비례한다.
2. **메모리** — x64의 데이터 포인터, 바이트 길이, 소유자 포인터 24바이트를 유지한다. 동적 소유자의 UTF-8 Vec 여유 공간을 재사용한다. [메모리 모델](STRING_MEMORY_MODEL.md)
3. **가변성과 소유권** — var 또는 change로 수정한다. let, 읽기 인자, 이동한 값, 살아 있는 뷰의 소유자에는 쓸 수 없다. 두 값을 유지하려면 clone을 사용한다.
4. **쓰기 시 복사** — 단독 버퍼는 재사용하고 리터럴과 공유 버퍼는 분리한다. 자기 삽입 시 원본을 먼저 보존한다. 일반 확장은 최소 8바이트에서 두 배로 늘린다.
5. **API** — +, +=, clone, append, appendChar, insert, remove, truncate, clear, capacity, reserve, shrinkToFit, replaceInPlace, trimInPlace, trimStartInPlace, trimEndInPlace, toStringBuilder를 지원한다. 편집 위치는 Unicode 스칼라, 용량은 바이트 기준이다. [호출 규칙](STRING_AND_UNICODE.md)
6. **변경 파일** — 아래에 기준 측정과 구현 커밋의 파일을 수록했다.
7. **호환성** — 기존 concat과 보간을 유지하고 연산자는 0.2 판본에 적용했다. 새 편집 심볼을 호출하는 바이너리에는 새 런타임이 필요하다.

## 8~9. 시간과 메모리

Windows x64 최적화 런타임에서 a한🙂를 1,000회 추가한 [기존 측정](STRING_BENCHMARK.md)이다. Builder는 마지막 UTF-8 변환 여부를 구분한다.

|경로|중앙값 µs|할당|재할당|누적 요청 B|
|---|---:|---:|---:|---:|
|기준 concat|260.3|2000|0|4036000|
|개선 후 concat|310.2|2000|0|4036000|
|append|27.0|2|10|16408|
|reserve 후 append|24.5|2|0|8032|
|StringBuilder|32.1|10|0|33536|
|StringBuilder → string|50.4|12|0|41568|

기존 concat은 오히려 느려졌다. 반복 연결에서 할당량을 줄이려면 append나 +=를 사용해야 한다.

## 10~14. 검증과 후속 작업

10. [Phase 5.5 검증 기록](PROGRESS.md)에서 V3-STR-001~011의 근거와 플랫폼별 결과를 확인할 수 있다. Windows workspace 980건과 별도 native_profiles 37건이 통과했다. 양 플랫폼에서 문자열 네이티브 경로를 확인했다.
11. Linux 동일 조건 성능 비교와 프로세스 RSS 비교는 이 표에서 검증하지 않았다. 할당기 내부 복사도 제외한다.
12. 공유본 반복 수정은 매번 분리할 수 있다. 중간 삽입과 삭제는 꼬리를 이동한다. 비원자적 참조 수는 스레드 간 임의 공유를 지원하지 않는다.
13. concat 회귀 원인 분석, Unicode 위치 탐색 비용 측정, 짧은 문자열 인라인 저장의 ABI 비용 비교를 후속 후보로 둔다.
14. STD-003-B 재개 조건을 충족했으며 b6e3ba8에서 범위 검사와 요소 교체를 구현했다.

## 변경 파일 목록

bafafe0에서 915c334까지의 차이이며 이후 컬렉션 작업은 제외한다.

- crates/nova-cli/runtime/stage_a.rs
- crates/nova-cli/runtime/string_bench.rs
- crates/nova-cli/tests/cli.rs
- crates/nova-cli/tests/native_profiles.rs
- crates/nova-cli/tests/runtime_abi.rs
- crates/nova-codegen-llvm/src/emit.rs
- crates/nova-mir/src/effects.rs
- crates/nova-mir/src/lib.rs
- crates/nova-mir/src/lower.rs
- crates/nova-mir/src/validate.rs
- crates/nova-typecheck/src/arrays.rs
- crates/nova-typecheck/src/const_eval.rs
- crates/nova-typecheck/src/lib.rs
- crates/nova-typecheck/src/primitives.rs
- crates/nova-types/src/lib.rs
- docs/development-v0.3/COMPATIBILITY.md
- docs/development-v0.3/FEATURE_MATRIX.md
- docs/development-v0.3/KNOWN_LIMITATIONS.md
- docs/development-v0.3/LANGUAGE_SPEC.md
- docs/development-v0.3/MEMORY_SAFETY.md
- docs/development-v0.3/MIGRATION_GUIDE.md
- docs/development-v0.3/PERFORMANCE.md
- docs/development-v0.3/PROGRESS.md
- docs/development-v0.3/RELEASE_CHECKLIST.md
- docs/development-v0.3/RELEASE_NOTES.md
- docs/development-v0.3/STANDARD_LIBRARY.md
- docs/development-v0.3/STDLIB_API_MATRIX.md
- docs/development-v0.3/STRING_AND_UNICODE.md
- docs/development-v0.3/STRING_BENCHMARK.md
- docs/development-v0.3/STRING_MEMORY_MODEL.md
- docs/development-v0.3/TASKS.md
- docs/development-v0.3/TEST_PLAN.md
- docs/development-v0.3/TYPE_SYSTEM.md
- docs/development-v0.3/string-baseline.csv
- docs/development-v0.3/string-candidate.csv
- docs/roadmap/PROGRESS.md

## 후속 검증 · 6c05c3b

[Linux 기준 및 후보 측정](STRING_BENCHMARK.md#linux-x64-재측정)으로 최초 보고의 Linux 성능 미측정 항목을 보완했다. 전체 workspace 시험도 Windows 1,038건과 Linux 1,045건이 통과했다. 당시 측정에 별도 Sanitizer, Miri 및 SSO 비교는 포함하지 않았다. 이후 [전체 개발 검증](COMPLETION_REPORT.md)에서 런타임 안전성 검사를 수행했다. SSO 비교는 미실행이다.
