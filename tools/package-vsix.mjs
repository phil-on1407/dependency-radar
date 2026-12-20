#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {output as outDir, binaries, arch, platform, windowsTar, verifyPackage} from "./packaging.mjs";

const rootDir = path.resolve(import.meta.dirname, "..");
const vscodeDir = path.join(rootDir, "apps", "vscode");
const pkg = JSON.parse(fs.readFileSync(path.join(vscodeDir, "package.json"), "utf8"));
const version = pkg.version;

const target = `${platform}-${arch}`;
const ext = platform === "win32" ? ".exe" : "";
const binName = `philon-radar${ext}`;
const cliBin = path.join(binaries,binName);

if (!fs.existsSync(cliBin)) {
  console.error(`Release CLI binary missing at ${cliBin}. Run: cargo build --release -p philon-radar-cli --offline`);
  process.exit(1);
}

// Compile extension TS cleanly without *.test.js leaking into VSIX.
execFileSync("node", [path.join(rootDir, "node_modules", "typescript", "bin", "tsc"), "-p", path.join(vscodeDir, "tsconfig.json")], {
  stdio: "inherit",
});

const stageRoot = path.join(outDir, `vsix-stage-${target}`);
const extStage = path.join(stageRoot, "extension");
fs.rmSync(stageRoot, { recursive: true, force: true });
fs.mkdirSync(path.join(extStage, "dist"), { recursive: true });
fs.mkdirSync(path.join(extStage, "resources"), { recursive: true });
fs.mkdirSync(path.join(extStage, "bin", target), { recursive: true });

// Stage extension manifest, docs, license, icon, and compiled runtime JS (exclude tests).
fs.copyFileSync(path.join(vscodeDir, "package.json"), path.join(extStage, "package.json"));
fs.copyFileSync(path.join(vscodeDir, "README.md"), path.join(extStage, "README.md"));
for (const file of ["LICENSE","NOTICE"]) {
  fs.copyFileSync(path.join(rootDir,file),path.join(extStage,file));
}
fs.copyFileSync(path.join(vscodeDir, "resources", "icon.svg"), path.join(extStage, "resources", "icon.svg"));

for (const file of ["cli-bridge.js","editor-assistant.js","extension.js","main.js","views.js","vscode-api.js"]) {
  fs.copyFileSync(path.join(vscodeDir, "dist", file), path.join(extStage, "dist", file));
}

fs.copyFileSync(path.join(outDir, "THIRD-PARTY.md"), path.join(extStage, "THIRD-PARTY.md"));
fs.copyFileSync(path.join(vscodeDir, "resources", "radar.png"), path.join(extStage, "resources", "radar.png"));
const stagedBin = path.join(extStage, "bin", target, binName);
fs.copyFileSync(cliBin, stagedBin);
if (platform !== "win32") {
  fs.chmodSync(stagedBin, 0o755);
}

const vsixTargetMap = {
  "darwin-arm64": "darwin-arm64",
  "darwin-x64": "darwin-x64",
  "linux-x64": "linux-x64",
  "win32-x64": "win32-x64",
};
const vsixTarget = vsixTargetMap[target] || target;

fs.writeFileSync(
  path.join(stageRoot, "[Content_Types].xml"),
  `<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension=".json" ContentType="application/json"/>
  <Default Extension=".js" ContentType="application/javascript"/>
  <Default Extension=".md" ContentType="text/markdown"/>
  <Default Extension=".png" ContentType="image/png"/>
  <Default Extension=".svg" ContentType="image/svg+xml"/>
  <Default Extension=".vsixmanifest" ContentType="text/xml"/>
  <Default Extension=".xml" ContentType="text/xml"/>
  <Override PartName="/extension/NOTICE" ContentType="text/plain"/>
  <Override PartName="/extension/LICENSE" ContentType="text/plain"/>
</Types>
`,
  "utf8",
);

fs.writeFileSync(
  path.join(stageRoot, "extension.vsixmanifest"),
  `<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="en-US" Id="${pkg.name}" Version="${version}" Publisher="${pkg.publisher}" TargetPlatform="${vsixTarget}"/>
    <DisplayName>${pkg.displayName}</DisplayName>
    <Description xml:space="preserve">${pkg.description}</Description>
    <Categories>Security,Other</Categories>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="${pkg.engines.vscode}"/>
      <Property Id="Microsoft.VisualStudio.Services.Links.Source" Value="https://philon.net"/>
      <Property Id="Microsoft.VisualStudio.Services.Links.Support" Value="https://ko-fi.com/philon1988"/>
    </Properties>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code"/>
  </Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE" Addressable="true"/>
  </Assets>
</PackageManifest>
`,
  "utf8",
);

const vsixPath = path.join(outDir, `philon-radar-${version}-${vsixTarget}.vsix`);
fs.rmSync(vsixPath, { force: true });
const files=["[Content_Types].xml","extension.vsixmanifest","extension"];
if(windowsTar){
  const archive=vsixPath+".zip";
  execFileSync(windowsTar,["-acf",archive,...files],{cwd:stageRoot,stdio:"inherit"});
  fs.renameSync(archive,vsixPath);
}else execFileSync("zip", ["-X", "-r", vsixPath, ...files], {
  cwd: stageRoot,
  stdio: "inherit",
});

// Verify VSIX inventory strictly excludes dev/test/sensitive files.
const entries = execFileSync(windowsTar??"unzip", [windowsTar?"-tf":"-Z1", vsixPath], { encoding: "utf8" })
  .trim()
  .split("\n")
  .filter(Boolean);

const forbidden = [
  /\.test\.js$/,
  /(^|\/)context(\/|$)/,
  /(^|\/)\.local-review(\/|$)/,
  /(^|\/)prompts(\/|$)/,
  /(^|\/)\.env($|\.)/,
  /\.sqlite/,
  /\.pem$/,
  /\.key$/,
];
for (const entry of entries) {
  for (const pat of forbidden) {
    if (pat.test(entry)) {
      console.error(`Forbidden entry in VSIX: ${entry}`);
      process.exit(1);
    }
  }
}

const bytes = fs.readFileSync(vsixPath);
const sha256 = crypto.createHash("sha256").update(bytes).digest("hex");
fs.writeFileSync(`${vsixPath}.sha256`, `${sha256}  ${path.basename(vsixPath)}\n`, "utf8");

// Clean-profile smoke test against the bundled CLI extracted from the VSIX.
const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "philon-radar-vsix-smoke-"));
try {
  execFileSync(windowsTar??"unzip", windowsTar?["-xf",vsixPath,"-C",tmpDir]:["-q", vsixPath, "-d", tmpDir], { stdio: "inherit" });
  const extractedBin = path.join(tmpDir, "extension", "bin", target, binName);
  verifyPackage(path.join(tmpDir,"extension"),extractedBin);
  if (platform !== "win32") fs.chmodSync(extractedBin, 0o755);
  const verJson = JSON.parse(
    execFileSync(extractedBin, ["version", "--json"], {
      encoding: "utf8",
      env: { PATH: "/usr/bin:/bin", HOME: tmpDir },
    }),
  );
  if (verJson.version !== version || verJson.protocolMajor !== 1 || verJson.brand?.creator !== "Phil On") {
    throw new Error("VSIX bundled binary handshake mismatch");
  }
  const scanJson = JSON.parse(
    execFileSync(extractedBin, ["demo", "scan", "--case", "B", "--format", "json"], {
      cwd: rootDir,
      encoding: "utf8",
      env: { PATH: "/usr/bin:/bin", HOME: tmpDir },
    }),
  );
  if (scanJson.schemaVersion !== "1.0.0") {
    throw new Error("VSIX bundled binary demo scan mismatch");
  }

  console.log(
    JSON.stringify(
      {
        status: "ok",
        vsix: path.relative(rootDir, vsixPath),
        bytes: bytes.length,
        sha256,
        entryCount: entries.length,
        entries,
        smokeVersion: verJson.version,
        smokeProtocol: verJson.protocolSchemaVersion,
      },
      null,
      2,
    ),
  );
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
