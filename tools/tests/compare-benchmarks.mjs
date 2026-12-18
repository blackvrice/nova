import { readFileSync, realpathSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";

const identity = [
    "target", "cpu", "logical_cpus", "cpu_governor", "rustc",
    "object_optimization", "runtime_optimization", "repetitions",
];
const sha256 = /^[0-9a-f]{64}$/;

function checkLookups(item, repetitions) {
    const phases = ["cold_session_load", "warm_session_load", "cache_disabled_load", "single_edit_load"];
    const counts = item.cache_lookups;
    if (!sha256.test(item.edit_sha256) || !counts ||
        phases.some(phase => !Object.hasOwn(item.phases, phase) ||
            !Array.isArray(counts[phase]) || counts[phase].length !== repetitions)) {
        throw new Error("incomplete incremental benchmark");
    }
    for (let i = 0; i < repetitions; i++) {
        const [cold, warm, off, edit] = phases.map(phase => counts[phase][i]);
        for (const sample of [cold, warm, off, edit]) {
            if (!sample || ![sample.hits, sample.misses, sample.bypasses].every(
                n => Number.isSafeInteger(n) && n >= 0)) {
                throw new Error("invalid cache lookup counters");
            }
        }
        if (cold.bypasses || warm.bypasses || edit.bypasses || off.hits || off.misses ||
            warm.misses || !warm.hits || !edit.hits || !edit.misses || edit.misses >= cold.misses ||
            off.bypasses !== warm.hits || cold.hits + cold.misses !== warm.hits ||
            edit.hits + edit.misses !== warm.hits) {
            throw new Error("inconsistent cache lookup counters");
        }
    }
}

function loadReport(path) {
    return validateReport(JSON.parse(readFileSync(path, "utf8")), path);
}

function validateReport(report, path) {
    const peak = report.benchmark_process_peak_rss_kib;
    const policy = report.cpu_governor;
    if (report.schema !== 2 || !sha256.test(report.compiler_build) ||
        ["cpu", "target", "rustc", "clang", "object_optimization", "runtime_optimization"]
            .some(key => typeof report[key] !== "string" || !report[key].trim()) ||
        (policy !== null && (typeof policy !== "string" || !policy.trim())) ||
        (peak !== null && (!Number.isSafeInteger(peak) || peak <= 0)) ||
        !Number.isInteger(report.logical_cpus) || report.logical_cpus < 1 ||
        !Number.isInteger(report.repetitions) || report.repetitions < 1 ||
        !Array.isArray(report.cases) || report.cases.length === 0 ||
        identity.some((key) => !Object.hasOwn(report, key))) {
        throw new Error(`incomplete benchmark report: ${path}`);
    }
    const cases = new Map();
    for (const item of report.cases) {
        if (typeof item.name !== "string" || item.name.length === 0 || cases.has(item.name) ||
            !sha256.test(item.sources_sha256) || !item.phases || Object.keys(item.phases).length === 0) {
            throw new Error(`invalid or duplicate benchmark case in ${path}`);
        }
        if (item.cache_lookups || item.edit_sha256 || Object.hasOwn(item.phases, "single_edit_load")) {
            checkLookups(item, report.repetitions);
        }
        cases.set(item.name, item);
    }
    return { ...report, cases };
}

function toolIdentity(output) {
    return output.split(/\r?\n/).filter((line) => !line.startsWith("InstalledDir:")).join("\n");
}

function median(samples, expectedCount) {
    if (!Array.isArray(samples) || samples.length !== expectedCount ||
        samples.some((value) => !Number.isFinite(value) || value < 0)) {
        throw new Error("invalid or missing benchmark samples");
    }
    const sorted = [...samples].sort((a, b) => a - b);
    const middle = Math.floor(sorted.length / 2);
    return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

function compare(baseline, candidate, limit, calibration, candidateCalibration) {
    const observedMax = limit === "--observed-max";
    if (observedMax && (calibration?.runs !== 3 || candidateCalibration?.runs !== 3)) {
        throw new Error("--observed-max requires exactly three runs on each side");
    }
    for (const key of identity) {
        if (baseline[key] !== candidate[key]) {
            throw new Error(`incompatible benchmark reports: ${key} differs`);
        }
    }
    if (toolIdentity(baseline.clang) !== toolIdentity(candidate.clang)) {
        throw new Error("incompatible benchmark reports: clang differs");
    }
    if (baseline.cases.size !== candidate.cases.size) {
        throw new Error("incompatible benchmark reports: case sets differ");
    }
    const metrics = [];
    const record = (name, unit, before, after) => {
        const range = calibration?.metrics[metrics.length];
        const observed = candidateCalibration?.metrics[metrics.length];
        if (range) before = range.median;
        if (observed) after = observed.median;
        if (![before, after].every((value) => Number.isFinite(value) && value >= 0) ||
            (!observedMax && limit !== null && before === 0 && after !== 0)) {
            throw new Error(`cannot compare ${name}: invalid or unmeasurable baseline`);
        }
        if (limit === null) {
            metrics.push({ name, unit, candidate: after });
            return;
        }
        const change = before === 0 ? (after === 0 ? 0 : null) : (after - before) * 100 / before;
        const exceeded = observedMax ? after > range.max : change > limit;
        const metric = { name, unit, baseline: before, candidate: after, change_percent: change, exceeded };
        if (observed) {
            metric.candidate_min = observed.min;
            metric.candidate_max = observed.max;
            metric.candidate_median_absolute_deviation = observed.median_absolute_deviation;
        }
        if (range) {
            metric.observed_min = range.min;
            metric.observed_max = range.max;
            metric.within_observed_range = after >= range.min && after <= range.max;
        }
        metrics.push(metric);
    };
    const count = baseline.repetitions;
    for (const [name, before] of baseline.cases) {
        const after = candidate.cases.get(name);
        if (!after || ["source_bytes", "sources_sha256", "stdout_sha256", "modules", "edit_sha256"].some((key) => before[key] !== after[key])) {
            throw new Error(`incompatible benchmark reports: inputs differ for ${name}`);
        }
        const phases = Object.entries(before.phases);
        if (phases.length !== Object.keys(after.phases).length ||
            phases.some(([phase]) => !Object.hasOwn(after.phases, phase))) {
            throw new Error(`incompatible benchmark reports: phases differ for ${name}`);
        }
        for (const [phase, samples] of phases) {
            record(`${name}/${phase}`, "ms", median(samples.samples_ms, count),
                median(after.phases[phase].samples_ms, count));
        }
        if (before.executable_sizes_bytes !== undefined || after.executable_sizes_bytes !== undefined) {
            record(`${name}/executable_size`, "bytes", median(before.executable_sizes_bytes, count),
                median(after.executable_sizes_bytes, count));
        }
    }
    if (baseline.benchmark_process_peak_rss_kib !== null || candidate.benchmark_process_peak_rss_kib !== null) {
        record("benchmark_process_peak_rss", "KiB", baseline.benchmark_process_peak_rss_kib,
            candidate.benchmark_process_peak_rss_kib);
    }
    return {
        baseline_build: baseline.compiler_build,
        baseline_runs: calibration?.runs,
        candidate_build: candidate.compiler_build,
        candidate_runs: candidateCalibration?.runs,
        max_regression_percent: observedMax ? null : limit,
        comparison: observedMax ? "candidate_median_vs_baseline_max" : undefined,
        metrics,
    };
}

function calibrate(paths, candidatePath) {
    const all = candidatePath ? [...paths, candidatePath] : paths;
    if (paths.length < 3 || new Set(all.map(path => realpathSync(path))).size !== all.length) {
        throw new Error("calibration requires at least three distinct reports");
    }
    return aggregate(paths.map(loadReport));
}

function aggregate(reports, order = reports[0]) {
    const first = reports[0];
    const runs = reports.map(report => {
        if (report.compiler_build !== first.compiler_build) {
            throw new Error("incompatible calibration reports: compiler_build differs");
        }
        // Align every run to the same case and phase order, even across builds.
        return compare(order, report, null).metrics;
    });
    const metrics = runs[0].map(({ name, unit }, index) => {
        const values = runs.map(run => run[index].candidate);
        const center = median(values, runs.length);
        const high = Math.max(...values);
        return {
            name, unit, median: center, min: Math.min(...values), max: high,
            median_absolute_deviation: median(values.map(value => Math.abs(value - center)), runs.length),
            max_increase_percent: center === 0 ? null : (high - center) * 100 / center,
        };
    });
    return { first, reports, calibration: { compiler_build: first.compiler_build, runs: runs.length, repetitions: first.repetitions, metrics } };
}

function pack(paths) {
    const { calibration, reports } = calibrate(paths);
    return { calibration_schema: 1, ...calibration, reports: reports.map(report => ({
        ...report, clang: toolIdentity(report.clang), cases: [...report.cases.values()],
    })) };
}

function readInput(path) {
    const data = JSON.parse(readFileSync(path, "utf8"));
    if (!Object.hasOwn(data, "calibration_schema")) return { first: validateReport(data, path) };
    const { calibration_schema, reports, ...saved } = data;
    if (calibration_schema !== 1 || !Array.isArray(reports) || reports.length < 3) {
        throw new Error("invalid calibration bundle");
    }
    const result = aggregate(reports.map(report => validateReport(report, path)));
    if (!isDeepStrictEqual(saved, result.calibration)) throw new Error("inconsistent calibration summary");
    return result;
}

const [baselinePath, candidatePath, limitText, ...rest] = process.argv.slice(2);
const limit = limitText === "--observed-max" ? limitText : Number(limitText);
if (baselinePath === "--calibrate") {
    try {
        console.log(JSON.stringify(pack(process.argv.slice(3)), null, 2));
    } catch (error) {
        console.error(error.message);
        process.exitCode = 2;
    }
} else if (!baselinePath || !candidatePath || !limitText?.trim() || (baselinePath !== "--baseline-set" && rest.length) ||
    (limit !== "--observed-max" && (!Number.isFinite(limit) || limit < 0))) {
    console.error("usage: node tools/tests/compare-benchmarks.mjs <baseline.json> <candidate.json> <maximum-regression-percent|--observed-max>");
    console.error("   or: node tools/tests/compare-benchmarks.mjs --baseline-set <candidate.json> <maximum-regression-percent> <base1.json> <base2.json> <base3.json> ...");
    process.exitCode = 2;
} else {
    try {
        const { first, calibration } = baselinePath === "--baseline-set"
            ? calibrate(rest, candidatePath) : readInput(baselinePath);
        const candidate = readInput(candidatePath);
        // Verify the saved summary in its original order before realigning.
        const aligned = candidate.reports && aggregate(candidate.reports, first).calibration;
        const result = compare(first, candidate.first, limit, calibration, aligned);
        console.log(JSON.stringify(result, null, 2));
        process.exitCode = result.metrics.some((metric) => metric.exceeded) ? 1 : 0;
    } catch (error) {
        console.error(error.message);
        process.exitCode = 2;
    }
}
