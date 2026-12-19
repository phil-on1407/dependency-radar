export const PROTOCOL_SCHEMA_VERSION = "1.0.0";
export const PROTOCOL_MAJOR = 1;

export type EnvelopeStatus =
  | "completed"
  | "incomplete"
  | "canceled"
  | "failed"
  | "unknown";

export type DiagnosticLevel = "info" | "warning" | "error" | "unknown";

export interface RelativeSourceLocation {
  readonly file: string;
  readonly line?: number | undefined;
  readonly column?: number | undefined;
  readonly locator?: string | undefined;
}

export interface DiagnosticIssue {
  readonly code: string;
  readonly level: DiagnosticLevel;
  readonly message: string;
  readonly location?: RelativeSourceLocation | undefined;
  readonly retryable: boolean;
}

export type ScanMode =
  | "demo_fixture"
  | "local_only"
  | "offline_index"
  | "authorized_online"
  | "unknown";

export type SourceFreshness =
  | "synthetic_fixture"
  | "fresh"
  | "stale"
  | "unavailable"
  | "not_requested"
  | "unknown";

export interface SourceStatus {
  readonly sourceId: string;
  readonly displayName: string;
  readonly revision?: string | undefined;
  readonly freshness: SourceFreshness;
  readonly updatedAt?: string | undefined;
  readonly isSample: boolean;
  readonly note?: string | undefined;
}

export type SourceClassification =
  | "public_registry"
  | "private_or_internal"
  | "local_path"
  | "git"
  | "unknown";

export type ResolvedVersion =
  | { readonly kind: "exact"; readonly value: string }
  | {
      readonly kind: "unresolved";
      readonly constraint?: string | undefined;
      readonly reason: string;
    };

export type LocalObservationStatus =
  | "matched"
  | "different"
  | "not_found_in_scope"
  | "unreadable"
  | "unchecked"
  | "unknown";

export interface LocalObservation {
  readonly installedVersion: string | null;
  readonly matchesLockfile: boolean | null;
  readonly status?: LocalObservationStatus | undefined;
  readonly observedName?: string | undefined;
  readonly observedLookupKey?: string | undefined;
  readonly observedAt: string;
  readonly sourceLocation: RelativeSourceLocation;
  readonly note?: string | undefined;
}

export interface Occurrence {
  readonly id: string;
  readonly relativeLocator: string;
  readonly workspace: string;
  readonly ecosystem: string;
  readonly originalName: string;
  readonly canonicalName: string;
  readonly version: ResolvedVersion;
  readonly sourceClassification: SourceClassification;
  readonly targetPlatform?: string | undefined;
  readonly observation?: LocalObservation | undefined;
  readonly isDev: boolean;
  readonly isOptional: boolean;
}

export type EdgeKind =
  | "runtime"
  | "dev"
  | "optional"
  | "peer"
  | "build"
  | "unknown";

export type EdgeConfidence = "exact" | "inferred" | "partial" | "unknown";

export type EdgeTarget =
  | { readonly kind: "occurrence"; readonly id: string }
  | { readonly kind: "unresolved"; readonly reason: string };

export interface DependencyEdge {
  readonly parentId: string;
  readonly target: EdgeTarget;
  readonly requestedName: string;
  readonly requestedRange: string;
  readonly kind: EdgeKind;
  readonly sourceLocation: RelativeSourceLocation;
  readonly confidence: EdgeConfidence;
}

export type SeverityValue =
  | {
      readonly state: "known";
      readonly scheme: string;
      readonly score?: number | undefined;
      readonly label?: string | undefined;
    }
  | { readonly state: "unavailable"; readonly reason: string };

export interface AdvisoryRangeEvent {
  readonly introduced?: string | undefined;
  readonly fixed?: string | undefined;
  readonly lastAffected?: string | undefined;
}

export interface AdvisoryRange {
  readonly type: string;
  readonly events: readonly AdvisoryRangeEvent[];
}

export interface AdvisoryAffected {
  readonly ecosystem: string;
  readonly packageName: string;
  readonly ranges: readonly AdvisoryRange[];
}

export interface AdvisoryReference {
  readonly type: string;
  readonly url: string;
}

export interface AdvisoryProvenance {
  readonly sourceId: string;
  readonly revision: string;
  readonly isSample: boolean;
  readonly freshness: SourceFreshness;
}

export interface Advisory {
  readonly id: string;
  readonly source: string;
  readonly aliases: readonly string[];
  readonly modified?: string | undefined;
  readonly withdrawn?: string | undefined;
  readonly summary: string;
  readonly affected: readonly AdvisoryAffected[];
  readonly severities: readonly SeverityValue[];
  readonly references: readonly AdvisoryReference[];
  readonly provenance: AdvisoryProvenance;
}

export type LookupCoverageStatus =
  | "checked"
  | "excluded"
  | "unsupported"
  | "unresolved"
  | "stale"
  | "failed"
  | "not_requested"
  | "unknown";

export interface QueryCoverageEntry {
  readonly queryKey: string;
  readonly ecosystem: string;
  readonly packageName: string;
  readonly version?: string | undefined;
  readonly status: LookupCoverageStatus;
  readonly reason?: string | undefined;
  readonly retryable: boolean;
  readonly lastKnownEvidence?: string | undefined;
}

export interface CoverageSummary {
  readonly scopeDescription: string;
  readonly denominator: number;
  readonly checkedCount: number;
  readonly failedCount: number;
  readonly unresolvedCount: number;
  readonly unsupportedCount: number;
  readonly excludedCount: number;
  readonly staleCount: number;
  readonly notRequestedCount: number;
  readonly complete: boolean;
  readonly entries: readonly QueryCoverageEntry[];
  readonly sources: readonly SourceStatus[];
}

export interface DependencyPath {
  readonly routeId: string;
  readonly directParent: string;
  readonly effectiveScope: EdgeKind;
  readonly steps: readonly string[];
  readonly occurrenceIds: readonly string[];
  readonly truncated: boolean;
}

export type EvidenceState =
  | "affected"
  | "clean_verified"
  | "unverified"
  | "not_requested"
  | "unknown";

export type ReviewStatus =
  | "open"
  | "investigating"
  | "accepted_risk"
  | "deferred"
  | "unknown";

export type LocalInstallationState =
  | "not_checked"
  | "matches_lockfile"
  | "drift_detected"
  | "missing"
  | "unknown";

export interface PatchCandidate {
  readonly directParent: string;
  readonly packageName: string;
  readonly targetVersion: string;
  readonly isEstimate: boolean;
  readonly note?: string | undefined;
}

export interface Finding {
  readonly id: string;
  readonly projectKey: string;
  readonly ecosystem: string;
  readonly canonicalPackage: string;
  readonly advisoryId: string;
  readonly aliases: readonly string[];
  readonly affectedVersions: readonly string[];
  readonly affectedOccurrenceIds: readonly string[];
  readonly affectedPaths: readonly DependencyPath[];
  readonly unknownPaths: readonly DependencyPath[];
  readonly pathCountIsLowerBound: boolean;
  readonly evidenceState: EvidenceState;
  readonly severity: SeverityValue;
  readonly patchCandidates: readonly PatchCandidate[];
  readonly unknowns: readonly string[];
  readonly reviewStatus: ReviewStatus;
  readonly localInstallationState: LocalInstallationState;
}

export interface ScanCounts {
  readonly advisoryGroups: number | null;
  readonly distinctAffectedVersions: number | null;
  readonly physicalOccurrences: number;
  readonly logicalRoutes: number;
  readonly affectedOccurrences: number;
  readonly affectedRoutes: number;
  readonly unknownRoutes: number;
  readonly pathCountIsLowerBound: boolean;
}

export interface ScanMetadata {
  readonly projectKey: string;
  readonly projectName: string;
  readonly scopeDescription: string;
  readonly lockfileHashes: Readonly<Record<string, string>>;
  readonly parserVersion: string;
  readonly startedAt: string;
  readonly endedAt: string;
  readonly mode: ScanMode;
  readonly isSample: boolean;
  readonly canceled: boolean;
}

export interface ScanReport {
  readonly scan: ScanMetadata;
  readonly counts: ScanCounts;
  readonly occurrences: readonly Occurrence[];
  readonly edges: readonly DependencyEdge[];
  readonly advisories: readonly Advisory[];
  readonly findings: readonly Finding[];
}

export type ComparisonOutcome =
  | "remaining"
  | "resolved_in_lockfile"
  | "unverified"
  | "introduced"
  | "withdrawn"
  | "scope_changed"
  | "no_applicable_findings"
  | "unknown";

export type ComparisonChangeCause =
  | "newly_installed"
  | "newly_disclosed"
  | "moved_package"
  | "removed_workspace"
  | "lockfile_updated"
  | "source_outage"
  | "scope_changed"
  | "advisory_withdrawn"
  | "unknown";

export interface ComparisonGroup {
  readonly ecosystem: string;
  readonly canonicalPackage: string;
  readonly advisoryId: string;
  readonly aliases: readonly string[];
  readonly outcome: ComparisonOutcome;
  readonly baselineAffectedRoutes: readonly string[];
  readonly targetAffectedRoutes: readonly string[];
  readonly resolvedRoutes: readonly string[];
  readonly introducedRoutes: readonly string[];
  readonly targetUnknownRoutes: readonly string[];
  readonly reason: string;
  readonly changeCause?: ComparisonChangeCause | undefined;
  readonly baselinePaths?: readonly DependencyPath[] | undefined;
  readonly targetPaths?: readonly DependencyPath[] | undefined;
  readonly withdrawnReason?: string | undefined;
}

export interface ComparisonReport {
  readonly baselineScanId: string;
  readonly targetScanId: string;
  readonly baselineLabel: string;
  readonly targetLabel: string;
  readonly equivalentScope: boolean;
  readonly sourceRevisions: Readonly<Record<string, string>>;
  readonly overallOutcome: ComparisonOutcome;
  readonly groups: readonly ComparisonGroup[];
  readonly sourceChanges: readonly string[];
  readonly localDriftNotes: readonly string[];
}

export type ProgressStage =
  | "discovering"
  | "parsing"
  | "resolving"
  | "querying_advisories"
  | "analyzing"
  | "persisting"
  | "completed"
  | "canceled"
  | "unknown";

export interface ProgressEvent {
  readonly schemaVersion: string;
  readonly requestId: string;
  readonly scanId: string;
  readonly sequence: number;
  readonly stage: ProgressStage;
  readonly completed: number;
  readonly total?: number | undefined;
  readonly message: string;
}

export interface ProtocolEnvelope<T> {
  readonly schemaVersion: string;
  readonly requestId: string;
  readonly scanId: string;
  readonly status: EnvelopeStatus;
  readonly coverage: CoverageSummary;
  readonly payload: T;
  readonly issues: readonly DiagnosticIssue[];
}

export class ProtocolValidationError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "ProtocolValidationError";
  }
}

export function validateRelativePath(path: string): string {
  if (path.length === 0) {
    throw new ProtocolValidationError("Invalid relative source path: path must not be empty");
  }
  if (path.includes("\0")) {
    throw new ProtocolValidationError(
      `Invalid relative source path '${path}': NUL bytes are forbidden`,
    );
  }
  if (path.startsWith("/") || path.startsWith("\\")) {
    throw new ProtocolValidationError(
      `Invalid relative source path '${path}': absolute and UNC paths are forbidden`,
    );
  }
  if (/^[A-Za-z]:/.test(path)) {
    throw new ProtocolValidationError(
      `Invalid relative source path '${path}': drive-letter paths are forbidden`,
    );
  }
  if (path.includes("\\")) {
    throw new ProtocolValidationError(
      `Invalid relative source path '${path}': use POSIX forward slashes only`,
    );
  }
  if (path.split("/").some((segment) => segment === "..")) {
    throw new ProtocolValidationError(
      `Invalid relative source path '${path}': parent traversal ('..') is forbidden`,
    );
  }
  return path;
}

export function validateSchemaVersion(version: string): string {
  const match = /^(\d+)\.(\d+)\.(\d+)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/.exec(version);
  if (!match) {
    throw new ProtocolValidationError(
      `Invalid schema version '${version}': expected MAJOR.MINOR.PATCH`,
    );
  }
  const major = Number(match[1]);
  if (major !== PROTOCOL_MAJOR) {
    throw new ProtocolValidationError(
      `Unsupported protocol major version '${version}' (supported major: ${PROTOCOL_MAJOR})`,
    );
  }
  return version;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseProtocolEnvelope<T>(raw: string): ProtocolEnvelope<T> {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (err) {
    throw new ProtocolValidationError(
      `Invalid JSON payload: ${err instanceof Error ? err.message : String(err)}`,
    );
  }
  if (!isRecord(parsed)) {
    throw new ProtocolValidationError("Protocol envelope must be a JSON object");
  }
  if (typeof parsed["schemaVersion"] !== "string") {
    throw new ProtocolValidationError("Protocol envelope is missing string field 'schemaVersion'");
  }
  validateSchemaVersion(parsed["schemaVersion"]);

  for (const required of ["requestId", "scanId", "status", "coverage", "payload", "issues"]) {
    if (!(required in parsed)) {
      throw new ProtocolValidationError(`Protocol envelope is missing required field '${required}'`);
    }
  }
  const issues = parsed["issues"];
  if (!Array.isArray(issues)) {
    throw new ProtocolValidationError("Protocol envelope field 'issues' must be an array");
  }
  for (const issue of issues) {
    if (isRecord(issue) && isRecord(issue["location"]) && typeof issue["location"]["file"] === "string") {
      validateRelativePath(issue["location"]["file"]);
    }
  }

  return parsed as unknown as ProtocolEnvelope<T>;
}

/** Recursively sorts object keys for deterministic JSON comparison across languages. */
export function normalizeJson(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(normalizeJson);
  }
  if (isRecord(value)) {
    const out: Record<string, unknown> = {};
    for (const key of Object.keys(value).sort()) {
      const entry = value[key];
      if (entry !== undefined) {
        out[key] = normalizeJson(entry);
      }
    }
    return out;
  }
  return value;
}
