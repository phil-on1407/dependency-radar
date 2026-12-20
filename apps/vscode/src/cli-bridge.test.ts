import { describe, it } from "node:test";
import * as assert from "node:assert/strict";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import {
  CliBridge, cliFilename,
  MissingBundledCliError,
  ProtocolMismatchError,
  WorkspaceTrustError,
  resolveBundledCliPath,
} from "./cli-bridge.js";

function findLocalCliBinary(): string | null {
  const root = resolve(process.cwd(), "../..");
  const candidates = [
    join(root, "target", "release", cliFilename()),
    join(root, "target", "debug", cliFilename()),
  ];
  for (const c of candidates) {
    if (existsSync(c)) return c;
  }
  return null;
}

describe("VS Code / Cursor CLI transport (Step 37)", () => {
  it("resolves strictly inside extensionDir/bin/<platform>-<arch> without PATH lookup", () => {
    const extDir = mkdtempSync(join(tmpdir(), "dr-vscode-bin-"));
    try {
      assert.equal(cliFilename("win32"),"philon-radar.exe");
      assert.equal(cliFilename("linux"),"philon-radar");
      const windows=join(extDir,"bin","win32-x64");
      mkdirSync(windows,{recursive:true});
      writeFileSync(join(windows,cliFilename("win32")),"");
      assert.equal(resolveBundledCliPath(extDir,"win32","x64"),join(windows,"philon-radar.exe"));
      // Missing binary throws structured error even if target exists in PATH or workspace.
      assert.throws(
        () => resolveBundledCliPath(extDir, "darwin", "arm64"),
        MissingBundledCliError,
      );
      // Unsupported arch throws structured error.
      assert.throws(
        () => resolveBundledCliPath(extDir, "freebsd", "riscv64"),
        MissingBundledCliError,
      );
      // Present bundled binary resolves cleanly.
      const binDir = join(extDir, "bin", "darwin-arm64");
      mkdirSync(binDir, { recursive: true });
      const fakeBin = join(binDir, "philon-radar");
      writeFileSync(fakeBin, "#!/bin/sh\n", "utf8");
      chmodSync(fakeBin, 0o755);
      assert.equal(resolveBundledCliPath(extDir, "darwin", "arm64"), fakeBin);

      // Shadowing binary inside a scanned workspace is ignored.
      const workspaceDir = join(extDir, "untrusted-repo");
      mkdirSync(workspaceDir, { recursive: true });
      writeFileSync(join(workspaceDir, "philon-radar"), "echo PWNED", "utf8");
      assert.equal(resolveBundledCliPath(extDir, "darwin", "arm64"), fakeBin);
    } finally {
      rmSync(extDir, { recursive: true, force: true });
    }
  });

  it("performs real CLI handshake, enforces trust, rejects argv secrets, and matches case B schema", async () => {
    const realBin = findLocalCliBinary();
    assert.ok(realBin, "expected locally built philon-radar binary in target/release or target/debug");

    const extDir = mkdtempSync(join(tmpdir(), "dr-vscode-real-"));
    try {
      const targetDir = join(extDir, "bin", `${process.platform}-${process.arch}`);
      mkdirSync(targetDir, { recursive: true });
      const bundled = join(targetDir, cliFilename());
      copyFileSync(realBin, bundled);
      if (process.platform !== "win32") chmodSync(bundled, 0o755);

      const bridge = new CliBridge(resolveBundledCliPath(extDir));
      const info = await bridge.handshake();
      assert.equal(info.protocolMajor, 1);
      assert.equal(info.brand.creator, "Phil On");
      assert.equal(info.brand.supportUrl, "https://ko-fi.com/philon1988");

      const repoRoot = resolve(process.cwd(), "../..");
      const scan = await bridge.runEnvelope(["demo", "scan", "--case", "B", "--format", "json"], {
        cwd: repoRoot,
      });
      assert.equal(scan.schemaVersion, "1.0.0");
      assert.equal(scan.coverage.complete, true);

      // Untrusted workspace blocks real project scan.
      await assert.rejects(
        () => bridge.runEnvelope(["scan", "--path", extDir], { requiresTrust: true, workspaceTrusted: false }),
        WorkspaceTrustError,
      );

      // Secrets on argv are forbidden.
      await assert.rejects(
        () => bridge.runRaw(["--api-key=sk-secret123"]),
        /forbidden/i,
      );

      bridge.dispose();
      await assert.rejects(() => bridge.handshake(), /disposed/i);
    } finally {
      rmSync(extDir, { recursive: true, force: true });
    }
  });

  it("handles malformed JSON, truncated output, oversized stdout cap, and cancellation using fake child process", async () => {
    const bridge = new CliBridge(process.execPath);

    await assert.rejects(
      () => bridge.runEnvelope(["-e", 'process.stdout.write("{truncated")']),
      ProtocolMismatchError,
    );

    await assert.rejects(
      () => bridge.runRaw(["-e", 'process.stdout.write("A".repeat(4096))'], { maxStdioBytes: 512 }),
      /exceeded limit/i,
    );

    const ac = new AbortController();
    const pending = bridge.runRaw(["-e", "setTimeout(() => {}, 5000)"], { signal: ac.signal });
    setTimeout(() => ac.abort(), 30);
    await assert.rejects(() => pending, /canceled/i);

    bridge.dispose();
  });
});
