import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmdirSync, unlinkSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const [binary, seedText = "421031", countText = "64"] = process.argv.slice(2);
const seed = Number(seedText);
const count = Number(countText);
if (!binary || process.argv.length > 5 || !Number.isInteger(seed) || seed <= 0 ||
    seed > 0xffff_ffff || !Number.isInteger(count) || count <= 0 || count > 4096) {
    process.stderr.write("usage: node tools/tests/fuzz.mjs <nova> [positive-32-bit-seed] [cases:1..4096]\n");
    process.exit(2);
}
const nova = resolve(binary);
const outputRoot = resolve("target/fuzz");
mkdirSync(outputRoot, { recursive: true });
const scratch = mkdtempSync(join(outputRoot, "run-"));
const inputFile = join(scratch, "case.nova");
const timeout = 8000;
let random = seed;
function next(limit) {
    random ^= random << 13;
    random ^= random >>> 17;
    random ^= random << 5;
    return (random >>> 0) % limit;
}

function run(args, input) {
    const child = spawnSync(nova, args, {
        cwd: scratch,
        input,
        timeout,
        maxBuffer: 8 * 1024 * 1024,
        windowsHide: true,
    });
    if (child.error) {
        throw new Error(`${child.error.code ?? "process"}: ${child.error.message}`);
    }
    if (child.signal || (child.status !== 0 && child.status !== 1)) {
        throw new Error(`compiler terminated with ${child.signal ?? child.status}: ${child.stderr.toString("utf8")}`);
    }
    return { status: child.status, stdout: child.stdout, stderr: child.stderr };
}

function compare(first, second) {
    if (first.status !== second.status || !first.stdout.equals(second.stdout) || !first.stderr.equals(second.stderr)) {
        throw new Error("same bytes produced different results");
    }
}

function checkExpected(result, expected) {
    if (expected === "accept" && result.status !== 0) {
        throw new Error(`valid generated program was rejected: ${result.stderr.toString("utf8")}`);
    }
    if (expected === "reject" && (result.status !== 1 || result.stderr.length === 0)) {
        throw new Error("malformed program needs a user diagnostic and exit 1");
    }
    if (expected === "encoding" && (result.status !== 1 || !result.stderr.includes("N8001"))) {
        throw new Error("invalid UTF-8 needs N8001 and exit 1");
    }
    if (expected === "budget" && (result.status !== 1 || !result.stderr.includes("parser diagnostic limit"))) {
        throw new Error("repeated syntax errors need a bounded parser diagnostic summary");
    }
    if (expected === "nesting" && (result.status !== 1 ||
        (!result.stderr.includes("N1102") && !result.stderr.includes("N8901")))) {
        throw new Error("excess nesting needs a resource-limit diagnostic and exit 1");
    }
}

function validProgram() {
    const a = next(120);
    const b = next(120);
    const newline = ["\n", "\r\n", "\r"][next(3)];
    const tokenSeparator = [" ", " /* inside /* nested */ comment */ ", "\t"][next(3)];
    return [
        `func 계산(x: int) -> int { if x > ${a} { return x - ${b} } else { return x + ${a} } }`,
        "func main() {",
        `let data: Array<int> = [${a}, ${b}]`,
        `let value = 계산${tokenSeparator}(data[0])`,
        'print("한글 🙂 {value}")',
        "}",
        "",
    ].join(newline);
}

function samples() {
    const cases = [
        { kind: "nesting", bytes: Buffer.from("func f()->int{return " + "(".repeat(180) + "1" + ")".repeat(180) + "}") },
        { kind: "reject", bytes: Buffer.from('func f(){ print("unterminated') },
        { kind: "reject", bytes: Buffer.from("func f(){ let x = [1,2 }") },
        { kind: "budget", bytes: Buffer.from("func broken(){let x=;}\n".repeat(180)) },
        { kind: "encoding", bytes: Buffer.from([0xef, 0xbb, 0xbf, 0xc0, 0x80]) },
    ];
    for (let index = 0; index < count; index++) {
        const valid = Buffer.from(validProgram());
        switch (index % 4) {
            case 0:
                cases.push({ kind: "accept", bytes: valid });
                break;
            case 1:
                cases.push({ kind: "mutated", bytes: Buffer.concat([valid.subarray(0, next(valid.length)), Buffer.from(["", "}", "\r\n", "{/*"][next(4)])]) });
                break;
            case 2:
                cases.push({ kind: "encoding", bytes: Buffer.concat([valid.subarray(0, next(valid.length)), Buffer.from([0xff, next(256)])]) });
                break;
            case 3:
                cases.push({ kind: "reject", bytes: Buffer.concat([valid, Buffer.from("\n/* unterminated /* depth")]) });
                break;
        }
    }
    return cases;
}

function reduce(sample, original) {
    const abnormal = /^(compiler terminated with [^:]+|ETIMEDOUT|same bytes produced different results)/;
    const signature = original.message.match(abnormal)?.[0];
    if (!signature) return sample.bytes;
    // Limit reduction time separately from the execution timeout.
    const deadline = Date.now() + 24000;
    let bytes = sample.bytes;
    let stride = Math.ceil(bytes.length / 2);
    let attempts = 0;
    while (stride > 0 && bytes.length > 0 && attempts < 64 && Date.now() < deadline) {
        let removed = false;
        for (let offset = 0; offset < bytes.length && attempts < 64 && Date.now() < deadline; offset += stride) {
            const shorter = Buffer.concat([bytes.subarray(0, offset), bytes.subarray(offset + stride)]);
            attempts++;
            try {
                exercise({ ...sample, bytes: shorter });
            } catch (error) {
                if (error.message.match(abnormal)?.[0] === signature) {
                    bytes = shorter;
                    removed = true;
                    break;
                }
            }
        }
        if (!removed) stride = Math.floor(stride / 2);
    }
    return bytes;
}

function exercise({ kind, bytes }) {
    writeFileSync(inputFile, bytes);
    const command = kind === "encoding" ? "tokens" : "check";
    const args = [command, "case.nova", "--diagnostic-format", "json"];
    const first = run(args);
    checkExpected(first, kind);
    compare(first, run(args));
    if (kind === "accept") {
        const formatted = run(["fmt", "-"], bytes);
        checkExpected(formatted, "accept");
        const repeated = run(["fmt", "-"], formatted.stdout);
        compare(formatted, repeated);
        writeFileSync(inputFile, formatted.stdout);
        checkExpected(run(args), "accept");
    }
}

const cases = samples();
for (const [index, sample] of cases.entries()) {
    try {
        exercise(sample);
    } catch (error) {
        const smaller = reduce(sample, error);
        writeFileSync(inputFile, sample.bytes);
        if (smaller.length < sample.bytes.length) writeFileSync(join(scratch, "minimized.nova"), smaller);
        const version = spawnSync(nova, ["version", "--format", "json"], {
            cwd: scratch, timeout, windowsHide: true, encoding: "utf8",
        });
        writeFileSync(join(scratch, "reproduction.json"), JSON.stringify({
            seed, count, index, kind: sample.kind, platform: process.platform,
            architecture: process.arch, compiler: nova, version: version.stdout,
            timeout_ms: timeout, failure: error.message,
            original_bytes: sample.bytes.length, reduced_bytes: smaller.length,
        }, null, 2) + "\n");
        process.stderr.write(`seed ${seed} case ${index} (${sample.kind}) failed: ${error.message}\n${inputFile}\n`);
        process.exit(1);
    }
}
unlinkSync(inputFile);
rmdirSync(scratch);
process.stdout.write(`Nova frontend fuzz passed ${cases.length} inputs with seed ${seed}\n`);
