import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "../..");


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
export function localCliInfoPlugin() {
  return {
    name: "philon-radar-local-cli-info",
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
          res.statusCode = 404;
          res.end(JSON.stringify({ error: "Unknown dev bridge route." }));
        } catch (err) {
          res.statusCode = 500;
          res.end(
            JSON.stringify({
              error: err instanceof Error ? err.message : "Failed to run local CLI version check.",
            }),
          );
        }
      });
    },
  };
}
