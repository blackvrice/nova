# PERF-020-E · 프로그램에서 참조하는 런타임 심볼

## 구현

[CLI의 런타임 소스 선택](../../../crates/nova-cli/src/runtime.rs)은 실행 파일용 LLVM 모듈에서 nova_로 시작하는 심볼 이름을 모은다. 직접 호출뿐 아니라 선언, 함수 포인터와 원소 해제 콜백도 포함한다. 전체 소스를 유지하면서 참조되지 않은 단순 Rust 함수 선언에서만 no_mangle을 생략한다. Rust 내부 의존성은 rustc가 추적하므로 선택된 함수가 다른 런타임 함수를 호출할 수 있다. 함수 본문을 잘라 내거나 LLVM 문자열을 Rust 코드로 삽입하지 않는다.

인식하지 못하는 Rust 시그니처와 매크로는 기존 내보내기를 유지한다. LLVM의 따옴표 심볼이 있으면 전체 내보내기를 유지한다. 줄 번호를 보존하고 패키지 캐시의 runtime_hash에는 실제로 쓴 소스를 반영한다. 독립 빌드에 쓰는 stage_a.rs의 공개 심볼과 런타임 ABI 버전은 그대로다.

[벤치마크](../../../crates/nova-cli/benches/conformance.rs)도 같은 소스 선택과 파일 쓰기를 runtime_compile_link 시간 안에서 수행한다. 기존 벤치마크는 전체 stage_a.rs를 직접 컴파일했으며, 새 경로는 CLI처럼 단일 파일에 내장 모듈을 포함한다. 이 비교는 두 경로의 전체 비용 차이를 나타낸다. 동일한 네 프로그램, 출력 검증, 캐시 검사, 최적화 수준과 판정 기준을 유지한다.

## c71902f 측정

[직전 8649089](RECHECK.md)와 같은 도구, CPU 및 최적화 설정에서 Windows를 먼저 측정한 뒤 네트워크 없는 Linux 컨테이너로 측정했다. 각 프로그램을 다섯 번 실행하는 묶음을 세 번 반복했다. 표는 각 묶음 중앙값 세 개의 중앙값이다. [Windows 원자료](windows-exports.json)와 [Linux 원자료](linux-exports.json)에 각 측정값과 도구 버전이 포함된다.

| 호스트 | 입력 | 이전 컴파일·링크 ms | 이번 ms | 변화 | 이전 크기 B | 이번 크기 B |
|---|---|---:|---:|---:|---:|---:|
| windows | large_source | 1063.684 | 733.653 | -31.03% | 156160 | 155648 |
| windows | generic_ownership | 1455.116 | 758.905 | -47.85% | 165888 | 165376 |
| windows | containers | 1266.459 | 785.475 | -37.98% | 200192 | 199168 |
| windows | stdout_loop | 1155.858 | 946.169 | -18.14% | 155136 | 154624 |
| linux | large_source | 667.883 | 371.008 | -44.45% | 12032536 | 11832944 |
| linux | generic_ownership | 619.378 | 380.981 | -38.49% | 12049936 | 11846304 |
| linux | containers | 604.162 | 399.511 | -33.87% | 12112384 | 11922944 |
| linux | stdout_loop | 659.789 | 374.737 | -43.20% | 12032752 | 11833160 |

모든 입력에서 두 지표가 낮아졌다. 측정 시점이 다르며 직전 Windows 시간 변동이 크므로 변화율 전체를 내보내기 선택만의 효과로 볼 수 없다. 컴파일·링크 시간에는 rustc와 시스템 링커 양쪽이 포함된다.

## 기준 최대를 넘은 지표

| 호스트 | bf8d08b 대비 | 3b82c4c 대비 | 8649089 대비 |
|---|---:|---:|---:|
| Windows | 21 / 49 | 25 / 49 | 3 / 49 |
| Linux | 3 / 49 | 6 / 49 | 11 / 49 |

0.2 예외 14건 중 이번에도 bf8d08b 최댓값을 넘은 항목은 Windows large_source/executable_size, generic_ownership/verified_object_build, stdout_loop/lex와 Linux large_source/hir다. Windows containers/resolve_check_specialize는 기준 이내로 돌아왔고 stdout_loop/lex가 다시 초과했다. 기존 예외를 제외한 20건도 검토 대상이다. 아래 표는 bf8d08b와 비교한다. 판정 후 표시값만 소수점 이하 최대 7자리로 반올림했다.

| 호스트 | 지표 | 단위 | 기준 최대 | 후보 최소 | 후보 중앙 | 후보 최대 |
|---|---|---|---:|---:|---:|---:|
| windows | large_source/emit_ir | ms | 3.0352 | 3.3151 | 3.3865 | 3.6702 |
| windows | large_source/runtime_compile_link | ms | 674.5952 | 723.7908 | 733.6527 | 742.3749 |
| windows | large_source/verified_object_build | ms | 259.6237 | 266.2251 | 266.2453 | 268.0559 |
| windows | large_source/executable_size | bytes | 155136 | 155648 | 155648 | 155648 |
| windows | generic_ownership/hir | ms | 0.1793 | 0.1859 | 0.1913 | 0.1946 |
| windows | generic_ownership/parse | ms | 0.1308 | 0.1274 | 0.1357 | 0.14 |
| windows | generic_ownership/program_wall | ms | 49.5228 | 49.6191 | 51.5912 | 64.4996 |
| windows | generic_ownership/runtime_compile_link | ms | 677.789 | 743.771 | 758.9053 | 1001.7878 |
| windows | generic_ownership/verified_object_build | ms | 245.018 | 249.4358 | 254.7263 | 335.2538 |
| windows | containers/program_wall | ms | 75.1841 | 75.3323 | 77.5195 | 110.268 |
| windows | containers/runtime_compile_link | ms | 727.3782 | 773.8834 | 785.4752 | 2576.2482 |
| windows | containers/verified_object_build | ms | 227.5121 | 227.1528 | 227.9047 | 344.4765 |
| windows | containers/executable_size | bytes | 198144 | 199168 | 199168 | 199168 |
| windows | stdout_loop/emit_ir | ms | 0.063 | 0.053 | 0.0781 | 0.0919 |
| windows | stdout_loop/hir | ms | 0.0468 | 0.0299 | 0.0566 | 0.063 |
| windows | stdout_loop/lex | ms | 0.0128 | 0.0089 | 0.0135 | 0.0156 |
| windows | stdout_loop/verified_object_build | ms | 245.8052 | 211.7224 | 281.2879 | 297.4734 |
| windows | module_discovery/cache_disabled_load | ms | 30.0435 | 31.7906 | 32.1751 | 42.4425 |
| windows | module_discovery/cold_session_load | ms | 31.6829 | 31.2351 | 37.0976 | 45.17 |
| windows | module_discovery/single_edit_load | ms | 30.5928 | 30.5943 | 33.3099 | 41.4079 |
| windows | module_discovery/warm_session_load | ms | 30.1141 | 29.5208 | 32.6912 | 38.1991 |
| linux | large_source/hir | ms | 0.575072 | 0.578075 | 0.615679 | 0.65002 |
| linux | containers/hir | ms | 0.035553 | 0.037876 | 0.038676 | 0.043021 |
| linux | containers/parse | ms | 0.017888 | 0.01874 | 0.020429 | 0.023001 |

## 검증과 재현

Windows workspace 1,038건과 Linux 1,045건, 양 플랫폼의 별도 native_profiles 전체 85건씩 통과했다. Windows에서는 runtime_abi 2건으로 독립 런타임의 심볼과 이전 ABI 교차 링크 방향도 확인했다. 모듈 선택 경로는 별도 단위 시험과 실제 프로그램에서 검증했다.

~~~sh
cargo bench --locked --offline -p nova-cli --bench conformance --no-run
os=linux
d=docs/development-v0.3/perf-020
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/3b82c4c/$os-bf8d08b.json "$d/$os-exports.json" --observed-max
node tools/tests/compare-benchmarks.mjs "$d/$os-shapes.json" "$d/$os-exports.json" --observed-max
~~~

os를 windows로 바꾸면 Windows 판정을 확인할 수 있다. 재측정은 빌드된 conformance 실행 파일에 5를 전달해 세 번 실행하고 각 JSON을 compare-benchmarks.mjs --calibrate에 순서대로 전달한다. 초과 지표가 남아 있어 PERF-020은 미완료다.
