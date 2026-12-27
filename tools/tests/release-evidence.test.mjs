import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { collect, sourceDigest, summary as renderSummary, verifyDownload } from "./release-evidence.mjs";

const commit = "a".repeat(40);
const baseline = "b".repeat(40);
const summary = (revision, linux, windows) => renderSummary(revision, linux, windows, baseline);
const linux = {
    source_digest: sourceDigest(),
    default_edition: "0.1", supported_editions: ["0.1", "0.2"],
    commit, compiler_version: "0.3.0", language_version: "0.2", llvm_version: "21.1.8",
    minimum_rust_version: "1.80", runtime_abi: 2, compiler_build: "b".repeat(64),
    native_host: "x86_64-unknown-linux-gnu",
    native_targets: ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"],
    archive: "nova-linux-x64-gnu.tar.gz",
    sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
};
const windows = {
    ...linux, native_host: linux.native_targets[0], archive: "nova-windows-x64-msvc.zip",
    compiler_build: "c".repeat(64), sha256: "d".repeat(64),
};

test("bind the digest to the bytes and exact archive name", async t => {
    const dir = mkdtempSync(join(tmpdir(), "nova-evidence-"));
    t.after(() => rmSync(dir, { recursive: true, force: true }));
    const path = join(dir, linux.archive);
    writeFileSync(path, "abc");
    writeFileSync(join(dir, "version.json"), JSON.stringify(linux));
    writeFileSync(path + ".sha256", linux.sha256 + "  " + linux.archive + "\n");
    assert.deepEqual(await collect("linux", commit, dir), linux);
    await verifyDownload("linux", commit, dir, linux);
    for (const changes of [{ sha256: windows.sha256 }, { compiler_build: windows.compiler_build }]) {
        await assert.rejects(verifyDownload("linux", commit, dir, { ...linux, ...changes }),
            /differs from tested linux archive/);
    }
    writeFileSync(path, "changed");
    await assert.rejects(collect("linux", commit, dir), /checksum mismatch/);
    writeFileSync(path, "abc");
    writeFileSync(path + ".sha256", linux.sha256 + "  " + windows.archive + "\n");
    await assert.rejects(collect("linux", commit, dir), /checksum mismatch/);
});

test("summarize distinct builds of the same revision", () => {
    const report = summary(commit, linux, windows);
    assert.ok(report.includes("/blob/" + commit + "/docs/development-v0.3/RELEASE_NOTES.md"));
    assert.ok(report.includes("/commit/" + baseline + ")"));
    for (const invalid of [undefined, "main", commit]) {
        assert.throws(() => renderSummary(commit, linux, windows, invalid), /Invalid compatibility baseline/);
    }
    assert.ok(report.includes(linux.source_digest));
    for (const field of [commit, linux.sha256, windows.sha256, linux.compiler_build, windows.compiler_build]) {
        assert.ok(report.includes(field));
    }
});

test("reject stale sources and version drift even when both hosts agree", () => {
    const stale = "0".repeat(64);
    assert.throws(() => summary(commit, linux, { ...windows, source_digest: stale }), /Host mismatch/);
    assert.throws(() => summary(commit, { ...linux, source_digest: stale },
        { ...windows, source_digest: stale }), /differs from checkout/);
    for (const patch of [{ runtime_abi: 3 }, { compiler_version: "0.2.0" }, { compiler_version: "0.2.1" },
        { default_edition: "0.2" }, { supported_editions: ["0.2"] },
        { supported_editions: ["0.1", "0.1"] }, { language_version: "0.1" }, { minimum_rust_version: "1.82" }, { llvm_version: "21.1.9" }]) {
        assert.throws(() => summary(commit, { ...linux, ...patch }, { ...windows, ...patch }),
            /Unexpected release/);
    }
});

test("reject mixed commits, hosts, malformed hashes and incompatible versions", () => {
    for (const patch of [
        { commit: "e".repeat(40) }, { native_host: linux.native_host }, { native_targets: [] },
        { sha256: "invalid" }, { compiler_build: "" }, { runtime_abi: 3 }, { compiler_version: "0.2.1" },
        { default_edition: "0.2" }, { supported_editions: ["0.2"] },
        { supported_editions: ["0.1", "0.1"] }, { language_version: "0.1" }, { minimum_rust_version: "1.82" }, { llvm_version: "21.1.9" },
    ]) assert.throws(() => summary(commit, linux, { ...windows, ...patch }));
});
