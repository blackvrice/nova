# PERF-020-C · LLVM IR 생성

2cb6eae와 수정 후보를 [기존 환경과 판정 기준](README.md)으로 비교했다. 컴파일러가 런타임 선언 31개 그룹을 선택할 때 각 그룹마다 문장 목록을 다시 훑던 작업을 단일 순회로 합쳤다. 선언 순서는 유지한다. LLVM 임시 변수 이름을 만들 때 중간 문자열을 하나 줄이고 일반 명령은 출력 버퍼에 직접 추가한다.

Windows는 [직전 측정](ANALYSIS.md)과 새 후보 세 묶음을 비교했다. Linux는 기준과 예비 후보를 교대로 세 쌍 측정한 다음 Clippy에서 발견한 도달 불가능한 else 절을 지우고 최종 후보 세 묶음을 다시 측정했다. [예비 후보](linux-ir-preview.json)도 보존한다. 최종 후보는 두 플랫폼 모두 직전 빌드와 측정 시점이 다르므로 시간 변동을 포함한다. 각 묶음은 같은 입력을 5회 실행한 중앙값이다. 최종 후보와 비교하는 Linux 기준은 이번에 다시 빌드한 [2cb6eae](linux-ir-base.json)다.

Windows 예제 75개와 제네릭 벤치마크의 emit-ir 출력, 표준 오류 및 종료 코드가 직전 실행 파일과 동일했다. Windows와 Linux 모두 실제 LLVM 검사 포함 emission 91건을 실행했다.

저장소 루트에서 다음 명령으로 비교한다.

```sh
d=docs/development-v0.3/perf-020
node tools/tests/compare-benchmarks.mjs "$d/windows-analysis.json" "$d/windows-ir.json" --observed-max
node tools/tests/compare-benchmarks.mjs "$d/linux-ir-base.json" "$d/linux-ir.json" --observed-max
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/3b82c4c/linux-bf8d08b.json "$d/linux-ir.json" --observed-max
```

## windows

[직전](windows-analysis.json) · [이번](windows-ir.json). 49개 중 직전 대비 1개, 3b82c4c 대비 13개, bf8d08b 대비 10개 초과. 기존 예외 6건 중 1건이 이번에도 초과했다.

| 단계 | 직전 중앙 ms | 범위 | 이번 중앙 ms | 범위 | 변화 |
|---|---:|---:|---:|---:|---:|
| large_source/emit_ir | 4.4732 | 3.1657–4.9392 | 3.2445 | 2.3044–3.3398 | -27.5% |
| generic_ownership/emit_ir | 0.3814 | 0.377–0.4095 | 0.3067 | 0.3062–0.3262 | -19.6% |
| containers/emit_ir | 0.2288 | 0.209–0.2728 | 0.1765 | 0.1701–0.1814 | -22.9% |
| stdout_loop/emit_ir | 0.0744 | 0.0743–0.0887 | 0.0517 | 0.0481–0.0585 | -30.5% |

### 기존 예외

| 지표 | 단위 | bf8d08b 최대 | 현재 중앙 | 판정 |
|---|---|---:|---:|---|
| large_source/executable_size | bytes | 155136 | 156160 | 초과 |
| generic_ownership/verified_object_build | ms | 245.018 | 239.4232 | 이내 |
| containers/lex | ms | 0.0408 | 0.017 | 이내 |
| containers/mir_validate | ms | 0.2504 | 0.1452 | 이내 |
| containers/resolve_check_specialize | ms | 0.1576 | 0.1246 | 이내 |
| stdout_loop/lex | ms | 0.0128 | 0.0094 | 이내 |

### 직전 대비 초과한 지표

benchmark_process_peak_rss

## linux

[직전](linux-ir-base.json) · [이번](linux-ir.json). 49개 중 직전 대비 32개, 3b82c4c 대비 29개, bf8d08b 대비 22개 초과. 기존 예외 8건 중 2건이 이번에도 초과했다.

| 단계 | 직전 중앙 ms | 범위 | 이번 중앙 ms | 범위 | 변화 |
|---|---:|---:|---:|---:|---:|
| large_source/emit_ir | 0.989004 | 0.975674–1.027886 | 0.878373 | 0.873586–0.889744 | -11.2% |
| generic_ownership/emit_ir | 0.165922 | 0.165473–0.179634 | 0.158229 | 0.15305–0.160984 | -4.6% |
| containers/emit_ir | 0.087702 | 0.086149–0.088942 | 0.091254 | 0.086143–0.104137 | 4.1% |
| stdout_loop/emit_ir | 0.040293 | 0.038382–0.061605 | 0.048104 | 0.045825–0.05836 | 19.4% |

### 기존 예외

| 지표 | 단위 | bf8d08b 최대 | 현재 중앙 | 판정 |
|---|---|---:|---:|---|
| large_source/emit_ir | ms | 0.929915 | 0.878373 | 이내 |
| large_source/hir | ms | 0.575072 | 0.611206 | 초과 |
| large_source/lex | ms | 0.181203 | 0.139523 | 이내 |
| large_source/mir_validate | ms | 3.719651 | 1.033025 | 이내 |
| large_source/resolve_check_specialize | ms | 1.796743 | 1.434707 | 이내 |
| generic_ownership/emit_ir | ms | 0.153318 | 0.158229 | 초과 |
| generic_ownership/lex | ms | 0.021849 | 0.016404 | 이내 |
| generic_ownership/normalize | ms | 0.009002 | 0.005883 | 이내 |

### 직전 대비 초과한 지표

large_source/normalize, large_source/program_wall, large_source/resolve_check_specialize, large_source/verified_object_build, generic_ownership/hir, generic_ownership/lex, generic_ownership/mir_validate, generic_ownership/normalize, generic_ownership/parse, generic_ownership/program_wall, generic_ownership/resolve_check_specialize, generic_ownership/runtime_compile_link, generic_ownership/verified_object_build, containers/emit_ir, containers/hir, containers/lex, containers/mir_validate, containers/parse, containers/program_wall, containers/resolve_check_specialize, containers/runtime_compile_link, containers/verified_object_build, stdout_loop/hir, stdout_loop/lex, stdout_loop/normalize, stdout_loop/parse, stdout_loop/program_wall, stdout_loop/resolve_check_specialize, stdout_loop/runtime_compile_link, stdout_loop/verified_object_build, module_discovery/cache_disabled_load, module_discovery/warm_session_load
