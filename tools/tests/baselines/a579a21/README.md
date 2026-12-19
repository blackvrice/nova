# 0.2 개발 스냅샷 성능 비교

비교 대상은 bf8d08b와 a579a21이다. 아래 값은 출력 전용 경로를 다시 분리하기 **전**에 측정했다. 두 버전을 먼저 빌드하고 forward는 기준부터, reverse는 후보부터 번갈아 세 쌍을 실행했다. cargo bench --locked --offline -p nova-cli --bench conformance -- 5로 한 번에 5회 반복했다. 객체 O2, 런타임 O0, LLVM 21.1.8을 사용했다. Windows x64 MSVC는 균형 조정 전원 설정, Linux x64 GNU는 네트워크 없는 nova-verify:llvm-21.1.8 컨테이너에서 측정했다. Linux의 호스트 전원 설정은 컨테이너 안에서 확인하지 못했다. 두 플랫폼 측정은 겹치지 않게 했다.

단계별로 기준 3회의 최대보다 후보 3회의 중앙값이 큰 항목은 재검토한다. 입력과 기대 출력 해시는 각 원자료에 포함된다. 표에는 양방향 중 한 번이라도 초과한 항목을 싣는다. **굵은 값**은 초과한 비교다.

## windows

49개 중 forward 12개, reverse 19개, 양쪽 공통 9개가 기준을 초과했다.

|지표|단위|forward 기준 최대 → 후보 중앙|reverse 기준 최대 → 후보 중앙|
|---|---|---:|---:|
|large_source/runtime_compile_link|ms|**663.8383 → 689.5808**|699.804 → 657.3331|
|large_source/executable_size|bytes|**155136 → 161280**|**155136 → 161280**|
|generic_ownership/emit_ir|ms|0.3369 → 0.3235|**0.3362 → 0.3392**|
|generic_ownership/mir_validate|ms|0.8415 → 0.8375|**0.8461 → 0.8867**|
|generic_ownership/program_wall|ms|50.1775 → 46.8979|**48.5816 → 48.6474**|
|generic_ownership/resolve_check_specialize|ms|1.3013 → 1.241|**1.3054 → 1.371**|
|generic_ownership/runtime_compile_link|ms|**674.8012 → 675.7894**|**660.0977 → 663.6192**|
|generic_ownership/executable_size|bytes|**165376 → 171008**|**165376 → 171008**|
|containers/emit_ir|ms|**0.1939 → 0.2125**|0.1988 → 0.1954|
|containers/lex|ms|**0.0167 → 0.0233**|**0.0186 → 0.0211**|
|containers/mir_validate|ms|**0.2469 → 0.2553**|**0.2365 → 0.258**|
|containers/normalize|ms|**0.0068 → 0.0069**|**0.0081 → 0.0082**|
|containers/program_wall|ms|74.9665 → 72.495|**71.6974 → 73.6342**|
|containers/resolve_check_specialize|ms|**0.1466 → 0.1492**|**0.1475 → 0.154**|
|containers/executable_size|bytes|**198144 → 204288**|**198144 → 204288**|
|stdout_loop/emit_ir|ms|0.0642 → 0.0491|**0.0524 → 0.0532**|
|stdout_loop/lex|ms|0.0111 → 0.0111|**0.0112 → 0.0121**|
|stdout_loop/parse|ms|0.0119 → 0.0112|**0.0109 → 0.0127**|
|stdout_loop/resolve_check_specialize|ms|0.0846 → 0.0727|**0.0819 → 0.0836**|
|stdout_loop/runtime_compile_link|ms|672.9703 → 652.0522|**652.8958 → 657.0636**|
|stdout_loop/executable_size|bytes|**155136 → 160768**|**155136 → 160768**|
|module_discovery/cold_session_load|ms|**31.1996 → 31.3843**|32.3196 → 30.7051|

## linux

49개 중 forward 17개, reverse 23개, 양쪽 공통 11개가 기준을 초과했다.

|지표|단위|forward 기준 최대 → 후보 중앙|reverse 기준 최대 → 후보 중앙|
|---|---|---:|---:|
|large_source/lex|ms|**0.165074 → 0.174181**|**0.15916 → 0.163623**|
|large_source/mir_validate|ms|**3.372013 → 3.520806**|3.195123 → 3.13872|
|large_source/normalize|ms|**0.070087 → 0.070272**|0.069033 → 0.065591|
|large_source/runtime_compile_link|ms|317.290277 → 313.842516|**313.477025 → 314.9997**|
|large_source/verified_object_build|ms|68.067142 → 67.87889|**65.448092 → 65.486128**|
|large_source/executable_size|bytes|**11852744 → 11860648**|**11852744 → 11860648**|
|generic_ownership/hir|ms|**0.06774 → 0.068591**|**0.066245 → 0.0671**|
|generic_ownership/lex|ms|**0.019963 → 0.021669**|**0.019187 → 0.02115**|
|generic_ownership/parse|ms|**0.032345 → 0.035497**|**0.029856 → 0.030204**|
|generic_ownership/runtime_compile_link|ms|**314.40358 → 322.60481**|314.437316 → 309.197898|
|generic_ownership/executable_size|bytes|**11870088 → 11877984**|**11870088 → 11877984**|
|containers/emit_ir|ms|0.08314 → 0.078576|**0.079585 → 0.07964**|
|containers/hir|ms|**0.03263 → 0.033001**|**0.031179 → 0.033555**|
|containers/lex|ms|0.012699 → 0.012077|**0.01097 → 0.013093**|
|containers/mir_validate|ms|0.132811 → 0.124739|**0.117858 → 0.122302**|
|containers/normalize|ms|0.004454 → 0.004107|**0.004113 → 0.004467**|
|containers/parse|ms|0.017397 → 0.017282|**0.014921 → 0.017754**|
|containers/resolve_check_specialize|ms|0.10051 → 0.091296|**0.079971 → 0.092434**|
|containers/runtime_compile_link|ms|358.542323 → 324.698841|**307.474136 → 311.740933**|
|containers/executable_size|bytes|**11932136 → 11940032**|**11932136 → 11940032**|
|stdout_loop/lex|ms|**0.006125 → 0.006613**|**0.005735 → 0.005757**|
|stdout_loop/mir_validate|ms|0.074403 → 0.069268|**0.066157 → 0.068174**|
|stdout_loop/parse|ms|**0.007435 → 0.008305**|**0.006913 → 0.008217**|
|stdout_loop/resolve_check_specialize|ms|0.066117 → 0.055489|**0.050796 → 0.054141**|
|stdout_loop/runtime_compile_link|ms|334.464678 → 317.687422|**304.671981 → 311.696746**|
|stdout_loop/executable_size|bytes|**11852888 → 11860864**|**11852888 → 11860864**|
|module_discovery/cache_disabled_load|ms|**0.614971 → 0.629444**|0.642397 → 0.629965|
|module_discovery/cold_session_load|ms|**0.798756 → 0.799427**|0.838377 → 0.798145|
|module_discovery/single_edit_load|ms|**0.582838 → 0.584864**|0.597848 → 0.565952|

## 재검사

저장소 루트에서 다음 비교를 실행한다. reverse와 linux에도 같은 방법을 쓴다. 초과가 한 건 이상이면 종료 코드 1, 비교 입력 오류는 2이다.

~~~sh
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/a579a21/forward/windows-bf8d08b.json tools/tests/baselines/a579a21/forward/windows-a579a21.json --observed-max
~~~

## 원인 분리 실험

두 순서와 두 플랫폼에서 네 실행 파일의 크기가 모두 증가했다. a579a21의 nova_print가 nova_output으로 위임하면서 stdout만 사용하는 구판 바이너리에 stderr 및 동적 Write 경로도 들어간다. 동일 입력으로 생성한 객체 하나를 각 런타임에 다시 연결했다. 마지막 열은 구판 nova_print의 표준 출력 전용 경로를 복원하고 0.2 nova_output과 포맷 지원은 유지한 결과다. 각 행의 세 실행 파일에서 종료 상태와 표준 출력이 일치했다. 개별 객체 비교는 위의 반복 벤치마크와 빌드 경로가 달라 Windows 파일 크기에 약간의 차이가 있다.

| 호스트 | 입력 | bf8d08b 런타임 (B) | a579a21 런타임 (B) | 경로 분리 (B) |
|---|---|---:|---:|---:|
| Windows | large_source | 155136 | 161280 | 155648 |
| Windows | generic_ownership | 164864 | 171008 | 164864 |
| Windows | containers | 197632 | 204288 | 198144 |
| Windows | stdout_loop | 155136 | 160768 | 154624 |
| Linux | large_source | 11852744 | 11860648 | 11852664 |
| Linux | generic_ownership | 11870088 | 11877984 | 11870008 |
| Linux | containers | 11932136 | 11940032 | 11932056 |
| Linux | stdout_loop | 11852888 | 11860864 | 11852888 |

Linux 네 사례는 기준 이하로 돌아왔다. Windows large_source와 containers는 여전히 512 B 크다. 크기 비교는 개별 입력의 연결 결과만 설명한다. 이 변경 이후 전체 벤치마크 재실행과 기준 초과 시간의 원인 확인은 남았다. 기존 자료에서 Windows containers의 lex, normalize, mir_validate, resolve_check_specialize 및 generic_ownership의 runtime_compile_link가 양방향 초과다. Linux는 large_source의 lex, generic_ownership의 lex·parse·hir, containers의 hir, stdout_loop의 lex·parse가 양방향 초과다. 재검토 없이 승인으로 처리하지 않는다.
