# Nova 0.3 개발 빌드 이관 가이드

## 먼저 현재 판본을 확인한다

nova version --format json에서 default_edition과 supported_editions를 확인한다. 이 개발 빌드는 기본 0.1과 명시적 0.2를 지원한다. 버전 표시에 0.2.0이 남아 있으며 0.3 판본 지정은 아직 지원하지 않는다. 기존 프로젝트는 nova.toml과 각 소스의 판본을 유지한 채 먼저 빌드한다.

| 현재 소스 | 출력 규칙 | 이관 시 선택 |
| --- | --- | --- |
| 기본 0.1 | print가 줄을 바꾼다 | 기존 동작을 유지하거나 아래 절차로 0.2를 선택한다 |
| 첫 줄이 // nova: 0.2인 파일 | print는 개행하지 않고 println이 개행한다 | 첫 줄을 유지한다 |
| 패키지 | 패키지별 edition을 따른다 | 의존 패키지의 판본을 함께 바꾸지 않는다 |

## 0.1에서 0.2로 선택 이관

수정하기 전에 작업 사본에 원본과 기대 출력을 보관한다. 다음 예제로 먼저 변경을 미리 본다.

```nova
func main() { print("one"); print("two") }
```

```sh
nova run main.nova
nova fix main.nova --migrate --dry-run
nova fix main.nova --migrate
nova check main.nova
nova run main.nova
```

첫 줄에 0.2 표시가 생기고 두 내장 호출이 println으로 바뀐다. 이관 전후에 one과 two가 각 한 줄에 표시돼야 한다. 사용자 정의 println과 이름이 겹치면 호출 대상부터 확인한다. 여러 모듈을 함께 바꿀 때는 [0.2 패키지 이관 절차](../development-v0.2/MIGRATION_GUIDE.md)를 따른다.

## 0.2에서 개발 기능 사용

- 0.2 정식 컴파일러에서도 빌드해야 한다면 [Result](RESOURCE_MANAGEMENT.md)의 기존 isSuccess()와 isError()를 유지한다. isOk()와 isErr()는 개발 빌드의 별칭이다.
- 배열과 문자열에서 빌린 뷰를 나중에 읽는 경우 원본 수정은 마지막 읽기 뒤로 옮긴다. 수정 전 값을 보존해야 하면 독립적인 소유자를 먼저 만든다. [메모리 규칙](MEMORY_SAFETY.md)
- [defer](../../examples/v03/11_defer_cleanup.nova)와 [using](../../examples/v03/12_using_file.nova)은 0.2 확장 모드에서 사용한다. defer 호출이 take로 인수를 받으면 등록한 뒤 원래 이름을 다시 쓰지 않는다. 파일을 직접 닫아 오류를 처리할 때는 File::close(take file)로 소유권을 이전한다.
- nova lint main.nova로 [사용하지 않은 반환값과 중복 복제](LINT.md)를 확인한다. 오류가 있는 Result를 버리기 전에 실패 경로부터 처리한다.
- 프로젝트 모듈이 같은 이름의 내장 모듈보다 우선한다. testing이나 debug를 가져왔을 때 예상한 함수가 보이지 않으면 로컬 파일과 가져오기 선언을 확인한다.
- 새 표준 라이브러리의 런타임 함수가 필요하면 컴파일러와 동봉 런타임을 같은 빌드로 맞추고 네이티브 산출물을 다시 생성한다. ABI 번호만 같아도 구판 런타임에는 새 심볼이 없을 수 있다.

## 확인과 복구

[기대 출력이 있는 예제](../../examples/v03/README.md)처럼 main.stdout.txt를 main.nova 옆에 두고 nova test main.nova --profile debug와 nova test main.nova --profile release로 검사한다. 패키지에서는 기존 nova.lock을 보존한 채 nova run --manifest-path nova.toml --locked --offline으로 대조한다. 차이가 나면 저장한 소스, manifest와 잠금 파일을 함께 복원하고 기존 컴파일러로 다시 확인한다. [구판 비교 기록](COMPATIBILITY.md)

## Phase 5.5 · UTF-8 문자열 편집

기존 코드는 그대로 사용할 수 있다. 수정본이 필요하면 원본을 clone하여 var에 저장한다. concat 반복은 append로 바꿀 수 있다. +와 +=는 // nova: 0.2 판본에서 사용한다. [예제](STRING_AND_UNICODE.md)
