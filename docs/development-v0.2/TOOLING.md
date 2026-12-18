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
