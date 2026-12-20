// Compare two release builds on identical loop-carried span or closure loans.
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir, cpus } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";

const binaries = process.argv.slice(2);
const captures = binaries[2] === "--captures";
if (captures) binaries.splice(2, 1);
if (binaries.length !== 2) throw Error("expected baseline and candidate executables [--captures]");
const dir = mkdtempSync(join(tmpdir(), "nova-loans-"));
const file = join(dir, "views.nova");
const functions = 256;
const samples = [[], []];

function run(binary, ...args) {
    const result = spawnSync(binary, args, { encoding: "utf8" });
    if (result.error) throw result.error;
    if (result.status !== 0) throw Error(result.stderr);
    return result.stdout;
}

try {
    const source = Array.from({ length: functions }, (_, i) =>
        "func sample" + i + "(flag:bool)->int{" +
        (captures ?
            "var n=0;let step=lambda[change n]()=>{n=n+1};" +
            "var i=0;while i<4{if flag{step()}else{step();return 0};i=i+1};step();return n}" :
            "var a=[1,2];let s=a.asReadOnlySpan();let t=s.slice(0,2);" +
            "var n=0;while n<5{if flag{n=n+t[0]}else{n=n+s[1]}};a=[n];return a[0]}"));
    writeFileSync(file, source.join("\n") + "\nfunc main(){print(sample0(true).toString())}\n");
    const builds = binaries.map(binary => JSON.parse(run(binary, "version", "--format", "json")).compiler_build);
    for (const binary of binaries) run(binary, "check", file);
    for (let pair = 0; pair < 3; pair++) {
        for (const i of [0, 1]) {
            const times = [];
            for (let trial = 0; trial < 5; trial++) {
                const start = performance.now();
                run(binaries[i], "check", file);
                times.push(Number((performance.now() - start).toFixed(3)));
            }
            samples[i].push(times);
        }
    }
    const medians = samples.map(group => group.map(row => [...row].sort((a, b) => a - b)[2]));
    const baselineMax = Math.max(...medians[0]);
    const candidateMedian = [...medians[1]].sort((a, b) => a - b)[1];
    console.log(JSON.stringify({ platform: process.platform, arch: process.arch, cpu: cpus()[0].model,
        workload: captures ? "captures" : "spans", functions, builds, samples_ms: samples, medians_ms: medians, baselineMax, candidateMedian,
        review: candidateMedian > baselineMax }, null, 2));
} finally {
    rmSync(dir, { recursive: true, force: true });
}
