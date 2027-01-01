# 출시 판정

22. v0.3.0 최종 완료 기준

[개발 완료 보고서](COMPLETION_REPORT.md) · [정식 릴리스 발행 완료](https://github.com/blackvrice/nova/releases/tag/v0.3.0)

다음 조건을 충족해야 한다.

- [x] 기존 [0.1 및 0.2 호환성 검증](COMPATIBILITY.md). b186f7a와 두 정식 태그를 Windows 및 Linux에서 비교했다.
- [x] V3-MEM-002 완료
- [x] V3-TYPE-005 완료
- [x] V3-ERR-002 완료 · [noPanic 증명 범위](ERROR_HANDLING.md)는 비제네릭 자유 함수로 제한
- [x] V3-LANG-006 완료
- [x] [PERF-020](perf-020/DELIMITERS.md) Windows와 Linux 각 49개 지표 기준 충족. 0.2 예외 14건 해소
- [x] [Core Prelude](STANDARD_LIBRARY.md) 구현 · FixedArray는 Phase 7 컬렉션에서 별도 추적
- [x] Option 및 Result 기본 API 완성
- [x] String 및 UTF-8 안전성 검증
- [x] Numeric 기본 API 완성 · [Phase 6 검증](STANDARD_LIBRARY.md)
- [x] [Collections 기본 API](COLLECTIONS.md) 11.1~11.3 구현. Windows와 Linux 각각 네이티브 24건 및 CLI 타입·대여 검사 통과. 스칼라 FixedArray와 콜백 제약은 API 문서에 명시했다.
- [x] [채택된 P1 기능과 검증 범위](PRODUCTIVITY.md). 15개 후보를 기존 기능과 대조하고 컴파일 진단 및 양 플랫폼의 실행 결과를 확인했다.
- [x] [표준 라이브러리 API 색인](STDLIB_API_MATRIX.md)과 분야별 호출 규칙 작성. 네 문서의 로컬 링크를 CI에서 검사한다. 미지원 범위와 구현 상태는 API 표에서 별도 관리한다.
- [x] 실제 실행 가능한 [통합 예제](../../examples/v03/README.md) 검증. Windows와 Linux 양쪽 debug 및 release에서 v03_examples_match_fixtures_and_real_input과 v03_projects_process_real_data 통과.
- [x] 기존 테스트 회귀 없음
- [x] 신규 기능의 정상 및 실패 테스트 통과
- [x] Windows 및 Linux 지원 범위 검증
- [x] [설치 패키지 검증](PACKAGE_VERIFICATION.md) · a9e6a71 Windows x64 MSVC 및 Linux x64 GNU
- [x] 이전 판본 [Migration Guide](MIGRATION_GUIDE.md) 작성. 0.1 단일 파일의 미리보기와 이관 후 출력을 대조했다.
- [x] [릴리스 노트](RELEASE_NOTES.md) 작성. 최종 버전 및 미해결 항목은 배포 전 다시 확인한다.
- [x] [미완료 기능의 이관 근거와 재개 조건](FOLLOW_UP.md) 기록. PERF-020은 0.3에 유지한다.

체크리스트가 모두 충족되기 전에는
0.3.0 정식 릴리스 완료로 표시하지 않는다.

승인 없이 원격 릴리스, 태그 생성, 배포를 수행하지 않는다.

## Phase 5.5 · UTF-8 문자열 편집

- [x] 문자열 전용 호환성, 네이티브 실행, [측정 결과](STRING_BENCHMARK.md) 기록
- [x] 문자열 변경을 [전체 개발 검증](COMPLETION_REPORT.md)에 포함했다. 프로젝트 소유자의 발행 요청으로 배포했다.
