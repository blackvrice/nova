import { createHash } from "node:crypto";
import { appendFileSync, createReadStream, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const platforms = {
    linux: ["x86_64-unknown-linux-gnu", "nova-linux-x64-gnu.tar.gz"],
    windows: ["x86_64-pc-windows-msvc", "nova-windows-x64-msvc.zip"],
};
const shared = ["compiler_version", "language_version", "minimum_rust_version", "llvm_version", "runtime_abi"];
const hex = (s, n) => typeof s === "string" && s.length === n && /^[0-9a-f]+$/.test(s);

function validate(platform, commit, record) {
    const [host, archive] = platforms[platform];
    if (!hex(commit, 40) || record.commit !== commit || record.native_host !== host ||
        record.archive !== archive || !hex(record.sha256, 64) || !hex(record.compiler_build, 64) ||
        !Number.isSafeInteger(record.runtime_abi) || record.runtime_abi < 1 ||
        !Array.isArray(record.native_targets) || record.native_targets.length !== 2 ||
        !Object.values(platforms).every(([target]) => record.native_targets.includes(target))) {
        throw new Error("Invalid release evidence for " + platform);
    }
    for (const field of shared.slice(0, -1)) {
        const pattern = field === "compiler_version" || field === "llvm_version"
            ? /^\d+\.\d+\.\d+$/ : /^\d+\.\d+$/;
        if (typeof record[field] !== "string" || !pattern.test(record[field])) {
            throw new Error("Invalid " + field);
        }
    }
}

export async function collect(platform, commit, directory) {
    const [, archive] = platforms[platform];
    const path = join(directory, archive);
    const digest = createHash("sha256");
    for await (const chunk of createReadStream(path)) digest.update(chunk);
    const sha256 = digest.digest("hex");
    const sidecar = readFileSync(path + ".sha256", "utf8").replace(/\r?\n$/, "");
    if (sidecar !== sha256 + "  " + archive) throw new Error("Archive checksum mismatch");
    const version = JSON.parse(readFileSync(join(directory, "version.json"), "utf8"));
    const record = { ...version, commit, archive, sha256 };
    validate(platform, commit, record);
    return record;
}

export function summary(commit, linux, windows) {
    validate("linux", commit, linux);
    validate("windows", commit, windows);
    for (const field of shared) {
        if (linux[field] !== windows[field]) throw new Error("Host mismatch for " + field);
    }
    // Build identity includes rustc -vV and is intentionally host-specific.
    const rows = [linux, windows].map(r => [r.archive, r.sha256, r.compiler_build].join(" | "));
    return [
        "## Nova candidate verification",
        "",
        "Tested commit " + commit,
        "",
        shared.map(field => field + "=" + linux[field]).join(", "),
        "",
        "Archive | SHA-256 | Compiler build",
        "--- | --- | ---",
        ...rows,
        "",
        "Both native jobs passed offline installation, removal, unpacked execution and compatibility checks.",
        "These checksums identify the tested archives only. Release approval and open decisions are tracked in RELEASE_STATUS.md.",
        "",
    ].join("\n");
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const { GITHUB_SHA, GITHUB_OUTPUT, GITHUB_STEP_SUMMARY, LINUX_RECORD, WINDOWS_RECORD } = process.env;
    const [, , action, directory] = process.argv;
    if (action === "summary") {
        const report = summary(GITHUB_SHA, JSON.parse(LINUX_RECORD), JSON.parse(WINDOWS_RECORD));
        appendFileSync(GITHUB_STEP_SUMMARY, report);
        console.log(report);
    } else {
        const record = await collect(action, GITHUB_SHA, directory);
        appendFileSync(GITHUB_OUTPUT, "record=" + JSON.stringify(record) + "\n");
    }
}
