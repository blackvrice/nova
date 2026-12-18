# 성능 비교 절차

기준은 v0.1.0의 bf8d08b이다. [이전 재검토](../../tools/tests/baselines/bf8d08b/README.md)에서 양방향 초과한 Linux의 containers/program_wall, module_discovery/cold_session_load, module_discovery/single_edit_load와 Windows stdout_loop/parse를 별도 추적한다.

동일 호스트, 전원 설정, 컴파일러, LLVM, Cargo 프로필과 입력을 고정한다. 기준과 후보를 번갈아 3회씩 실행하고 순서를 바꿔 반복한다. 기존 compare-benchmarks.mjs의 --calibrate와 --observed-max로 후보 중앙값이 기준 최댓값보다 큰 지표를 재검토한다. 출력이나 입력 해시가 다르면 먼저 의미 차이를 조사한다. 원인 미확정 초과는 통과로 집계하지 않는다.

[요구사항](REQUIREMENTS.md) §16의 단계별 시간, 증분 빌드, 메모리, 크기, 실행 시간과 할당 횟수에 추가로 직접 필드 대비 접근자, 정적 대비 가상 호출, 기존 연결 대비 보간, 직접 루프 대비 컬렉션 연산을 같은 결과로 비교한다. 배포 후보의 성능 측정 결과는 아직 없다.
