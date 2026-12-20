# Nova 0.2.0

기본 판본은 0.1이다. 단일 파일 첫 줄에 `// nova: 0.2`를 넣거나 패키지 manifest에서 `edition = "0.2"`를 지정한다. `nova version --format json`은 최신 언어 버전과 기본 판본을 구분한다.

- 정수 복합 대입과 증감, 비트 연산, 삼항식, Option 기본값, raw 문자열과 보간을 지원한다.
- 0.2에서 print는 줄을 바꾸지 않는다. 기존 줄바꿈을 유지하려면 println을 사용한다.
- [상호 재귀 예제](../../examples/v02/mutual_visits.nova)는 제네릭 순회 함수 사이에서 스칼라 캡처를 전달한다.
- defer는 0.3, 컬렉션과 Prelude의 전체 계약은 0.4, 프로퍼티·상속·사용자 연산자·동등성은 0.5에서 검증한다.

[릴리스 체크리스트](../roadmap/versions/v0.2.0/RELEASE_CHECKLIST.md)

## 설치와 검증

[정식 릴리스](https://github.com/blackvrice/nova/releases/tag/v0.2.0)에서 Windows x64 MSVC 또는 Linux x64 GNU 압축 파일과 SHA256SUMS를 받는다. Windows에서는 Get-FileHash, Linux에서는 sha256sum으로 해당 파일의 해시를 대조한다. 압축을 풀고 `nova version --format json`으로 0.2.0을 확인한다. 네이티브 빌드에는 LLVM/Clang 21.1.8과 호스트 링커가 필요하다.

[두 호스트 설치 시험](https://github.com/blackvrice/nova/actions/runs/50574133418)을 통과했다. [성능 기준 초과 14건](https://github.com/blackvrice/nova/blob/708de37/tools/tests/baselines/3b82c4c/README.md)은 이번 버전에만 승인했으며 0.3에서 최적화한다.
