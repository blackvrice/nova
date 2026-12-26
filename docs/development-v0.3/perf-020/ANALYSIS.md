# PERF-020-B · 분석 결과 재사용

직전 5535d0e와 이번 변경의 실제 CLI 경로를 [같은 입력, 측정 환경과 집계 방식](README.md)으로 비교했다. Windows와 Linux에서 각각 새 후보를 5회씩 3묶음 측정했다. 기준값은 직전 실험의 수정 후 세 묶음이다. 같은 세션에서 번갈아 측정한 결과가 아니므로 시스템 부하와 시간에 따른 변동을 포함한다.

## 변경 범위

- 특수화 루프에서는 방금 계산한 이름 해석 결과를 같은 모듈의 타입 검사에 사용한다. 공개 check는 외부에서 전달한 이름 해석 표를 계속 대조한다.
- Analysis는 컴파일러가 생성한 모듈과 분석 표를 묶어서 읽기 전용으로 제공한다. 이를 분리하면 증명이 소모된다. 공개 lower는 수정 가능한 표를 받으므로 기존 재계산 검사를 유지한다.
- lower_analysis는 앞 단계 진단을 확인하고 MIR을 생성한다. 검증과 효과 검사가 모두 통과해야 VerifiedModule을 반환한다. CodegenUnit::from_verified는 이를 소모해 코드 생성 단위로 옮긴다. 원시 MIR을 받는 CodegenUnit::new는 계속 검증한다.
- 벤치마크는 CLI와 같은 경로를 사용한다. resolve_check_specialize에는 모든 특수화 라운드, mir_validate에는 MIR 생성, 검증, 효과 검사 및 코드 생성 단위 구성이 포함된다. 입력, 표준 출력 대조, 반복 수, 판정식은 유지했다.

## 판정 재현

저장소 루트에서 다음 명령을 실행한다. linux 파일도 같은 방식으로 비교한다.

```sh
d=docs/development-v0.3/perf-020
node tools/tests/compare-benchmarks.mjs "$d/windows-post.json" "$d/windows-analysis.json" --observed-max
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/3b82c4c/windows-bf8d08b.json "$d/windows-analysis.json" --observed-max
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/3b82c4c/windows-3b82c4c.json "$d/windows-analysis.json" --observed-max
```

## windows

[직전](windows-post.json) · [이번](windows-analysis.json). 49개 중 직전 대비 20개, 3b82c4c 대비 25개, bf8d08b 대비 26개 초과. 기존 예외 6건 중 3건이 이번에도 초과했다.

| 단계 | 직전 중앙 ms | 범위 | 이번 중앙 ms | 범위 | 변화 |
|---|---:|---:|---:|---:|---:|
| large_source/mir_validate | 9.5995 | 8.6671–13.1638 | 4.4311 | 4.0399–4.5912 | -53.8% |
| large_source/resolve_check_specialize | 4.5661 | 4.4276–5.1298 | 4.391 | 3.7055–6.9627 | -3.8% |
| generic_ownership/mir_validate | 0.8891 | 0.8411–0.9153 | 0.4333 | 0.3773–0.4985 | -51.3% |
| generic_ownership/resolve_check_specialize | 1.3481 | 1.2697–1.4692 | 1.2609 | 1.2275–1.863 | -6.5% |
| containers/mir_validate | 0.283 | 0.2772–0.2844 | 0.1942 | 0.1664–0.2152 | -31.4% |
| containers/resolve_check_specialize | 0.1835 | 0.1695–0.1929 | 0.1623 | 0.1504–0.2356 | -11.6% |
| stdout_loop/mir_validate | 0.1574 | 0.1082–0.1761 | 0.103 | 0.1019–0.1088 | -34.6% |
| stdout_loop/resolve_check_specialize | 0.0995 | 0.0881–0.1101 | 0.1038 | 0.0912–0.1291 | 4.3% |

### 기존 예외

| 지표 | 단위 | bf8d08b 최대 | 현재 중앙 | 판정 |
|---|---|---:|---:|---|
| large_source/executable_size | bytes | 155136 | 156160 | 초과 |
| generic_ownership/verified_object_build | ms | 245.018 | 278.3416 | 초과 |
| containers/lex | ms | 0.0408 | 0.019 | 이내 |
| containers/mir_validate | ms | 0.2504 | 0.1942 | 이내 |
| containers/resolve_check_specialize | ms | 0.1576 | 0.1623 | 초과 |
| stdout_loop/lex | ms | 0.0128 | 0.0126 | 이내 |

### 직전 대비 초과한 지표

large_source/emit_ir, large_source/lex, large_source/normalize, large_source/parse, large_source/verified_object_build, generic_ownership/emit_ir, generic_ownership/program_wall, generic_ownership/runtime_compile_link, generic_ownership/verified_object_build, containers/lex, containers/program_wall, containers/runtime_compile_link, containers/verified_object_build, stdout_loop/hir, stdout_loop/lex, stdout_loop/parse, stdout_loop/verified_object_build, module_discovery/cache_disabled_load, module_discovery/cold_session_load, module_discovery/warm_session_load

## linux

[직전](linux-post.json) · [이번](linux-analysis.json). 49개 중 직전 대비 8개, 3b82c4c 대비 17개, bf8d08b 대비 15개 초과. 기존 예외 8건 중 2건이 이번에도 초과했다.

| 단계 | 직전 중앙 ms | 범위 | 이번 중앙 ms | 범위 | 변화 |
|---|---:|---:|---:|---:|---:|
| large_source/mir_validate | 3.591524 | 2.842595–4.110014 | 0.899921 | 0.728239–1.009789 | -74.9% |
| large_source/resolve_check_specialize | 1.636248 | 1.473531–1.645836 | 1.056802 | 1.037235–1.476866 | -35.4% |
| generic_ownership/mir_validate | 0.363921 | 0.335821–0.384691 | 0.165827 | 0.162178–0.170258 | -54.4% |
| generic_ownership/resolve_check_specialize | 0.528413 | 0.464779–0.552701 | 0.408507 | 0.384198–0.440537 | -22.7% |
| containers/mir_validate | 0.13094 | 0.126592–0.14653 | 0.096183 | 0.083283–0.105262 | -26.5% |
| containers/resolve_check_specialize | 0.089179 | 0.086787–0.115077 | 0.098725 | 0.079802–0.109514 | 10.7% |
| stdout_loop/mir_validate | 0.075125 | 0.070128–0.083797 | 0.059774 | 0.049366–0.072396 | -20.4% |
| stdout_loop/resolve_check_specialize | 0.055967 | 0.052898–0.056217 | 0.05676 | 0.041968–0.066952 | 1.4% |

### 기존 예외

| 지표 | 단위 | bf8d08b 최대 | 현재 중앙 | 판정 |
|---|---|---:|---:|---|
| large_source/emit_ir | ms | 0.929915 | 0.992091 | 초과 |
| large_source/hir | ms | 0.575072 | 0.506302 | 이내 |
| large_source/lex | ms | 0.181203 | 0.112297 | 이내 |
| large_source/mir_validate | ms | 3.719651 | 0.899921 | 이내 |
| large_source/resolve_check_specialize | ms | 1.796743 | 1.056802 | 이내 |
| generic_ownership/emit_ir | ms | 0.153318 | 0.1742 | 초과 |
| generic_ownership/lex | ms | 0.021849 | 0.015778 | 이내 |
| generic_ownership/normalize | ms | 0.009002 | 0.005396 | 이내 |

### 직전 대비 초과한 지표

large_source/emit_ir, large_source/normalize, generic_ownership/program_wall, containers/emit_ir, stdout_loop/emit_ir, stdout_loop/normalize, stdout_loop/parse, stdout_loop/resolve_check_specialize
