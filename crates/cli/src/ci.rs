use philon_radar_core::{
    stable_id, validate_relative_path, EdgeTarget, EnvelopeStatus, EvidenceState, Finding,
    ProtocolEnvelope, ScanMode, ScanReport, SeverityValue,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Scan = ProtocolEnvelope<ScanReport>;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Policy {
    minimum_score: f64,
    new_only: bool,
    #[serde(default)]
    exceptions: Vec<Exception>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Exception {
    project_key: String,
    workspace: String,
    ecosystem: String,
    package: String,
    version: String,
    advisory_id: String,
    owner: String,
    reason: String,
    expires: chrono::DateTime<chrono::Utc>,
}
fn fingerprint(f: &Finding, v: &str) -> String {
    stable_id(
        "dependency",
        &[&f.ecosystem, &f.canonical_package, &f.advisory_id, v],
    )
}
fn incomplete(s: &Scan) -> bool {
    !s.coverage.complete
        || s.status != EnvelopeStatus::Completed
        || s.payload.scan.mode == ScanMode::LocalOnly
        || s.coverage.not_requested_count > 0
        || s.coverage.failed_count + s.coverage.stale_count + s.coverage.unresolved_count > 0
        || s.payload.findings.iter().any(|f| {
            matches!(
                f.evidence_state,
                EvidenceState::Unverified | EvidenceState::Unknown
            )
        })
}
pub fn evaluate(
    s: &Scan,
    baseline: Option<&Scan>,
    policy: Option<Policy>,
) -> Result<(Value, u8), String> {
    let scan = &s.payload.scan;
    let mut previous = BTreeSet::new();
    if let Some(p) = &policy {
        if !(0.0..=10.0).contains(&p.minimum_score) {
            return Err("minimumScore must be between 0 and 10.".into());
        }
        if p.new_only && baseline.is_none() {
            return Err("newOnly requires a complete baseline.".into());
        }
    }
    if let Some(b) = baseline {
        let old = &b.payload.scan;
        if incomplete(b)
            || old.project_key != scan.project_key
            || old.scope_description != scan.scope_description
            || old.mode != scan.mode
            || old.is_sample != scan.is_sample
        {
            return Err(
                "Baseline is incomplete or belongs to another project, scope or mode.".into(),
            );
        }
        for f in &b.payload.findings {
            if f.evidence_state == EvidenceState::Affected {
                for v in &f.affected_versions {
                    previous.insert(fingerprint(f, v));
                }
            }
        }
    }
    let mut blocked = false;
    let mut results = vec![];
    let mut rules = BTreeMap::new();
    let now = chrono::Utc::now();
    for f in &s.payload.findings {
        let id = if f.advisory_id.starts_with("CVE-") || f.advisory_id.starts_with("GHSA-") {
            f.advisory_id.clone()
        } else {
            stable_id("advisory", &[&f.advisory_id])
        };
        rules.entry(id.clone()).or_insert_with(||json!({"id":id,"shortDescription":{"text":"Dependency advisory"},"help":{"text":"Review the affected locked paths and verify the upgrade in a fresh scan."}}));
        let score = match &f.severity {
            SeverityValue::Known { score, .. } => *score,
            _ => None,
        };
        let level = match score {
            Some(v) if v >= 7.0 => "error",
            Some(v) if v >= 4.0 => "warning",
            _ => "note",
        };
        let mut versions = f.affected_versions.clone();
        if versions.is_empty() {
            versions.push("unknown".into())
        }
        for version in versions {
            let fp = fingerprint(f, &version);
            let existing = previous.contains(&fp);
            let occurrences: Vec<_> = s
                .payload
                .occurrences
                .iter()
                .filter(|o| {
                    f.affected_occurrence_ids.contains(&o.id)
                        && o.version.exact_value() == Some(&version)
                })
                .collect();
            let exception = policy.as_ref().is_some_and(|p| {
                !occurrences.is_empty()
                    && occurrences.iter().all(|o| {
                        p.exceptions.iter().any(|ex| {
                            ex.project_key == scan.project_key
                                && ex.workspace == o.workspace
                                && ex.package == f.canonical_package
                                && ex.ecosystem == f.ecosystem
                                && ex.version == version
                                && ex.advisory_id == f.advisory_id
                                && ex.expires > now
                                && !ex.owner.trim().is_empty()
                                && !ex.reason.trim().is_empty()
                        })
                    })
            });
            let denied = policy.as_ref().is_some_and(|p| {
                f.evidence_state == EvidenceState::Affected
                    && (!existing || !p.new_only)
                    && !exception
                    && score.is_none_or(|v| v >= p.minimum_score)
            });
            blocked |= denied;
            let mut row = json!({"ruleId":id,"level":level,"message":{"text":format!("Review dependency advisory {id}.")},"partialFingerprints":{"dependency/v1":fp},"properties":{"existing":existing,"reviewedException":exception,"blocked":denied,"score":score}});
            if let Some(edge)=s.payload.edges.iter().find(|e|matches!(&e.target,EdgeTarget::Occurrence{id} if occurrences.iter().any(|o|o.id==*id))){
 let path=&edge.source_location.file;
 if validate_relative_path(path).is_ok()&&path.bytes().all(|b|b.is_ascii_alphanumeric()||b"-_./".contains(&b)){
 row["locations"]=json!([{"physicalLocation":{"artifactLocation":{"uri":path},"region":{"startLine":edge.source_location.line.unwrap_or(1).max(1)}}}]);
 }
 }
            results.push(row)
        }
    }
    let partial = incomplete(s);
    let exit = if scan.canceled || s.status == EnvelopeStatus::Canceled {
        130
    } else if s.status == EnvelopeStatus::Failed {
        1
    } else if partial {
        3
    } else if blocked {
        2
    } else {
        0
    };
    let report = json!({"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Dependency Radar","version":env!("CARGO_PKG_VERSION"),"rules":rules.into_values().collect::<Vec<_>>()}},"results":results,"invocations":[{"executionSuccessful":!partial,"exitCode":exit,"properties":{"coverageComplete":!partial,"checked":s.coverage.checked_count,"denominator":s.coverage.denominator}}]}]});
    Ok((report, exit))
}
