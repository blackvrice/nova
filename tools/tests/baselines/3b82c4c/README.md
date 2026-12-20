# Nova 0.2.0 후보 성능 검토

기준 bf8d08b와 후보 3b82c4c를 미리 빌드했다. Windows MSVC와 Linux GNU x64에서 각각 기준과 후보 순으로 세 쌍을 측정했다. Windows는 전체 시험과 호환성 빌드가 끝나기 전 시작된 예비 측정 두 쌍을 제외하고 3~5번째 쌍을 썼다. Linux는 격리된 nova-verify:llvm-21.1.8에서 Windows 측정 종료 후 실행했다. 각 보고서는 cargo bench --locked --offline -p nova-cli --bench conformance -- 5 결과다. 0.2에서는 lex_v02와 parse_v02를 사용한다.

각 묶음에는 원자료 3회와 집계가 있다. 이 디렉터리에서 아래 명령으로 비교한다. 종료 코드 1은 초과가 있음을 뜻한다.

```sh
node ../../compare-benchmarks.mjs windows-bf8d08b.json windows-3b82c4c.json --observed-max
node ../../compare-benchmarks.mjs linux-bf8d08b.json linux-3b82c4c.json --observed-max
```

각각 49개 지표 중 후보 중앙값이 기준 최댓값보다 큰 행만 싣는다. 표시값은 반올림했으며 판정은 반올림 전에 했다.

| 호스트 | 지표 | 단위 | 기준 최대 | 후보 중앙 | 초과율 |
|---|---|---|---:|---:|---:|
| windows | large_source/executable_size | bytes | 155136 | 155648 | 0.33% |
| windows | generic_ownership/verified_object_build | ms | 245.018 | 245.3578 | 0.14% |
| windows | containers/lex | ms | 0.0408 | 0.0411 | 0.74% |
| windows | containers/mir_validate | ms | 0.2504 | 0.2567 | 2.52% |
| windows | containers/resolve_check_specialize | ms | 0.1576 | 0.1602 | 1.65% |
| windows | stdout_loop/lex | ms | 0.0128 | 0.0141 | 10.16% |
| linux | large_source/emit_ir | ms | 0.929915 | 0.958046 | 3.03% |
| linux | large_source/hir | ms | 0.575072 | 0.625482 | 8.77% |
| linux | large_source/lex | ms | 0.181203 | 0.182541 | 0.74% |
| linux | large_source/mir_validate | ms | 3.719651 | 4.10083 | 10.25% |
| linux | large_source/resolve_check_specialize | ms | 1.796743 | 1.908148 | 6.20% |
| linux | generic_ownership/emit_ir | ms | 0.153318 | 0.15526 | 1.27% |
| linux | generic_ownership/lex | ms | 0.021849 | 0.023087 | 5.67% |
| linux | generic_ownership/normalize | ms | 0.009002 | 0.009084 | 0.91% |

## 분류와 후속 확인

- Windows의 large_source 실행 파일 차이는 512 B다. [이전 분리 실험](../a579a21/README.md)에서도 관찰됐다. Linux의 실행 파일 크기 초과는 없다. Windows에서 연결 지도와 섹션 크기를 대조해 차이를 추적한다.
- Windows에서 가장 큰 상대 차이는 stdout_loop의 lex로 1.3 μs다. Linux에서는 large_source의 MIR 검증이 381.179 μs로 가장 크다. lexer의 판본별 분기와 MIR 검증 방문 횟수를 각각 분리 측정할 대상으로 둔다.
- 두 호스트에 같은 입력과 단계가 함께 초과한 행은 없다. 실행 시간 자체의 초과도 없다. 이번 비교만으로 시간 차이를 측정 잡음으로 단정하거나 특정 변경에 귀속하지 않는다.

## Linux large_source 단계 분리 실험

[표본 원본](linux-mir-split.json)의 base는 bf8d08b, source는 3b82c4c다. 동일한 Linux 이미지에서 후보부터 시작해 번갈아 세 쌍을 실행했다. 각 버전의 conformance.rs 사본에서 mir_validate를 nova_mir::lower와 CodegenUnit::new로 나누고 각각 lower와 validate로 기록했다. 첫 입력 large_source에서 30번째 검증 직후 표본을 출력했다. 단위는 ms다. 합계는 같은 회차의 두 시간을 더한 뒤 중앙값을 구했다.

| 단계 | 기준 세 묶음의 중앙값 | 후보 세 묶음의 중앙값 |
|---|---|---|
| HIR | 0.476191, 0.517737, 0.475013 | 0.465351, 0.486206, 0.514018 |
| 이름·타입·특수화 | 1.549988, 1.394602, 1.342770 | 1.464910, 1.420260, 1.424669 |
| MIR 생성 | 2.900896, 2.834103, 2.766958 | 2.869048, 2.616354, 3.044992 |
| 검증 | 0.185175, 0.186235, 0.187027 | 0.189016, 0.190569, 0.188408 |
| 생성과 검증 합계 | 3.088084, 3.032408, 2.950435 | 3.057753, 2.803904, 3.233991 |

합계는 후보 중앙값 3.057753이 기준 최대 3.088084를 넘지 않았다. 검증만 보면 0.189016으로 기준 최대보다 1.989 μs 크다. 이 차이만으로 최초의 381.179 μs 초과를 설명할 수 없다. 실행 순서와 반복 횟수, 계측 위치가 함께 달라졌으므로 최초 14건의 판정을 바꾸지 않는다.
