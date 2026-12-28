// Supplemental timing only. Instrument a disposable source tree, leaving
// the production compiler and the 49-metric conformance gate unchanged.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const commit = execFileSync('git', ['rev-parse', '--verify', 'HEAD'], { encoding: 'utf8' }).trim();
mkdirSync('target', { recursive: true });
const cwd = mkdtempSync(resolve('target/phases-'));
const archive = join(cwd, 'src.tar');
execFileSync('git', ['archive', '--format=tar', '--output', archive, commit,
  '.cargo', 'Cargo.toml', 'Cargo.lock', 'crates', 'vendor', 'tools/tests/fixtures']);
execFileSync('tar', ['xf', archive], { cwd });

function patch(file, edits) {
  const path = join(cwd, 'crates', file);
  let source = readFileSync(path, 'utf8');
  for (const [anchor, replacement] of edits) {
    assert.equal(source.split(anchor).length, 2, 'Expected exactly one ' + anchor);
    source = source.replace(anchor, () => replacement);
  }
  writeFileSync(path, source);
}

patch('nova-typecheck/src/generics.rs', [
  ['let starting_nodes = module.nodes().len();',
    'let mut resolution_ns = 0u128; let mut check_ns = 0u128; let total = std::time::Instant::now(); let starting_nodes = module.nodes().len();'],
  ['        let resolved = nova_resolve::resolve(&module);',
    'let timer = std::time::Instant::now(); let resolved = nova_resolve::resolve(&module); resolution_ns += timer.elapsed().as_nanos(); let timer = std::time::Instant::now();'],
  ['let mut checked = check_resolved(&module, &resolved)?;',
    'let mut checked = check_resolved(&module, &resolved)?; check_ns += timer.elapsed().as_nanos();'],
  ['if checked.specialization_requests.is_empty() {',
    'if checked.specialization_requests.is_empty() { let other = total.elapsed().as_nanos() - resolution_ns - check_ns; eprintln!("TYPES {resolution_ns} {check_ns} {other}");'],
]);
patch('nova-mir/src/lower.rs', [
  ['let sources = hir', 'let timer = std::time::Instant::now(); let sources = hir'],
  ['let errors = validate(&result);',
    'let build = timer.elapsed().as_nanos(); let timer = std::time::Instant::now(); let errors = validate(&result); let verify = timer.elapsed().as_nanos(); let timer = std::time::Instant::now();'],
  ['Ok(VerifiedModule(result))',
    'let effects = timer.elapsed().as_nanos(); eprintln!("MIR {build} {verify} {effects}"); Ok(VerifiedModule(result))'],
]);
patch('nova-cli/benches/conformance.rs', [
  ['let typed = measure(&mut samples, "resolve_check_specialize", || {',
    'eprintln!("CASE {name}"); let typed = measure(&mut samples, "resolve_check_specialize", || {'],
  ['let ir = measure(&mut samples, "emit_ir", || {',
    'eprintln!("END"); let ir = measure(&mut samples, "emit_ir", || {'],
]);

const log = spawnSync('cargo', ['bench', '--locked', '--offline', '-p', 'nova-cli',
  '--bench', 'conformance', '--', '5'], {
  cwd, encoding: 'utf8', env: { ...process.env, CARGO_TARGET_DIR: join(cwd, 'target') },
  stdio: ['ignore', 'pipe', 'pipe'],
});

if (log.error) throw log.error;
assert.equal(log.status, 0, log.stderr);
const bench = JSON.parse(log.stdout);
const samples = {};
for (const match of log.stderr.matchAll(/^CASE (\w+)\r?\nTYPES (\d+) (\d+) (\d+)\r?\nMIR (\d+) (\d+) (\d+)\r?\nEND\r?$/gm)) {
  (samples[match[1]] ??= []).push(match.slice(2).map(Number));
}
for (const input of bench.cases.filter(c => c.name !== 'module_discovery')) {
  assert.equal(samples[input.name]?.length, 5, input.name);
}
assert.equal(Object.keys(samples).length, 4);
console.log(JSON.stringify({ commit, rustc: bench.rustc, target: bench.target, cpu: bench.cpu,
  fields: ['resolve_ns', 'check_ns', 'specialization_and_overhead_ns', 'lower_ns', 'validate_ns', 'effects_ns'], samples }));
