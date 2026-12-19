# 런타임 경계

RT-001은 [런타임](../../crates/nova-runtime/src/lib.rs)의 출력·자원·작업자와 [원자 연산](../../crates/nova-runtime/src/atomic.rs)을 담당한다. 표준 API와 런타임 심벌 표를 분리한다. 0.2에서 기존 nova_print와 새 nova_output의 줄바꿈·flush를 혼합 모듈로 시험한다. ABI 2 서명은 고정한다.

0.3 ERR-002는 정상 종료 시 정리 순서를 MIR과 대조한다. 오류 문맥은 Result 값으로 반환하며 panic은 위치·사유와 종료 상태를 확인한다. stack trace는 0.7의 심벌이 있을 때 선택 제공한다. 0.4 증설 실패에는 이전 소유자를 보존하고 0.6에는 작업자가 살아 있는 동안 공유 저장소 해제를 금지한다. 0.7에는 런타임 버전 불일치 링크 실패와 ABI fixture를 추가한다.
