# STRING AND UNICODE

바이트 오프셋을 문자 개수와 구분한다. 기존 scalarLength와 graphemeLength는 서로 다른 단위를 센다. [기존 예제](../../examples/graphemes.nova), [Unicode 18 경계 시험](../../crates/nova-cli/tests/graphemes.rs)과 [런타임](../../crates/nova-cli/runtime/grapheme.rs)을 재사용한다. scalarAt은 스칼라 순서, sliceBytes는 바이트 경계를 사용한다.

## STD-005-A 기본 조회

|호출|결과|기준|
|---|---|---|
|length(), scalarLength()|uint64|Unicode 스칼라 개수. scalarAt의 인덱스와 같은 단위이며 정규화하지 않는다.|
|byteLength()|uint64|UTF-8 바이트 수|
|graphemeLength()|uint64|확장 자소 클러스터 수|
|isEmpty()|bool|바이트 수가 0인지 검사한다.|
|isBlank()|bool|비어 있거나 모든 스칼라가 Unicode White_Space에 해당하면 true다. U+00A0과 U+3000은 공백이며 U+200B와 U+0000은 공백이 아니다.|
|chars()|Array<char>|스칼라 순서로 새 배열을 만든다. 원본이 해제되어도 배열은 유효하다.|
|bytes()|ReadOnlySpan<uint8>|기존 지역 소유자의 UTF-8 버퍼를 빌린다.|

A한日🙂é의 마지막 글자는 U+0065와 U+0301로 구성된다. 전체는 14바이트, 스칼라 6개, 자소 클러스터 5개다. chars()는 스칼라 개수를 센 뒤 한 번 할당하고 각 스칼라를 저장한다. 길이만 필요하면 length()로 배열 할당을 피할 수 있다.

## 두 문자열 연결

left.concat(right)는 두 string을 읽고 순서대로 붙인 소유 문자열을 반환한다. 두 입력은 계속 사용할 수 있다. 결과가 비어 있지 않으면 UTF-8 바이트 합계만큼 결과 저장 공간이 필요하다. 두 입력의 바이트 길이를 n과 m으로 놓으면 시간과 결과 공간은 O(n + m)이다. 출력 길이가 주소 지정 범위를 넘으면 실행을 중단한다.

반복문에서 매번 이전 결과에 concat을 호출하면 앞부분까지 다시 복사한다. 변경 가능한 문자열에서 크기를 미리 알면 reserve 후 append로 추가한다. [연결 방식별 측정](STRING_BENCHMARK.md)에서 기존 호출과 새 편집 경로의 비용을 비교할 수 있다.

## STD-005-B 문자열 검색

|호출|참이 되는 조건|
|---|---|
|text.contains(pattern)|pattern이 text 안에 연속해서 나타난다.|
|text.startsWith(pattern)|text가 pattern으로 시작한다.|
|text.endsWith(pattern)|text가 pattern으로 끝난다.|

세 메서드는 string 인자 하나를 받아 bool을 반환하며 pure 함수에서도 호출할 수 있다. 빈 패턴은 빈 본문을 포함한 모든 문자열에 일치한다. 빈 본문에서 비어 있지 않은 패턴은 일치하지 않는다.

UTF-8 문자열을 대소문자 변환이나 정규화 없이 비교한다. U+0065와 U+0301로 이루어진 문자열은 U+00E9를 포함하지 않지만 U+0301로 끝난다. U+0000도 검색 가능한 문자다. 입력 문자열을 빌려 읽으므로 새 문자열이나 문자 배열을 만들지 않는다.

    let title = "한🙂日"
    println(title.contains("🙂"))       // true
    println(title.startsWith("한🙂"))  // true
    println(title.endsWith("한"))      // false

## STD-005-C 일치 위치와 횟수

indexOf(pattern)와 lastIndexOf(pattern)는 각각 첫 번째와 마지막 일치의 시작 위치를 Option<uint64>로 반환한다. 일치하지 않으면 none이다. 인덱스는 scalarAt과 동일하게 0부터 세는 Unicode 스칼라 단위다. count(pattern)는 왼쪽부터 겹치지 않는 일치를 uint64로 센다. 세 메서드의 인자는 string 한 개이며 비교 규칙은 contains와 같다.

|본문|패턴|indexOf|lastIndexOf|count|
|---|---|---|---|---|
|한🙂日🙂|🙂|Some(1)|Some(3)|2|
|aaa|aa|Some(0)|Some(1)|1|
|🙂日|빈 문자열|Some(0)|Some(2)|3|
|빈 문자열|빈 문자열|Some(0)|Some(0)|1|
|빈 문자열|x|none|none|0|

빈 패턴은 문자열 양 끝을 포함한 모든 스칼라 경계에 일치한다. 길이가 n이면 경계는 n+1개다. UTF-8 코드 단위 중간은 일치 위치로 반환하지 않는다.

## STD-005-D 문자열 변환

아래 메서드는 인자 없이 호출하며 원본을 유지하고 새 string 값을 반환한다. pure 함수에서도 사용할 수 있다.

|호출|동작|
|---|---|
|toUpper(), toLower()|로캘을 지정하지 않는 Unicode 대소문자 변환이다. ß가 SS로 바뀌는 경우처럼 스칼라 개수가 변할 수 있다.|
|trim(), trimStart(), trimEnd()|각각 양 끝, 앞, 뒤의 Unicode 공백을 모두 제거한다. 내부 공백은 유지한다.|
|reverse()|graphemeLength()와 같은 확장 자소 클러스터 단위로 순서를 뒤집는다. 각 클러스터 내부의 UTF-8 바이트 순서는 유지한다.|

예를 들어 "Aé👩‍💻한".reverse()는 "한👩‍💻éA"를 반환한다. e 다음 결합 악센트와 이모지의 연결 문자가 보존된다. 빈 문자열에서 여섯 메서드 모두 빈 문자열을 반환한다.

## STD-005-E 치환과 반복

세 메서드는 원본을 유지하고 string 값을 반환한다. pure 함수에서도 사용할 수 있다.

|호출|동작|
|---|---|
|replace(pattern, replacement)|왼쪽부터 겹치지 않는 모든 일치를 바꾼다. 새로 삽입한 문자열은 검색하지 않는다.|
|replaceFirst(pattern, replacement)|첫 일치만 바꾼다.|
|repeat(count)|uint64 횟수만큼 원본을 이어 붙인다. 0회 또는 빈 원본의 결과는 빈 문자열이다.|

두 치환 인자는 string이다. 일치하지 않으면 원래 내용이 유지된다. 빈 패턴은 count와 같은 규칙으로 스칼라 경계에 일치한다. "한🙂".replace("", "-")는 "-한-🙂-"이고 replaceFirst의 결과는 "-한🙂"이다. "aaaaa".replace("aa", "b")는 "bba"가 된다.

결과의 바이트 길이를 할당 전에 검사한다. 주소 지정 가능한 크기를 넘으면 String length overflow, 메모리 확보에 실패하면 String allocation failed로 실행을 중단한다.

## STD-005-F 문자열 분리

split(separator)와 lines()는 각각 새 Array<string>을 반환한다. 두 메서드 모두 pure 함수에서 쓸 수 있다. 원본과 구분자가 사라진 뒤에도 배열 원소를 사용할 수 있다.

|호출|결과|
|---|---|
|"한::::日::".split("::")|["한", "", "日", ""]|
|"한🙂".split("")|["", "한", "🙂", ""]|
|"".split(",")|[""]|
|"one\r\n\n세\n".lines()|["one", "", "세"]|
|"".lines()|[]|

split은 겹치지 않는 구분자를 왼쪽부터 찾고 양 끝과 중간의 빈 필드를 유지한다. 빈 구분자는 양 끝을 포함한 모든 스칼라 경계에서 분리한다. lines는 LF 또는 CRLF를 제거하고 마지막 줄바꿈 뒤에 필드를 추가하지 않는다. 단독 CR은 본문에 남긴다.

## STD-005-G 첫 구분자에서 분리

splitOnce(separator)는 처음 일치하는 string 구분자만 제거한다. 결과 타입은 Option<(string, string)>이다. 구분자가 없으면 none이다. 빈 구분자는 첫 스칼라 앞에서 일치하므로 왼쪽은 빈 문자열이고 오른쪽은 원본 내용이다.

    let result = "한::日::🙂".splitOnce("::")
    match take result {
        Option::Some(parts) => {
            println(parts.0) // 한
            println(parts.1) // 日::🙂
        }
        none => { println("missing") }
    }

두 필드는 원본과 독립적으로 소유된다. 소유하는 필드를 let (a, b) = parts로 분리하면 N4103이 발생한다. 튜플을 유지하고 parts.0과 parts.1로 읽는다.

## STD-005-H 문자열 배열 결합

separator.join(fields)는 Array<string>을 읽어 원소 사이에만 구분자를 넣은 새 string을 반환한다. pure 함수에서도 호출할 수 있다. 입력 배열을 소비하지 않으며 이후 배열의 원소를 변경해도 반환 문자열에 영향을 주지 않는다.

    let words = ["한", "", "日"]
    println("🙂".join(words)) // 한🙂🙂日
    println("".join(words))   // 한日

빈 배열의 결과는 빈 문자열이다. 원소가 하나면 그 내용만 반환한다. 빈 필드도 구분자 위치를 유지한다. 비어 있지 않은 구분자로 분리한 뒤 같은 구분자로 결합하면 원문이 복원된다.

결과의 UTF-8 바이트 수는 각 필드 길이의 합과 구분자 길이에 삽입 횟수를 곱한 값의 합이다. 전체 길이를 할당 전에 검사하며 크기 초과는 String length overflow, 메모리 확보 실패는 String allocation failed로 보고한다.

## STD-005-I 부분 문자열

각 메서드는 uint64 두 개를 받아 Result<string, BoundaryError>를 반환한다. 시작점은 0부터 세고 범위의 끝은 포함하지 않는다. 원본은 유지되며 결과 문자열은 독립적으로 사용할 수 있다.

|호출|단위와 범위|예시|
|---|---|---|
|slice(start, end)|Unicode 스칼라 [start, end)|"A한🙂日".slice(1, 3)은 "한🙂"|
|substring(start, count)|start에서 시작하는 스칼라 count개|"A한🙂日".substring(1, 3)은 "한🙂日"|
|sliceBytes(start, end)|UTF-8 바이트 [start, end)|"A한🙂日".sliceBytes(1, 8)은 "한🙂"|

문자열의 끝을 포함한 유효한 경계에서 길이 0은 성공한다. 역순, 끝을 벗어난 범위, start와 count의 덧셈 초과는 BoundaryError::InvalidRange다. sliceBytes에서 UTF-8 스칼라 중간을 지정하면 BoundaryError::NotCharBoundary다. 스칼라 범위는 결합 문자만 따로 선택할 수 있으므로 자소 단위와 구별해야 한다.

    pure func middle(text: string) -> Result<string, BoundaryError> {
        return text.slice(1, 3)
    }

## STD-005-J 문자열 패딩과 toString

padLeft(width)와 padRight(width)는 앞 또는 뒤에 공백을 붙여 최소 너비에 맞춘다. 두 번째 인자로 char를 지정하면 그 문자로 채운다. width는 uint64이며 length()와 동일하게 Unicode 스칼라를 센다. 화면 열 너비나 자소 개수와 다를 수 있다. 너비가 현재 길이 이하면 원래 내용이 그대로 유지된다.

    let label = "한🙂"
    println(label.padLeft(4, '0')) // 00한🙂
    println(label.padRight(3, '日')) // 한🙂日

두 메서드는 pure 함수에서 쓸 수 있다. 결과의 UTF-8 크기를 할당 전에 검사한다. string.toString()은 같은 내용을 반환한다. 기존 숫자, char, bool의 toString()도 유지한다.

0.2 판본의 보간식 $"{n:04}"는 정수의 앞을 0으로 채운다. 허용하는 자릿수는 1부터 64까지다. 정수 보간으로 만든 문자열도 format의 인자로 사용할 수 있다.

## STD-005-K UTF-8 변환과 검사

|호출|결과|소유권|
|---|---|---|
|text.bytes()|ReadOnlySpan<uint8>|원본의 UTF-8 버퍼를 빌린다.|
|text.toUtf8()|Array<uint8>|새 배열을 반환한다. 배열을 수정해도 원본은 바뀌지 않는다.|
|string::isValidUtf8(data)|bool|Array<uint8>을 빌린다. 검사 후에도 배열을 사용할 수 있다.|
|string::fromUtf8(take data)|Result<string, Utf8Error>|배열을 소비한다. 실패 시 InvalidBytes에 오류 바이트 위치와 원래 배열을 담는다.|

    let data = "한🙂".toUtf8()
    println(data.length()) // 7
    println(string::isValidUtf8(data)) // true
    let decoded = string::fromUtf8(take data)
    println((take decoded).unwrap()) // 한🙂

빈 배열과 NUL 바이트는 유효하다. 단독 연속 바이트, 필요 이상으로 긴 인코딩, 서로게이트, 잘린 시퀀스와 U+10FFFF를 초과하는 인코딩은 거부한다. 검사와 변환 모두 잘못된 바이트를 대체 문자로 바꾸지 않는다.

## STD-005-L 동적 서식

template.format(values)는 Array<string>을 빌려 Result<string, uint64>를 반환한다. {}는 다음 인자 한 개를 사용하고 {{와 }}는 각각 중괄호 한 개를 출력한다. 인자의 내용은 다시 해석하지 않는다. 템플릿 리터럴은 기존 보간식과 구별하기 위해 0.2 판본의 원시 문자열로 작성할 수 있다.

    let n = 7
    let result = r"{{{}}} {}".format(["한", $"{n:04}"])
    match result {
        Result::Success(text) => { println(text) } // {한} 0007
        Result::Error(offset) => { println(offset) }
    }

오류 값은 템플릿의 0부터 시작하는 UTF-8 바이트 위치다. 닫히지 않은 중괄호, 지원하지 않는 {0} 같은 토큰 또는 인자가 부족한 {}는 해당 토큰의 첫 바이트를 가리킨다. 인자가 남으면 템플릿 바이트 길이를 반환한다. 빈 템플릿과 빈 배열의 조합은 빈 문자열로 성공한다. 서식과 결과 길이를 검사한 뒤 출력 공간을 할당하며 입력 배열과 결과는 독립적이다.

## STD-005-M StringBuilder

    var b: StringBuilder = StringBuilder::new()
    b.reserve(64)
    b.append("Nova")
    b.appendChar('🙂')
    let title = b.toString()
    b.appendLine("!")
    println(title) // Nova🙂

빌더는 Unicode 스칼라를 32비트 단위로 보관한다. length()는 저장한 스칼라 수, capacity()는 버퍼에 보관할 수 있는 전체 스칼라 수를 uint64로 반환한다. reserve(n)은 현재 길이에 더해 n개를 담을 공간을 확보한다. 충분한 용량이 있으면 크기를 바꾸지 않는다. 버퍼 확장 시 최소 8개로 시작하고 기존 용량의 두 배와 필요한 용량 중 큰 값을 선택한다.

append(string), appendChar(char), appendLine(string), appendLine(), reserve(uint64)는 변경 가능한 변수에 호출한다. appendLine은 마지막에 LF 한 개를 추가한다. toString()은 독립된 UTF-8 문자열을 반환한다.

일반 대입은 소유권을 이동한다. 두 빌더를 계속 사용하려면 clone()을 호출한다. 복제 직후에는 버퍼를 공유하며 한쪽을 변경할 때 분리한다. 함수에 읽기 전용으로 전달하거나 change로 수정하고 take로 소유권을 이전할 수 있다.

## STD-005-N StringBuilder 편집

모든 위치와 개수는 0부터 시작하는 Unicode 스칼라 단위의 uint64 값이다. 변경 가능한 빌더에서 호출한다.

|호출|반환값과 동작|
|---|---|
|insert(index, text)|index 앞에 string을 삽입하면 true다. 길이와 같은 위치는 맨 끝이다.|
|remove(start, count)|start부터 count개를 삭제하면 true다.|
|clear()|길이를 0으로 만들고 기존 용량을 유지한다. 반환 타입은 Unit이다.|

위치가 길이보다 크거나 삭제 개수가 남은 길이보다 크면 false를 반환하며 빌더를 바꾸지 않는다. 유효한 위치에서 빈 문자열 삽입과 0개 삭제는 성공한다. 뒤쪽 내용이 이동할 때는 겹치는 메모리 영역을 안전하게 복사한다. 공유된 빌더의 끝 부분 삭제와 clear()는 길이만 변경하며 이후 버퍼 쓰기 시 다른 복제본을 보호한다.

    var b = StringBuilder::new()
    b.append("AB")
    println(b.insert(1, "한🙂")) // true
    println(b.toString())       // A한🙂B
    println(b.remove(1, 2))     // true
    println(b.toString())       // AB
    b.clear()

## 목표 범위

9. Phase 5 — 문자열 및 Unicode

9.1 string

다음 API를 검토하고 구현한다.

기본 조회
- length
- byteLength
- isEmpty
- isBlank
- chars
- bytes

검색
- contains
- startsWith
- endsWith
- indexOf
- lastIndexOf
- count

변환
- toUpper
- toLower
- trim
- trimStart
- trimEnd
- replace
- replaceFirst
- repeat
- reverse

분리 및 결합
- split
- splitOnce
- lines
- join
- substring
- slice
- concat

서식
- padLeft
- padRight
- format
- toString

인코딩
- fromUtf8
- toUtf8
- isValidUtf8

UTF-8 바이트 길이, Unicode 스칼라 개수,
사용자가 인식하는 글자 개수를 구분한다.

인덱스가 바이트 단위인지 스칼라 단위인지
각 API별로 명확하게 정의한다.

UTF-8 중간 바이트를 잘라 잘못된 string을 만들지 않는다.

한글, 영어, 일본어, 이모지, 결합 문자,
빈 문자열, 잘못된 UTF-8을 테스트한다.

Unicode 전체 기능을 지원하지 않는 경우
ASCII 전용 기능과 명확히 구분한다.

9.2 StringBuilder

- append
- appendLine
- appendChar
- insert
- remove
- clear
- reserve
- length
- capacity
- toString

반복 문자열 연결 시 불필요한 복사와
메모리 재할당을 줄인다.

## Phase 5.5 · UTF-8 문자열 편집

아래는 native_profiles의 mutable_string_operators_preserve_order에서 검사한 흐름이다. a는 Hello를 유지하고 b만 Hello World Nova가 된다.

```nova
// nova: 0.2
func main(){
    var a="Hello"
    var b=a.clone()
    b.append(" World")
    b+=" Nova"
    println(a)
    println(b)
}
```

let으로 보관한 스냅샷은 읽기 전용이다. 수정 메서드는 성공하거나 변경이 필요 없으면 true, 잘못된 범위에서는 원래 내용을 유지하고 false를 반환한다. 위치 및 개수는 uint64 스칼라 단위다. 결합 문자와 이모지 시퀀스가 여러 위치를 차지할 수 있다. 끝 위치 삽입은 가능하다.

n은 기존 바이트 수, m은 입력 바이트 수, r은 출력 바이트 수다. 단독 소유와 충분한 용량을 가정한다. 공유 분리나 재할당으로 O(n) 복사가 추가될 수 있다.

| API | 의미 | 시간 |
| --- | --- | --- |
| clone() | 독립된 string 값, 버퍼 공유 | O(1) |
| append(string), appendChar(char) | 끝에 추가 | 분할 상환 O(m), O(1) |
| insert(at,string) | 지정 위치 앞에 삽입 | O(n+m) |
| remove(at,count), truncate(length) | 구간 삭제, 앞부분 유지 | O(n) |
| clear() | 비우고 단독 버퍼 유지 | O(1) |
| capacity() | uint64 바이트 용량, 정적 값은 길이 | O(1) |
| reserve(extra) | 추가 바이트 확보, 크기 초과나 예약 실패 시 false | 최악 O(n) |
| shrinkToFit() | 여유 공간 반환 요청 | 최악 O(n) |
| replaceInPlace(string,string) | 비중첩 전체 치환, 빈 패턴은 스칼라 경계 | 검색 비용 + O(n+r) |
| trimInPlace(), trimStartInPlace(), trimEndInPlace() | 양쪽, 앞, 뒤 Unicode 공백 제거 | O(n) |
| toStringBuilder(), StringBuilder.toString() | 스칼라 배열과 UTF-8 간 변환 | O(n) |

메모리 부족과 치환 출력 길이 초과에는 기존 런타임 종료 규칙이 적용된다. reserve의 버퍼 예약 실패는 반환값으로 확인한다.

## Phase 5 양쪽 호스트 검증

Linux b186f7a의 native_profiles 전체 실행과 Windows 32010f8의 선별 실행에서 string, utf8, unicode 중 하나를 이름에 포함하는 동일한 20건이 통과했다. 두 커밋 사이에 컴파일러, 런타임 및 해당 시험 파일 변경은 없다. 잘못된 UTF-8, 스칼라 범위, 자소 변환, 공유본과 Map 키, Builder 편집과 성장, 입출력을 포함한다. Windows에서 clang 경로 누락으로 첫 실행이 실패해 NOVA_CLANG에 LLVM 21.1.8의 clang.exe를 지정했다.

    cargo test --locked --offline -p nova-cli --test native_profiles -- --ignored string utf8 unicode
