use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::decisions::ReviewDecision;
use crate::explain::filter_safe_https_references;
use crate::model::{ComparisonReport, CoverageSummary, EvidenceState, ScanReport};
use crate::protocol::PROTOCOL_SCHEMA_VERSION;

#[derive(Debug, Error)]
pub enum ReportError {
    #[error("Export destination must reside outside the scanned target repository by default.")]
    DestinationInsideTarget,
    #[error("Export destination already exists. Confirm overwrite before replacing it.")]
    DestinationExists,
    #[error("Export was canceled before writing the file.")]
    Canceled,
    #[error("I/O error writing report: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportFormat {
    Json,
    Markdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportExportOptions {
    pub format: ReportFormat,
    pub scope_label: String,
    pub include_relative_paths: bool,
    pub include_decisions: bool,
    pub include_comparison: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableFindingSummary {
    pub advisory_id: String,
    pub package_name: String,
    pub versions: Vec<String>,
    pub technical_status: String,
    pub path_count: usize,
    pub direct_parents: Vec<String>,
    pub relative_paths: Vec<String>,
    pub validated_references: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableExceptionSummary {
    pub finding_id: String,
    pub ecosystem: String,
    pub state: crate::EffectiveDecisionState,
    pub advisory_id: String,
    pub package_name: String,
    pub package_version: String,
    pub workspace: String,
    pub status: String,
    pub expires_at: Option<String>,
    pub revoked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableReport {
    pub schema_version: String,
    pub methodology: String,
    pub selected_scope: String,
    pub is_sample: bool,
    pub coverage_complete: bool,
    pub checked_count: u64,
    pub denominator: u64,
    pub findings: Vec<PortableFindingSummary>,
    pub unknowns: Vec<String>,
    pub change_history: Vec<String>,
    pub source_freshness: Vec<String>,
    pub recommended_actions: Vec<String>,
    pub exception_policy: Vec<PortableExceptionSummary>,
    pub omissions: Vec<String>,
}

/// Scrubs absolute host paths and common API/secret token patterns from exported text.
pub fn redact_sensitive_text(input: &str) -> String {
    let mut out = Vec::new();
    for token in input.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        let is_path = token.starts_with("/Users/")
            || token.starts_with("/home/")
            || token.starts_with("/private/var/")
            || token.starts_with("C:\\")
            || token.starts_with("c:\\");
        let is_secret = token.starts_with("sk-")
            || token.starts_with("ghp_")
            || token.starts_with("gho_")
            || token.starts_with("AIza")
            || token.starts_with("AKIA")
            || lower == "bearer"
            || lower.contains("token=")
            || lower.contains("apikey=");
        if is_path || is_secret {
            out.push("[REDACTED]");
        } else {
            out.push(token);
        }
    }
    out.join(" ")
}

/// Escapes hostile characters for safe Markdown table cells (pipes, HTML markup, backticks, newlines).
pub fn escape_markdown_cell(input: &str) -> String {
    redact_sensitive_text(input)
        .replace(['\r','\n'], " ")
        .replace('|', "\\|")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('`', "\\`")
}

/// Match the exact workspace/version pair on a single path, never their cross product.
pub fn review_summaries(report:&ScanReport, decisions:&[ReviewDecision]) -> Vec<PortableExceptionSummary> {
    let mut rows=Vec::new();
    if decisions.is_empty(){return rows;}
    let now=chrono::Utc::now().to_rfc3339();
    let copies:std::collections::HashMap<_,_>=report.occurrences.iter().map(|o|(&o.id,o)).collect();
    for d in decisions {
        let scope=&d.scope;
        for f in &report.findings {
            if f.project_key!=scope.project_key || f.ecosystem!=scope.ecosystem || f.canonical_package!=scope.canonical_package
                || f.advisory_id!=scope.advisory_id || !f.affected_versions.contains(&scope.package_version){continue;}
            let matches=|root:&String,leaf:&String| {
                copies.get(root).is_some_and(|o|o.workspace==scope.workspace) &&
                copies.get(leaf).is_some_and(|o|o.version.exact_value()==Some(scope.package_version.as_str()))
            };
            let applies=if f.affected_paths.is_empty(){
                f.affected_occurrence_ids.iter().any(|id|matches(id,id))
            }else{
                f.affected_paths.iter().any(|p|p.occurrence_ids.first().zip(p.occurrence_ids.last()).is_some_and(|(a,b)|matches(a,b)))
            };
            if !applies {continue;}
            rows.push(PortableExceptionSummary{
                finding_id:f.id.clone(), ecosystem:scope.ecosystem.clone(),
                state:crate::evaluate_decision(d,f,&scope.workspace,&now),
                advisory_id:redact_sensitive_text(&scope.advisory_id),
                package_name:redact_sensitive_text(&scope.canonical_package),
                package_version:redact_sensitive_text(&scope.package_version),
                workspace:redact_sensitive_text(&scope.workspace),
                status:format!("{:?}",d.status),
                expires_at:d.expires_at.clone(),revoked:d.revoked_at.is_some()
            });
        }
    }
    rows
}

/// Builds a default-redacted portable report containing zero raw payloads, keys, or absolute host roots.
pub fn build_portable_report(
    report: &ScanReport,
    coverage: &CoverageSummary,
    decisions: &[ReviewDecision],
    comparison: Option<&ComparisonReport>,
    opts: &ReportExportOptions,
) -> PortableReport {
    let mut omissions = vec![
        "Raw lockfile contents, absolute host paths, private credentials, and raw advisory payloads are excluded by default.".to_string(),
    ];
    if !opts.include_relative_paths {
        omissions.push("Relative file paths inside the repository are omitted (opt-in disabled).".to_string());
    }
    if !opts.include_decisions {
        omissions.push("Local human risk review decisions are omitted.".to_string());
    }

    let adv_by_id: std::collections::BTreeMap<&str, &crate::model::Advisory> = report
        .advisories
        .iter()
        .map(|a| (a.id.as_str(), a))
        .collect();

    let mut findings = Vec::new();
    let mut unknowns = Vec::new();
    let mut recommended_actions = Vec::new();

    for f in &report.findings {
        let status = match f.evidence_state {
            EvidenceState::Affected => "affected",
            EvidenceState::Unverified => "unverified",
            EvidenceState::CleanVerified => "clean_verified",
            EvidenceState::NotRequested => "not_requested",
            EvidenceState::Unknown => "unknown",
        };
        let parents: Vec<String> = f
            .affected_paths
            .iter()
            .chain(f.unknown_paths.iter())
            .map(|p| redact_sensitive_text(&p.direct_parent))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let rel_paths = if opts.include_relative_paths {
            f.affected_occurrence_ids
                .iter()
                .filter_map(|oid| report.occurrences.iter().find(|o| &o.id == oid))
                .map(|o| redact_sensitive_text(&o.relative_locator))
                .collect()
        } else {
            vec![]
        };
        let refs = adv_by_id
            .get(f.advisory_id.as_str())
            .map(|a| {
                filter_safe_https_references(&a.references.iter().map(|r| r.url.clone()).collect::<Vec<_>>())
            })
            .unwrap_or_default();

        findings.push(PortableFindingSummary {
            advisory_id: redact_sensitive_text(&f.advisory_id),
            package_name: redact_sensitive_text(&f.canonical_package),
            versions: f.affected_versions.iter().map(|v| redact_sensitive_text(v)).collect(),
            technical_status: status.to_string(),
            path_count: f.affected_paths.len() + f.unknown_paths.len(),
            direct_parents: parents.clone(),
            relative_paths: rel_paths,
            validated_references: refs,
        });

        for u in &f.unknowns {
            unknowns.push(redact_sensitive_text(u));
        }
        if f.evidence_state == EvidenceState::Affected {
            recommended_actions.push(format!(
                "Review direct parent(s) ({}) for {} ({}).",
                if parents.is_empty() {
                    redact_sensitive_text(&f.canonical_package)
                } else {
                    parents.join(", ")
                },
                redact_sensitive_text(&f.canonical_package),
                redact_sensitive_text(&f.advisory_id)
            ));
        }
    }

    if !coverage.complete {
        unknowns.push(format!(
            "Advisory coverage is incomplete ({} of {} lookup key(s) checked).",
            coverage.checked_count, coverage.denominator
        ));
    }

    let source_freshness: Vec<String> = coverage
        .sources
        .iter()
        .map(|s| format!("{}: {:?}", redact_sensitive_text(&s.source_id), s.freshness))
        .collect();

    let change_history = if opts.include_comparison {
        comparison
            .map(|c| {
                c.groups
                    .iter()
                    .map(|g| {
                        format!(
                            "{} ({}): {:?} — {} · Before [{}] · After [{}] · Unverified [{}]",
                            redact_sensitive_text(&g.canonical_package),
                            redact_sensitive_text(&g.advisory_id),
                            g.outcome,
                            redact_sensitive_text(&g.reason),
                            redact_sensitive_text(&g.baseline_affected_routes.join(", ")),
                            redact_sensitive_text(&g.target_affected_routes.join(", ")),
                            redact_sensitive_text(&g.target_unknown_routes.join(", "))
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        vec![]
    };

    let exception_policy = if opts.include_decisions {
        review_summaries(report, decisions)
    } else {
        vec![]
    };

    PortableReport {
        schema_version: PROTOCOL_SCHEMA_VERSION.to_string(),
        methodology: "Deterministic local-first lockfile analysis. Technical evidence status is strictly separate from severity, runtime reachability, and human review decisions.".to_string(),
        selected_scope: redact_sensitive_text(&opts.scope_label),
        is_sample: report.scan.is_sample,
        coverage_complete: coverage.complete,
        checked_count: coverage.checked_count,
        denominator: coverage.denominator,
        findings,
        unknowns,
        change_history,
        source_freshness,
        recommended_actions,
        exception_policy,
        omissions,
    }
}

/// Renders a portable report as safe escaped Markdown with zero raw HTML or unescaped table breaks.
pub fn render_markdown_report(report: &PortableReport) -> String {
    let mut out = String::new();
    out.push_str("# Dependency Radar Report\n\n");
    if report.is_sample {
        out.push_str("> **Sample data notice:** Synthetic fixture output — not a real project scan.\n\n");
    }
    out.push_str(&format!("- **Schema version:** `{}`\n", escape_markdown_cell(&report.schema_version)));
    out.push_str(&format!("- **Scope:** {}\n", escape_markdown_cell(&report.selected_scope)));
    out.push_str(&format!(
        "- **Coverage:** {} of {} checked ({})\n",
        report.checked_count,
        report.denominator,
        if report.coverage_complete { "complete" } else { "incomplete" }
    ));
    out.push_str(&format!("- **Methodology:** {}\n\n", escape_markdown_cell(&report.methodology)));

    out.push_str("## Findings\n\n");
    if report.findings.is_empty() {
        out.push_str("No finding rows in the selected scope.\n\n");
    } else {
        out.push_str("| Advisory | Package | Versions | Technical status | Paths | Direct parents |\n");
        out.push_str("| --- | --- | --- | --- | --- | --- |\n");
        for f in &report.findings {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                escape_markdown_cell(&f.advisory_id),
                escape_markdown_cell(&f.package_name),
                escape_markdown_cell(&f.versions.join(", ")),
                escape_markdown_cell(&f.technical_status),
                f.path_count,
                escape_markdown_cell(&f.direct_parents.join(", ")),
            ));
        }
        out.push('\n');
    }

    for f in &report.findings {
        if !f.relative_paths.is_empty() {
            out.push_str(&format!("- {} · {} · {}\\n", escape_markdown_cell(&f.package_name),
                escape_markdown_cell(&f.advisory_id), escape_markdown_cell(&f.relative_paths.join(", "))));
        }
    }
    for (heading, values) in [("Source freshness", &report.source_freshness), ("Changes", &report.change_history)] {
        if !values.is_empty() {
            out.push_str(&format!("\\n## {heading}\\n\\n"));
            for value in values { out.push_str(&format!("- {}\\n", escape_markdown_cell(value))); }
        }
    }
    if !report.unknowns.is_empty() {
        out.push_str("## Unknowns\n\n");
        for u in &report.unknowns {
            out.push_str(&format!("- {}\n", escape_markdown_cell(u)));
        }
        out.push('\n');
    }

    if !report.recommended_actions.is_empty() {
        out.push_str("## Recommended actions\n\n");
        for a in &report.recommended_actions {
            out.push_str(&format!("- {}\n", escape_markdown_cell(a)));
        }
        out.push('\n');
    }

    if !report.exception_policy.is_empty() {
        out.push_str("\n## Scoped review decisions\n\n");
        for d in &report.exception_policy {
            out.push_str(&format!("- {} · {}/{}@{} · {} · {} ({:?}) · expires {}\n",
                escape_markdown_cell(&d.workspace),escape_markdown_cell(&d.ecosystem),escape_markdown_cell(&d.package_name),
                escape_markdown_cell(&d.package_version),escape_markdown_cell(&d.advisory_id),d.status,d.state,
                escape_markdown_cell(d.expires_at.as_deref().unwrap_or("unspecified"))));
        }
    }
    out.push_str("## Omissions and privacy\n\n");
    for o in &report.omissions {
        out.push_str(&format!("- {}\n", escape_markdown_cell(o)));
    }
    out
}

/// Writes exported report content atomically outside `scanned_root`, checking collisions and cancellation.
pub fn write_report_atomically(
    dest: &Path,
    scanned_root: Option<&Path>,
    content: &str,
    overwrite: bool,
    canceled: Option<&AtomicBool>,
) -> Result<(), ReportError> {
    if canceled.map(|f| f.load(Ordering::SeqCst)).unwrap_or(false) {
        return Err(ReportError::Canceled);
    }
    let parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent)?;
    if let Some(root) = scanned_root {
        if parent.starts_with(fs::canonicalize(root)?) {
            return Err(ReportError::DestinationInsideTarget);
        }
    }
    let dest = parent.join(dest.file_name().ok_or(std::io::ErrorKind::InvalidInput).map_err(std::io::Error::from)?);
    if dest.is_symlink() || (dest.exists() && !overwrite) {
        return Err(ReportError::DestinationExists);
    }
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(content.as_bytes())?;
    tmp.as_file().sync_all()?;
    if canceled.is_some_and(|flag| flag.load(Ordering::SeqCst)) {
        return Err(ReportError::Canceled);
    }
    if overwrite { tmp.persist(dest) } else { tmp.persist_noclobber(dest) }
        .map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Advisory, AdvisoryProvenance, AdvisoryReference, Finding, LocalInstallationState,
        ReviewStatus, ScanCounts, ScanMetadata, ScanMode, SeverityValue, SourceFreshness,
    };
    use tempfile::tempdir;

    #[test]
    fn escapes_hostile_markdown_scrubs_secrets_and_writes_atomically_outside_target() {
        let report = ScanReport {
            scan: ScanMetadata {
                project_key: "p".to_string(),
                project_name: "p".to_string(),
                scope_description: "npm".to_string(),
                lockfile_hashes: Default::default(),
                parser_version: "test".to_string(),
                started_at: "2026-12-19T00:00:00Z".to_string(),
                ended_at: "2026-12-19T00:00:00Z".to_string(),
                mode: ScanMode::LocalOnly,
                is_sample: false,
                canceled: false,
            },
            counts: ScanCounts {
                advisory_groups: Some(1),
                distinct_affected_versions: Some(1),
                physical_occurrences: 1,
                logical_routes: 1,
                affected_occurrences: 1,
                affected_routes: 1,
                unknown_routes: 0,
                path_count_is_lower_bound: false,
            },
            occurrences: vec![],
            edges: vec![],
            advisories: vec![Advisory {
                id: "ADV-1".to_string(),
                source: "osv".to_string(),
                aliases: vec![],
                modified: None,
                withdrawn: None,
                summary: "hostile".to_string(),
                affected: vec![],
                severities: vec![],
                references: vec![
                    AdvisoryReference { ref_type: "ADVISORY".to_string(), url: "https://example.com/ok".to_string() },
                    AdvisoryReference { ref_type: "BAD".to_string(), url: "javascript:alert(1)".to_string() },
                ],
                provenance: AdvisoryProvenance { source_id: "osv".to_string(), revision: "1".to_string(), is_sample: false, freshness: SourceFreshness::Fresh },
            }],
            findings: vec![Finding {
                id: "f1".to_string(),
                project_key: "p".to_string(),
                ecosystem: "npm".to_string(),
                canonical_package: "@long/pkg|name|<script>`fence` /Users/CANARY_SECRET sk-CANARY999".to_string(),
                advisory_id: "ADV-1".to_string(),
                aliases: vec![],
                affected_versions: vec!["1.0.0".to_string()],
                affected_occurrence_ids: vec![],
                affected_paths: vec![],
                unknown_paths: vec![],
                path_count_is_lower_bound: false,
                evidence_state: EvidenceState::Affected,
                severity: SeverityValue::Unavailable { reason: "test".to_string() },
                patch_candidates: vec![],
                unknowns: vec!["ghp_CANARYTOKEN leaked?".to_string()],
                review_status: ReviewStatus::Open,
                local_installation_state: LocalInstallationState::NotChecked,
            }],
        };
        let cov = CoverageSummary {
            scope_description: "npm".to_string(),
            denominator: 1,
            checked_count: 1,
            failed_count: 0,
            unresolved_count: 0,
            unsupported_count: 0,
            excluded_count: 0,
            stale_count: 0,
            not_requested_count: 0,
            complete: true,
            entries: vec![],
            sources: vec![],
        };

        let opts = ReportExportOptions {
            format: ReportFormat::Markdown,
            scope_label: "npm production".to_string(),
            include_relative_paths: false,
            include_decisions: false,
            include_comparison: false,
        };
        let portable = build_portable_report(&report, &cov, &[], None, &opts);
        let json = serde_json::to_string(&portable).unwrap();
        let md = render_markdown_report(&portable);

        // Zero canary secrets or absolute roots leak in JSON or Markdown.
        for output in [&json, &md] {
            assert!(!output.contains("CANARY_SECRET"));
            assert!(!output.contains("sk-CANARY999"));
            assert!(!output.contains("ghp_CANARYTOKEN"));
            assert!(!output.contains("javascript:"));
        }
        assert!(md.contains("\\|name\\|"));
        assert!(md.contains("&lt;script&gt;"));
        assert_eq!(portable.findings[0].validated_references, vec!["https://example.com/ok"]);

        // Atomic write rejects inside scanned root, enforces collision check, and succeeds outside.
        let dir = tempdir().unwrap();
        let target_repo = dir.path().join("repo");
        let out_dir = dir.path().join("exports");
        fs::create_dir_all(&target_repo).unwrap();
        fs::create_dir_all(&out_dir).unwrap();

        let inside = target_repo.join("report.md");
        assert!(matches!(
            write_report_atomically(&inside, Some(&target_repo), &md, false, None),
            Err(ReportError::DestinationInsideTarget)
        ));

        let outside = out_dir.join("report.md");
        write_report_atomically(&outside, Some(&target_repo), &md, false, None).unwrap();
        assert!(matches!(
            write_report_atomically(&outside, Some(&target_repo), &md, false, None),
            Err(ReportError::DestinationExists)
        ));
        write_report_atomically(&outside, Some(&target_repo), "updated", true, None).unwrap();
        assert!(matches!(write_report_atomically(&outside,Some(&target_repo),"canceled",true,Some(&AtomicBool::new(true))),Err(ReportError::Canceled)));
        assert!(write_report_atomically(&outside.join("nested"),Some(&target_repo),"x",false,None).is_err());
        assert_eq!(fs::read_to_string(&outside).unwrap(), "updated");
    }
}
