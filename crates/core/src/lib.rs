pub mod advisory;
pub mod brand;
pub mod clock;
pub mod compare;
pub mod consent;
pub mod decisions;
pub mod explain;
pub mod fixtures;
pub mod graph;
pub mod model;
pub mod planner;
pub mod protocol;
pub mod report;
pub mod sbom;
mod severity;
pub mod tree;

pub use advisory::{AdvisoryLookup, LookupError, LookupKey, LookupResult};
pub use brand::{
    app_info, app_info_with_brand, open_validated_external_url, validate_external_url, AppInfo,
    BrandIdentity, ExternalUrlOpener,
};
pub use clock::{Clock, FixedClock, SystemClock};
pub use compare::compare_scans;
pub use consent::{
    authorize_outbound_keys, build_outbound_preview, validate_advisory_destination,
    ConsentDuration, ConsentError, ExcludedOutboundEntry, OutboundDecision, OutboundPreview,
    ProjectConsentPolicy, APPROVED_ADVISORY_DESTINATIONS, CISA_KEV_DESTINATION,
    EPSS_CSV_DESTINATION, FIRST_EPSS_DESTINATION, OSV_API_DESTINATION,
};
pub use decisions::{
    effective_technical_state, evaluate_decision, redact_audit_note, DecisionAuditEntry,
    EffectiveDecisionState, ReviewDecision, ReviewDecisionScope, ReviewDecisionStatus,
};
pub use explain::{build_risk_explanation, filter_safe_https_references, RiskExplanation};
pub use fixtures::{
    reject_fixture_for_mode, DemoCaseId, DemoModeToken, FixtureCaseData, FixtureCaseReader,
    FixtureError, FixtureSourceFile, FixtureTransport, FIXTURE_DATE_PLACEHOLDER, FIXTURE_SIGNPOST,
};
pub use graph::{
    build_why_installed_graph, GraphEdge, GraphNode, GraphRelationKind, WhyInstalledGraph,
    WhyInstalledPath,
};
pub use model::*;
pub use planner::{
    build_upgrade_plan, BlockingConstraint, CandidateRecheckStatus, ChangeKind,
    DirectParentRemediation, UpgradeCandidate, UpgradePlan,
};
pub use protocol::*;
pub use report::{
    review_summaries, build_portable_report, escape_markdown_cell, redact_sensitive_text, render_markdown_report,
    write_report_atomically, PortableExceptionSummary, PortableFindingSummary, PortableReport,
    ReportError, ReportExportOptions, ReportFormat,
};
pub use tree::{build_dependency_tree, build_stable_path_id, BoundedTreeSlice, TreeNodeView};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_app_info_matches_decisions() {
        let info = app_info();
        assert_eq!(info.brand.display_name, "Dependency Radar");
        assert_eq!(info.brand.namespace, "philon-radar");
        assert_eq!(info.brand.creator, "Phil On");
        assert_eq!(info.brand.creator_url, "https://philon.net");
        assert_eq!(info.brand.support_url, "https://ko-fi.com/philon1988");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.protocol_major, 1);
        assert!(info.local_only_default);
    }

    #[test]
    fn brand_identity_is_configurable() {
        let custom = BrandIdentity {
            display_name: "Custom Radar".to_string(),
            namespace: "custom-radar".to_string(),
            ..BrandIdentity::default()
        };
        let info = app_info_with_brand(custom);
        assert_eq!(info.brand.display_name, "Custom Radar");
        assert_eq!(info.brand.namespace, "custom-radar");
        assert_eq!(info.brand.creator, "Phil On");
    }

    #[test]
    fn relative_path_validation_rejects_unsafe_paths() {
        assert!(validate_relative_path("package-lock.json").is_ok());
        assert!(validate_relative_path("apps/web/package-lock.json").is_ok());

        for bad in [
            "",
            "/etc/passwd",
            "../secret.json",
            "a/../../b",
            "C:\\Users\\secret",
            "C:/Users/secret",
            "\\\\server\\share\\file",
            "dir\\file.json",
            "file\0.json",
        ] {
            assert!(
                validate_relative_path(bad).is_err(),
                "expected invalid relative path rejection for {bad:?}"
            );
        }
    }

    #[test]
    fn protocol_rejects_unsupported_major_and_invalid_issue_path() {
        let future_major = r#"{
            "schemaVersion": "2.0.0",
            "requestId": "req_1",
            "scanId": "scan_1",
            "status": "completed",
            "coverage": {
                "scopeDescription": "test",
                "denominator": 0,
                "checkedCount": 0,
                "failedCount": 0,
                "unresolvedCount": 0,
                "unsupportedCount": 0,
                "excludedCount": 0,
                "staleCount": 0,
                "notRequestedCount": 0,
                "complete": true,
                "entries": [],
                "sources": []
            },
            "payload": {},
            "issues": []
        }"#;
        let err = parse_protocol_envelope::<serde_json::Value>(future_major).unwrap_err();
        assert!(matches!(
            err,
            ProtocolError::UnsupportedMajorVersion {
                supported_major: 1,
                ..
            }
        ));

        let bad_path = r#"{
            "schemaVersion": "1.0.0",
            "requestId": "req_2",
            "scanId": "scan_2",
            "status": "incomplete",
            "coverage": {
                "scopeDescription": "test",
                "denominator": 0,
                "checkedCount": 0,
                "failedCount": 0,
                "unresolvedCount": 0,
                "unsupportedCount": 0,
                "excludedCount": 0,
                "staleCount": 0,
                "notRequestedCount": 0,
                "complete": false,
                "entries": [],
                "sources": []
            },
            "payload": {},
            "issues": [{
                "code": "bad_path",
                "level": "error",
                "message": "Invalid location",
                "location": { "file": "../outside/package-lock.json" },
                "retryable": false
            }]
        }"#;
        let err = parse_protocol_envelope::<serde_json::Value>(bad_path).unwrap_err();
        assert!(matches!(err, ProtocolError::InvalidRelativePath { .. }));
    }

    #[test]
    fn round_trips_full_and_incomplete_reports_and_preserves_nulls() {
        let full = std::fs::read_to_string(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/protocol/full-scan.v1.json"),
        )
        .expect("full-scan fixture should exist");
        let parsed_full: ProtocolEnvelope<ScanReport> =
            parse_protocol_envelope(&full).expect("full-scan should parse");
        parsed_full.payload.validate_paths().unwrap();
        assert_eq!(parsed_full.status, EnvelopeStatus::Completed);
        assert_eq!(parsed_full.payload.counts.advisory_groups, Some(1));
        assert!(parsed_full.coverage.complete);

        let re_full = serde_json::to_string_pretty(&parsed_full).unwrap();
        let v1: serde_json::Value = serde_json::from_str(&full).unwrap();
        let v2: serde_json::Value = serde_json::from_str(&re_full).unwrap();
        assert_eq!(v1, v2);

        let incomplete = std::fs::read_to_string(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../examples/protocol/incomplete-scan.v1.json"
            ),
        )
        .expect("incomplete-scan fixture should exist");
        let parsed_inc: ProtocolEnvelope<ScanReport> =
            parse_protocol_envelope(&incomplete).expect("incomplete-scan should parse");
        parsed_inc.payload.validate_paths().unwrap();
        assert_eq!(parsed_inc.status, EnvelopeStatus::Incomplete);
        // Unknown counts remain None (null), never coerced to zero.
        assert_eq!(parsed_inc.payload.counts.advisory_groups, None);
        assert_eq!(parsed_inc.payload.counts.distinct_affected_versions, None);
        assert!(!parsed_inc.coverage.complete);
        // Lookup failure stays distinct from unavailable severity.
        assert_eq!(parsed_inc.coverage.failed_count, 1);
        assert!(matches!(
            &parsed_inc.payload.findings[0].severity,
            SeverityValue::Unavailable { .. }
        ));

        let re_inc = serde_json::to_string_pretty(&parsed_inc).unwrap();
        let i1: serde_json::Value = serde_json::from_str(&incomplete).unwrap();
        let i2: serde_json::Value = serde_json::from_str(&re_inc).unwrap();
        assert_eq!(i1, i2);
    }

    #[test]
    fn unknown_enum_variants_deserialize_gracefully() {
        let env_status: EnvelopeStatus = serde_json::from_str("\"future_status\"").unwrap();
        assert_eq!(env_status, EnvelopeStatus::Unknown);
        let cov: LookupCoverageStatus = serde_json::from_str("\"deferred_custom\"").unwrap();
        assert_eq!(cov, LookupCoverageStatus::Unknown);
    }
}
