# 패키지와 빌드

PKG-001의 [그래프](../../crates/nova-driver/src/package/graph.rs), [잠금](../../crates/nova-driver/src/package/lock.rs), [Git](../../crates/nova-driver/src/package/git.rs), [캐시](../../crates/nova-driver/src/cache.rs)를 유지한다. PKG-002는 경로 및 명시 Git revision의 추가·삭제 전 그래프를 확인한다. 누락된 캐시, 순환과 충돌 시 기존 파일을 보존한다.

PKG-003은 workspace 구성원과 직접 의존을 먼저 읽고 중복 이름과 순환을 진단한다. SemVer 범위는 잠긴 해가 유효하면 유지하고 명시 update 때만 재선택한다. 없는 오프라인 입력은 실패한다. 같은 checkout을 다른 절대 경로에서 프로필별로 빌드해 lock, 공개 API, 결과와 산출물 차이 원인을 기록한다. 의미 재현과 바이트 재현을 구분한다. 타깃·ABI·도구 버전 불일치는 캐시를 공유하지 않는다.

PKG-004의 바이너리 배포와 registry는 출처 확인, 취소·회수, 오프라인 복구 정책 이후다. 임의 설치 스크립트를 기본 실행하지 않는다.
