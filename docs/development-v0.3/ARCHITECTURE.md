# 분석 경계

lexer → parser → HIR → resolve → typecheck → MIR → LLVM. 빌림 검사는 MIR에서 제어 흐름과 실제 저장 위치를 사용한다. 타입 검사는 API의 인수와 반환 계약을 담당한다. 표준 함수는 Nova 소스를 우선하고 파일 핸들 등 호스트 자원만 runtime 경계에서 처리한다.
