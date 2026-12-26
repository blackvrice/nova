# PERF-020 · 렉서와 줄바꿈 정규화

수정 직전은 fb85029다. 수정 후 빌드는 이 자료와 함께 커밋한 nova-lexer의 scanner.rs와 normalize.rs 변경을 포함한다. 두 빌드 모두 네 입력의 표준 출력과 모듈 캐시 동작을 검사한다. 각 파일은 원본 보고서 세 개와 집계값을 함께 담는다.

- Intel i7-14700K, 논리 CPU 28개. Windows x64 MSVC 균형 조정, rustc 1.99.0. Linux x64 GNU는 네트워크를 끈 nova-verify:llvm-21.1.8 컨테이너, rustc 1.93.1이며 전원 정책은 미확인이다. 양쪽 모두 Clang 21.1.8, 오브젝트 O2, 런타임 O0이다.
- cargo bench --locked --offline -p nova-cli --bench conformance --no-run으로 빌드한 실행 파일에 5를 전달했다. Windows는 수정 전 세 묶음 후 수정 후 세 묶음, Linux는 수정 전후 교대로 세 쌍이다. 두 OS의 측정은 겹치지 않았다. Windows에서는 시간 순서에 의한 영향을 분리할 수 없다.
- 각 묶음은 다섯 번 측정한 중앙값이다. 표는 세 묶음의 중앙값과 최솟값부터 최댓값까지를 표시한다. 후보 중앙값이 기준 최대를 넘으면 재검토한다. 변화율은 중앙값끼리 비교했으며 판정에는 반올림 전 값을 썼다.
- 기존 예외는 [0.2의 14건](../../../tools/tests/baselines/3b82c4c/README.md)과 같은 bf8d08b 기준으로 다시 평가한다. 수정 직전과 3b82c4c 비교도 별도로 유지한다. 한 번의 기준 이내 결과로 지속적인 개선을 보장할 수 없다.

저장소 루트에서 다음 명령으로 판정을 재현한다. linux도 같은 방식으로 비교한다. 종료 코드 1은 초과 항목이 있다는 뜻이다.

```sh
d=docs/development-v0.3/perf-020
node tools/tests/compare-benchmarks.mjs "$d/windows-pre.json" "$d/windows-post.json" --observed-max
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/3b82c4c/windows-bf8d08b.json "$d/windows-post.json" --observed-max
node tools/tests/compare-benchmarks.mjs tools/tests/baselines/3b82c4c/windows-3b82c4c.json "$d/windows-post.json" --observed-max
```

## windows

[수정 전](windows-pre.json) · [수정 후](windows-post.json). 전체 49개 중 수정 전 대비 11개, 3b82c4c 대비 23개, bf8d08b 대비 20개 초과.

| 단계 | 수정 전 중앙 ms | 범위 | 수정 후 중앙 ms | 범위 | 중앙값 변화 |
|---|---:|---:|---:|---:|---:|
| large_source/lex | 0.5446 | 0.5376–0.6011 | 0.4226 | 0.4144–0.4487 | -22.4% |
| large_source/normalize | 0.183 | 0.1647–0.1841 | 0.0895 | 0.0886–0.1095 | -51.1% |
| generic_ownership/lex | 0.0454 | 0.0412–0.0536 | 0.0321 | 0.0242–0.0346 | -29.3% |
| generic_ownership/normalize | 0.0186 | 0.0183–0.0224 | 0.0092 | 0.0092–0.0157 | -50.5% |
| containers/lex | 0.0234 | 0.0204–0.0278 | 0.015 | 0.0142–0.0188 | -35.9% |
| containers/normalize | 0.0078 | 0.0073–0.0086 | 0.0061 | 0.006–0.0077 | -21.8% |
| stdout_loop/lex | 0.0114 | 0.0106–0.0134 | 0.0115 | 0.0092–0.0122 | 0.9% |
| stdout_loop/normalize | 0.003 | 0.0026–0.0034 | 0.0026 | 0.0025–0.0032 | -13.3% |

### 기존 예외 재검토

| 지표 | 단위 | bf8d08b 최대 | 3b82c4c 중앙 | 현재 중앙 | 판정 |
|---|---|---:|---:|---:|---|
| large_source/executable_size | bytes | 155136 | 155648 | 156160 | 초과 |
| generic_ownership/verified_object_build | ms | 245.018 | 245.3578 | 244.2864 | 이내 |
| containers/lex | ms | 0.0408 | 0.0411 | 0.015 | 이내 |
| containers/mir_validate | ms | 0.2504 | 0.2567 | 0.283 | 초과 |
| containers/resolve_check_specialize | ms | 0.1576 | 0.1602 | 0.1835 | 초과 |
| stdout_loop/lex | ms | 0.0128 | 0.0141 | 0.0115 | 이내 |

### 수정 직전 대비 초과

| 지표 | 단위 | 수정 전 최대 | 수정 후 중앙 |
|---|---|---:|---:|
| large_source/program_wall | ms | 48.9321 | 51.4517 |
| large_source/resolve_check_specialize | ms | 4.3399 | 4.5661 |
| large_source/runtime_compile_link | ms | 972.6771 | 976.1239 |
| generic_ownership/parse | ms | 0.1141 | 0.1459 |
| generic_ownership/runtime_compile_link | ms | 973.2354 | 976.7185 |
| containers/emit_ir | ms | 0.2256 | 0.2537 |
| containers/hir | ms | 0.0909 | 0.0987 |
| containers/mir_validate | ms | 0.2795 | 0.283 |
| containers/parse | ms | 0.0403 | 0.0457 |
| containers/resolve_check_specialize | ms | 0.1829 | 0.1835 |
| stdout_loop/mir_validate | ms | 0.132 | 0.1574 |

## linux

[수정 전](linux-pre.json) · [수정 후](linux-post.json). 전체 49개 중 수정 전 대비 5개, 3b82c4c 대비 17개, bf8d08b 대비 13개 초과.

| 단계 | 수정 전 중앙 ms | 범위 | 수정 후 중앙 ms | 범위 | 중앙값 변화 |
|---|---:|---:|---:|---:|---:|
| large_source/lex | 0.179564 | 0.16194–0.24939 | 0.127187 | 0.119549–0.132604 | -29.2% |
| large_source/normalize | 0.079175 | 0.078044–0.081704 | 0.032548 | 0.03072–0.036117 | -58.9% |
| generic_ownership/lex | 0.021385 | 0.021274–0.024818 | 0.015047 | 0.014941–0.017926 | -29.6% |
| generic_ownership/normalize | 0.008749 | 0.008451–0.008951 | 0.005263 | 0.005064–0.006998 | -39.8% |
| containers/lex | 0.011761 | 0.01149–0.013093 | 0.010142 | 0.009616–0.010462 | -13.8% |
| containers/normalize | 0.003978 | 0.00384–0.004018 | 0.002663 | 0.002484–0.002898 | -33.1% |
| stdout_loop/lex | 0.007621 | 0.006582–0.008707 | 0.005119 | 0.005044–0.006284 | -32.8% |
| stdout_loop/normalize | 0.001847 | 0.00161–0.001874 | 0.001341 | 0.001339–0.001389 | -27.4% |

### 기존 예외 재검토

| 지표 | 단위 | bf8d08b 최대 | 3b82c4c 중앙 | 현재 중앙 | 판정 |
|---|---|---:|---:|---:|---|
| large_source/emit_ir | ms | 0.929915 | 0.958046 | 0.967147 | 초과 |
| large_source/hir | ms | 0.575072 | 0.625482 | 0.563213 | 이내 |
| large_source/lex | ms | 0.181203 | 0.182541 | 0.127187 | 이내 |
| large_source/mir_validate | ms | 3.719651 | 4.10083 | 3.591524 | 이내 |
| large_source/resolve_check_specialize | ms | 1.796743 | 1.908148 | 1.636248 | 이내 |
| generic_ownership/emit_ir | ms | 0.153318 | 0.15526 | 0.176712 | 초과 |
| generic_ownership/lex | ms | 0.021849 | 0.023087 | 0.015047 | 이내 |
| generic_ownership/normalize | ms | 0.009002 | 0.009084 | 0.005263 | 이내 |

### 수정 직전 대비 초과

| 지표 | 단위 | 수정 전 최대 | 수정 후 중앙 |
|---|---|---:|---:|
| generic_ownership/resolve_check_specialize | ms | 0.507278 | 0.528413 |
| containers/hir | ms | 0.035033 | 0.035044 |
| containers/parse | ms | 0.016783 | 0.017024 |
| stdout_loop/program_wall | ms | 1.861442 | 1.953055 |
| stdout_loop/verified_object_build | ms | 41.818413 | 41.847946 |

## 해석과 미해결 항목

기존 14건 중 9건이 이번에 bf8d08b 기준 이내였다. 그중 lex 4건과 normalize 1건이 이번 수정 대상이다. Windows stdout_loop/lex는 수정 직전보다 0.0001 ms 늘어나 범위가 겹친다. 나머지 네 건도 이번 변경의 효과로 단정하지 않는다.

Windows에서 남은 세 건은 large_source 실행 파일 크기, containers의 이름 해석·타입 검사·특수화 및 MIR 생성·검증이다. 실행 파일은 수정 전후 모두 156160 B로 bf8d08b 최대보다 1024 B 크다. Linux의 두 건은 large_source와 generic_ownership의 LLVM IR 생성이다. 이 다섯 건 외에 새로 초과한 지표도 있어 PERF-020은 미완료다.

벤치마크 프로세스 최대 메모리의 세 묶음 중앙값은 Windows 21300 → 21068 KiB, Linux 20864 → 20840 KiB였다. 범위는 Windows 21248–21516 → 21060–21376, Linux 19864–20956 → 20452–21004 KiB로 겹친다. 자식 프로세스 메모리 및 생성된 프로그램의 할당 횟수와 구분한다.

기존 비교 도구는 이름 해석·타입 검사·특수화와 MIR 생성·검증을 각각 묶어 측정한다. 단계 분리 측정, 일반 런타임 할당 횟수와 표준 라이브러리 초기화 비용 검증은 별도로 남아 있다. 0.2 예외는 연장하지 않았다.
