# PERF-020 · 8649089 전체 재측정

기존 0.2 예외 14건 가운데 10건은 기준 이내이고 4건은 여전히 초과했다. 별도로 34건이 bf8d08b 대비 초과했다. 이전 예외 승인을 연장하지 않았으며 릴리스 판정은 열려 있다.

## 측정 방법

각 플랫폼에서 cargo bench --locked --offline -p nova-cli --bench conformance --no-run으로 빌드한 실행 파일에 5를 전달해 총 세 번 실행했다. 네 프로그램의 표준 출력과 모듈 캐시 동작 검사가 포함된다. Windows 종료 후 네트워크가 꺼진 nova-verify:llvm-21.1.8 컨테이너에서 Linux를 측정했다. 오브젝트 O2, 런타임 O0이다. 아래 파일은 원자료와 집계값을 함께 담고 있다.

- [windows](windows-shapes.json) · x86_64-pc-windows-msvc / Intel(R) Core(TM) i7-14700K / 28 logical CPUs / rustc 1.99.0 (b940084d7 2026-09-28) / clang version 21.1.8 / 381b4222-f694-41f0-9685-ff5bb260df2e
- [linux](linux-shapes.json) · x86_64-unknown-linux-gnu / Intel(R) Core(TM) i7-14700K / 28 logical CPUs / rustc 1.93.1 (01f6ddf75 2026-02-11) (built from a source tarball) / Ubuntu clang version 21.1.8 (6ubuntu1) / governor unknown

표시값은 소수점 이하 최대 7자리이며 판정에는 반올림 전 값을 사용했다. 각 지표는 세 묶음의 중앙값을 기준 세 묶음의 최대와 비교한다. 기준과 후보는 측정 시점이 달라 단일 변경의 효과를 분리할 수 없다. 아래 표의 마지막 세 열은 각 비교 대상보다 높은 지표 수이며 분모는 각각 49다. 신규는 0.2 예외 목록에 없었던 bf8d08b 초과 지표를 뜻한다.

| 호스트 | 기존 예외 | 여전히 초과 | 신규 | bf8d08b 대비 | 3b82c4c 대비 | PERF-020-C 대비 |
|---|---:|---:|---:|---:|---:|---:|
| windows | 6 | 3 | 24 | 27 | 27 | 36 |
| linux | 8 | 1 | 10 | 11 | 10 | 4 |

## 기존 예외 14건

| 호스트 | 지표 | 단위 | 기준 최대 | 후보 최소 | 후보 중앙 | 후보 최대 | 판정 |
|---|---|---|---:|---:|---:|---:|---|
| windows | large_source/executable_size | bytes | 155136 | 156160 | 156160 | 156160 | 재검토 |
| windows | generic_ownership/verified_object_build | ms | 245.018 | 283.0873 | 338.7536 | 614.1849 | 재검토 |
| windows | containers/lex | ms | 0.0408 | 0.0189 | 0.0192 | 0.0224 | 기준 이내 |
| windows | containers/mir_validate | ms | 0.2504 | 0.1735 | 0.2118 | 0.2886 | 기준 이내 |
| windows | containers/resolve_check_specialize | ms | 0.1576 | 0.1905 | 0.2028 | 0.2696 | 재검토 |
| windows | stdout_loop/lex | ms | 0.0128 | 0.0113 | 0.0124 | 0.0197 | 기준 이내 |
| linux | large_source/emit_ir | ms | 0.929915 | 0.874153 | 0.884977 | 0.888653 | 기준 이내 |
| linux | large_source/hir | ms | 0.575072 | 0.693027 | 0.726004 | 0.761853 | 재검토 |
| linux | large_source/lex | ms | 0.181203 | 0.138542 | 0.144449 | 0.153669 | 기준 이내 |
| linux | large_source/mir_validate | ms | 3.719651 | 0.797406 | 1.095381 | 1.33206 | 기준 이내 |
| linux | large_source/resolve_check_specialize | ms | 1.796743 | 1.55191 | 1.566324 | 1.610538 | 기준 이내 |
| linux | generic_ownership/emit_ir | ms | 0.153318 | 0.140618 | 0.144579 | 0.169143 | 기준 이내 |
| linux | generic_ownership/lex | ms | 0.021849 | 0.014851 | 0.016917 | 0.023987 | 기준 이내 |
| linux | generic_ownership/normalize | ms | 0.009002 | 0.005378 | 0.005545 | 0.008318 | 기준 이내 |

## 추가 검토 대상

| 호스트 | 지표 | 단위 | 기준 최대 | 후보 최소 | 후보 중앙 | 후보 최대 | 판정 |
|---|---|---|---:|---:|---:|---:|---|
| windows | large_source/emit_ir | ms | 3.0352 | 2.327 | 3.2193 | 3.2807 | 재검토 |
| windows | large_source/hir | ms | 1.8891 | 2.0997 | 2.1809 | 2.6682 | 재검토 |
| windows | large_source/parse | ms | 1.0926 | 1.0484 | 1.2094 | 1.2719 | 재검토 |
| windows | large_source/program_wall | ms | 52.5629 | 51.8194 | 53.7282 | 62.1372 | 재검토 |
| windows | large_source/runtime_compile_link | ms | 674.5952 | 1041.7031 | 1063.6844 | 1132.3883 | 재검토 |
| windows | large_source/verified_object_build | ms | 259.6237 | 278.4894 | 281.6733 | 300.3792 | 재검토 |
| windows | generic_ownership/emit_ir | ms | 0.3395 | 0.3217 | 0.3429 | 0.3496 | 재검토 |
| windows | generic_ownership/hir | ms | 0.1793 | 0.1756 | 0.2316 | 0.2353 | 재검토 |
| windows | generic_ownership/parse | ms | 0.1308 | 0.1223 | 0.1747 | 0.1964 | 재검토 |
| windows | generic_ownership/program_wall | ms | 49.5228 | 61.1144 | 75.9285 | 118.0037 | 재검토 |
| windows | generic_ownership/resolve_check_specialize | ms | 1.421 | 1.249 | 1.4552 | 1.5255 | 재검토 |
| windows | generic_ownership/runtime_compile_link | ms | 677.789 | 1126.6167 | 1455.116 | 2175.9647 | 재검토 |
| windows | generic_ownership/executable_size | bytes | 165376 | 165888 | 165888 | 165888 | 재검토 |
| windows | containers/hir | ms | 0.0974 | 0.089 | 0.1019 | 0.1446 | 재검토 |
| windows | containers/parse | ms | 0.0389 | 0.0483 | 0.0628 | 0.0801 | 재검토 |
| windows | containers/program_wall | ms | 75.1841 | 85.8737 | 88.5855 | 169.1748 | 재검토 |
| windows | containers/runtime_compile_link | ms | 727.3782 | 1116.4379 | 1266.4588 | 2429.2753 | 재검토 |
| windows | containers/verified_object_build | ms | 227.5121 | 273.3147 | 291.9635 | 539.0417 | 재검토 |
| windows | containers/executable_size | bytes | 198144 | 200192 | 200192 | 200192 | 재검토 |
| windows | stdout_loop/verified_object_build | ms | 245.8052 | 233.8789 | 250.9073 | 634.557 | 재검토 |
| windows | module_discovery/cache_disabled_load | ms | 30.0435 | 30.3371 | 31.3844 | 41.5231 | 재검토 |
| windows | module_discovery/cold_session_load | ms | 31.6829 | 33.7681 | 35.3346 | 46.3496 | 재검토 |
| windows | module_discovery/single_edit_load | ms | 30.5928 | 32.4026 | 32.7064 | 44.1426 | 재검토 |
| windows | module_discovery/warm_session_load | ms | 30.1141 | 29.6341 | 32.472 | 43.5253 | 재검토 |
| linux | large_source/program_wall | ms | 0.941081 | 0.707454 | 0.976873 | 1.123377 | 재검토 |
| linux | large_source/runtime_compile_link | ms | 406.046084 | 568.980419 | 667.882608 | 846.960417 | 재검토 |
| linux | large_source/executable_size | bytes | 11852744 | 12032536 | 12032536 | 12032536 | 재검토 |
| linux | generic_ownership/runtime_compile_link | ms | 386.264743 | 602.542466 | 619.378105 | 814.426421 | 재검토 |
| linux | generic_ownership/executable_size | bytes | 11870088 | 12049936 | 12049936 | 12049936 | 재검토 |
| linux | containers/parse | ms | 0.017888 | 0.018243 | 0.018842 | 0.019644 | 재검토 |
| linux | containers/runtime_compile_link | ms | 433.808056 | 574.561536 | 604.161509 | 702.315089 | 재검토 |
| linux | containers/executable_size | bytes | 11932136 | 12112384 | 12112384 | 12112384 | 재검토 |
| linux | stdout_loop/runtime_compile_link | ms | 561.289195 | 597.96886 | 659.788793 | 684.690323 | 재검토 |
| linux | stdout_loop/executable_size | bytes | 11852888 | 12032752 | 12032752 | 12032752 | 재검토 |

## 해석 및 재현

두 플랫폼 모두 런타임 컴파일과 링크를 먼저 조사한다. Linux에서 네 프로그램 모두 이 단계와 실행 파일 크기가 초과했다. Windows에서는 generic_ownership의 런타임 컴파일·링크 묶음 중앙값이 1,126.6~2,176.0 ms로 변동했다. 전체 단계에 공통으로 영향을 주는 호스트 요인을 분리하려면 같은 시점에 기준과 후보를 교차 측정해야 한다. [타입 분석 할당량 실험](SHAPES.md)은 별개이며 공식 결과를 대체하지 않는다.

저장소 루트에서 os에 windows 또는 linux를 지정한다. 종료 코드 1은 초과 지표가 있다는 뜻이다. 다른 기준은 첫 번째 입력 파일만 교체해 확인한다.

~~~sh
os=windows
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/3b82c4c/$os-bf8d08b.json docs/development-v0.3/perf-020/$os-shapes.json --observed-max
~~~
