# 0.2 표준 출력

첫 줄에 `// nova: 0.2`가 있는 소스에서 아래 함수를 별도 import 없이 사용한다. 사용자 선언과 명시적 import를 먼저 찾고, 불러오기에 실패한 이름을 출력 함수로 바꾸지 않는다. 매개변수는 string, 고정 폭 정수, 실수, bool, char를 지원한다. 반환 타입은 void다.

| 함수 | 스트림 | LF | 빈 인수 |
|---|---|---|---|
| print | stdout | 없음 | 금지 |
| println | stdout | 하나 | 허용 |
| eprint | stderr | 없음 | 금지 |
| eprintln | stderr | 하나 | 허용 |

문자열은 빌려서 길이만큼 쓴다. 기본값의 문자열 변환은 보간용 MIR을 재사용한다. 각 호출에서 한 번 잠그고 모든 바이트와 필요한 LF를 쓴 뒤 flush한다. 실패하면 기존 소스 위치를 포함해 중단한다. 기존 nova_print의 심벌과 인수 및 동작을 유지한다. 새 네이티브 출력 호출에는 nova_output이 포함된 런타임이 필요하다.

~~~nova
// nova: 0.2
func main() {
    print("score = ")
    println(42)
    eprintln("done")
}
~~~
