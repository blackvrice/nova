# STANDARD LIBRARY

중복 API를 추가하기 전에 기존 변환과 실패 타입을 확인한다. 아래는 후보 목록이다. 수학, IO와 시간은 요구사항 12~14절을 따른다.

## 목표 범위

10. Phase 6 — Numeric 및 Convert

Nova가 지원하는 모든 고정 폭 정수 및 실수 타입에 대해
다음 기능을 일관성 있게 제공한다.

- minValue
- maxValue
- parse
- tryParse
- toString
- abs
- min
- max
- clamp
- sign

정수 연산

- checkedAdd
- checkedSub
- checkedMul
- checkedDiv
- saturatingAdd
- saturatingSub
- saturatingMul
- wrappingAdd
- wrappingSub
- wrappingMul
- countOnes
- countZeros
- leadingZeros
- trailingZeros
- rotateLeft
- rotateRight
- swapBytes

실수 연산

- isNaN
- isInfinite
- isFinite
- floor
- ceil
- round
- trunc
- fract
- epsilon

진법 변환

- 2진수
- 8진수
- 10진수
- 16진수
- 지원 범위 내 임의 진법

경계값 테스트

- 정수 최솟값과 최댓값
- 최소 음수의 절댓값
- 0으로 나누기
- 오버플로와 언더플로
- NaN과 Infinity
- 음의 0
- 잘못된 숫자 문자열
- 부호 및 공백 처리
- 표현 가능 범위를 초과한 변환

parse와 tryParse의 역할이 중복된다면
Result 또는 Option 기반의 일관된 API로 통합한다.
