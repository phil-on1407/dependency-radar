import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "../..");
const ALLOWED_CASES = new Set(["A", "B", "C", "D"]);

function runCli(args) {
  const bin = path.join(
    repoRoot,
    "target/debug",
    process.platform === "win32" ? "philon-radar.exe" : "philon-radar",
  );
  try {
    return execFileSync(bin, args, {
      cwd: repoRoot,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
  } catch (err) {
    // Exit code 3 is valid incomplete coverage (e.g. case D or B -> D) with JSON on stdout.
    if (err && typeof err === "object" && err.status === 3 && typeof err.stdout === "string") {
      return err.stdout;
    }
    throw err;
  }
}

/** Dev-only bridge invoking the local compiled Rust CLI binary with strict allowlisted args. */
export function localCliDemoPlugin() {
  return {
    name: "philon-radar-local-cli-demo",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (!req.url || !req.url.startsWith("/api/")) {
          next();
          return;
        }
        const url = new URL(req.url, "http://127.0.0.1");
        try {
          if (url.pathname === "/api/app-info") {
            res.setHeader("Content-Type", "application/json");
            res.end(runCli(["version", "--json"]));
            return;
          }
          if (url.pathname === "/api/demo/scan") {
            const caseId = (url.searchParams.get("case") ?? "").toUpperCase();
            if (!ALLOWED_CASES.has(caseId)) {
              res.statusCode = 400;
              res.end(JSON.stringify({ error: "Invalid demo case." }));
              return;
            }
            const args = ["demo", "scan", "--case", caseId, "--format", "json"];
            const retry = url.searchParams.get("retry");
            if (retry && /^[a-z0-9/@._-]+$/i.test(retry)) {
              args.push("--retry", retry);
            }
            res.setHeader("Content-Type", "application/json");
            res.end(runCli(args));
            return;
          }
          if (url.pathname === "/api/demo/compare") {
            const from = (url.searchParams.get("from") ?? "").toUpperCase();
            const to = (url.searchParams.get("to") ?? "").toUpperCase();
            if (!ALLOWED_CASES.has(from) || !ALLOWED_CASES.has(to)) {
              res.statusCode = 400;
              res.end(JSON.stringify({ error: "Invalid demo comparison cases." }));
              return;
            }
            res.setHeader("Content-Type", "application/json");
            res.end(runCli(["demo", "compare", "--from", from, "--to", to, "--format", "json"]));
            return;
          }
          res.statusCode = 404;
          res.end(JSON.stringify({ error: "Unknown dev bridge route." }));
        } catch (err) {
          res.statusCode = 500;
          res.end(
            JSON.stringify({
              error: err instanceof Error ? err.message : "Failed to run local CLI demo bridge.",
            }),
          );
        }
      });
    },
  };
}
