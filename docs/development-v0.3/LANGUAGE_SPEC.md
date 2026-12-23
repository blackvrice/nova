# LANGUAGE SPEC

기본 판본은 0.1로 유지한다. 0.2의 이름 가림 규칙을 보존한다. 아래는 제안이며 0.3 표기는 아직 허용하지 않는다.

## 목표 범위

8. Phase 4 — 표준 라이브러리 아키텍처

다음 논리적 모듈 구조를 기준으로 설계한다.

core
collections
string
text
unicode
numeric
math
io
fs
path
os
time
datetime
random
convert
iter
algorithm
testing
debug

실제 디렉터리 및 패키지 구조는 기존 저장소 규칙을 따른다.

8.1 Core Prelude

개발자가 매번 import하지 않아도 되는
최소한의 기본 타입과 함수를 선정한다.

자동 import 후보

- 기본 정수 타입
- 기본 실수 타입
- bool
- char
- string
- Option
- Result
- Array
- FixedArray
- List
- print
- println
- assert
- panic

이미 언어 키워드나 내장 타입인 경우 중복 등록하지 않는다.

다음 이름 탐색 우선순위를 유지한다.

1. 지역 선언
2. 명시적인 use
3. 자동으로 열린 core 이름

명시적인 import가 실패한 경우
Prelude 이름으로 조용히 대체하지 않는다.

모든 표준 라이브러리에 std:: 접두사를 강제하지 않는다.

기존 Nova 모듈 경로는 ::를 사용하고
인스턴스 멤버 접근은 .을 사용한다.

다음 형태를 기존 문법과 호환되도록 지원한다.

use math
use math::sqrt

math::sqrt(16.0)
sqrt(16.0)

기존 패키지가 math 등의 이름을 사용하고 있을 때
기존 모듈이 임의로 가려지지 않도록 한다.

## Phase 5.5 · UTF-8 문자열 편집

// nova: 0.2 판본에서 string 왼쪽 피연산자에 string 또는 char를 +로 연결하거나 +=로 추가한다. 피연산자를 왼쪽부터 한 번씩 평가한다. +는 새 값을 만든다. +=는 쓰기 가능한 대상이 필요하다. 기본 판본의 기존 연산자 진단을 유지한다.
