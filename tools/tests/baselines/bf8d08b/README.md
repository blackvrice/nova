# Nova 0.1.0 성능 재검토

[기준 a7c1d25](https://github.com/blackvrice/nova/commit/a7c1d25f17cc81fd0e34599592bfc08af25f795e)와 [후보 bf8d08b](https://github.com/blackvrice/nova/commit/bf8d08be1027f04ba1efd5fa8ac15e5d3955ed29)를 같은 머신에서 비교했다. 호스팅 러너와 CPU가 달라 두 커밋 모두 다시 빌드했다. 설치 아카이브 자체의 실행 시간과는 별도 측정이다.

각 커밋을 미리 빌드한 뒤 forward는 기준부터, reverse는 후보부터 한 번씩 번갈아 세 쌍을 실행했다. 각 실행은 5회 반복한다. Linux는 네트워크를 차단한 LLVM 21.1.8 컨테이너를 사용했다. 컨테이너에서 전원 정책을 확인할 수 없었다. Windows는 LLVM 21.1.8과 같은 전원 구성표를 사용했다. CPU, 도구와 원시 표본은 각 JSON에 있다.

## 판정

각 지표에서 후보 중앙값이 기준 최댓값을 넘으면 재검토한다. 두 번의 독립 비교 모두 종료 코드 1이다. 아래는 한 번이라도 초과한 시간 지표다. 각 칸은 기준 최댓값 → 후보 중앙값(ms)이며 굵은 글씨가 초과를 뜻한다. 각 호스트의 49개 지표 중 실행 파일 크기 4개와 최대 메모리 1개는 두 비교 모두 초과하지 않았다.

| 환경 | 지표 | forward | reverse |
|---|---|---:|---:|
| linux | large_source/emit_ir | 0.915219 → 0.875542 | **0.899597 → 0.908402** |
| linux | large_source/lex | **0.177947 → 0.180128** | 0.194331 → 0.186880 |
| linux | large_source/normalize | **0.068059 → 0.072989** | 0.069287 → 0.068013 |
| linux | large_source/verified_object_build | 80.909847 → 75.741935 | **76.734664 → 78.098327** |
| linux | generic_ownership/hir | **0.068650 → 0.075999** | 0.072942 → 0.071714 |
| linux | generic_ownership/lex | **0.019699 → 0.020789** | 0.035846 → 0.020771 |
| linux | generic_ownership/normalize | **0.008733 → 0.008780** | 0.009660 → 0.008658 |
| linux | generic_ownership/parse | **0.032609 → 0.038213** | 0.046194 → 0.033459 |
| linux | generic_ownership/resolve_check_specialize | **0.454451 → 0.494091** | 0.584165 → 0.521066 |
| linux | generic_ownership/runtime_compile_link | **359.619140 → 360.576080** | 394.986380 → 369.328377 |
| linux | containers/program_wall | **19.423144 → 20.296609** | **19.369632 → 19.455134** |
| linux | containers/resolve_check_specialize | 0.175730 → 0.123885 | **0.103311 → 0.108694** |
| linux | containers/verified_object_build | **56.227951 → 56.258449** | 56.730936 → 55.079346 |
| linux | stdout_loop/program_wall | **1.865745 → 1.876644** | 1.912693 → 1.823696 |
| linux | stdout_loop/runtime_compile_link | **362.175762 → 362.751361** | 382.470110 → 366.315667 |
| linux | stdout_loop/verified_object_build | 45.633481 → 45.307211 | **45.475193 → 46.058843** |
| linux | module_discovery/cold_session_load | **0.853211 → 0.885743** | **0.835462 → 0.890476** |
| linux | module_discovery/single_edit_load | **0.661584 → 0.662276** | **0.599579 → 0.706825** |
| linux | module_discovery/warm_session_load | 0.625322 → 0.596485 | **0.599142 → 0.618483** |
| windows | large_source/runtime_compile_link | **747.205700 → 748.028900** | 744.104100 → 724.745400 |
| windows | large_source/verified_object_build | **365.111300 → 366.948600** | 368.361500 → 360.423400 |
| windows | generic_ownership/emit_ir | **0.358200 → 0.361800** | 0.360300 → 0.354000 |
| windows | generic_ownership/lex | **0.051000 → 0.053700** | 0.058900 → 0.047300 |
| windows | generic_ownership/mir_validate | 1.101200 → 0.869600 | **0.869100 → 0.901700** |
| windows | generic_ownership/normalize | 0.023700 → 0.023700 | **0.024100 → 0.025100** |
| windows | generic_ownership/parse | **0.118900 → 0.119200** | 0.123200 → 0.122900 |
| windows | generic_ownership/resolve_check_specialize | 1.674000 → 1.377300 | **1.298500 → 1.433300** |
| windows | generic_ownership/verified_object_build | **347.641300 → 352.668000** | 367.860700 → 344.653700 |
| windows | containers/hir | **0.100200 → 0.100900** | 0.095100 → 0.087700 |
| windows | containers/mir_validate | **0.244900 → 0.281200** | 0.293500 → 0.271100 |
| windows | containers/normalize | 0.009100 → 0.007700 | **0.009200 → 0.009600** |
| windows | containers/parse | 0.040800 → 0.040200 | **0.039700 → 0.044800** |
| windows | containers/program_wall | **79.176900 → 81.410500** | 83.407700 → 81.281800 |
| windows | containers/resolve_check_specialize | **0.155000 → 0.197200** | 0.166600 → 0.149600 |
| windows | stdout_loop/hir | 0.035000 → 0.032000 | **0.028500 → 0.031300** |
| windows | stdout_loop/mir_validate | 0.123500 → 0.112700 | **0.109700 → 0.115000** |
| windows | stdout_loop/parse | **0.011900 → 0.014300** | **0.010800 → 0.011600** |
| windows | stdout_loop/verified_object_build | **312.031700 → 318.906400** | 321.085400 → 309.004800 |
| windows | module_discovery/cache_disabled_load | 50.044900 → 48.967500 | **51.385100 → 51.712600** |
| windows | module_discovery/single_edit_load | 51.117600 → 50.884100 | **51.295600 → 51.630400** |

## 검토 결과

- linux에서 순방향 14개, 역방향 8개가 초과했다. 두 번 모두 초과한 항목은 containers/program_wall (최대 초과 0.873465ms), module_discovery/cold_session_load (최대 초과 0.055014ms), module_discovery/single_edit_load (최대 초과 0.107246ms)이다.
- windows에서 순방향 12개, 역방향 10개가 초과했다. 두 번 모두 초과한 항목은 stdout_loop/parse (최대 초과 0.002400ms)이다.
- 두 커밋의 컴파일러 변경은 패키지 오브젝트 캐시, CLI 출력과 오버로드 함수 인자 처리에 집중돼 있다. 어휘 분석기와 파서 소스는 동일하고 대형 소스는 오버로드가 없는 함수 512개를 생성한다. 모듈 로드는 패키지 오브젝트 캐시를 사용하지 않는다. 이 비교만으로 초과 원인을 특정할 수 없다.
- 실행별 출력과 캐시 적중 조건을 검증했고 두 비교 모두 입력 및 출력 해시가 일치했다. Windows의 네이티브 오브젝트 빌드도 초과한 사례가 있으므로 실행 시간의 변동을 계속 추적한다. 측정 차이는 공개하며 성능 개선이나 회귀 해소를 주장하지 않는다. 검토한 차이는 기능 릴리스를 차단할 정확성 오류로 판단하지 않았다.

## 재현

저장소 루트에서 아래 명령을 실행한다. reverse와 windows에도 같은 방식으로 적용한다. 각 비교에서 전체 49개 지표와 초과 여부를 확인할 수 있다.

~~~sh
dir=tools/tests/baselines/bf8d08b/forward
node tools/tests/compare-benchmarks.mjs "$dir/linux-a7c1d25.json" "$dir/linux-bf8d08b.json" --observed-max
~~~
