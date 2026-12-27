# PERF-020-G · 선택한 런타임 소스와 컴파일·링크 시간

fe4f4b5의 conformance 최적화 빌드로 입력마다 5회씩 3세트를 실행했다. [Windows](windows-sections.json)와 [Linux](linux-sections.json)의 후보 중앙값을 기준 3세트의 최댓값과 비교했다. 시간은 ms다. 직전 측정은 [6c05c3b](FRONTEND.md)다. 버전 변경과 호스트 상태의 영향도 포함하므로 전체 차이를 단일 변경의 효과로 해석할 수 없다.

|호스트|입력|직전 중앙값|현재 중앙값|변화|bf8d08b 최댓값|
|---|---|---:|---:|---:|---:|
|windows|large_source|826.33|662.29|-19.9%|674.60|
|windows|generic_ownership|832.80|678.13|-18.6%|677.79|
|windows|containers|968.60|741.51|-23.4%|727.38|
|windows|stdout_loop|849.14|676.63|-20.3%|1841.90|
|linux|large_source|437.53|270.49|-38.2%|406.05|
|linux|generic_ownership|422.25|281.11|-33.4%|386.26|
|linux|containers|439.31|312.71|-28.8%|433.81|
|linux|stdout_loop|422.55|270.44|-36.0%|561.29|

## 기준 초과

- windows / bf8d08b · 11/49 · large_source/emit_ir (+15.26%), large_source/verified_object_build (+1.25%), large_source/executable_size (+0.33%), generic_ownership/program_wall (+2.33%), generic_ownership/runtime_compile_link (+0.05%), generic_ownership/verified_object_build (+4.29%), containers/parse (+19.02%), containers/runtime_compile_link (+1.94%), containers/executable_size (+0.52%), module_discovery/single_edit_load (+1.93%), module_discovery/warm_session_load (+1.97%)
- windows / 3b82c4c · 12/49 · large_source/emit_ir (+19.34%), large_source/verified_object_build (+2.21%), generic_ownership/verified_object_build (+3.30%), generic_ownership/executable_size (+0.31%), containers/parse (+19.64%), containers/runtime_compile_link (+9.70%), containers/verified_object_build (+0.96%), containers/executable_size (+0.52%), stdout_loop/program_wall (+5.61%), module_discovery/cache_disabled_load (+3.82%), module_discovery/single_edit_load (+4.43%), module_discovery/warm_session_load (+8.32%)
- windows / frontend · 0/49
- linux / bf8d08b · 0/49
- linux / 3b82c4c · 1/49 · module_discovery/single_edit_load (+2.58%)
- linux / frontend · 0/49

기존 0.2 예외 14건 중 bf8d08b 대비 Windows large_source/executable_size와 generic_ownership/verified_object_build가 남았다. 예외를 승계하지 않는다.

## 실행 환경과 제한

Windows 3세트를 먼저 마쳤다. Linux 첫 실행은 두 번째 세트의 Clang이 large_source 객체를 생성하지 못해 중단했다. 해당 프로세스가 종료 신호 이후에도 커널에서 CPU 한 코어를 사용했다. 두 번째 컨테이너는 ld.bfd가 libc.so.6 심볼을 추가하지 못해 종료 코드 101로 실패했다. 두 실패의 부분 표본은 사용하지 않았다. 세 번째 독립 컨테이너에서 같은 커밋과 도구로 세 세트를 연속 완료했다. 첫 컨테이너의 CPU 점유가 지속된 상태여서 Linux 수치는 참고용이다. 유휴 환경에서 다시 측정하기 전까지 Linux 회귀 해소를 확정하지 않는다.
