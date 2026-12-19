#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const rootDir = path.resolve(import.meta.dirname, "..");
const outDir = path.join(rootDir, "dist-local");
const pkg = JSON.parse(fs.readFileSync(path.join(rootDir, "package.json"), "utf8"));
const version = pkg.version || "0.1.0";

const platMap = { darwin: "macos", linux: "linux", win32: "windows" };
const archMap = { arm64: "arm64", x64: "x64" };
const platLabel = platMap[process.platform] || process.platform;
const archLabel = archMap[process.arch] || process.arch;
const ext = process.platform === "win32" ? ".exe" : "";
const binName = `philon-radar${ext}`;
const releaseBin = path.join(rootDir, "target", "release", binName);

if (!fs.existsSync(releaseBin)) {
  console.error(`Release CLI binary not found at ${releaseBin}. Run: cargo build --release -p philon-radar-cli --offline`);
  process.exit(1);
}

const bundleName = `philon-radar-${version}-${platLabel}-${archLabel}`;
const stageDir = path.join(outDir, bundleName);
fs.rmSync(stageDir, { recursive: true, force: true });
fs.mkdirSync(stageDir, { recursive: true });

// Stage ONLY the binary, README, and LICENSE (never context/, .local-review/, .env, keys, or SQLite DBs).
fs.copyFileSync(releaseBin, path.join(stageDir, binName));
if (process.platform !== "win32") {
  fs.chmodSync(path.join(stageDir, binName), 0o755);
}
fs.copyFileSync(path.join(rootDir, "README.md"), path.join(stageDir, "README.md"));
if (fs.existsSync(path.join(rootDir, "LICENSE"))) {
  fs.copyFileSync(path.join(rootDir, "LICENSE"), path.join(stageDir, "LICENSE"));
}

const archivePath = path.join(outDir, `${bundleName}.tar.gz`);
fs.rmSync(archivePath, { force: true });
execFileSync("tar", ["-czf", archivePath, "-C", outDir, bundleName], { stdio: "inherit" });

// Verify archive contents strictly exclude dev/sensitive files.
const listing = execFileSync("tar", ["-tzf", archivePath], { encoding: "utf8" })
  .trim()
  .split("\n")
  .filter(Boolean);

const forbiddenPatterns = [
  /(^|\/)context(\/|$)/,
  /(^|\/)\.local-review(\/|$)/,
  /(^|\/)prompts(\/|$)/,
  /(^|\/)\.env($|\.)/,
  /\.sqlite/,
  /\.pem$/,
  /\.key$/,
  /\.p12$/,
  /\.pfx$/,
];

for (const entry of listing) {
  for (const pat of forbiddenPatterns) {
    if (pat.test(entry)) {
      console.error(`Forbidden entry found in archive: ${entry}`);
      process.exit(1);
    }
  }
}

// Compute SHA-256 checksum.
const bytes = fs.readFileSync(archivePath);
const sha256 = crypto.createHash("sha256").update(bytes).digest("hex");
const shaPath = `${archivePath}.sha256`;
fs.writeFileSync(shaPath, `${sha256}  ${path.basename(archivePath)}\n`, "utf8");

// Clean-profile smoke test against the extracted archive binary.
const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "philon-radar-smoke-"));
try {
  execFileSync("tar", ["-xzf", archivePath, "-C", tmpDir], { stdio: "inherit" });
  const extractedBin = path.join(tmpDir, bundleName, binName);
  const versionRaw = execFileSync(extractedBin, ["version", "--json"], {
    encoding: "utf8",
    env: { PATH: process.env.PATH || "/usr/bin:/bin", HOME: tmpDir },
  });
  const versionObj = JSON.parse(versionRaw);
  if (!versionObj.version || !JSON.stringify(versionObj).includes("Phil On")) {
    console.error("Smoke test version --json missing expected version or attribution:", versionRaw);
    process.exit(1);
  }

  const scanRaw = execFileSync(extractedBin, ["demo", "scan", "--case", "B", "--format", "json"], {
    encoding: "utf8",
    env: { PATH: process.env.PATH || "/usr/bin:/bin", HOME: tmpDir },
  });
  const scanObj = JSON.parse(scanRaw);
  if (!scanObj.payload || !scanObj.schemaVersion) {
    console.error("Smoke test demo scan --case B missing payload/schemaVersion");
    process.exit(1);
  }

  console.log(
    JSON.stringify(
      {
        status: "ok",
        archive: path.relative(rootDir, archivePath),
        bytes: bytes.length,
        sha256,
        entries: listing,
        smokeVersion: versionObj.version,
        smokeSchemaVersion: scanObj.schemaVersion,
      },
      null,
      2,
    ),
  );
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
