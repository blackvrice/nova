# Nova 0.3.0 개발 결과

이 문서는 발행 전 기록이다. 이후 [배포 전 검증과 정식 발행](../roadmap/versions/v0.3.0/COMPLETION_REPORT.md)을 완료했다.

[개발 체크리스트](RELEASE_CHECKLIST.md) · [릴리스 노트](RELEASE_NOTES.md) · [이관 가이드](MIGRATION_GUIDE.md) · [표준 API](STDLIB_API_MATRIX.md)

컴파일러 버전은 0.3.0, 기본 판본은 0.1, 확장 판본은 0.2다. 언어 판본은 자동으로 올라가지 않는다. 태그 생성과 GitHub Release 발행, 배포는 수행하지 않았다.

## 구현과 사용 범위

- [메모리 안전성](MEMORY_SAFETY.md)에서 마지막 사용과 반복문 역방향 간선을 추적한다. 뷰가 살아 있으면 소유자 변경을 거부한다. [타입 검사](TYPE_SYSTEM.md)는 제약 순환 경로를 보고한다.
- [자원 관리](RESOURCE_MANAGEMENT.md)는 using과 defer를 지원한다. 정상 종료와 조기 반환을 검사했다. 패닉이나 강제 종료 중 정리는 보장하지 않는다. [noPanic](ERROR_HANDLING.md) 증명은 비제네릭 자유 함수에 한정한다.
- [표준 라이브러리](STANDARD_LIBRARY.md)와 [컬렉션](COLLECTIONS.md)을 확장했다. FixedArray는 스칼라 0~1024개를 지원한다. 간접 테스트 호출의 원래 위치 전달 등 [후속 범위](FOLLOW_UP.md)는 별도 관리한다.
- [예제](../../examples/v03/README.md) 20개와 프로젝트 4개는 두 호스트의 debug 및 release에서 검증했다.

## 문자열과 메모리

[문자열 보고서](STRING_REPORT.md)에 API, 변경 파일, 소유권 규칙과 후속 최적화를 정리했다. let은 불변이며 var에 편집 메서드를 사용할 수 있다. clone은 저장소를 공유한다. 쓰기 시 공유 버퍼와 정적 리터럴을 분리하고, 단독 버퍼는 여유 용량을 재사용한다. 문자열 뷰가 살아 있는 동안 소유자는 수정할 수 없다.

[혼합 UTF-8 1,000회 측정](STRING_BENCHMARK.md)에서 Windows 기준판은 문자열 +를 지원하지 않아 concat을 비교 대상으로 사용했다. 아래 값은 해당 문자열 변경 당시의 중앙값과 누적 요청량이다.

|경로|시간 µs|할당|재할당|요청 바이트|
|---|---:|---:|---:|---:|
|기존 concat|260.3|2000|0|4036000|
|변경 후 concat|310.2|2000|0|4036000|
|+|301.0|2000|0|4036000|
|+=|25.3|2|10|16408|
|append|27.0|2|10|16408|
|reserve 후 append|24.5|2|0|8032|
|StringBuilder|32.1|10|0|33536|
|예약한 StringBuilder|30.3|1|0|12080|
|StringBuilder와 UTF-8 변환|50.4|12|0|41568|

반복 편집에서 최종 크기를 알면 reserve 후 append를 권장한다. 기존 concat은 Windows와 Linux에서 모두 느려졌고 할당량도 그대로다. 이 경로의 비용 분석, 스칼라 위치 탐색과 짧은 문자열 인라인 저장 비교가 남는다. 할당기 내부 복사량과 문자열별 프로세스 RSS는 측정하지 않았다. Phase 7은 문자열 개선 후 재개해 기본 컬렉션 범위를 완료했다.

## 검증 이력

- [판본 비교](COMPATIBILITY.md)는 b186f7a와 두 정식 태그를 대조했다. 예상 출력 320회와 패키지 8회가 일치했다. 최종 커밋에서 이 조합 전체를 반복한 수치는 아니다.
- [PERF-020](perf-020/DELIMITERS.md)은 b449f70 기준 두 플랫폼에서 각각 49개 지표가 기준 이내다. 이전 예외 14건을 연장하지 않았다. 위 문자열 단독 벤치마크는 이 49개 지표에 포함되지 않는다.
- b449f70의 workspace 시험은 Windows 1,043건, Linux 1,050건 통과했다. a9e6a71에서는 Clippy를 위해 테스트 모듈과 타입 정의 순서만 변경했다. 이후 추가한 계측 도구와 문서는 제품 빌드에 포함되지 않는다.
- Windows 로컬에서 b449f70 네이티브 시험 162건을 통과했다. 이후 LLVM 코드 생성 38건, 런타임 ABI 1건, 네이티브 프로필 86건과 release 런타임 10건이 통과했다. Linux에서도 네이티브 프로필 86건을 통과했다.
- [설치 패키지](PACKAGE_VERIFICATION.md)는 a9e6a71 소스 해시와 대조했다. Windows x64 MSVC 및 Linux x64 GNU의 오프라인 설치, 실행과 제거가 통과했다.
- [a9e6a71 GitHub Actions](https://github.com/blackvrice/nova/actions/runs/52242801473)에서 check, 최소 Rust, 소유권 sanitizer, Miri, TSan, Linux 및 Windows 네이티브, 패키지 정보 대조가 성공했다. 수동 실행 전용 clean-linux와 clean-windows는 push에서 SKIPPED다. 배포 아카이브를 별도 호스트에 다운로드하는 시험은 수행하지 않았다.

## 판정

채택된 0.3.0 개발 범위와 검증을 완료했다. 정식 발행 전에 [배포 검토표](../roadmap/versions/v0.3.0/RELEASE_CHECKLIST.md)의 검토 서명, 복귀 연습과 해당 배포 조건을 확인해야 한다.
