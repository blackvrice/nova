import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const directory = new URL('../../docs/development-v0.3/', import.meta.url);
const read = url => readFileSync(url, 'utf8');

for (const name of ['STDLIB_API_MATRIX.md', 'COLLECTIONS.md', 'STANDARD_LIBRARY.md', 'STRING_AND_UNICODE.md',
  'FOLLOW_UP.md', '../roadmap/versions/v0.4.0/TASKS.md']) {
  test(name + ' links resolve to local examples and API sections', () => {
    const source = new URL(name, directory);
    let checked = 0;
    for (const [, href] of read(source).matchAll(/\[[^\]\n]*\]\(([^)\s]+)\)/g)) {
      if (/^https?:/.test(href)) continue;
      const [path, fragment] = href.split('#');
      const url = new URL(path, source);
      assert.ok(url.href.startsWith(new URL('../../', directory).href), 'Outside repository ' + href);
      const target = read(url);
      checked++;
      if (!fragment) continue;
      const headings = [...target.matchAll(/^#{1,6} (.+)$/gm)].map(([, title]) =>
        title.trim().toLowerCase().replace(/[^\p{L}\p{N}_ -]/gu, '').replaceAll(' ', '-'));
      assert.ok(headings.includes(decodeURIComponent(fragment)), 'Missing section ' + href);
    }
    assert.ok(checked > 0, 'No local links found');
  });
}
