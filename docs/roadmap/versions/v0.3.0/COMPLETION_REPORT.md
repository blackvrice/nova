# Nova 0.3.0 배포 기록

[정식 릴리스](https://github.com/blackvrice/nova/releases/tag/v0.3.0) · 2027-01-01 UTC · v0.3.0 · 002ebc04556f752f9e69ba08af9250a672e99fc9

프로젝트 소유자의 태그 생성 및 발행 요청에 따라 배포했다. [수동 검증](https://github.com/blackvrice/nova/actions/runs/53153590306) 10개 작업이 모두 성공했다. 소스 없는 Windows와 Linux에서 각각 다운로드, 체크섬, 버전, debug 및 release 실행과 제거를 확인했다.

## 기술 검토 기록

검토자 Codex · 위 커밋에서 [메모리 분석 기준](../../../development-v0.3/MEMORY_SAFETY.md)과 MIR 회귀 입력을 대조했다. 블록 방문과 최대 생존 뷰는 스칼라 0/0, 순차 1/1, 중첩 1/2, 반복 5/1로 일치했다. 읽기 및 쓰기 뷰의 마지막 사용 시험도 통과했다.

두 호스트에서 0.2.0 정식판 → 0.3.0 배포 후보 → 0.2.0 순서로 실행 경로를 바꿔 두 프로필의 버전과 hello 출력을 확인했다. 0.3.0의 예제 09~12 출력, int 최솟값과 최댓값, 이동 후 사용 N4101의 사용 지점 2:44와 이동 지점 2:29도 일치했다. Windows에서 처음에 실행 접근이 거부됐지만 설정과 파일을 바꾸지 않고 재시도해 통과했다. 최초 원인은 확인하지 못했다.

[개발 검증](../../../development-v0.3/COMPLETION_REPORT.md)과 [이관표](../../../development-v0.3/FOLLOW_UP.md)의 범위를 유지했다. 새로운 성능 예외는 없다. GitHub 후보 검증에 사용한 아카이브를 그대로 올리고 공개 파일 세 개를 다시 다운로드해 해시를 대조했다.

    76088e4f9cf2d69f536442c913bd8ed52cfc54174d9f1caa3d3d746ec7dcf519  nova-linux-x64-gnu.tar.gz
    b66db7b359fdce21dfa25d70fd6a56fd5d80cd4fd9580f16469a5c6118d95bad  nova-windows-x64-msvc.zip
