# 프로젝트 생성

~~~sh
nova new demo
nova run --manifest-path demo/nova.toml --offline
nova new math --template package
nova test --manifest-path math/nova.toml --offline
~~~

nova init은 현재 폴더, nova new는 새 폴더에 작성한다. --name으로 패키지 이름을 지정하며 생략하면 마지막 경로 이름을 쓴다. 첫 글자는 영문 소문자, 나머지는 소문자·숫자·하이픈·밑줄이다. 기존 src 또는 nova.toml이 있으면 중단한다. 모든 파일은 새로 생성할 때만 열며 I/O 오류가 생기면 먼저 생성된 파일이 남을 수 있다.

| --template | 대상 |
|---|---|
| console | 기본 실행 프로그램 |
| library | 공개 add 함수 |
| package | 라이브러리와 이를 불러오는 출력 검증 테스트 |
| c-abi | example_add 심벌을 노출하는 라이브러리 소스 |
| test | 테스트 실행 프로그램과 예상 출력 |

생성된 패키지 자체 버전은 0.1.0, 언어 edition은 0.2다. 생성한 소스에는 단일 파일 도구에서도 같은 동작을 선택하도록 첫 줄 표기를 넣는다.

## nova fix

nova fix main.nova --dry-run은 변경할 파일의 전체 새 소스를 stdout에 표시한다. 변경이 없으면 빈 출력이다. --dry-run을 빼면 해당 파일의 변경 전 내용을 다시 확인하고 저장한다. 한 줄짜리 단독 미사용 import, 사용하지 않는 지역 변수의 이름과 불필요한 var를 대상으로 한다. 한 줄에 다른 코드 또는 주석이 있는 import는 유지한다. --migrate는 버전 전환만 수행한다. 변환 후 오버레이의 컴파일러 검사를 통과해야 저장한다. 누락된 import나 타입 오류로 현재 컴파일에 실패하는 파일은 아직 자동 수정하지 않는다.

## 의존성 관리

~~~sh
nova add math --path ../arithmetic --offline
nova tree --offline
nova update --offline
nova remove math
~~~

기본 매니페스트는 현재 폴더의 nova.toml이다. --manifest-path로 다른 패키지를 지정할 수 있다. Git은 --path 대신 --git <url> --rev <40자리 커밋>을 사용한다. add와 remove는 변경 후 의존성 그래프를 먼저 검증하고 원본이 바뀌지 않았을 때만 저장한다. 소스의 import는 수정하지 않는다. update는 현재 경로와 고정된 Git 커밋에서 nova.lock을 다시 계산한다. Git 브랜치를 추적하거나 고정 커밋을 변경하지 않는다. tree는 별칭, 실제 이름 및 버전을 표시한다.

## 변경 감지

nova watch check main.nova 또는 nova watch run --manifest-path nova.toml --offline처럼 명령 앞에 watch를 붙인다. build와 test도 같은 방식이다. Ctrl+C로 중단하며 nova watch --runs 2 check main.nova는 첫 검사와 변경 후 재검사를 실행한다.

250ms마다 파일 크기와 수정 시각을 비교하고 150ms 뒤 같은 결과를 확인한 후 실행한다. 실행 중에는 다음 명령을 시작하지 않는다. .nova 파일, nova.toml, nova.lock과 테스트 예상 출력 및 종료 코드가 대상이다. target, .nova-cache, .git과 하위 링크는 제외한다. 같은 크기와 수정 시각을 유지한 변경은 감지하지 못한다. 패키지 그래프를 오프라인에서 해석할 수 없으면 해당 매니페스트의 폴더만 감시한다.

## 오류 설명

nova explain N2101은 코드, 원인과 수정 방법을 표시한다. n2101 및 2101도 가능하다. 원인별 예제는 현재 컴파일러에서 검사한다. [오타 진단](DIAGNOSTICS.md)도 참고한다.

## 편집기 심벌과 빠른 수정

textDocument/documentSymbol과 workspace/symbol은 함수, 메서드, 구조체, 인터페이스, 열거형, 타입 별칭과 전역 상수의 이름 위치를 반환한다. 작업 공간 검색은 대소문자를 구분하지 않는 부분 일치를 사용한다. 루트가 없으면 열린 문서만 검색한다. textDocument/codeAction은 최신 문서의 해당 범위에서 진단 제안을 다시 구하고 문서 버전을 편집에 포함한다. N2001 추천은 사용자가 직접 선택한다.

## 타깃 모듈 이관

nova fix --manifest-path nova.toml --migrate --include-modules는 내부 모듈의 변경을 함께 검사한다. [절차와 복구](MIGRATION_GUIDE.md)를 따른다. 단일 파일 동작은 유지한다.
