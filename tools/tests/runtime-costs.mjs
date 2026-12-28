// Run from the repository root with an offline-built nova and NOVA_CLANG.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const suffix = process.platform === 'win32' ? '.exe' : '';
const nova = resolve(process.argv[2] ?? 'target/debug/nova' + suffix);
const clang = process.env.NOVA_CLANG ?? 'clang';
const rustc = process.env.NOVA_RUSTC ?? 'rustc';
mkdirSync('target', { recursive: true });
const dir = mkdtempSync(resolve('target/runtime-costs-'));
const empty = join(dir, 'empty.nova');
writeFileSync(empty, 'func main() {}\n');
const report = {
  version: JSON.parse(execFileSync(nova, ['version', '--format', 'json'])),
  clang: execFileSync(clang, ['--version'], { encoding: 'utf8' }).split(/\r?\n/)[0],
  rustc: execFileSync(rustc, ['--version'], { encoding: 'utf8' }).trim(),
  fields: ['init_ns', 'init_alloc', 'init_realloc', 'entry_alloc', 'entry_realloc'],
  samples: {},
};
for (const name of ['empty', 'hello', 'utf8', 'map', 'array_new']) {
  const source = name === 'empty' ? empty : 'examples/' + name + '.nova';
  const expected = name === 'empty' ? Buffer.alloc(0) : name === 'hello'
    ? Buffer.from('Hello, Nova\n') : readFileSync('examples/' + name + '.stdout.txt');
  const ir = join(dir, name + '.ll');
  const object = join(dir, name + '.o');
  const binary = join(dir, name + suffix);
  execFileSync(nova, ['build', source, '--emit=llvm', '-o', ir]);
  execFileSync(clang, ['-target', report.version.native_host, '-x', 'ir', '-O2', '-Xclang', '-llvm-verify-each', '-c', ir, '-o', object]);
  execFileSync(rustc, ['--edition=2021', '-Cpanic=abort', '-Copt-level=0', '-Clink-arg=' + object,
    'tools/tests/runtime-costs.rs', '-o', binary]);
  const samples = report.samples[name] = [];
  for (let trial = 0; trial <= 15; trial++) {
    const child = spawnSync(binary, [], { timeout: 30000 });
    if (child.error) throw child.error;
    assert.equal(child.status, 0, child.stderr.toString());
    assert.deepEqual(child.stdout, expected, name);
    const line = child.stderr.toString().trim();
    assert.match(line, /^\d+( \d+){4}$/);
    if (trial) samples.push(line.split(' ').map(Number));
  }
}
console.log(JSON.stringify(report));
