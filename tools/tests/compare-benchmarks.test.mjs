import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmdirSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

test("preserved Nova 0.1 measurements replay all 49 metrics per host", () => {
    for (const [os, digest] of [
        ["linux", "fd8c4f84bcdc9da91621f7c42a68d73d14db203613e9c2c9aeab74d594e2d066"],
        ["windows", "37da41ef784a8af9d9aaab49e0db03395201fdb57d661c313c8cc5a0978da86c"],
    ]) {
        const path = fileURLToPath(new URL(`baselines/a7c1d25/${os}.json`, import.meta.url));
        assert.equal(createHash("sha256").update(readFileSync(path)).digest("hex"), digest);
        const script = fileURLToPath(new URL("compare-benchmarks.mjs", import.meta.url));
        const replay = spawnSync(process.execPath, [script, path, path, "--observed-max"],
            { encoding: "utf8", windowsHide: true });
        assert.equal(replay.status, 0, replay.stderr);
        const report = JSON.parse(replay.stdout);
        assert.equal(report.metrics.length, 49);
        assert.equal(report.comparison, "candidate_median_vs_baseline_max");
        assert.ok(report.metrics.every(m => m.candidate <= m.observed_max && !m.exceeded));
    }
});

test("calibration measures between-run noise only for compatible builds", () => {
    const dir = mkdtempSync(join(tmpdir(), "nova-calibrate-"));
    const paths = [0, 1, 2].map(i => join(dir, i + ".json"));
    const candidate = join(dir, "candidate.json");
    const bundle = join(dir, "baseline.json");
    const compareSet = (limit, path = candidate) => spawnSync(process.execPath,
        [script, "--baseline-set", path, limit, ...paths], { encoding: "utf8", windowsHide: true });
    const script = fileURLToPath(new URL("compare-benchmarks.mjs", import.meta.url));
    const run = (...files) => spawnSync(process.execPath, [script, "--calibrate", ...files],
        { encoding: "utf8", windowsHide: true });
    const reports = [8, 10, 15].map((value, i) => ({
        schema: 2, compiler_build: "a".repeat(64), target: "test", cpu: "test",
        logical_cpus: 1, cpu_governor: null, rustc: "rust", clang: "clang\nInstalledDir: /local/test",
        object_optimization: "O2", runtime_optimization: "O0", repetitions: 3,
        benchmark_process_peak_rss_kib: null,
        cases: [{ name: "sample", source_bytes: 1, sources_sha256: "b".repeat(64),
            phases: { parse: { samples_ms: [0, value, 100] },
                load: { samples_ms: [0, 0, i] } } }],
    }));
    try {
        reports.forEach((report, i) => writeFileSync(paths[i], JSON.stringify(report)));
        const next = structuredClone(reports[0]);
        next.compiler_build = "d".repeat(64);
        next.cases[0].phases.parse.samples_ms = [12, 12, 12];
        writeFileSync(candidate, JSON.stringify(next));
        const allowed = compareSet("20");
        assert.equal(allowed.status, 0, allowed.stderr);
        const comparison = JSON.parse(allowed.stdout);
        assert.equal(comparison.baseline_runs, 3);
        assert.equal(comparison.candidate_build, next.compiler_build);
        assert.deepEqual(comparison.metrics[0], { name: "sample/parse", unit: "ms",
            baseline: 10, candidate: 12, change_percent: 20, exceeded: false,
            observed_min: 8, observed_max: 15, within_observed_range: true });
        assert.equal(compareSet("19").status, 1);
        assert.equal(compareSet("--observed-max").status, 2);
        assert.equal(compareSet("20", paths[1]).status, 2);
        const packed = run(...paths);
        assert.equal(packed.status, 0, packed.stderr);
        assert.ok(!packed.stdout.includes("/local/test"));
        const replay = data => {
            writeFileSync(bundle, JSON.stringify(data));
            return spawnSync(process.execPath, [script, bundle, candidate, "20"],
                { encoding: "utf8", windowsHide: true });
        };
        const data = JSON.parse(packed.stdout);
        assert.deepEqual(JSON.parse(replay(data).stdout), comparison);
        // Candidate reports deliberately list phases in the opposite order.
        // A single high first run must not decide the comparison.
        [80, 12, 11].forEach((value, i) => {
            const report = structuredClone(next);
            const { load } = report.cases[0].phases;
            report.cases[0].phases = { load, parse: { samples_ms: [0, value, 100] } };
            writeFileSync(paths[i], JSON.stringify(report));
        });
        const candidateBundle = JSON.parse(run(...paths).stdout);
        const changed = structuredClone(next);
        for (const [value, expected] of [[15, 0], [16, 1]]) {
            changed.cases[0].phases.parse.samples_ms = [value, value, value];
            writeFileSync(paths[1], JSON.stringify(changed));
            writeFileSync(candidate, run(...paths).stdout);
            const check = spawnSync(process.execPath, [script, bundle, candidate, "--observed-max"],
                { encoding: "utf8", windowsHide: true });
            assert.equal(check.status, expected, check.stderr);
            const metric = JSON.parse(check.stdout).metrics[0];
            assert.equal(metric.candidate, value);
            assert.equal(metric.exceeded, expected === 1);
        }
        reports.forEach((report, i) => writeFileSync(paths[i], JSON.stringify(report)));
        writeFileSync(candidate, JSON.stringify(candidateBundle));
        const paired = replay(data);
        assert.equal(paired.status, 0, paired.stderr);
        const both = JSON.parse(paired.stdout);
        assert.equal(both.candidate_runs, 3);
        assert.equal(both.candidate_build, next.compiler_build);
        assert.deepEqual(both.metrics[0], { ...comparison.metrics[0],
            candidate_min: 11, candidate_max: 80, candidate_median_absolute_deviation: 1 });
        assert.equal(both.metrics[1].candidate, 0);
        assert.equal(compareSet("19").status, 1);
        candidateBundle.metrics[1].median = 0;
        writeFileSync(candidate, JSON.stringify(candidateBundle));
        assert.match(replay(data).stderr, /inconsistent calibration summary/);
        writeFileSync(candidate, JSON.stringify(next));
        data.metrics[0].median = 999;
        assert.match(replay(data).stderr, /inconsistent calibration summary/);
        data.reports[1].cpu = "different";
        assert.match(replay(data).stderr, /cpu differs/);
        next.cases[0].phases.load.samples_ms = [1, 1, 1];
        writeFileSync(candidate, JSON.stringify(next));
        assert.match(compareSet("20").stderr, /unmeasurable baseline/);
        const result = run(...paths);
        assert.equal(result.status, 0, result.stderr);
        const { metrics } = JSON.parse(result.stdout);
        assert.deepEqual(metrics[0], { name: "sample/parse", unit: "ms", median: 10,
            min: 8, max: 15, median_absolute_deviation: 2, max_increase_percent: 50 });
        assert.equal(metrics[1].max_increase_percent, null);
        assert.equal(run(...paths.slice(1)).status, 2);
        assert.equal(run(...paths, paths[0]).status, 2);
        writeFileSync(paths[2], JSON.stringify({ ...reports[2], cpu: "other" }));
        assert.match(run(...paths).stderr, /cpu differs/);
        writeFileSync(paths[2], JSON.stringify({ ...reports[2], compiler_build: "c".repeat(64) }));
        assert.match(run(...paths).stderr, /compiler_build differs/);
    } finally {
        paths.forEach(path => unlinkSync(path));
        unlinkSync(candidate);
        unlinkSync(bundle);
        rmdirSync(dir);
    }
});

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
        candidate.cpu_governor = "performance";
        assert.match(run("10").stderr, /cpu_governor differs/);
        candidate.cpu_governor = null;
        candidate.benchmark_process_peak_rss_kib = 2048;
        const memory = run("10");
        assert.equal(memory.status, 1);
        assert.deepEqual(JSON.parse(memory.stdout).metrics.at(-1), {
            name: "benchmark_process_peak_rss", unit: "KiB", baseline: 1024, candidate: 2048,
            change_percent: 100, exceeded: true,
        });
        for (const invalid of [null, 0, -1, 1.5, "1024"]) {
            candidate.benchmark_process_peak_rss_kib = invalid;
            assert.equal(run("10").status, 2);
        }
        candidate.benchmark_process_peak_rss_kib = 1024;
        candidate.cases[0].sources_sha256 = "e".repeat(64);
        const changed = run("10");
        assert.equal(changed.status, 2);
        assert.match(changed.stderr, /inputs differ/);
        candidate.cases[0].sources_sha256 = baseline.cases[0].sources_sha256;
        candidate.cases[0].phases.parse.samples_ms.pop();
        assert.equal(run("10").status, 2);

        const counts = (hits, misses, bypasses) => Array.from({ length: 3 },
            () => ({ hits, misses, bypasses }));
        const cache_lookups = {
            cold_session_load: counts(3, 63, 0),
            warm_session_load: counts(66, 0, 0),
            single_edit_load: counts(64, 2, 0),
            cache_disabled_load: counts(0, 0, 66),
        };
        baseline.cases = [{
            name: "module_discovery", modules: 33, source_bytes: 2048,
            sources_sha256: "a".repeat(64), edit_sha256: "b".repeat(64), cache_lookups,
            phases: Object.fromEntries(Object.keys(cache_lookups).map(
                phase => [phase, { samples_ms: [1, 2, 3] }])),
        }];
        writeFileSync(baselinePath, JSON.stringify(baseline));
        candidate.cases = structuredClone(baseline.cases);
        assert.equal(run("0").status, 0);
        const modules = candidate.cases[0];
        modules.edit_sha256 = "c".repeat(64);
        assert.match(run("0").stderr, /inputs differ/);
        modules.edit_sha256 = baseline.cases[0].edit_sha256;
        modules.cache_lookups.single_edit_load[0].misses = 0;
        assert.match(run("0").stderr, /inconsistent cache/);
        modules.cache_lookups.single_edit_load[0].misses = -1;
        assert.match(run("0").stderr, /invalid cache/);
        delete modules.cache_lookups;
        assert.match(run("0").stderr, /incomplete incremental/);
    } finally {
        unlinkSync(candidatePath);
        unlinkSync(baselinePath);
        rmdirSync(dir);
    }
});
