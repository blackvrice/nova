import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { appendFileSync, createReadStream, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { fileURLToPath } from "node:url";

const platforms = {
    linux: ["x86_64-unknown-linux-gnu", "nova-linux-x64-gnu.tar.gz"],
    windows: ["x86_64-pc-windows-msvc", "nova-windows-x64-msvc.zip"],
};
const pins = {
    compiler_version: "0.3.0", language_version: "0.2", default_edition: "0.1", minimum_rust_version: "1.80",
    llvm_version: "21.1.8", runtime_abi: 2,
};
const shared = [...Object.keys(pins), "source_digest"];
const hex = (s, n) => typeof s === "string" && s.length === n && /^[0-9a-f]+$/.test(s);

// Independently reconstruct the portable prefix of nova-cli/build.rs in
// the summary job's fresh checkout. Never take input paths from a job record.
export function sourceDigest() {
    const root = fileURLToPath(new URL("../../", import.meta.url));
    const files = execFileSync("git", ["ls-files", "-z", "--", "crates", "vendor"],
        { cwd: root, encoding: "utf8" }).split("\0")
        .filter(name => /\.(rs|toml)$|\/\.cargo-checksum\.json$/.test(name));
    files.push("Cargo.toml", "Cargo.lock", ".cargo/config.toml");
    const hash = createHash("sha256");
    function field(bytes) {
        const size = Buffer.alloc(8);
        size.writeBigUInt64BE(BigInt(bytes.length));
        hash.update(size).update(bytes);
    }
    field(Buffer.from("nova-compiler-build-v1"));
    for (const path of files.map(name => Buffer.from(name)).sort(Buffer.compare)) {
        field(path);
        field(readFileSync(join(root, path.toString())));
    }
    return hash.digest("hex");
}

function validate(platform, commit, record) {
    const [host, archive] = platforms[platform];
    if (!hex(commit, 40) || record.commit !== commit || record.native_host !== host ||
        record.archive !== archive || !hex(record.sha256, 64) || !hex(record.compiler_build, 64) ||
        !hex(record.source_digest, 64) ||
        !Array.isArray(record.native_targets) || record.native_targets.length !== 2 ||
        !Object.values(platforms).every(([target]) => record.native_targets.includes(target))) {
        throw new Error("Invalid release evidence for " + platform);
    }
    if (!Array.isArray(record.supported_editions) || record.supported_editions.length !== 2 ||
        !["0.1", "0.2"].every(edition => record.supported_editions.includes(edition))) {
        throw new Error("Unexpected release supported_editions");
    }
    for (const [field, expected] of Object.entries(pins)) {
        if (record[field] !== expected) throw new Error("Unexpected release " + field);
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

export async function verifyDownload(platform, commit, directory, expected) {
    validate(platform, commit, expected);
    const actual = await collect(platform, commit, directory);
    if (!isDeepStrictEqual(actual, expected)) {
        throw new Error("Downloaded candidate differs from tested " + platform + " archive");
    }
}

export function summary(commit, linux, windows, baseline) {
    if (!hex(baseline, 40) || baseline === commit) throw new Error("Invalid compatibility baseline");
    validate("linux", commit, linux);
    validate("windows", commit, windows);
    if (linux.source_digest !== sourceDigest()) throw new Error("Candidate source differs from checkout");
    for (const field of shared) {
        if (linux[field] !== windows[field]) throw new Error("Host mismatch for " + field);
    }
    // Build identity includes rustc -vV and is intentionally host-specific.
    const rows = [linux, windows].map(r => [r.archive, r.sha256, r.compiler_build].join(" | "));
    return [
        "## Nova " + linux.compiler_version + " candidate verification",
        "",
        "Tested commit " + commit,
        "",
        "[Candidate release notes](https://github.com/blackvrice/nova/blob/" + commit +
            "/docs/development-v0.3/RELEASE_NOTES.md) · " +
            "[Compatibility baseline](https://github.com/blackvrice/nova/commit/" + baseline + ")",
        "",
        shared.map(field => field + "=" + linux[field]).join(", "),
        "",
        "Archive | SHA-256 | Compiler build",
        "--- | --- | ---",
        ...rows,
        "",
        "Both native jobs passed offline installation, removal, unpacked execution and compatibility checks.",
        "These checksums identify the tested archives only. Release approval and open decisions are tracked in docs/development-v0.3/RELEASE_CHECKLIST.md.",
        "",
    ].join("\n");
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const { GITHUB_SHA, GITHUB_OUTPUT, GITHUB_STEP_SUMMARY, LINUX_RECORD, WINDOWS_RECORD } = process.env;
    const [, , action, directory] = process.argv;
    if (action === "summary") {
        const linux = JSON.parse(LINUX_RECORD);
        const windows = JSON.parse(WINDOWS_RECORD);
        if (directory) {
            await verifyDownload("linux", GITHUB_SHA, join(directory, "linux"), linux);
            await verifyDownload("windows", GITHUB_SHA, join(directory, "windows"), windows);
        }
        const report = summary(GITHUB_SHA, linux, windows, process.env.NOVA_COMPAT_REVISION)
            + (directory ? "\nDownloaded candidate archives matched both native job records.\n" : "");
        appendFileSync(GITHUB_STEP_SUMMARY, report);
        console.log(report);
    } else {
        const record = await collect(action, GITHUB_SHA, directory);
        appendFileSync(GITHUB_OUTPUT, "record=" + JSON.stringify(record) + "\n");
    }
}
