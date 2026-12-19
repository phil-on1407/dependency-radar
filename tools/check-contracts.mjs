// Verifies that exported protocol JSON Schema and golden fixtures match Rust definitions.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

const res = spawnSync(
  "cargo",
  ["run", "--quiet", "--offline", "-p", "philon-radar-core", "--bin", "export-schema", "--", "--check"],
  { cwd: root, stdio: "inherit" },
);

if (res.status !== 0) {
  console.error("Contract check failed. Regenerate with: cargo run -p philon-radar-core --bin export-schema");
  process.exit(res.status ?? 1);
}

for (const rel of [
  "packages/contracts/schemas/protocol-v1.schema.json",
  "examples/protocol/full-scan.v1.json",
  "examples/protocol/incomplete-scan.v1.json",
]) {
  const full = path.join(root, rel);
  JSON.parse(fs.readFileSync(full, "utf8"));
}

console.log("OK: protocol v1 schema and golden fixtures match Rust source.");
