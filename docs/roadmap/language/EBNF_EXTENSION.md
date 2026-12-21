# 판본 증분 문법 초안

아래는 제안 파서의 진입점 모음이다. 구판 문법을 교체하지 않는다. [0.1 문장](../../development-v0.1/GRAMMAR_STAGE_B_RANGE_LOOP.ebnf)과 [0.2 연산](../../development-v0.2/GRAMMAR.ebnf)에 연결한다. 대문자는 기존 파서 또는 문맥 어댑터다. IDENT 이름, INT 정수, TYPE 타입, PAT 패턴, EXPR 전체 식, TERM 현재 축에서 범위 앞까지의 식, BLOCK 블록, END 문장 끝, DECL 선언, PARAM 이름과 타입, BODY 멤버 블록, SIGNATURE 함수 서명, CALL 직접 호출, LITERAL 리터럴, ARM 매치 arm, PLACE 대입 위치다. 확장 키워드는 문맥 토큰이다. NX-05·17의 단위 생성·19의 람다·21·22·26의 라이브러리 호출과 NX-28·29는 기존 표현 또는 도구 입력이므로 별도 생산식이 없다. 예약 후보는 기본 문법에 연결하지 않는다.

```ebnf
binding_condition = "let", PAT, "=", EXPR ;
guard_stmt = "guard", binding_condition, "else", BLOCK ;
pattern_stmt = "if", binding_condition, BLOCK, [ "else", BLOCK ] | "while", binding_condition, BLOCK ;
label_loop = IDENT, ":", "loop", BLOCK ;
jump = "break", [ IDENT ], [ "(", EXPR, ")" ], END | "continue", [ IDENT ], END ;
branch_value = "match", EXPR, "{", ARM, { ",", ARM }, "}" | "if", EXPR, BLOCK, "else", BLOCK | "loop", BLOCK ;
swap = "(", PLACE, ",", PLACE, { ",", PLACE }, ")", "=", EXPR, END ;
pipeline = EXPR, "|>", CALL, { "|>", CALL } ;
resource = "using", IDENT, [ ":", TYPE ], "=", EXPR, BLOCK ;
cleanup = ( "defer" | "errdefer" ), CALL, END ;
bound = [ "^" ], TERM ;
axis = bound, [ "..", [ bound ] ] | "..", [ bound ] ;
indices = "[", axis, { ",", axis }, "]" ;
item = [ ".." ], EXPR ;
collection = "[", [ item, { ",", item } ], "]" ;
comprehension = "[", "for", PAT, "in", EXPR, [ "if", EXPR ], "=>", EXPR, "]" ;
accessors = "{", "get", [ BLOCK ], [ [ "private" ], ( "set" | "init" ), [ BLOCK ] ], "}" ;
indexer = [ "public" ], "index", "[", PARAM, { ",", PARAM }, "]", "->", TYPE, accessors ;
property = [ "public" ], [ "required" ], "property", IDENT, ":", TYPE, accessors ;
update = IDENT, "=", EXPR ;
with_value = TERM, "with", "{", update, { ",", update }, "}" ;
parent = TYPE, [ "by", IDENT ] ;
class_decl = [ "sealed" | "abstract" ], "class", IDENT, [ "(", [ PARAM, { ",", PARAM } ], ")" ], [ ":", TYPE ], [ "implements", parent, { ",", parent } ], BODY ;
distinct_decl = "distinct", IDENT, "=", TYPE, END ;
generic_param = IDENT, [ "=", TYPE ] | "const", PARAM ;
params = "<", generic_param, { ",", generic_param }, ">" ;
arg = TYPE | INT | "(", EXPR, ")" ;
type_args = "<", arg, { ",", arg }, ">" ;
constraint = "where", IDENT, ":", TYPE, { ",", IDENT, ":", TYPE } ;
attribute_arg = IDENT | LITERAL ;
attribute = "@", IDENT, [ "(", attribute_arg, { ",", attribute_arg }, ")" ] ;
decorated = attribute, { attribute }, DECL ;
layout_query = ( "sizeof" | "alignof" ), "(", TYPE, ")" | "offsetof", "(", TYPE, ",", IDENT, ")" ;
static_branch = "comptime", "if", EXPR, BLOCK, [ "else", BLOCK ] ;
static_assert = "comptime", "assert", EXPR, END ;
contract = SIGNATURE, { "requires", EXPR }, { "ensures", EXPR }, BLOCK ;
group_stmt = "taskgroup", BLOCK ;
child_stmt = "spawn", CALL, END ;
parallel = "parallel", "for", IDENT, "in", EXPR, BLOCK ;
```

pipeline의 EXPR은 파이프를 제외한 기존 최저 결합력 식이다. branch_value의 값 블록은 마지막 값과 이탈 흐름을 검사해야 한다. 계약 절이 없으면 기존 함수로 처리한다. 상수 인수의 단독 이름은 TYPE 모양을 읽은 뒤 선언의 매개변수 종류에 따라 재분류한다. 속성 목록의 허용 대상은 의미 단계에서 제한한다. [결정점](GRAMMAR_CONFLICT_ANALYSIS.md)과 함께 검토하며 실행 가능한 생성 문법으로 승인하지 않았다.
