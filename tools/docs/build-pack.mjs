import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { topics } from './topics.mjs';
import { topicsMiddle } from './topics-middle.mjs';
import { topicsTail } from './topics-tail.mjs';
import { decisionMarkdown } from './decisions.mjs';
import { conformanceMarkdown, codes } from './registries.mjs';
import { writeFixtures } from './fixtures.mjs';

const root = path.resolve(import.meta.dirname, '../..');
const out = path.join(root, 'docs/development-v0.1');
const bodies = { ...topics, ...topicsMiddle, ...topicsTail };
function csvFields(line) {
  const fields = [];
  let field = '';
  let quoted = false;
  for (let i = 0; i < line.length; i++) {
    const character = line[i];
    if (character === '"') {
      if (quoted && line[i + 1] === '"') { field += '"'; i++; }
      else quoted = !quoted;
    } else if (character === ',' && !quoted) {
      fields.push(field);
      field = '';
    } else field += character;
  }
  if (quoted) throw new Error('Unclosed CSV quote');
  fields.push(field);
  return fields;
}
const rows = fs.readFileSync(path.join(root, 'docs/docs_manifest.csv'), 'utf8')
  .trim().split(/\r?\n/).slice(1).map(line => {
    const fields = csvFields(line);
    if (fields.length !== 6) throw new Error('Unexpected source manifest CSV shape');
    return { number: Number(fields[0]), category: fields[1], title: fields[2], original: fields[5] };
  });
if (rows.length !== 148 || Object.keys(bodies).length !== 148) throw new Error('Expected 148 topics');

const excluded = new Set([59, 66, 67, 111, 112, 113, 135, 148]);
function stage(n) {
  if (excluded.has(n)) return '제외/후속';
  if (n <= 7) return '전 Stage';
  if (n <= 18) return n === 18 ? 'E' : 'A~B';
  if (n <= 34) return [25, 26].includes(n) ? 'A~B' : n === 34 ? 'D' : 'B~E';
  if (n <= 50) return [38, 39].includes(n) ? 'D' : 'A~B';
  if (n <= 60) return n >= 57 ? 'C~E' : 'C';
  if (n <= 65) return 'D';
  if (n <= 83) return 'A~E';
  if (n <= 86) return 'C';
  if (n <= 92) return n === 89 ? 'D' : 'B~E';
  if (n <= 110) return 'A~E';
  if (n <= 124) return 'B~E (print: A)';
  if (n <= 134) return n === 125 ? 'A~E' : 'E';
  return '전 Stage';
}
const hash = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
fs.mkdirSync(path.join(out, 'specs'), { recursive: true });
fs.writeFileSync(path.join(out, 'DECISIONS.md'), decisionMarkdown(), 'utf8');
fs.writeFileSync(path.join(out, 'CONFORMANCE.md'), conformanceMarkdown(), 'utf8');
fs.writeFileSync(path.join(out, 'DIAGNOSTICS.csv'), 'code,category,trigger,primary,secondary,stage\n' +
  codes.map(row => row.join(',')).join('\n') + '\n', 'utf8');
writeFixtures(out);
const index = [];
const manifest = [];
const audit = [];
for (const row of rows) {
  const id = `NOVA-${String(row.number).padStart(3, '0')}`;
  const body = bodies[row.number];
  if (!body || body.length < 150) throw new Error(`Missing substantive body for ${id}`);
  const content = `# ${id} — ${row.title}\n\n` +
    `| 항목 | 값 |\n|---|---|\n| 대상 | Nova 0.1 |\n| 작성일 | 2026-10-03 |\n` +
    `| 문서 상태 | Draft — 기존 결정은 유지, 추가 상세는 승인 대기 |\n| 적용 Stage | ${stage(row.number)} |\n` +
    `| 근거 | [원본 ${id}](../../${row.original}) |\n\n` +
    `이 문서는 원본을 대체하는 확정 사양이 아니다. 기존 확정 기준은 [CANONICAL](../CANONICAL.md)을 따르며, ` +
    `새 의미·문법·API·정책은 [DECISIONS](../DECISIONS.md)의 승인이 필요하다. ` +
    `D01~D05 Lexer 상세는 [승인 기준](../ACCEPTED_LEXER.md)을 따른다. [전체 색인](../INDEX.md).\n\n` +
    ([14, 15, 16, 35, 43, 44, 72, 73, 136].includes(row.number)
      ? `Stage A Parser 구문/복구는 사용자 승인 [P01](../PARSER_STAGE_A_PROPOSAL.md)과 [전용 EBNF](../GRAMMAR_STAGE_A.ebnf)가 우선한다. 나머지 추가 상세는 Draft다.\n\n` : '') +
    ([19, 24, 25, 26, 35, 43, 44, 74, 75, 76, 77, 114, 116, 136].includes(row.number)
      ? `Stage A 단일 파일 의미 검사는 사용자 승인 [P02](../SEMANTICS_STAGE_A_PROPOSAL.md)가 우선한다. runtime/전체 타입/미래 Stage의 추가 상세는 Draft다.\n\n` : '') +
    ([81, 82, 83, 91, 92, 136].includes(row.number)
      ? `Stage A MIR은 원본 CFG/Place 기준과 P02의 평가 순서에 따라 구현했다. [MIR 구현 기록](../MIR_IMPLEMENTATION.md)은 현재 API/검증 경계이며 runtime/미래 Stage 정책의 승인이 아니다.\n\n` : '') +
    ([25, 26, 93, 94, 95, 96, 97, 98, 99, 100, 101, 114, 116, 125, 128, 136, 139, 140].includes(row.number)
      ? `Stage A Native 최소 arithmetic/print/entry/internal ABI/toolchain 계약은 사용자 승인 [P03](../NATIVE_STAGE_A_PROPOSAL.md)를 따른다. [구현·지원·검증 범위](../NATIVE_IMPLEMENTATION.md). 전체 D07~D28과 미래 Stage 정책은 Draft다.\n\n` : '') +
    ([14, 15, 16, 19, 24, 43, 44, 73, 74, 75, 76, 77, 81, 82, 83, 91, 136].includes(row.number)
      ? `Stage B 가변 지역 변수·반복문 최소 부분은 사용자 진행 요청으로 승인한 [P04](../CONTROL_STAGE_B_PROPOSAL.md)와 [전용 EBNF](../GRAMMAR_STAGE_B_CONTROL.ebnf)가 우선한다. [구현·검증 기록](../CONTROL_IMPLEMENTATION.md). 전체 Stage B와 ownership/Drop 정책은 Draft다.\n\n` : '') +
    ([14, 15, 16, 19, 24, 25, 26, 32, 73, 74, 75, 76, 77, 81, 87, 91, 136].includes(row.number)
      ? `함수 내부 const와 제한된 상수 평가는 사용자 승인 [P05](../CONST_STAGE_B_PROPOSAL.md)와 [전용 EBNF](../GRAMMAR_STAGE_B_CONST.ebnf)가 우선한다. [구현·검증 기록](../CONST_IMPLEMENTATION.md). 전역 상수는 P05 범위가 아니며 const function/전체 D09 상세는 Draft다.\n\n` : '') +
    ([14, 15, 16, 19, 24, 25, 26, 32, 73, 74, 75, 76, 77, 78, 81, 87, 91, 136].includes(row.number)
      ? `단일 파일 전역 const·forward dependency/cycle 최소 부분은 사용자 승인 [P06](../GLOBAL_CONST_STAGE_B_PROPOSAL.md)와 [전용 EBNF](../GRAMMAR_STAGE_B_GLOBAL_CONST.ebnf)를 따른다. [구현·검증 기록](../GLOBAL_CONST_IMPLEMENTATION.md). 함수 print shadow는 기존 P02대로 허용하고 전역 const print만 N2002다. module/const function/전체 D06·D09는 Draft다.\n\n` : '') +
    ([25, 26, 74, 75, 76, 77, 81, 87, 91, 93, 94, 95, 96, 97, 114, 116, 125, 136].includes(row.number)
      ? `8종 고정 폭 정수·기대/peer literal 문맥·lossless 승격·checked runtime/const·MIR 변환·보간은 사용자 승인 [P07](../INTEGER_STAGE_B_PROPOSAL.md)를 따른다. [구현·검증 기록](../INTEGER_IMPLEMENTATION.md). P06 grammar를 재사용한다. 숫자 cast는 P10, 전체 D07은 Draft다.\n\n` : '') +
    ([10, 11, 14, 15, 16, 25, 26, 73, 74, 75, 76, 77, 81, 87, 91, 93, 94, 95, 96, 97, 114, 116, 136].includes(row.number)
      ? `char의 Unicode scalar 값·동일 타입 비교·선언/대입/함수/const·UTF-8 보간·private scalar ABI는 사용자 승인 [P08](../CHAR_STAGE_B_PROPOSAL.md)과 [CHAR primary EBNF](../GRAMMAR_STAGE_B_CHAR.ebnf)를 따른다. [구현·검증 기록](../CHAR_IMPLEMENTATION.md). D04 Lexer/escape/END는 유지하며 cast/char 산술·전체 D07은 Draft다.\n\n` : '') +
    ([10, 14, 15, 16, 25, 26, 32, 73, 74, 75, 76, 77, 81, 87, 91, 93, 94, 95, 96, 97, 114, 116, 125, 136].includes(row.number)
      ? `binary32/64 literal·손실 없는 숫자 승격·IEEE 산술/비교·canonical NaN·const·최단 fixed decimal 보간·private ABI는 사용자 승인 [P09](../FLOAT_STAGE_B_PROPOSAL.md)와 [FLOAT primary EBNF](../GRAMMAR_STAGE_B_FLOAT.ebnf)를 따른다. [구현·검증 기록](../FLOAT_IMPLEMENTATION.md). float IEEE 결과는 const 실패가 아니며 INT checked 정책은 유지한다. 숫자 cast는 P10, float remainder/math API·전체 D07은 Draft다.\n\n` : '') +
    ([14, 15, 16, 25, 26, 73, 74, 75, 76, 77, 78, 81, 87, 91, 93, 94, 95, 96, 97, 114, 116, 136].includes(row.number)
      ? `숫자 10종의 postfix as·operand literal 문맥 격리·checked 범위/직접 RN 반올림·float truncation·const N3201/Runtime Abort는 사용자 승인 [P10](../CAST_STAGE_B_PROPOSAL.md)과 [전용 EBNF](../GRAMMAR_STAGE_B_CAST.ebnf)를 따른다. [구현·검증 기록](../CAST_IMPLEMENTATION.md). Bool/Char/unsafe cast와 전체 D07은 Draft다.\n\n` : '') +
    ([14, 16, 19, 20, 21, 22, 23, 24, 32, 70, 73, 74, 75, 76, 77, 78, 81, 87, 91, 93, 94, 95, 96, 97, 125, 136].includes(row.number)
      ? `root-relative 함수/전역 const item import·alias·internal/private/public·reachable graph·cross-file const·entry/source identity는 사용자 승인 [P11](../MODULE_STAGE_B_PROPOSAL.md)과 [전용 EBNF](../GRAMMAR_STAGE_B_MODULE.ebnf)를 따른다. [구현·검증 기록](../MODULE_IMPLEMENTATION.md). module alias/qualified value/reexport/Package와 전체 D06/D30은 후속이다.\n\n` : '') +
    ([14, 16, 19, 20, 23, 24, 25, 27, 31, 33, 51, 73, 74, 75, 76, 77, 78, 81, 83, 87, 91, 93, 94, 95, 96, 97, 136].includes(row.number)
      ? `nominal Copy struct·위치 생성·type import·가변 field 경로·const·private layout/ABI와 자원 제한은 사용자 승인 [P12](../STRUCT_STAGE_B_PROPOSAL.md)와 [37-production EBNF](../GRAMMAR_STAGE_B_STRUCT.ebnf)를 따른다. [구현·검증 기록](../STRUCT_IMPLEMENTATION.md). String field·init/Drop·일반 Move/borrow와 전체 D06/D10/D12/D16/D30은 후속이다.\n\n` : '') +
    ([14, 16, 25, 27, 29, 32, 33, 51, 73, 74, 75, 76, 77, 78, 81, 83, 87, 91, 93, 94, 95, 96, 97, 136].includes(row.number)
      ? `structural Copy Tuple·numeric selector subspan·혼합 가변 경로·const·private aggregate ABI와 자원 제한은 사용자 승인 [P13](../TUPLE_STAGE_B_PROPOSAL.md)와 [40-production EBNF](../GRAMMAR_STAGE_B_TUPLE.ebnf)를 따른다. [구현·검증 기록](../TUPLE_IMPLEMENTATION.md). Array/일반 Move element와 전체 D09/D10/D12/D16은 후속이다.\n\n` : '') +
    ([14, 16, 25, 27, 29, 32, 33, 47, 48, 51, 73, 74, 75, 76, 77, 78, 81, 83, 87, 91, 93, 94, 95, 96, 97, 136].includes(row.number)
      ? `사용자 승인한 Copy Enum·qualified variant·Enum/Bool statement match·coverage/binder·const·private tagged ABI는 [P14](../ENUM_STAGE_B_PROPOSAL.md), [48-production EBNF](../GRAMMAR_STAGE_B_ENUM.ebnf), [수용 fixture](../enum-proposal-fixtures/README.md), [구현 기록](../ENUM_IMPLEMENTATION.md)을 따른다. 전체 D06/D08/D09/D10/D12/D16/D25/D30은 계속 Draft다.\n\n` : '') +
    ([14, 16, 25, 27, 28, 29, 32, 33, 47, 48, 51, 73, 74, 75, 76, 77, 78, 81, 83, 87, 91, 93, 94, 95, 96, 97, 119, 120, 136].includes(row.number)
      ? `사용자 승인한 Copy Option<T>/Result<T,E>·T?·qualified 생성/none·문맥·match·const·private tagged ABI는 [P15 Accepted](../OPTION_RESULT_STAGE_B_PROPOSAL.md), [51-production EBNF](../GRAMMAR_STAGE_B_OPTION_RESULT.ebnf), [수용 fixture](../option-result-proposal-fixtures/README.md), [구현 기록](../OPTION_RESULT_IMPLEMENTATION.md)을 따른다. try·Move/Drop·사용자 Generic과 전체 D06/D08/D09/D10/D12/D15/D16/D23/D25/D30은 후속이다.\n\n` : '') +
    ([14, 16, 25, 28, 32, 40, 43, 44, 47, 48, 49, 51, 73, 74, 75, 76, 77, 78, 81, 83, 87, 91, 93, 94, 95, 96, 97, 120, 136].includes(row.number)
      ? `사용자 승인한 Copy prefix try·Result Error 조기 반환·operand 문맥 격리·정확한 E·const 금지·Source/CFG 검증은 [P16 Accepted](../TRY_STAGE_B_PROPOSAL.md), [51-production EBNF](../GRAMMAR_STAGE_B_TRY.ebnf), [수용 fixture](../try-proposal-fixtures/README.md), [구현 기록](../TRY_IMPLEMENTATION.md)을 따른다. Option try·error conversion·일반 Move/Drop와 전체 D08/D09/D10/D12/D16/D23/D25는 후속이다.\n\n` : '') +
    ([14, 16, 19, 24, 35, 36, 49, 73, 74, 75, 76, 77, 78, 81, 83, 91, 136].includes(row.number)
      ? `사용자 승인한 함수 이름 인수·parameter mapping·source-order snapshot/try·진단 계약은 [P17 Accepted](../NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md), [52-production EBNF](../GRAMMAR_STAGE_B_NAMED_ARGUMENTS.ebnf), [수용 fixture](../named-arguments-proposal-fixtures/README.md), [구현 기록](../NAMED_ARGUMENTS_IMPLEMENTATION.md)을 따른다. 구현·검증 완료이며 기본 인수·overload·named constructor와 전체 D11/D16/D25/D30 승인이 아니다.\n\n` : '') +
      ([14, 16, 19, 24, 32, 35, 36, 73, 74, 75, 76, 77, 78, 81, 83, 87, 91, 136].includes(row.number)
      ? `사용자 승인한 상수 표현식 함수 기본 인수·declaration scope·caller materialization·생략 인수 대응·상수 실패/예산 계약은 [P18 Accepted](../DEFAULT_ARGUMENTS_STAGE_B_PROPOSAL.md), [52-production EBNF](../GRAMMAR_STAGE_B_DEFAULT_ARGUMENTS.ebnf), [수용 fixture](../default-arguments-proposal-fixtures/README.md), [구현 기록](../DEFAULT_ARGUMENTS_IMPLEMENTATION.md)을 따른다. 구현·검증 완료이며 runtime/parameter 의존 default·overload·named constructor와 전체 D09/D11/D16/D25/D30 승인이 아니다.\n\n` : '') +       ([14, 26, 43, 44, 73, 74, 75, 76, 77, 78, 81, 83, 91, 136].includes(row.number)
      ? `사용자 승인한 loop·정수 범위 for는 [P19 Accepted](../RANGE_LOOP_STAGE_B_PROPOSAL.md), [54-production EBNF](../GRAMMAR_STAGE_B_RANGE_LOOP.ebnf), [수용 fixture](../range-loop-proposal-fixtures/README.md)를 따른다. 구현·검증 완료이며 [구현 기록](../RANGE_LOOP_IMPLEMENTATION.md)을 제공한다. 기존 P01~P18과 일반 iterable/Array/Move/Drop 경계는 보존한다.\n\n` : '') +
    ([14, 16, 24, 28, 73, 74, 76, 77, 78, 81, 83, 87, 91, 136].includes(row.number)
      ? `Copy intrinsic Option postfix exists·Bool·const/default·단일 평가·Source/MIR 검증은 [P20 Accepted](../EXISTS_STAGE_B_PROPOSAL.md), [54-production EBNF](../GRAMMAR_STAGE_B_EXISTS.ebnf), [수용 fixture](../exists-proposal-fixtures/README.md)를 따른다. [구현 기록](../EXISTS_IMPLEMENTATION.md)에 검증을 기록했다. Result exists·flow narrowing·Move/Drop·Array와 전체 D08/D09/D10/D16/D23/D25/D30 승인이 아니다.\n\n` : '') +
    ([14, 20, 23, 24, 25, 28, 29, 30, 33, 73, 74, 76, 77, 78, 81, 83, 136].includes(row.number)
      ? `비제네릭 transparent type alias·type 위치·forward/import·cycle/자원·Source/MIR 검증은 [P21 Accepted](../ALIAS_STAGE_B_PROPOSAL.md), [55-production EBNF](../GRAMMAR_STAGE_B_ALIAS.ebnf), [수용 fixture](../alias-proposal-fixtures/README.md)를 따른다. [구현 기록](../ALIAS_IMPLEMENTATION.md)에 검증을 기록했다. type은 D01에서 이미 keyword이며 전체 D06/D10/D11/D12/D16/D30·generic alias/newtype·alias constructor/variant·API leak/export 정책은 승인하지 않았다.\n\n` : '') +
    ([14,16,20,23,24,25,27,29,30,31,33,35,36,37,40,51,73,74,75,76,77,78,81,83,87,91,93,94,95,96,97,136].includes(row.number)
      ? `Copy struct Read instance method·contextual self·member scope/visibility·receiver-first snapshot·named/default·Source/MIR 검증은 [P22 Accepted](../METHOD_STAGE_B_PROPOSAL.md), [58-production EBNF](../GRAMMAR_STAGE_B_METHOD.ebnf), [수용 fixture](../method-proposal-fixtures/README.md)와 [구현 기록](../METHOD_IMPLEMENTATION.md)을 따른다. 구현·검증 완료다. change/take·Move/borrow/Drop·init·overload·bound method·Enum method·Array와 전체 D06/D09/D10/D11/D12/D16/D25/D30은 승인하지 않았다.\n\n` : '') +
    ([14,20,23,24,27,29,30,31,32,33,35,36,37,40,73,74,75,76,77,78,81,83,87,91,93,94,95,96,97,136].includes(row.number)
      ? `Copy struct generated constructor 이름 인수·field mapping·source-order snapshot·const/default·Source/MIR 계약은 [P23 Accepted](../STRUCT_NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md)·[수용 fixture](../struct-named-arguments-proposal-fixtures/README.md)·[구현 기록](../STRUCT_NAMED_ARGUMENTS_IMPLEMENTATION.md)을 따른다. 구현·검증 완료이며 승인 P22 58-production EBNF를 변경 없이 재사용한다. explicit init·field default·Enum/sum named constructor·Array·일반 Move/Drop은 범위 밖이다.\n\n` : '') +
    ([14, 29, 43, 46, 47, 48, 73, 74, 75, 76, 77, 78, 81, 83, 94, 95, 136].includes(row.number)
      ? `중첩 Copy sum/tuple pattern·Unit/Copy Tuple statement match·recursive binder·matrix coverage·Source/MIR 검증은 [P24 Accepted](../NESTED_PATTERN_STAGE_B_PROPOSAL.md)·[60-production EBNF](../GRAMMAR_STAGE_B_NESTED_PATTERN.ebnf)·[수용 fixture](../nested-pattern-proposal-fixtures/README.md)와 [구현 기록](../NESTED_PATTERN_IMPLEMENTATION.md)을 따른다. 구현·검증 완료이며 P14/P15의 flat match와 P01~P23 승인 범위를 보존한다. guard/일반 literal/struct destructuring·Array·Move/loan/Drop·전체 D08/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([14,43,46,47,48,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy match Bool guard·pattern-success 단일 평가·false continuation·unguarded 합집합 coverage·try/Source/MIR 계약은 [P25 Accepted](../GUARD_STAGE_B_PROPOSAL.md)·[61-production EBNF](../GRAMMAR_STAGE_B_GUARD.ebnf)·[수용 fixture](../guard-proposal-fixtures/README.md)와 [구현 기록](../GUARD_IMPLEMENTATION.md)을 따른다. 구현·검증 완료이며 P01~P24와 guard 없는 경로를 보존한다. guard truth/refinement 증명·Array·Move/loan/Drop·전체 D08/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([14,29,35,37,38,44,46,47,48,73,74,75,76,77,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Irrefutable Copy local let 구조 분해·Tuple/Unit/single-variant Enum·initializer 단일 평가/snapshot·선언 시점·Source/MIR 계약은 [P26 Accepted](../DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](../GRAMMAR_STAGE_B_DESTRUCTURING.ebnf)·[수용 fixture](../destructuring-proposal-fixtures/README.md)와 [구현 기록](../DESTRUCTURING_IMPLEMENTATION.md)을 따른다. 구현·검증 완료이며 N3103을 등록했다. P01~P25·일반 IDENT binding을 보존하고 var/const/global/parameter/for/assignment destructuring·Array·Move/loan/Drop·전체 D08/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([14,29,35,37,38,44,46,47,48,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `가변 Copy local var 구조 분해·mutable binder·원 let/var Source identity·기존 경로 대입과 snapshot 계약은 [P27 Accepted](../VAR_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](../GRAMMAR_STAGE_B_VAR_DESTRUCTURING.ebnf)·[수용 fixture](../var-destructuring-proposal-fixtures/README.md)·[구현 기록](../VAR_DESTRUCTURING_IMPLEMENTATION.md)을 따른다. 구현·검증 완료이며 P26 let/match immutable binder와 N3103/자원 한도를 보존한다. const/global/parameter/for/assignment destructuring·Array·일반 Move/borrow/Drop·전체 D08/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([14,29,32,35,37,38,44,46,47,48,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `함수 내부 Copy const 구조 분해·initializer 한 번 평가·whole/component cached 값·독립 const/pattern 예산·Source/Checked/MIR 계약은 [P28 Accepted](../CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](../GRAMMAR_STAGE_B_CONST_DESTRUCTURING.ebnf)·[수용 fixture](../const-destructuring-proposal-fixtures/README.md)·[구현 기록](../CONST_DESTRUCTURING_IMPLEMENTATION.md)을 따른다. 구현·검증 완료이며 기존 let/var·단일 const·전역 const·N3103/N3201/N3202를 보존한다. 전역/parameter/for/assignment destructuring·const function·String/Move element·Array·일반 Move/borrow/Drop·전체 D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([14,29,32,35,37,38,44,46,47,48,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `전역 Copy const 구조 분해·공유 declaration owner·component import/visibility·정적 group SCC·단일 initializer cached 값·Source/Resolved/Checked/MIR 계약은 [P29 Accepted](../GLOBAL_CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](../GRAMMAR_STAGE_B_GLOBAL_CONST_DESTRUCTURING.ebnf)·[수용 fixture](../global-const-destructuring-proposal-fixtures/README.md)·[구현 기록](../GLOBAL_CONST_DESTRUCTURING_IMPLEMENTATION.md)을 따른다. 기존 local 의미·61개 production·P01~P28 ledger·const node 예산을 보존한다. const function·String/Move element·Array·일반 Move/borrow/Drop·전체 D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,27,29,35,38,44,46,47,48,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `숫자·char·Copy struct statement match의 whole binder/wildcard·Bool guard·snapshot·opaque domain coverage·Source/Checked/MIR 계약은 [P30 Accepted](../COPY_VALUE_MATCH_STAGE_B_PROPOSAL.md)·[수용 fixture](../copy-value-match-proposal-fixtures/README.md)·[구현 기록](../COPY_VALUE_MATCH_IMPLEMENTATION.md)을 따른다. P29 62-production EBNF와 기존 P01~P29 의미·평가 순서·예산을 보존한다. literal/field/or/range pattern·Array·String/Move·match expression·일반 Move/borrow/Drop·전체 D08/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([14,27,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Unicode char literal 패턴·decoded scalar alias·observed/complement matrix coverage·guard·refutable binding·Source/Checked/MIR 계약은 [P31 Accepted](../CHAR_PATTERN_STAGE_B_PROPOSAL.md)·[62-production EBNF](../GRAMMAR_STAGE_B_CHAR_PATTERN.ebnf)·[수용 fixture](../char-pattern-proposal-fixtures/README.md)·[구현 기록](../CHAR_PATTERN_IMPLEMENTATION.md)을 따른다. 기존 61개 production·P01~P30 ledger·opaque-only char witness·Copy snapshot/guard 순서/예산을 보존한다. integer/float/string literal·field/or/range pattern·Array·String/Move·일반 Move/borrow/Drop·전체 D08/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([14,26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `고정 폭 정수 literal 패턴·component 기대 타입/checked range·radix/zero alias·finite/observed-complement matrix·guard·refutable binding·Source/Checked/MIR 계약은 [P32 Accepted](../INTEGER_PATTERN_STAGE_B_PROPOSAL.md)·[63-production EBNF](../GRAMMAR_STAGE_B_INTEGER_PATTERN.ebnf)·[수용 fixture](../integer-pattern-proposal-fixtures/README.md)·[구현 기록](../INTEGER_PATTERN_IMPLEMENTATION.md)을 따른다. 기존 61개 production·P01~P31 ledger·opaque-only witness·snapshot/guard 순서/예산을 보존한다. float/string literal·field/or/range pattern·Array·String/Move·일반 Move/borrow/Drop·전체 D07/D08/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy struct 위치 패턴·nominal/import head·전체 필드 순서/가시성·let/var/const 분해·bounded coverage·snapshot/guard·Source/Checked/MIR 계약은 [P33 Accepted](../STRUCT_PATTERN_STAGE_B_PROPOSAL.md)·[64-production EBNF](../GRAMMAR_STAGE_B_STRUCT_PATTERN.ebnf)·[수용 fixture](../struct-pattern-proposal-fixtures/README.md)·[구현 기록](../STRUCT_PATTERN_IMPLEMENTATION.md)을 따른다. 기존 61개 production·P01~P32 ledger·opaque-only witness·평가 순서/예산을 보존한다. 이름 field/rest/or/range 패턴·Array·String/Move field·일반 Move/borrow/Drop·전체 D06/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy struct 이름 필드 패턴·역순/위치 prefix label 대응·Source 순서/선언 field 순서 plan·전체 필드 가시성·transparent wrapper·const/coverage·Source/Checked/MIR 계약은 [P34 Accepted](../STRUCT_NAMED_PATTERN_STAGE_B_PROPOSAL.md)·[66-production EBNF](../GRAMMAR_STAGE_B_STRUCT_NAMED_PATTERN.ebnf)·[수용 fixture](../struct-named-pattern-proposal-fixtures/README.md)·[구현 기록](../STRUCT_NAMED_PATTERN_IMPLEMENTATION.md)을 따른다. 기존 63개 production·P01~P33 ledger·평가 순서/예산을 보존한다. rest/shorthand/부분 필드·Enum/sum/Tuple 이름 payload·Array·String/Move field·일반 Move/borrow/Drop·전체 D06/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy struct trailing rest 패턴·부분 field/명시 field_indices·전체 initializer 평가·기존 private 가시성·implicit wildcard coverage·sparse const/MIR·Source 검증은 [P35 Accepted](../STRUCT_REST_PATTERN_STAGE_B_PROPOSAL.md)·[67-production EBNF](../GRAMMAR_STAGE_B_STRUCT_REST_PATTERN.ebnf)·[수용 fixture](../struct-rest-pattern-proposal-fixtures/README.md)·[구현 기록](../STRUCT_REST_PATTERN_IMPLEMENTATION.md)을 따른다. 기존 65개 production·P01~P34 ledger·평가 순서/예산을 보존한다. shorthand·Tuple/Enum payload rest·private 접근 완화·Array·일반 Move/borrow/Drop·전체 D06/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy Tuple trailing rest 패턴·명시 prefix/field_indices·Unit 구분·전체 initializer 평가·implicit wildcard coverage·prefix const/MIR·Source 검증은 [P36 Accepted](../TUPLE_REST_PATTERN_STAGE_B_PROPOSAL.md)·[68-production EBNF](../GRAMMAR_STAGE_B_TUPLE_REST_PATTERN.ebnf)·[수용 fixture](../tuple-rest-pattern-proposal-fixtures/README.md)·[구현 기록](../TUPLE_REST_PATTERN_IMPLEMENTATION.md)을 따른다. 기존 66개 production·P01~P35 ledger·평가 순서/예산을 보존한다. middle rest·Enum payload rest·Array·일반 Move/borrow/Drop·전체 D06/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy Enum·sum payload trailing rest 패턴·explicit prefix ordinal·nullary 괄호 금지·tag 보존·전체 initializer 평가·implicit wildcard coverage·const/MIR·Source 검증은 [P37 Accepted](../PAYLOAD_REST_PATTERN_STAGE_B_PROPOSAL.md)·[69-production EBNF](../GRAMMAR_STAGE_B_PAYLOAD_REST_PATTERN.ebnf)·[수용 fixture](../payload-rest-pattern-proposal-fixtures/README.md)·[구현 기록](../PAYLOAD_REST_PATTERN_IMPLEMENTATION.md)을 따른다. 기존 67개 production·P01~P36 ledger·평가 순서/예산을 보존한다. middle rest·named payload·Array·일반 Move/borrow/Drop·전체 D06/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy Tuple 중간 rest 패턴·prefix/suffix 실제 field_indices·빈 생략·실제 annotation·전체 initializer 평가·const/MIR·Source 검증은 [P38 Accepted](../TUPLE_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](../GRAMMAR_STAGE_B_TUPLE_MIDDLE_REST.ebnf)·[수용 fixture](../tuple-middle-rest-proposal-fixtures/README.md)·[구현 기록](../TUPLE_MIDDLE_REST_IMPLEMENTATION.md)을 따른다. 기존 68개 production·P01~P37 ledger·평가 순서/예산을 보존한다. struct/Enum payload middle rest·rest binder·Array·일반 Move/borrow/Drop·전체 D06/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy Enum·sum payload 중간 rest 패턴·prefix/suffix 실제 field_indices·빈 생략·실제 annotation·전체 initializer 평가·const/MIR·Source 검증은 [P39 Accepted](../PAYLOAD_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](../GRAMMAR_STAGE_B_PAYLOAD_MIDDLE_REST.ebnf)·[수용 fixture](../payload-middle-rest-proposal-fixtures/README.md)·[구현 기록](../PAYLOAD_MIDDLE_REST_IMPLEMENTATION.md)을 따른다. 기존 69개 production·P01~P38 ledger·평가 순서/예산을 보존한다. struct middle rest·rest binder·Array·일반 Move/borrow/Drop·전체 D06/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `Copy struct 중간 rest 패턴·prefix/suffix 실제 field_indices·빈 생략·실제 annotation·전체 initializer 평가·const/MIR·Source 검증은 [P40 Accepted](../STRUCT_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](../GRAMMAR_STAGE_B_STRUCT_MIDDLE_REST.ebnf)·[수용 fixture](../struct-middle-rest-proposal-fixtures/README.md)·[구현 기록](../STRUCT_MIDDLE_REST_IMPLEMENTATION.md)을 따른다. 기존 69개 production·P01~P39 ledger·평가 순서/예산을 보존한다. shorthand·rest binder·Array·일반 Move/borrow/Drop·전체 D06/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') +
    ([10,25,26,29,35,38,44,46,47,48,73,74,76,78,81,83,87,91,94,95,136].includes(row.number)
      ? `float literal 패턴·Float32/64 직접 반올림·signed-zero equality·관측 finite/complement coverage·N3101/N3102/N3103·ordered MIR equality·Source 검증은 [P41 Accepted](../FLOAT_PATTERN_STAGE_B_PROPOSAL.md)·[71-production EBNF](../GRAMMAR_STAGE_B_FLOAT_PATTERN.ebnf)·[수용 fixture](../float-pattern-proposal-fixtures/README.md)·[구현 기록](../FLOAT_PATTERN_IMPLEMENTATION.md)을 따른다. 기존 69개 production·P01~P40 ledger·IEEE/평가 순서/예산을 보존한다. range/or·string literal·NaN/Infinity literal·Array·일반 Move/borrow/Drop·전체 D07/D08/D09/D10/D12/D16/D25/D30은 제외한다.\n\n` : '') + body.trim() + '\n';
  fs.writeFileSync(path.join(out, 'specs', `${id}.md`), content, 'utf8');
  const original = fs.readFileSync(path.join(root, 'docs', row.original));
  const originalText = original.toString('utf8');
  const usesGenericTemplate = originalText.includes('입력·출력·불변 조건을 명시한다');
  index.push(`| ${id} | ${row.category} | [${row.title}](specs/${id}.md) | ${stage(row.number)} | Draft |`);
  audit.push(`| [${id}](../${row.original}) | ${usesGenericTemplate ? '공통 양식 포함; 주제별 정의 보완' : '전용 요약; 상세 계약/검증 보완'} | [작성 문서](specs/${id}.md) |`);
  manifest.push({ id, title: row.title, category: row.category, stage: stage(row.number),
    status: 'Draft', original: `../${row.original}`, draft: `specs/${id}.md`,
    original_sha256: hash(original), draft_sha256: hash(content) });
}
fs.writeFileSync(path.join(out, 'INDEX.md'), `# Nova 0.1 개발 문서 전체 색인\n\n` +
  `148개 원본 주제를 빠짐없이 보완했다. 전체 상세는 Draft이며 D01~D05 Lexer, [P01 Parser](PARSER_STAGE_A_PROPOSAL.md), [P02 의미 검사](SEMANTICS_STAGE_A_PROPOSAL.md), [P03 Native](NATIVE_STAGE_A_PROPOSAL.md), [P04 가변 변수·반복문](CONTROL_STAGE_B_PROPOSAL.md), [P05 const](CONST_STAGE_B_PROPOSAL.md) subset은 Accepted다. 승인/구현/테스트 통과 상태를 구분한다.\n\n` +
  `[P06 단일 파일 전역 const](GLOBAL_CONST_STAGE_B_PROPOSAL.md)와 [전용 EBNF](GRAMMAR_STAGE_B_GLOBAL_CONST.ebnf) subset도 Accepted이며 [구현·검증 기록](GLOBAL_CONST_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P07 고정 폭 정수·승격](INTEGER_STAGE_B_PROPOSAL.md) subset도 Accepted이며 [구현·검증 기록](INTEGER_IMPLEMENTATION.md)을 따른다. 기존 P06 source grammar를 재사용한다.\n\n` +
  `[P08 char·scalar 비교·UTF-8 보간](CHAR_STAGE_B_PROPOSAL.md)과 [CHAR primary 전용 EBNF](GRAMMAR_STAGE_B_CHAR.ebnf)는 Accepted이며 [구현·검증 기록](CHAR_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P09 float·IEEE 결과·숫자 승격·보간](FLOAT_STAGE_B_PROPOSAL.md)과 [전용 EBNF](GRAMMAR_STAGE_B_FLOAT.ebnf)는 Accepted이며 [구현·검증 기록](FLOAT_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P10 명시적 숫자 cast](CAST_STAGE_B_PROPOSAL.md)와 [전용 EBNF](GRAMMAR_STAGE_B_CAST.ebnf)는 Accepted이며 [구현·검증 기록](CAST_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P11 Module·다중 파일 최소 계약](MODULE_STAGE_B_PROPOSAL.md)과 [전용 EBNF](GRAMMAR_STAGE_B_MODULE.ebnf)는 Accepted이며 [구현·검증 기록](MODULE_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P12 Copy struct 최소 계약](STRUCT_STAGE_B_PROPOSAL.md)과 [37-production EBNF](GRAMMAR_STAGE_B_STRUCT.ebnf), [수용 fixture](struct-proposal-fixtures/README.md)는 Accepted이며 [구현·검증 기록](STRUCT_IMPLEMENTATION.md)을 따른다. 전체 D06/D10/D12/D16/D30 승인이 아니다.\n\n` +
  `[P13 Copy Tuple 최소 계약](TUPLE_STAGE_B_PROPOSAL.md), [40-production EBNF](GRAMMAR_STAGE_B_TUPLE.ebnf), [수용 fixture](tuple-proposal-fixtures/README.md)는 Accepted이며 [구현 기록](TUPLE_IMPLEMENTATION.md)을 따른다. 전체 D09/D10/D12/D16 승인이 아니다.\n\n` +
  `[P14 Copy Enum·statement match 최소 계약](ENUM_STAGE_B_PROPOSAL.md), [48-production EBNF](GRAMMAR_STAGE_B_ENUM.ebnf), [수용 fixture](enum-proposal-fixtures/README.md)는 Accepted / 구현 완료이며 [구현 기록](ENUM_IMPLEMENTATION.md)을 따른다. 전체 D06/D08/D09/D10/D12/D16/D25/D30 승인이 아니다.\n\n` +
  `[P15 Copy Option·Result·nullable 최소 계약](OPTION_RESULT_STAGE_B_PROPOSAL.md), [51-production EBNF](GRAMMAR_STAGE_B_OPTION_RESULT.ebnf), [수용 fixture](option-result-proposal-fixtures/README.md)는 Accepted / 구현 완료다. [구현·검증 기록](OPTION_RESULT_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P16 Copy try·Result 오류 전파 최소 계약](TRY_STAGE_B_PROPOSAL.md), [51-production EBNF](GRAMMAR_STAGE_B_TRY.ebnf), [두 파일·부정 18사례 수용 fixture](try-proposal-fixtures/README.md)는 Accepted / 구현 완료다. [구현 기록](TRY_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P17 함수 이름 인수 최소 계약](NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md), [52-production EBNF](GRAMMAR_STAGE_B_NAMED_ARGUMENTS.ebnf), [두 파일·부정 16사례 수용 fixture](named-arguments-proposal-fixtures/README.md)는 Accepted / 구현 완료다. [구현 기록](NAMED_ARGUMENTS_IMPLEMENTATION.md)을 따른다. 기본 인수·overload·named constructor는 포함하지 않는다.\n\n` +
  `[P18 상수 표현식 함수 기본 인수 최소 계약](DEFAULT_ARGUMENTS_STAGE_B_PROPOSAL.md), [52-production EBNF](GRAMMAR_STAGE_B_DEFAULT_ARGUMENTS.ebnf), [두 파일·부정 20사례 수용 fixture](default-arguments-proposal-fixtures/README.md)는 Accepted / 구현 완료다. [구현 기록](DEFAULT_ARGUMENTS_IMPLEMENTATION.md)을 따른다. runtime default·parameter 참조·overload·named constructor는 포함하지 않는다.\n\n` +
  `[P19 loop·정수 범위 for](RANGE_LOOP_STAGE_B_PROPOSAL.md), [54-production EBNF](GRAMMAR_STAGE_B_RANGE_LOOP.ebnf), [두 파일·부정 18/Runtime 2사례 fixture](range-loop-proposal-fixtures/README.md)는 Accepted / 구현 완료다. [구현 기록](RANGE_LOOP_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P20 Copy Option postfix exists](EXISTS_STAGE_B_PROPOSAL.md), [54-production EBNF](GRAMMAR_STAGE_B_EXISTS.ebnf), [두 파일·정상 2/부정 20/Runtime 1사례](exists-proposal-fixtures/README.md)는 Accepted / 구현 완료다. [구현 기록](EXISTS_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P21 비제네릭 Type Alias](ALIAS_STAGE_B_PROPOSAL.md), [55-production EBNF](GRAMMAR_STAGE_B_ALIAS.ebnf), [두 파일·부정 16사례](alias-proposal-fixtures/README.md)는 Accepted / 구현 완료다. [구현·검증 기록](ALIAS_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P22 Copy struct Read 메서드](METHOD_STAGE_B_PROPOSAL.md), [58-production EBNF](GRAMMAR_STAGE_B_METHOD.ebnf), [두 파일·정상 1/부정 20/Runtime 1사례](method-proposal-fixtures/README.md)는 Accepted / 구현 완료다. [구현·검증 기록](METHOD_IMPLEMENTATION.md)을 따른다.\n\n` +
  `[P23 Copy struct 생성자 이름 인수](STRUCT_NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md)·[수용 fixture: 두 파일/정상 2/부정 24/Runtime 1](struct-named-arguments-proposal-fixtures/README.md)은 Accepted / 구현 완료다. [구현 기록](STRUCT_NAMED_ARGUMENTS_IMPLEMENTATION.md)을 제공하며 승인 P22 58-production EBNF를 그대로 재사용한다.\n\n` +
  `[P24 중첩 Copy 패턴·Tuple match](NESTED_PATTERN_STAGE_B_PROPOSAL.md)·[60-production EBNF](GRAMMAR_STAGE_B_NESTED_PATTERN.ebnf)·[수용 fixture](nested-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](NESTED_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 56개 production과 P01~P23 승인 범위를 보존한다.\n\n` +
  `[P25 Copy match guard](GUARD_STAGE_B_PROPOSAL.md)·[61-production EBNF](GRAMMAR_STAGE_B_GUARD.ebnf)·[수용 fixture](guard-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](GUARD_IMPLEMENTATION.md)을 제공한다. 기존 59개 production과 P01~P24 승인 범위를 보존한다.\n\n` +
  `[P26 Copy let 구조 분해](DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](GRAMMAR_STAGE_B_DESTRUCTURING.ebnf)·[수용 fixture](destructuring-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](DESTRUCTURING_IMPLEMENTATION.md)을 제공한다. 기존 60개 production·P01~P25·일반 IDENT binding을 보존한다.\n\n` +
  `[P27 가변 Copy var 구조 분해](VAR_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](GRAMMAR_STAGE_B_VAR_DESTRUCTURING.ebnf)·[수용 fixture](var-destructuring-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](VAR_DESTRUCTURING_IMPLEMENTATION.md)을 제공한다. 기존 61개 production·P01~P26 ledger·let/match immutable binder를 보존한다.\n\n` +
  `[P28 함수 내부 Copy const 구조 분해](CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](GRAMMAR_STAGE_B_CONST_DESTRUCTURING.ebnf)·[수용 fixture](const-destructuring-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](CONST_DESTRUCTURING_IMPLEMENTATION.md)을 제공한다. 기존 61개 production·P01~P27 ledger·let/var/전역 const를 보존한다.\n\n` +
  `[P29 전역 Copy const 구조 분해](GLOBAL_CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md)·[62-production EBNF](GRAMMAR_STAGE_B_GLOBAL_CONST_DESTRUCTURING.ebnf)·[수용 fixture](global-const-destructuring-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](GLOBAL_CONST_DESTRUCTURING_IMPLEMENTATION.md)을 제공한다. 기존 61개 production·P01~P28 ledger를 보존한다.\n\n` +
  `[P30 숫자·char·Copy struct statement match](COPY_VALUE_MATCH_STAGE_B_PROPOSAL.md)·[수용 fixture](copy-value-match-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](COPY_VALUE_MATCH_IMPLEMENTATION.md)을 제공한다. P29 62-production EBNF를 원 bytes 그대로 재사용하고 P01~P29 ledger를 보존한다.\n\n` +
  `[P31 Unicode char literal 패턴](CHAR_PATTERN_STAGE_B_PROPOSAL.md)·[62-production EBNF](GRAMMAR_STAGE_B_CHAR_PATTERN.ebnf)·[수용 fixture](char-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](CHAR_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 61개 production·P01~P30 ledger를 보존한다.\n\n` +
  `[P32 고정 폭 정수 literal 패턴](INTEGER_PATTERN_STAGE_B_PROPOSAL.md)·[63-production EBNF](GRAMMAR_STAGE_B_INTEGER_PATTERN.ebnf)·[수용 fixture](integer-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](INTEGER_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 61개 production·P01~P31 ledger를 보존한다.\n\n` +
  `[P33 Copy struct 위치 패턴](STRUCT_PATTERN_STAGE_B_PROPOSAL.md)·[64-production EBNF](GRAMMAR_STAGE_B_STRUCT_PATTERN.ebnf)·[수용 fixture](struct-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](STRUCT_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 61개 production·P01~P32 ledger를 보존한다.\n\n` +
  `[P34 Copy struct 이름 필드 패턴](STRUCT_NAMED_PATTERN_STAGE_B_PROPOSAL.md)·[66-production EBNF](GRAMMAR_STAGE_B_STRUCT_NAMED_PATTERN.ebnf)·[수용 fixture](struct-named-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](STRUCT_NAMED_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 63개 production·P01~P33 ledger를 보존한다.\n\n` +
  `[P35 Copy struct trailing rest 패턴](STRUCT_REST_PATTERN_STAGE_B_PROPOSAL.md)·[67-production EBNF](GRAMMAR_STAGE_B_STRUCT_REST_PATTERN.ebnf)·[수용 fixture](struct-rest-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](STRUCT_REST_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 65개 production·P01~P34 ledger를 보존한다.\n\n` +
  `[P36 Copy Tuple trailing rest 패턴](TUPLE_REST_PATTERN_STAGE_B_PROPOSAL.md)·[68-production EBNF](GRAMMAR_STAGE_B_TUPLE_REST_PATTERN.ebnf)·[수용 fixture](tuple-rest-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](TUPLE_REST_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 66개 production·P01~P35 ledger를 보존한다.\n\n` +
  `[P37 Copy Enum·sum payload trailing rest 패턴](PAYLOAD_REST_PATTERN_STAGE_B_PROPOSAL.md)·[69-production EBNF](GRAMMAR_STAGE_B_PAYLOAD_REST_PATTERN.ebnf)·[수용 fixture](payload-rest-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](PAYLOAD_REST_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 67개 production·P01~P36 ledger를 보존한다.\n\n` +
  `[P38 Copy Tuple 중간 rest 패턴](TUPLE_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](GRAMMAR_STAGE_B_TUPLE_MIDDLE_REST.ebnf)·[수용 fixture](tuple-middle-rest-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](TUPLE_MIDDLE_REST_IMPLEMENTATION.md)을 제공한다. 기존 68개 production·P01~P37 ledger를 보존한다.\n\n` +
  `[P39 Copy Enum·sum payload 중간 rest 패턴](PAYLOAD_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](GRAMMAR_STAGE_B_PAYLOAD_MIDDLE_REST.ebnf)·[수용 fixture](payload-middle-rest-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](PAYLOAD_MIDDLE_REST_IMPLEMENTATION.md)을 제공한다. 기존 69개 production·P01~P38 ledger를 보존한다.\n\n` +
  `[P40 Copy struct 중간 rest 패턴](STRUCT_MIDDLE_REST_STAGE_B_PROPOSAL.md)·[70-production EBNF](GRAMMAR_STAGE_B_STRUCT_MIDDLE_REST.ebnf)·[수용 fixture](struct-middle-rest-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](STRUCT_MIDDLE_REST_IMPLEMENTATION.md)을 제공한다. 기존 69개 production·P01~P39 ledger를 보존한다.\n\n` +
  `[P41 float literal 패턴](FLOAT_PATTERN_STAGE_B_PROPOSAL.md)·[71-production EBNF](GRAMMAR_STAGE_B_FLOAT_PATTERN.ebnf)·[수용 fixture](float-pattern-proposal-fixtures/README.md)은 Accepted / 구현·검증 완료다. [구현 기록](FLOAT_PATTERN_IMPLEMENTATION.md)을 제공한다. 기존 69개 production·P01~P40 ledger를 보존한다.\n\n` +
  `[시작 문서](README.md) · [결정](DECISIONS.md) · [문법](GRAMMAR.ebnf) · [검증 사례](CONFORMANCE.md)\n\n` +
  `| ID | 분야 | 작성 문서 | Stage | 상태 |\n|---|---|---|---|---|\n${index.join('\n')}\n`, 'utf8');
fs.writeFileSync(path.join(out, 'SPEC_AUDIT.md'), `# 원본 사양 감사와 보완 경계\n\n` +
  `원본 148개 NOVA 문서를 기준으로 새 계약을 작성했다. '공통 양식 포함'은 자동 탐지한 구조 분류이며 ` +
  `그 문서 전체가 무효라는 판정은 아니다. 원본 파일은 수정하지 않았다.\n\n` +
  `## 구현 전 핵심 문제\n\n` +
  `- NOVA-014: 실제 EBNF Production 부재 → 전체 GRAMMAR는 Draft. D01~D05와 Stage A Parser P01/GRAMMAR_STAGE_A.ebnf는 승인 완료. 나머지 의미/미래 구문 결정은 승인 필요.\n` +
  `- NOVA-004 vs 072: use keyword 누락 → D01; alias/lambda/noPanic contextual 표기도 검토.\n` +
  `- NOVA-070: compiler source Span과 runtime Span<T> 항목 혼재 → 담당 문서 070/118 구분(D10).\n` +
  `- NOVA-026/037: numeric widening/default/overload 비용 불완전 → D07/D11.\n` +
  `- Stage A HIR/name/type 최소 부분은 P02 승인 완료. 전체 widening/overload/ABI/runtime 정책은 Draft.\n` +
  `- NOVA-029/117/121: growable Array와 List 역할 중복 → D23.\n` +
  `- NOVA-059/066/067/135/148: 비지원 기능의 문서 존재는 구현 허가가 아님.\n` +
  `- NOVA-111~113: hosted adapters는 C FFI 동결표에 없음 → D27 후속 제안.\n` +
  `- 사양 날짜는 원본 값 그대로; 새 작성일은 2026-10-03.\n\n` +
  `| 원본 | 조사 분류 | 보완 문서 |\n|---|---|---|\n${audit.join('\n')}\n`, 'utf8');
fs.writeFileSync(path.join(out, 'MANIFEST.json'), JSON.stringify({
  schema_version: 1, language: 'Nova', language_version: '0.1', document_status: 'PartiallyAccepted',
  accepted_decisions: Array.from({length: 30}, (_, i) => 'D' + String(i + 1).padStart(2, '0')),
  release_scope: { document: 'RELEASE_REVIEW.md', approval_date: '2026-12-18', first: 'D06', last: 'D30' },
  accepted_proposals: [
    { id: 'P01', scope: 'Stage A Parser syntax and recovery', approval_date: '2026-10-04', document: 'PARSER_STAGE_A_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_A.ebnf' },
    { id: 'P02', scope: 'Stage A single-file HIR name and type checking', approval_date: '2026-10-04', document: 'SEMANTICS_STAGE_A_PROPOSAL.md' },
    { id: 'P03', scope: 'Stage A Native checked arithmetic print entry internal ABI and LLVM host subset', approval_date: '2026-10-04', document: 'NATIVE_STAGE_A_PROPOSAL.md' },
    { id: 'P04', scope: 'Stage B initialized mutable locals direct assignment while break continue and N3004', approval_date: '2026-10-04', document: 'CONTROL_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_CONTROL.ebnf' },
    { id: 'P05', scope: 'Stage B local const restricted expressions checked evaluation and 10000 node budget', approval_date: '2026-10-04', document: 'CONST_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_CONST.ebnf' },
    { id: 'P06', scope: 'Stage B single-file global const forward references static dependency cycles and P05 evaluation', approval_date: '2026-10-04', document: 'GLOBAL_CONST_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_GLOBAL_CONST.ebnf', print_name_policy: 'P02 function shadow retained; global const print is N2002' },
    { id: 'P07', approval_date: '2026-10-04', scope: 'Stage B fixed-width signed and unsigned integers contextual literals lossless widening checked arithmetic const MIR conversion and interpolation', document: 'INTEGER_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_GLOBAL_CONST.ebnf', grammar_change: false, implementation_verified: true },
    { id: 'P08', approval_date: '2026-10-04', scope: 'Stage B Unicode scalar char literals type comparison const UTF-8 interpolation and private scalar ABI', document: 'CHAR_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_CHAR.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P09', approval_date: '2026-10-04', scope: 'Stage B binary32 binary64 contextual real literals lossless numeric promotion IEEE arithmetic canonical NaN const interpolation and private ABI', document: 'FLOAT_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_FLOAT.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P10', approval_date: '2026-10-05', scope: 'Stage B explicit checked numeric postfix casts integer ranges float rounding truncation const and private Native failure behavior', document: 'CAST_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_CAST.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P11', approval_date: '2026-10-05', scope: 'Stage B root-relative multi-file direct function and global const item imports aliases visibility module graph and cross-file checking', document: 'MODULE_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_MODULE.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P12', status: 'Accepted', approval_date: '2026-10-05', scope: 'Stage B nominal Copy structs positional construction type imports field reads mutable paths const private aggregate ABI and resource bounds', document: 'STRUCT_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_STRUCT.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P13', status: 'Accepted', approval_date: '2026-10-07', scope: 'Stage B structural Copy tuples selector token subspans mixed mutation paths const private aggregate ABI and resource bounds', document: 'TUPLE_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_TUPLE.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P14', status: 'Accepted', approval_date: '2026-10-07', scope: 'Stage B nominal Copy enums qualified variants Enum and Bool statement match Copy binders exhaustive coverage const construction private tagged ABI and resource bounds', document: 'ENUM_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_ENUM.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P15', status: 'Accepted', approval_date: '2026-10-07', scope: 'Stage B intrinsic Copy Option Result nullable type arguments contextual construction none match const private tagged ABI and bounded specialization', document: 'OPTION_RESULT_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_OPTION_RESULT.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P16', status: 'Accepted', approval_date: '2026-10-07', scope: 'Stage B Copy prefix try isolated operand context exact Result error identity single evaluation snapshot early return const rejection and Source CFG validation', document: 'TRY_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_TRY.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P17', status: 'Accepted', approval_date: '2026-10-07', scope: 'Stage B user function named arguments mapped expected types source-order snapshots parameter-order passing and try effect preservation', document: 'NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_NAMED_ARGUMENTS.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P18', status: 'Accepted', approval_date: '2026-10-07', scope: 'Stage B constant-expression function defaults declaration-module scope checked evaluation omitted argument mapping caller materialization and Source CFG validation', document: 'DEFAULT_ARGUMENTS_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_DEFAULT_ARGUMENTS.ebnf', grammar_change: true, implementation_verified: true },
    { id: 'P19', status: 'Accepted', approval_date: '2026-10-08', grammar_change: true, document: 'RANGE_LOOP_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_RANGE_LOOP.ebnf', scope: 'Stage B statement loop ascending integer range for immutable binder single evaluation snapshots inclusive max safe termination and Source CFG validation', implementation_verified: true },
    { id: 'P20', status: 'Accepted', approval_date: '2026-10-08', document: 'EXISTS_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_EXISTS.ebnf', grammar_change: true, scope: 'Stage B Copy intrinsic Option postfix exists Bool const default single evaluation and Source MIR validation', implementation_verified: true },
    { id: 'P21', status: 'Accepted', approval_date: '2026-10-08', document: 'ALIAS_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_ALIAS.ebnf', grammar_change: true, scope: 'Stage B non-generic transparent type aliases type positions forward imports iterative normalization cycles limits and Source MIR validation', implementation_verified: true },
    { id: 'P22', status: 'Accepted', approval_date: '2026-10-08', document: 'METHOD_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_METHOD.ebnf', grammar_change: true, scope: 'Stage B Copy struct explicit self Read instance methods member registry receiver first snapshots named defaults and Source MIR validation', implementation_verified: true },
    { id: 'P23', status: 'Accepted', approval_date: '2026-10-08', document: 'STRUCT_NAMED_ARGUMENTS_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_METHOD.ebnf', grammar_change: false, scope: 'Stage B Copy struct generated constructor named field mapping source order snapshots const defaults and Source MIR validation', implementation_verified: true },
    { id: 'P24', status: 'Accepted', approval_date: '2026-10-08', document: 'NESTED_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_NESTED_PATTERN.ebnf', grammar_change: true, scope: 'Stage B recursive Copy sum tuple Unit patterns immutable binders bounded matrix coverage and Source MIR validation', implementation_verified: true },
    { id: 'P25', status: 'Accepted', approval_date: '2026-10-12', document: 'GUARD_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_GUARD.ebnf', grammar_change: true, scope: 'Stage B Copy statement match Bool guards single evaluation false continuation unguarded union coverage try and Source MIR validation', implementation_verified: true },
    { id: 'P26', status: 'Accepted', approval_date: '2026-10-12', document: 'DESTRUCTURING_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_DESTRUCTURING.ebnf', grammar_change: true, scope: 'Stage B irrefutable Copy local let tuple Unit single variant Enum destructuring initializer first scope snapshot and Source MIR validation', diagnostic_codes: ['N3103'], implementation_verified: true },
    { id: 'P27', status: 'Accepted', approval_date: '2026-10-12', approval_evidence: '다음 개발 진행해줘 / 또한 다음개발 작업 승인할께', document: 'VAR_DESTRUCTURING_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_VAR_DESTRUCTURING.ebnf', grammar_change: true, scope: 'Stage B mutable Copy local var tuple Unit single variant Enum destructuring initializer first scope source flag identity snapshot and existing assignment', implementation_verified: true },
    { id: 'P28', status: 'Accepted', approval_date: '2026-10-12', approval_evidence: '다음 개발 승인할테니 개발 진행해줘', document: 'CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_CONST_DESTRUCTURING.ebnf', grammar_change: true, scope: 'Stage B local Copy const destructuring one bounded initializer evaluation immutable cached binders failure propagation and Source MIR validation', implementation_verified: true },
    { id: 'P29', status: 'Accepted', approval_date: '2026-10-12', approval_evidence: '다음 개발 승읺 ㅏㄹ테니 개발 진행해줘', document: 'GLOBAL_CONST_DESTRUCTURING_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_GLOBAL_CONST_DESTRUCTURING.ebnf', grammar_change: true, scope: 'Stage B global Copy const destructuring shared declaration owner component import visibility static SCC and single bounded initializer cache Source MIR validation', implementation_verified: true },
    { id: 'P30', status: 'Accepted', approval_date: '2026-10-12', approval_evidence: '다음 개발 승인할테니 개발 진행해줘', document: 'COPY_VALUE_MATCH_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_GLOBAL_CONST_DESTRUCTURING.ebnf', grammar_change: false, scope: 'Stage B numeric Char Copy struct statement match whole immutable binder wildcard Bool guards conservative opaque coverage existing snapshot Source MIR validation', implementation_verified: true },
    { id: 'P31', status: 'Accepted', approval_date: '2026-10-12', approval_evidence: '다음 작업 승인할태니 개발 진행해줘', document: 'CHAR_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_CHAR_PATTERN.ebnf', grammar_change: true, scope: 'Stage B Unicode char literal patterns decoded aliases observed complement matrix coverage guards refutable bindings and Source MIR equality validation', implementation_verified: true },
    { id: 'P32', status: 'Accepted', approval_date: '2026-10-12', approval_evidence: '다음 작업 승인할태니 개발 진행해줘', document: 'INTEGER_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_INTEGER_PATTERN.ebnf', grammar_change: true, scope: 'Stage B fixed width integer literal patterns contextual checked range radix aliases finite observed complement coverage guards refutable bindings and Source MIR equality validation', implementation_verified: true },
    { id: 'P33', status: 'Accepted', approval_date: '2026-10-12', approval_evidence: '다음 작업 승인할태니 개발 진행해줘', document: 'STRUCT_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_STRUCT_PATTERN.ebnf', grammar_change: true, scope: 'Stage B positional Copy struct patterns nominal imported heads field visibility irrefutable bindings const projection bounded coverage guards snapshots and Source MIR validation', implementation_verified: true },
    { id: 'P34', status: 'Accepted', approval_date: '2026-10-12', approval_evidence: '다음 작업 승인할테니 개발 작업 진행해줘', document: 'STRUCT_NAMED_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_STRUCT_NAMED_PATTERN.ebnf', grammar_change: true, scope: 'Stage B named Copy struct field patterns positional prefix labels complete field mapping source ordered HIR canonical checked plan transparent wrappers const coverage and Source MIR validation', implementation_verified: true },
    { id: 'P35', status: 'Accepted', approval_date: '2026-10-19', approval_evidence: '다음 작업 승인할테니 개발 진행해줘', document: 'STRUCT_REST_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_STRUCT_REST_PATTERN.ebnf', grammar_change: true, scope: 'Stage B trailing Copy struct rest patterns sparse explicit field indices implicit wildcard coverage full initializer effects strict visibility const MIR projection and Source validation', implementation_verified: true },
    { id: 'P36', status: 'Accepted', approval_date: '2026-10-19', approval_evidence: '다음 작업 승인할테니 개발 진행해줘', document: 'TUPLE_REST_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_TUPLE_REST_PATTERN.ebnf', grammar_change: true, scope: 'Stage B trailing Copy Tuple rest patterns explicit prefix field indices Unit distinction implicit wildcard coverage full initializer effects const MIR and Source validation', implementation_verified: true },
    { id: 'P37', status: 'Accepted', approval_date: '2026-10-20', approval_evidence: '다음 작업 승인할태니 개발 해줘', document: 'PAYLOAD_REST_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_PAYLOAD_REST_PATTERN.ebnf', grammar_change: true, scope: 'Stage B trailing Copy Enum and intrinsic sum payload rest patterns explicit prefix ordinal nullary parentheses rejection active tag full initializer effects const MIR and Source validation', implementation_verified: true },
    { id: 'P38', status: 'Accepted', approval_date: '2026-10-20', approval_evidence: '다음 작업 승인할태니 개발 해줘', document: 'TUPLE_MIDDLE_REST_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_TUPLE_MIDDLE_REST.ebnf', grammar_change: true, scope: 'Stage B Copy Tuple middle rest patterns explicit prefix suffix field indices real annotation empty omission full initializer effects const MIR and Source validation', implementation_verified: true },
    { id: 'P39', status: 'Accepted', approval_date: '2026-10-20', approval_evidence: '다음 작업 승인할태니 개발 해줘', document: 'PAYLOAD_MIDDLE_REST_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_PAYLOAD_MIDDLE_REST.ebnf', grammar_change: true, scope: 'Stage B Copy Enum and intrinsic sum payload middle rest patterns explicit indices shared Tuple mapping tag checks real annotation full initializer effects const MIR and Source validation', implementation_verified: true },
    { id: 'P40', status: 'Accepted', approval_date: '2026-10-20', approval_evidence: '다음 작업 승인할태니 개발 해줘', document: 'STRUCT_MIDDLE_REST_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_STRUCT_MIDDLE_REST.ebnf', grammar_change: true, scope: 'Stage B Copy struct middle rest patterns positional prefix suffix named mapping canonical field indices source annotation full initializer effects const MIR and Source validation', implementation_verified: true },
    { id: 'P41', status: 'Accepted', approval_date: '2026-10-20', approval_evidence: '다음 작업 승인할태니 개발 해줘', document: 'FLOAT_PATTERN_STAGE_B_PROPOSAL.md', grammar: 'GRAMMAR_STAGE_B_FLOAT_PATTERN.ebnf', grammar_change: true, scope: 'Stage B Float32 Float64 finite literal patterns direct rounding IEEE equality signed zero canonical coverage observed finite complement bounded matrix MIR and Source validation', implementation_verified: true },
  ],
  draft_proposals: [],
  authored_date: '2026-10-03', topics: manifest,
}, null, 2) + '\n', 'utf8');
console.log(`Generated ${manifest.length} authored topic documents, INDEX, audit and manifest.`);
