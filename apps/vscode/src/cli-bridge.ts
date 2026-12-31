import { spawn, type ChildProcessLike } from "node:child_process";
import { existsSync, statSync } from "node:fs";
import { join, resolve } from "node:path";

export const SUPPORTED_PROTOCOL_MAJOR = 1;
export const MAX_STDIO_BYTES = 8 * 1024 * 1024;
export const DEFAULT_TIMEOUT_MS = 30_000;

export interface HandshakeInfo {
  version: string;
  protocolMajor: number;
  protocolSchemaVersion: string;
  localOnlyDefault: boolean;
  brand: {
    displayName: string;
    namespace: string;
    creator: string;
    creatorUrl: string;
    supportUrl: string;
  };
}

export interface ProtocolEnvelopeLike<T = Record<string, unknown>> {
  schemaVersion: string;
  requestId?: string;
  scanId?: string;
  status: string;
  coverage: {
    complete: boolean;
    denominator: number;
    checkedCount: number;
    sources?: Array<{sourceId:string;displayName:string;freshness:string;updatedAt?:string}>;
    failedCount?: number;
    notRequestedCount?: number;
    [k: string]: unknown;
  };
  payload: T;
  issues?: Array<{ code: string; level: string; message: string; location?: { file: string; line?: number }; [k: string]: unknown }>;
}

export class MissingBundledCliError extends Error {
  readonly platform: string;
  readonly arch: string;
  readonly expectedPath: string;

  constructor(platform: string, arch: string, expectedPath: string, reason: string) {
    super(
      `Bundled Dependency Radar CLI unavailable for ${platform}-${arch} (expected ${expectedPath}): ${reason}. Install the matching platform VSIX or build the CLI from source.`,
    );
    this.name = "MissingBundledCliError";
    this.platform = platform;
    this.arch = arch;
    this.expectedPath = expectedPath;
  }
}

export class ProtocolMismatchError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "ProtocolMismatchError";
  }
}

export class WorkspaceTrustError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "WorkspaceTrustError";
  }
}

export function cliFilename(platform:string=process.platform):string {
  return platform==="win32" ? "philon-radar.exe" : "philon-radar";
}

const SUPPORTED_TARGETS = new Set([
  "darwin-arm64",
  "darwin-x64",
  "linux-x64",
  "win32-x64",
]);

/**
 * Resolves the platform-specific bundled CLI strictly inside `extensionDir/bin/<platform>-<arch>/`.
 * NEVER searches PATH or the scanned workspace folder, eliminating executable shadowing risks.
 */
export function resolveBundledCliPath(
  extensionDir: string,
  platform: string = process.platform,
  arch: string = process.arch,
): string {
  const target = `${platform}-${arch}`;
  const binaryName = cliFilename(platform);
  const expectedPath = join(resolve(extensionDir), "bin", target, binaryName);

  if (!SUPPORTED_TARGETS.has(target)) {
    throw new MissingBundledCliError(platform, arch, expectedPath, "unsupported platform or architecture");
  }
  if (!existsSync(expectedPath)) {
    throw new MissingBundledCliError(platform, arch, expectedPath, "bundled binary not found");
  }
  const st = statSync(expectedPath);
  if (!st.isFile()) {
    throw new MissingBundledCliError(platform, arch, expectedPath, "path is not a regular file");
  }
  return expectedPath;
}

export interface RunCommandOptions {
  stdin?:string;
  cwd?: string;
  timeoutMs?: number;
  maxStdioBytes?: number;
  signal?: AbortSignal;
  workspaceTrusted?: boolean;
  requiresTrust?: boolean;
  extraArgsBeforeBinary?: readonly string[];
}

export class CliBridge {
  private readonly binaryPath: string;
  private readonly activeChildren = new Set<ChildProcessLike>();
  private disposed = false;

  constructor(binaryPath: string) {
    this.binaryPath = binaryPath;
  }

  getBinaryPath(): string {
    return this.binaryPath;
  }

  async runRaw(args: readonly string[], options: RunCommandOptions = {}): Promise<{ stdout: string; stderr: string; exitCode: number }> {
    if (this.disposed) {
      throw new Error("Dependency Radar CLI bridge has been disposed.");
    }
    if (options.requiresTrust && options.workspaceTrusted === false) {
      throw new WorkspaceTrustError(
        "Workspace is not trusted. Grant Workspace Trust before scanning local project files.",
      );
    }
    if (options.signal?.aborted) {
      throw new Error("CLI command was canceled before start.");
    }

    // Defensive check: reject obvious secret flags on argv.
    for (const arg of args) {
      if (/^--(api-key|token|secret)=/i.test(arg)) {
        throw new Error("Passing credentials via CLI arguments is forbidden.");
      }
    }

    const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
    const maxBytes = options.maxStdioBytes ?? MAX_STDIO_BYTES;
    const fullArgs = [...(options.extraArgsBeforeBinary ?? []), ...args];

    return new Promise((resolvePromise, rejectPromise) => {
      let settled = false;
      let stdoutBytes = 0;
      let stderrBytes = 0;
      const stdoutChunks: Uint8Array[] = [];
      const stderrChunks: Uint8Array[] = [];

      const child = spawn(this.binaryPath, fullArgs, {
        ...(options.cwd !== undefined ? { cwd: options.cwd } : {}),
        shell: false,
        stdio: options.stdin===undefined ? ["ignore", "pipe", "pipe"] : "pipe",
        env: {
          PATH: "/usr/bin:/bin",
          HOME: process.env["HOME"] ?? "",
        },
      });
      this.activeChildren.add(child);

      const finishError = (err: Error) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        if (options.signal) options.signal.removeEventListener("abort", onAbort);
        this.activeChildren.delete(child);
        try {
          child.kill("SIGTERM");
        } catch {
          // Process may have already exited.
        }
        rejectPromise(err);
      };

      const onAbort = () => {
        finishError(new Error("CLI command was canceled."));
      };
      if (options.signal) {
        options.signal.addEventListener("abort", onAbort, { once: true });
      }

      const timer = setTimeout(() => {
        finishError(new Error(`CLI command timed out after ${timeoutMs} ms.`));
      }, timeoutMs);

      const decoder = new TextDecoder("utf-8");

      child.stdout?.on("data", (chunk) => {
        const buf = typeof chunk === "string" ? Buffer.from(chunk, "utf8") : chunk;
        stdoutBytes += buf.byteLength;
        if (stdoutBytes > maxBytes) {
          finishError(new Error(`CLI stdout exceeded limit (${maxBytes} bytes).`));
          return;
        }
        stdoutChunks.push(buf);
      });

      child.stderr?.on("data", (chunk) => {
        const buf = typeof chunk === "string" ? Buffer.from(chunk, "utf8") : chunk;
        stderrBytes += buf.byteLength;
        if (stderrBytes > maxBytes) {
          finishError(new Error(`CLI stderr exceeded limit (${maxBytes} bytes).`));
          return;
        }
        stderrChunks.push(buf);
      });

      if(options.stdin!==undefined){
        child.stdin?.on("error",()=>finishError(new Error("Could not deliver the private CLI request.")));
        child.stdin?.end(options.stdin);
      }
      child.on("error", (err) => {
        finishError(new Error(`Failed to execute bundled CLI: ${err.message}`));
      });

      child.on("close", (code) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        if (options.signal) options.signal.removeEventListener("abort", onAbort);
        this.activeChildren.delete(child);
        const stdout = decoder.decode(Buffer.concat(stdoutChunks));
        const stderr = decoder.decode(Buffer.concat(stderrChunks));
        resolvePromise({ stdout, stderr, exitCode: code ?? 1 });
      });
    });
  }

  async handshake(): Promise<HandshakeInfo> {
    const res = await this.runRaw(["version", "--json"], { requiresTrust: false });
    if (res.exitCode !== 0) {
      throw new ProtocolMismatchError(`CLI version check failed (exit ${res.exitCode}): ${res.stderr.trim()}`);
    }
    let parsed: unknown;
    try {
      parsed = JSON.parse(res.stdout);
    } catch {
      throw new ProtocolMismatchError("CLI version --json returned malformed JSON.");
    }
    const info = parsed as Partial<HandshakeInfo>;
    if (typeof info.protocolMajor !== "number" || info.protocolMajor !== SUPPORTED_PROTOCOL_MAJOR) {
      throw new ProtocolMismatchError(
        `Unsupported protocol major version: ${String(info.protocolMajor)} (expected ${SUPPORTED_PROTOCOL_MAJOR}).`,
      );
    }
    if (!info.version || !info.brand?.creator) {
      throw new ProtocolMismatchError("CLI version response missing required version or brand fields.");
    }
    return info as HandshakeInfo;
  }

  async runEnvelope<T = Record<string, unknown>>(
    args: readonly string[],
    options: RunCommandOptions = {},
  ): Promise<ProtocolEnvelopeLike<T>> {
    const res = await this.runRaw(args, options);
    let parsed: unknown;
    try {
      parsed = JSON.parse(res.stdout);
    } catch {
      throw new ProtocolMismatchError(
        `CLI returned malformed or truncated JSON (exit ${res.exitCode}): ${res.stderr.trim().slice(0, 200)}`,
      );
    }
    const env = parsed as Partial<ProtocolEnvelopeLike<T>>;
    if (!env.schemaVersion || !env.status || !env.coverage || !env.payload) {
      throw new ProtocolMismatchError("CLI JSON output does not match ProtocolEnvelope v1.");
    }
    if (!env.schemaVersion.startsWith(`${SUPPORTED_PROTOCOL_MAJOR}.`)) {
      throw new ProtocolMismatchError(`Unsupported envelope schemaVersion: ${env.schemaVersion}`);
    }
    return env as ProtocolEnvelopeLike<T>;
  }

  dispose(): void {
    this.disposed = true;
    for (const child of this.activeChildren) {
      try {
        child.kill("SIGTERM");
      } catch {
        // Ignore already exited child.
      }
    }
    this.activeChildren.clear();
  }
}
