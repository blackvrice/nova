import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmdirSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

test("benchmark comparison checks the inputs and applies the inclusive limit to measured medians", () => {
    const dir = mkdtempSync(join(tmpdir(), "nova-compare-"));
    const baselinePath = join(dir, "baseline.json");
    const candidatePath = join(dir, "candidate.json");
    const script = fileURLToPath(new URL("compare-benchmarks.mjs", import.meta.url));
    const baseline = {
        schema: 2, compiler_build: "a".repeat(64), target: "x86_64-unknown-linux-gnu",
        cpu: "test", logical_cpus: 1, cpu_governor: null, rustc: "test-rust",
        clang: "test-clang\nInstalledDir: a", object_optimization: "O2", runtime_optimization: "O0",
        repetitions: 3, benchmark_process_peak_rss_kib: 1024,
        cases: [{
            name: "example", source_bytes: 12, sources_sha256: "c".repeat(64),
            stdout_sha256: "d".repeat(64), executable_sizes_bytes: [300, 300, 300],
            phases: { parse: { samples_ms: [30, 20, 10] } },
        }],
    };
    writeFileSync(baselinePath, JSON.stringify(baseline));
    const candidate = structuredClone(baseline);
    candidate.compiler_build = "b".repeat(64);
    candidate.clang = "test-clang\nInstalledDir: b";
    candidate.cases[0].phases.parse.samples_ms = [21, 200, 22];
    const run = (limit) => {
        writeFileSync(candidatePath, JSON.stringify(candidate));
        return spawnSync(process.execPath, [script, baselinePath, candidatePath, limit], {
            encoding: "utf8", windowsHide: true,
        });
    };
    try {
        const allowed = run("10");
        assert.equal(allowed.status, 0, allowed.stderr);
        assert.deepEqual(JSON.parse(allowed.stdout).metrics[0], {
            name: "example/parse", unit: "ms", baseline: 20, candidate: 22, change_percent: 10,
            exceeded: false,
        });
        assert.equal(run("9").status, 1);
        candidate.logical_cpus = 2;
        assert.match(run("10").stderr, /logical_cpus differs/);
        candidate.logical_cpus = 1;
        candidate.cases[0].sources_sha256 = "e".repeat(64);
        const changed = run("10");
        assert.equal(changed.status, 2);
        assert.match(changed.stderr, /inputs differ/);
        candidate.cases[0].sources_sha256 = baseline.cases[0].sources_sha256;
        candidate.cases[0].phases.parse.samples_ms.pop();
        assert.equal(run("10").status, 2);
    } finally {
        unlinkSync(candidatePath);
        unlinkSync(baselinePath);
        rmdirSync(dir);
    }
});
