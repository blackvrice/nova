import { test } from 'node:test';
import assert from 'node:assert/strict';
import { releaseCheck, releaseSummary } from './release-check.mjs';

const decisions = [['D01', 'Syntax'], ['D02', 'ABI']];
const cases = [['T001', '', '', 'D02'], ['T002', '', '', 'D01'], ['T003', '', '', 'D02']];
const all = new Set(['D01', 'D02']);
const evidence = () => new Map(cases.map(([id]) => [id, ['test', '']]));

test('a draft blocks all of its cases even with no evidence follow-ups', () => {
  const rows = evidence();
  rows.get('T001')[1] = '—';
  const result = releaseCheck(decisions, cases, new Set(['D01']), rows, []);
  assert.equal(result.status, 'pending');
  assert.deepEqual(result.drafts, [{ id: 'D02', title: 'ABI', cases: ['T001', 'T003'] }]);
  assert.deepEqual(result.pending, []);
  assert.equal(releaseCheck(decisions, cases, all, rows, []).status, 'clear');
});

test('accepted decisions do not hide remaining checks or invalid evidence', () => {
  const rows = evidence();
  rows.get('T002')[1] = 'verify release candidate';
  const result = releaseCheck(decisions, cases, all, rows, []);
  assert.equal(result.status, 'pending');
  assert.deepEqual(result.pending, [{ id: 'T002', decision: 'D01', reason: 'verify release candidate' }]);
  assert.match(releaseSummary(result), /Follow-up items \(1\/3\): T002/);
  rows.set('T003', ['missing column']);
  assert.equal(releaseCheck(decisions, cases, all, rows, []).status, 'invalid');
  assert.equal(releaseCheck(decisions, cases, all, evidence(), ['broken link']).status, 'invalid');
});
