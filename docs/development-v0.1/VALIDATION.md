# 문서 기계 검증 결과

검사일: 2026-12-14. 명령: node tools/docs/validate-pack.mjs

결과: **PASS**

- 148개 NOVA ID 연속성/중복/원본·보완 SHA-256/상태/본문 섹션
- 5794개 로컬 Markdown 링크/코드 fence/D·T 참조
- 30개 결정 (Accepted 5 / Draft 25), 60개 수용 묶음, 44개 진단 코드 유일성/영역
- 결정별 승인 상태와 매니페스트 대조, 수용 계획·근거 링크·릴리스 검토안의 항목 대응
- GRAMMAR.ebnf: 94개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_A.ebnf: 26개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_CONTROL.ebnf: 30개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_CONST.ebnf: 30개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_GLOBAL_CONST.ebnf: 31개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_CHAR.ebnf: 31개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_FLOAT.ebnf: 31개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_CAST.ebnf: 31개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_MODULE.ebnf: 34개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_STRUCT.ebnf: 37개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- GRAMMAR_STAGE_B_TUPLE.ebnf: 40개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P01 Stage A Parser 승인 범위/날짜와 전용 EBNF 기록
- P02 Stage A 의미 검사 승인 범위/날짜 기록
- P03 Stage A Native 승인 subset/날짜 기록
- P04 Stage B control 승인 subset/날짜/전용 EBNF와 N3004 등록
- P05 local const 승인 subset/날짜/전용 EBNF 기록
- P06 global const 승인 subset/날짜/전용 EBNF·P02 print shadow 보존 정정
- P07 integer 승인 subset/날짜·P06 grammar 재사용·전체 D07 Draft 경계
- P08 char 승인 subset/날짜·전용 EBNF는 CHAR primary만 추가·전체 D07 Draft 경계
- P09 float 승인 subset/날짜·전용 EBNF는 FLOAT primary만 추가·전체 D07 Draft 경계
- P10 숫자 cast 승인 subset/날짜·전용 EBNF는 as type postfix만 추가·전체 D07 Draft 경계
- P11 Module 승인 subset/날짜·accepted ledger·기존 P10 production 보존·34-production EBNF와 수용 2-file fixture 데이터 (컴파일 실행 아님)
- P12 Accepted/승인·구현 ledger·P11의 세 production 변경/세 production 추가·37-production EBNF·두 파일/부정 10사례 UTF-8 Span·검증 결과 데이터 (컴파일 실행 아님)
- P13 Accepted/승인·구현 ledger·P12 네 production 확장/세 production 추가·40-production EBNF·두 파일/부정 10사례 UTF-8 Span·검증 결과 데이터 (컴파일 실행 아님)
- GRAMMAR_STAGE_B_ENUM.ebnf: 48개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P14 Accepted/승인·구현 ledger·P13 세 production 확장/여덟 추가·48-production EBNF·두 파일/부정 16사례 UTF-8 Span·검증 기대값 데이터 (문서 validator는 컴파일 실행 아님)
- GRAMMAR_STAGE_B_OPTION_RESULT.ebnf: 51개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P15 Accepted/승인·구현 ledger·P14 세 production 확장/세 추가·51-production EBNF·두 파일/부정 21사례 UTF-8 Span·검증 기대값 데이터 (문서 validator는 컴파일 실행 아님)
- GRAMMAR_STAGE_B_TRY.ebnf: 51개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P16 Accepted/승인·구현 ledger·P15 prefix_expr 한 production 확장·51-production EBNF·두 파일/부정 18사례 UTF-8 Span·const/cascade·검증 19줄 출력 데이터 (문서 validator는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_NAMED_ARGUMENTS.ebnf: 52개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P17 Accepted/승인·구현 ledger·P16 arguments 확장/argument 추가·52-production EBNF·두 파일/정상 2·부정 16사례 UTF-8 Span·cascade·검증 24줄 출력 metadata (Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_DEFAULT_ARGUMENTS.ebnf: 52개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P18 Accepted/승인·구현 ledger·P17 parameter 한 production 확장·52-production EBNF/기존 51개 보존·두 파일/정상 2/부정 20사례 UTF-8 Span·cascade·검증 20줄 출력 metadata (Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_RANGE_LOOP.ebnf: 54개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P19 Accepted/승인·구현 ledger·P18 statement 확장/두 production 추가·54-production EBNF/기존 51개 보존·두 파일/정상 2/부정 18/Runtime 2 UTF-8 Span·cascade·검증 18줄 metadata (문서 validator는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_EXISTS.ebnf: 54개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P20 Accepted/승인·구현 ledger·P19 postfix 한 production 확장·54-production EBNF/기존 53개 보존·두 파일/정상 2/부정 20/Runtime 1 UTF-8 Span·cascade·검증 18줄 metadata (Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_ALIAS.ebnf: 55개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P21 Accepted ledger·P20 program 한 production 확장/alias_decl 추가·55-production EBNF/기존 53개 보존·두 파일/정상 1/부정 16 UTF-8 Span·검증된 8줄 metadata (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_METHOD.ebnf: 58개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P22 Accepted ledger·P21 struct_decl 한 production 확장/세 production 추가·58-production EBNF/기존 54개 보존·두 파일/정상 1/부정 20/Runtime 1 UTF-8 Span·검증된 15줄 metadata (문서 검사 자체는 Compiler/Native 실행 아님)
- P23 Accepted/승인·구현 ledger·P22 58-production EBNF 재사용/변경 없음·두 파일/정상 2/부정 24/Runtime 1 UTF-8 Span·cascade·검증된 20줄 metadata (문서 validator 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_NESTED_PATTERN.ebnf: 60개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P24 Accepted/승인·구현 ledger·60-production EBNF/기존 56개 보존·원 source 24개 hash·두 파일/정상 3/부정 18/Runtime 1 UTF-8 Span·검증된 12줄 metadata·finite coverage vector 6개 (문서 validator 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_GUARD.ebnf: 61개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P25 Accepted/승인·구현 ledger·61-production EBNF/기존 59개 보존·원 source 22개 hash·두 파일/정상 3/부정 16/Runtime 1 UTF-8 Span·검증된 16줄 metadata·finite coverage/trace vector 6개 (문서 validator 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_DESTRUCTURING.ebnf: 62개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P26 Accepted/승인·구현 ledger·62-production EBNF/기존 60개 보존·N3103 등록·source 28개 hash·두 파일/정상 3/부정 22/Runtime 1 UTF-8 Span·검증된 17줄 metadata·finite irrefutability vector 6개 (문서 validator 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_VAR_DESTRUCTURING.ebnf: 62개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P27 Accepted/next-work 승인 ledger·62-production EBNF/기존 61개 보존·24개 원 source hash·두 파일/정상 2/부정 18/Runtime 2 UTF-8 Span·검증 13줄 metadata·P26 var 거부 역사와 현재 성공 override (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_CONST_DESTRUCTURING.ebnf: 62개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P28 Accepted/next-step 승인 ledger·62-production EBNF/기존 61개 보존·25개 원 source hash·두 파일/정상 2/부정 20/Runtime 1 UTF-8 Span·검증 10줄 metadata·P26/P27 const 거부 역사와 현재 local 성공 override (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_GLOBAL_CONST_DESTRUCTURING.ebnf: 62개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P29 Accepted/next-step 승인 ledger·62-production EBNF/기존 61개 보존·6개 UTF-8/LF source hash·두 파일 출력/부정 4 byte Span·P28 global 거부 역사와 현재 성공 override (문서 검사 자체는 Compiler/Native 실행 아님)
- P30 Accepted/next-step 승인 ledger·P29 62-production EBNF 원 hash 재사용·16개 UTF-8/LF source hash·두 파일 출력/정상 1/부정 12 byte Span/Runtime 1·P14/P24/P25 root 거부 역사와 현재 성공 override (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_CHAR_PATTERN.ebnf: 62개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P31 Accepted/next-step 승인 ledger·62-production EBNF/기존 61개 보존·18개 UTF-8/LF source hash·두 파일 출력/정상 2/부정 13 code별 byte Span/Runtime 1·P30 char 거부 역사와 현재 성공 override (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_INTEGER_PATTERN.ebnf: 63개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P32 Accepted/next-step 승인 ledger·63-production EBNF/기존 61개 보존·24개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 18 code별 byte Span/Runtime 1·P24/P30/P31 INT 거부 역사와 현재 성공 overrides (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_STRUCT_PATTERN.ebnf: 64개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P33 Accepted/next-step 승인 ledger·64-production EBNF/기존 61개 보존·26개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 20 code별 byte Span/Runtime 1 (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_STRUCT_NAMED_PATTERN.ebnf: 66개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P34 Accepted/next-step 승인 ledger·66-production EBNF/기존 63개 보존·31개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 25 code별 byte Span/Runtime 1 (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_STRUCT_REST_PATTERN.ebnf: 67개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P35 Accepted/next-step 승인 ledger·67-production EBNF/기존 65개 보존·28개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 21 code별 byte Span/Runtime 2 (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_TUPLE_REST_PATTERN.ebnf: 68개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P36 Accepted/next-step 승인 ledger·68-production EBNF/기존 66개 보존·28개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 21 code별 byte Span/Runtime 2·P35 고정 source/당시 거부 metadata/current override (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_PAYLOAD_REST_PATTERN.ebnf: 69개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P37 Accepted/next-step 승인 ledger·69-production EBNF/기존 67개 보존·28개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 21 code별 byte Span/Runtime 2·P36 고정 source/당시 거부 metadata/current override (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_TUPLE_MIDDLE_REST.ebnf: 70개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P38 Accepted/next-step 승인 ledger·70-production EBNF/기존 68개 보존·28개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 21 code별 byte Span/Runtime 2·P36 고정 source/당시 거부 metadata/current override (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_PAYLOAD_MIDDLE_REST.ebnf: 70개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P39 Accepted/next-step 승인 ledger·70-production EBNF/기존 69개 보존·28개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 21 code별 byte Span/Runtime 2·P37/P38 고정 source/당시 거부 metadata/current overrides (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_STRUCT_MIDDLE_REST.ebnf: 70개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P40 Accepted/next-step 승인 ledger·70-production EBNF/기존 69개 보존·32개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 25 code별 byte Span/Runtime 2·P35/P38/P39 고정 source/당시 거부 metadata/current overrides (문서 검사 자체는 Compiler/Native 실행 아님)
- GRAMMAR_STAGE_B_FLOAT_PATTERN.ebnf: 71개 EBNF production 중복/미정의·도달 불가 nonterminal 검사 (무모호성 증명 아님)
- P41 Accepted/next-step 승인 ledger·71-production EBNF/기존 69개 보존·28개 UTF-8/LF source hash·두 파일 출력/정상 3/부정 21 code별 byte Span/Runtime 2·P32 고정 source/당시 거부 metadata/current override (문서 검사 자체는 Compiler/Native 실행 아님)
- 20개 예제 sidecar/UTF-8 byte Span/등록 code 검사 (컴파일 실행 아님)

## 검증의 범위

이 검사는 문서 구조/링크/ID/hash/grammar 참조와 fixture 데이터 유효성을 확인한다. 언어 사양 승인, EBNF 무모호성/완전성 증명, parser/semantic 구현 검증, 예제 Native 실행, Rust fmt/clippy/test/check는 실행하지 않았다. 초안 수용 테스트가 통과했다는 뜻이 아니다.
