import { describe, expect, it } from "vitest";
import fullFixture from "../../../examples/protocol/full-scan.v1.json";
import incompleteFixture from "../../../examples/protocol/incomplete-scan.v1.json";
import {
  normalizeJson,
  parseProtocolEnvelope,
  ProtocolValidationError,
  type ScanReport,
  validateRelativePath,
} from "./protocol.js";

describe("protocol v1 contracts", () => {
  it("round-trips the full and incomplete scan fixtures without altering null semantics", () => {
    const fullRaw = JSON.stringify(fullFixture);
    const full = parseProtocolEnvelope<ScanReport>(fullRaw);
    expect(full.status).toBe("completed");
    expect(full.coverage.complete).toBe(true);
    expect(full.payload.counts.advisoryGroups).toBe(1);
    expect(normalizeJson(JSON.parse(JSON.stringify(full)))).toEqual(
      normalizeJson(fullFixture),
    );

    const incompleteRaw = JSON.stringify(incompleteFixture);
    const incomplete = parseProtocolEnvelope<ScanReport>(incompleteRaw);
    expect(incomplete.status).toBe("incomplete");
    expect(incomplete.coverage.complete).toBe(false);
    // Null counts must stay null, never coerced to 0.
    expect(incomplete.payload.counts.advisoryGroups).toBeNull();
    expect(incomplete.payload.counts.distinctAffectedVersions).toBeNull();
    // Lookup failure stays distinct from unavailable severity.
    expect(incomplete.coverage.failedCount).toBe(1);
    expect(incomplete.payload.findings[0]?.severity.state).toBe("unavailable");
    expect(normalizeJson(JSON.parse(JSON.stringify(incomplete)))).toEqual(
      normalizeJson(incompleteFixture),
    );
  });

  it("rejects unsupported protocol major versions", () => {
    const payload = JSON.stringify({
      schemaVersion: "2.0.0",
      requestId: "r1",
      scanId: "s1",
      status: "completed",
      coverage: {},
      payload: {},
      issues: [],
    });
    expect(() => parseProtocolEnvelope(payload)).toThrowError(
      /Unsupported protocol major version '2\.0\.0'/,
    );
  });

  it("rejects unsafe relative source paths", () => {
    expect(validateRelativePath("package-lock.json")).toBe("package-lock.json");
    for (const bad of ["", "/etc/passwd", "../secret", "C:\\temp", "\\\\host\\share", "a\\b", "a\0b"]) {
      expect(() => validateRelativePath(bad)).toThrowError(ProtocolValidationError);
    }
  });
});
