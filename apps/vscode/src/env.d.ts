// Minimal ambient declarations for offline compilation with zero @types/* downloads.
declare module "node:child_process" {
  export interface SpawnOptions {
    cwd?: string;
    env?: Record<string, string | undefined>;
    shell?: boolean;
    stdio?: "pipe" | ["ignore", "pipe", "pipe"];
  }
  export interface ReadableStreamLike {
    on(event: "data", listener: (chunk: Uint8Array | string) => void): this;
    on(event: "end", listener: () => void): this;
  }
  export interface ChildProcessLike {
    stdin: { end(data:string):void; on(event:"error",listener:()=>void):void } | null;
    stdout: ReadableStreamLike | null;
    stderr: ReadableStreamLike | null;
    kill(signal?: string): boolean;
    on(event: "error", listener: (err: Error) => void): this;
    on(event: "close", listener: (code: number | null) => void): this;
  }
  export function spawn(command: string, args: readonly string[], options?: SpawnOptions): ChildProcessLike;
}

declare module "node:fs" {
  export function existsSync(p: string): boolean;
  export function statSync(p: string): { isFile(): boolean; mode: number };
  export function mkdtempSync(prefix: string): string;
  export function mkdirSync(p: string, opts?: { recursive?: boolean }): void;
  export function writeFileSync(p: string, data: string, encoding?: string): void;
  export function chmodSync(p: string, mode: number): void;
  export function rmSync(p: string, opts?: { recursive?: boolean; force?: boolean }): void;
  export function copyFileSync(src: string, dest: string): void;
}

declare module "node:path" {
  export function join(...segments: string[]): string;
  export function resolve(...segments: string[]): string;
  export function dirname(p: string): string;
  export function relative(from: string, to: string): string;
  export function isAbsolute(p: string): boolean;
  export function normalize(p: string): string;
  export const sep: string;
}

declare module "node:os" {
  export function tmpdir(): string;
}

declare module "node:crypto" {
  export function randomBytes(size: number): { toString(encoding: "hex" | "base64"): string };
  export function createHash(alg: string): {
    update(data: string): { digest(encoding: "hex"): string };
  };
}

declare module "node:test" {
  export function describe(name: string, fn: () => void | Promise<void>): void;
  export function it(name: string, fn: () => void | Promise<void>): void;
}

declare module "node:assert/strict" {
  export function equal<T>(actual: T, expected: T, message?: string): void;
  export function deepEqual<T>(actual: T, expected: T, message?: string): void;
  export function ok(value: unknown, message?: string): asserts value;
  export function match(value: string, regexp: RegExp, message?: string): void;
  export function rejects(fn: () => Promise<unknown>, err?: RegExp | { new (...args: never[]): Error }): Promise<void>;
  export function throws(fn: () => unknown, err?: RegExp | { new (...args: never[]): Error }): void;
}

declare const process: {
  platform: string;
  arch: string;
  execPath: string;
  cwd(): string;
  env: Record<string, string | undefined>;
};

declare const Buffer: {
  from(input: Uint8Array | string, encoding?: string): Uint8Array;
  concat(list: Uint8Array[]): Uint8Array;
  byteLength(input: string, encoding?: string): number;
};

interface TextDecoder {
  decode(input: Uint8Array): string;
}
declare const TextDecoder: {
  new (label?: string): TextDecoder;
};

declare function setTimeout(fn: () => void, ms: number): unknown;
declare function clearTimeout(id: unknown): void;

interface AbortSignal {
  readonly aborted: boolean;
  addEventListener(type: "abort", listener: () => void, options?: { once?: boolean }): void;
  removeEventListener(type: "abort", listener: () => void): void;
}

declare class AbortController {
  readonly signal: AbortSignal;
  abort(): void;
}
