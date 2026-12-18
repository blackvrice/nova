// A document gate only. Build, runtime and archive checks run separately.
export function releaseCheck(decisions, cases, accepted, evidence, failures) {
  const drafts = decisions.filter(([id]) => !accepted.has(id)).map(([id, title]) => ({
    id, title, cases: cases.filter(row => row[3] === id).map(row => row[0]),
  }));
  const pending = [];
  for (const [id, , , decision] of cases) {
    const cells = evidence.get(id);
    if (!cells || cells.length !== 2 || !cells[0]) {
      failures.push(`${id} must have evidence and a separate follow-up column`);
    } else if (cells[1] && cells[1] !== '—') {
      pending.push({ id, decision, reason: cells[1] });
    }
  }
  const status = failures.length ? 'invalid' : drafts.length || pending.length ? 'pending' : 'clear';
  return { status, decisions: decisions.length, cases: cases.length, drafts, pending, failures };
}

export function releaseSummary(result) {
  return [
    '## Nova release documentation',
    '',
    'Document checks: **' + result.status + '**',
    '',
    'Draft decisions (' + result.drafts.length + '/' + result.decisions + '): ' +
      result.drafts.map(row => row.id).join(', '),
    '',
    'Follow-up items (' + result.pending.length + '/' + result.cases + '): ' +
      result.pending.map(row => row.id).join(', '),
    '',
    'Candidate verification does not grant release approval.',
    '',
  ].join('\n');
}
