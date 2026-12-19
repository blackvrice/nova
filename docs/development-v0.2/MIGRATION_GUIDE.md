# 소스 호환성

0.1에서는 ++i와 --i가 중첩 단항 연산일 수 있다. 기존 의미를 유지할 파일에는 버전 표기를 추가하지 않는다. 증감 연산을 사용할 파일은 첫 줄에 아래 주석을 넣는다.

~~~nova
// nova: 0.2
func main() {
    var n = 1
    let previous = n++
    print("{previous} {n}")
}
~~~

전환 전 + +i, - -i와 같이 분리해 기존 단항 부호를 명확히 하고 a++b는 a + +b로 고친다. 첫 줄 표시가 없는 소스도 기존에 허용되지 않았던 비트 연산과 복합 대입, 원시 문자열을 사용할 수 있다. 표시를 추가할 때 기존 내장 print 호출은 println으로 바꿔 LF를 보존한다. 이름이 같은 사용자 함수와 다른 모듈의 호출은 변경하지 않는다. [출력 규칙](STDLIB_API.md)을 참조한다. nova.toml의 edition을 "0.2"로 바꾸면 패키지에 속한 소스 전체에서 새 동작을 사용한다. 다른 패키지는 각자의 edition을 따른다. 단일 파일로 실행하거나 포맷할 때는 첫 줄 표시도 넣는다. List 전환은 아직 구현되지 않았다.

nova fix main.nova --migrate --dry-run으로 결과를 확인한 뒤 --dry-run 없이 실행한다. 버전 표기 추가와 내장 print → println 전환, 연속 단항 부호의 공백 보존을 수행한다. println이 이미 선언된 경우 수동 검토가 필요하다. 파일별로 먼저 이관하고 패키지 edition을 바꾼다.

여러 파일을 이관할 때는 먼저 기존 판본에서 출력을 기록하고 각 파일의 nova fix <파일> --migrate --dry-run 결과를 검토한다. 파일별로 --migrate를 실행한 뒤 마지막에 manifest의 edition을 바꾼다. 이미 이관한 의존 모듈에서 내장 println을 사용해도 이관할 수 있다. 수정한 호출이 사용자 선언에 연결되면 해당 파일 저장을 중단한다. 한 타깃의 내부 모듈을 함께 바꾸려면 아래 옵션을 사용한다.

~~~sh
nova fix --manifest-path nova.toml --offline --migrate --include-modules --dry-run
nova fix --manifest-path nova.toml --offline --migrate --include-modules
~~~

선택된 타깃에서 불러온 같은 패키지 소스만 대상이다. 다른 패키지, 도달하지 않는 파일, manifest는 바꾸지 않는다. 명시적으로 0.2를 선택한 파일은 건너뛴다. 미리보기에는 경로별 변경 후 내용이 나온다. 변경한 호출을 함께 재해석한 뒤 전체가 유효해야 저장을 시작한다. 저장 실패 시 앞서 교체한 파일의 복구를 시도하고 외부 변경으로 복구할 수 없으면 백업 위치를 알린다. 여러 타깃이라면 모두 확인한 다음 manifest를 전환한다. 롤백은 미리 보존한 소스와 manifest를 함께 복원하고 출력을 대조한다.
