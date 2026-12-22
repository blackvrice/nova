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
