use philon_radar_core::*;

fn snapshot() -> ProtocolEnvelope<ScanReport> {
    serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json")).unwrap()
}

#[test]
fn approval_preview_matches_transport_across_origins_repeated_copies_and_revocation() {
    for origin in [
        "http://api.osv.dev",
        "https://a@api.osv.dev",
        "https://api.osv.dev?x",
        "https://api.osv.dev#x",
        "https://other.test",
    ] {
        assert!(validate_advisory_destination(origin).is_err());
    }
    let env = snapshot();
    let mut items = env.payload.occurrences;
    let public = items[2].clone();
    items.push(public.clone());
    for (index, source) in [
        SourceClassification::PrivateOrInternal,
        SourceClassification::LocalPath,
        SourceClassification::Git,
        SourceClassification::Unknown,
    ]
    .into_iter()
    .enumerate()
    {
        let mut item = public.clone();
        item.source_classification = source;
        item.canonical_name = format!("canary-{index}");
        items.extend([item.clone(), item]);
    }
    let mut unknown = public.clone();
    unknown.version = ResolvedVersion::Unresolved {
        constraint: None,
        reason: "Missing version".into(),
    };
    items.push(unknown);
    let mut other = public;
    other.ecosystem = "PyPI".into();
    items.push(other);
    let preview = build_outbound_preview("https://api.osv.dev/", &items, None).unwrap();
    assert_eq!(
        preview.candidate_public_keys,
        ["PyPI/sample-lib@1.2.3", "npm/sample-lib@1.2.3"]
    );
    assert!(preview
        .excluded_entries
        .iter()
        .any(|e| e.reason == "Missing version"));
    assert_eq!(
        preview
            .excluded_entries
            .iter()
            .filter(|e| e.package_name.starts_with("canary-"))
            .count(),
        4
    );
    let approve = |policy| authorize_outbound_keys(OSV_API_DESTINATION, &items, policy).unwrap();
    assert!(approve(None).authorized_keys.is_empty());
    let mut policy = ProjectConsentPolicy {
        project_key: env.payload.scan.project_key,
        destination: OSV_API_DESTINATION.into(),
        duration: ConsentDuration::OneTime,
        approved_keys: ["npm/sample-lib@1.2.3".into(), "npm/canary-0@1.2.3".into()].into(),
        revoked: false,
    };
    let reviewed = build_outbound_preview(OSV_API_DESTINATION, &items, Some(&policy)).unwrap();
    let result = approve(Some(&policy));
    assert_eq!(
        result
            .authorized_keys
            .iter()
            .map(LookupKey::formatted)
            .collect::<Vec<_>>(),
        reviewed.approved_keys
    );
    assert_eq!(reviewed.approved_keys, ["npm/sample-lib@1.2.3"]);
    assert_eq!(result.blocked_unseen_keys, reviewed.unseen_public_keys);
    assert!(
        authorize_outbound_keys(FIRST_EPSS_DESTINATION, &items, Some(&policy))
            .unwrap()
            .authorized_keys
            .is_empty()
    );
    policy.revoke();
    let denied = authorize_outbound_keys(OSV_API_DESTINATION, &items, Some(&policy)).unwrap();
    assert!(denied.revoked && denied.authorized_keys.is_empty());
}

#[test]
fn legacy_cvss_vectors_round_trip_and_fail_closed_for_mismatched_schemes() {
    for (scheme, vector, expected) in [
        (
            "CVSS_V3",
            "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H",
            Some(7.5),
        ),
        (
            "CVSS_V4",
            "CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:H/VI:H/VA:H/SC:H/SI:H/SA:H/E:P",
            Some(10.0),
        ),
        (
            "CVSS_V4",
            "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H",
            None,
        ),
        ("CVSS_V3", "0", Some(0.0)),
        ("CVSS_V4", "10.1", None),
        ("CVSS_V3", "∅", None),
    ] {
        let mut env = snapshot();
        let score = SeverityValue::from_osv(scheme.into(), vector.into());
        let legacy = SeverityValue::Known {
            scheme: scheme.into(),
            score: None,
            label: Some(vector.into()),
        };
        env.payload.advisories[0].severities = vec![legacy.clone()];
        env.payload.findings[0].severity = legacy;
        let restored: ProtocolEnvelope<ScanReport> =
            serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
        assert_eq!(restored.payload.findings[0].severity, score);
        assert_eq!(restored.payload.advisories[0].severities[0], score);
        assert!(matches!(score,SeverityValue::Known{score:s,..} if s==expected));
    }
}

#[test]
fn expired_review_is_portable_only_on_opt_in_and_never_erases_the_finding() {
    let mut env = snapshot();
    env.coverage.complete = false;
    let report = &env.payload;
    let f = &report.findings[0];
    let mut decision = ReviewDecision {
        decision_id: "d".into(),
        owner: "private-owner".into(),
        reason: "private-notes".into(),
        status: ReviewDecisionStatus::AcceptedRisk,
        scope: ReviewDecisionScope {
            project_key: f.project_key.clone(),
            ecosystem: f.ecosystem.clone(),
            canonical_package: f.canonical_package.clone(),
            package_version: f.affected_versions[0].clone(),
            advisory_id: f.advisory_id.clone(),
            workspace: report.occurrences[0].workspace.clone(),
        },
        created_at: "2020-01-01T00:00:00Z".into(),
        expires_at: Some("2020-01-02T02:00:00+02:00".into()),
        revoked_at: None,
    };
    assert_eq!(
        evaluate_decision(
            &decision,
            f,
            &decision.scope.workspace,
            "2020-01-02T00:00:00Z"
        ),
        EffectiveDecisionState::Expired
    );
    let cmp = compare_scans(
        "a",
        report,
        &env.coverage,
        "b",
        report,
        &env.coverage,
        "a",
        "b",
    );
    for include in [false, true] {
        let options = ReportExportOptions {
            format: ReportFormat::Markdown,
            scope_label: "scope".into(),
            include_relative_paths: include,
            include_decisions: include,
            include_comparison: include,
        };
        let portable = build_portable_report(
            report,
            &env.coverage,
            std::slice::from_ref(&decision),
            Some(&cmp),
            &options,
        );
        let md = render_markdown_report(&portable);
        assert_eq!(md.contains("Expired"), include);
        assert_eq!(md.contains("## Changes"), include);
        assert_eq!(
            md.contains(&report.occurrences[2].relative_locator),
            include
        );
        assert!(md.contains("incomplete") && md.contains("affected"));
        assert!(!md.contains("private-"));
    }
    decision.scope.workspace = "different".into();
    assert!(review_summaries(report, &[decision]).is_empty());
}

#[test]
fn explanations_keep_installation_separate_from_advisory_uncertainty() {
    let mut env = snapshot();
    env.coverage.complete = false;
    let report = &mut env.payload;
    let f = &mut report.findings[0];
    for (evidence, observed, headline, observation) in [
        (
            EvidenceState::NotRequested,
            LocalInstallationState::Unknown,
            "not checked",
            "unknown",
        ),
        (
            EvidenceState::Unverified,
            LocalInstallationState::DriftDetected,
            "could not be verified",
            "differs",
        ),
        (
            EvidenceState::CleanVerified,
            LocalInstallationState::Missing,
            "No matching",
            "not found",
        ),
        (
            EvidenceState::Unknown,
            LocalInstallationState::MatchesLockfile,
            "unknown",
            "matched",
        ),
    ] {
        f.evidence_state = evidence;
        f.local_installation_state = observed;
        let explanation = build_risk_explanation(f, None, None, &env.coverage, &[]);
        assert!(explanation.headline.contains(headline));
        assert!(explanation.evidence_summary.contains(observation));
        assert!(explanation
            .remaining_unknowns
            .iter()
            .any(|v| v.contains("incomplete")));
        assert!(explanation.affected_range.contains("unavailable"));
    }
}
