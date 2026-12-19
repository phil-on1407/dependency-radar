use philon_radar_core::{planner::package_reviews, ProtocolEnvelope, ScanReport};

fn sample() -> ScanReport {
    serde_json::from_str::<ProtocolEnvelope<ScanReport>>(include_str!(
        "../../../examples/protocol/full-scan.v1.json"
    ))
    .unwrap()
    .payload
}

fn add_issue(report: &mut ScanReport, id: &str, fixed: &str) {
    let mut advisory = report.advisories[0].clone();
    advisory.id = id.into();
    advisory.aliases = vec!["CVE-2025-00002".into()];
    advisory.affected[0].ranges[0].events[1].fixed = Some(fixed.into());
    let mut finding = report.findings[0].clone();
    finding.id = format!("f-{id}");
    finding.advisory_id = id.into();
    finding.aliases = advisory.aliases.clone();
    report.advisories.push(advisory);
    report.findings.push(finding);
}

#[test]
fn one_package_groups_aliases_and_keeps_ecosystems_and_versions_separate() {
    let mut report = sample();
    add_issue(&mut report, "SECOND", "1.2.6");
    let mut other = report.findings[0].clone();
    other.ecosystem = "PyPI".into();
    report.findings.push(other);
    report.findings[0].affected_versions.push("1.0.0".into());
    let plans = package_reviews(&report);
    assert_eq!(plans.len(), 2);
    let npm = plans.iter().find(|r| r.ecosystem == "npm").unwrap();
    assert_eq!(
        npm.cves.iter().map(String::as_str).collect::<Vec<_>>(),
        ["CVE-2025-00001", "CVE-2025-00002"]
    );
    assert_eq!(npm.releases.len(), 2);
    assert_eq!(npm.releases[0].advisory_ids.len(), 1);
    assert_eq!(npm.releases[1].advisory_ids.len(), 2);
    report.findings.reverse();
    assert_eq!(plans, package_reviews(&report));
}

#[test]
fn fixes_are_checked_against_every_issue_including_regressions_on_the_target() {
    let mut report = sample();
    add_issue(&mut report, "SECOND", "1.2.6");
    report.derive_patch_candidates();
    assert!(report
        .findings
        .iter()
        .all(|f| f.patch_candidates[0].target_version == "1.2.6"));
    // The next release becomes affected by a separate interval.
    let mut regression = report.advisories[0].affected[0].ranges[0].clone();
    regression.events[0].introduced = Some("1.2.6".into());
    regression.events[1].fixed = Some("1.2.7".into());
    report.advisories[0].affected[0].ranges.push(regression);
    report.derive_patch_candidates();
    assert!(report
        .findings
        .iter()
        .all(|f| f.patch_candidates[0].target_version == "1.2.7"));
    report.advisories[1].affected[0].ranges[0].events.pop();
    report.derive_patch_candidates();
    assert!(report
        .findings
        .iter()
        .all(|f| f.patch_candidates.is_empty()));
}

#[test]
fn missing_record_or_unverified_match_suppresses_the_package_target() {
    let mut report = sample();
    add_issue(&mut report, "SECOND", "1.2.6");
    report.advisories.pop();
    report.derive_patch_candidates();
    assert!(report
        .findings
        .iter()
        .all(|f| f.patch_candidates.is_empty()));
}

#[test]
fn unrelated_release_lines_stay_separate_and_never_suggest_a_downgrade() {
    let mut report = sample();
    let adv = &mut report.advisories[0];
    let mut next = adv.affected[0].ranges[0].clone();
    next.events[0].introduced = Some("2.0.0".into());
    next.events[1].fixed = Some("2.0.8".into());
    adv.affected[0].ranges.push(next);
    report.findings[0].affected_versions.push("2.0.7".into());
    let releases = &package_reviews(&report)[0].releases;
    assert_eq!(releases[0].target.as_deref(), Some("1.2.4"));
    assert_eq!(releases[1].target.as_deref(), Some("2.0.8"));
    report.derive_patch_candidates();
    assert!(report.findings[0].patch_candidates.is_empty());
}

#[test]
fn checks_every_incoming_edge_including_unlisted_peer_paths_and_unknown_ranges() {
    use philon_radar_core::{planner::Compatibility, EdgeKind};
    let mut report = sample();
    let mut peer = report.edges.last().unwrap().clone();
    peer.parent_id = report.occurrences[0].id.clone();
    peer.requested_range = "~1.2.1".into();
    peer.kind = EdgeKind::Peer;
    report.edges.push(peer);
    let review = |report: &ScanReport| package_reviews(report).remove(0).releases.remove(0);
    let row = review(&report);
    assert_eq!(row.parents.len(), 2);
    assert_eq!(row.compatibility, Compatibility::Allowed);
    let last = report.edges.len() - 1;
    report.edges[last].requested_range = "workspace:*".into();
    assert_eq!(review(&report).compatibility, Compatibility::Unknown);
    report.edges[last].requested_range = "1.2.3".into();
    assert_eq!(review(&report).compatibility, Compatibility::Blocked);
    report.edges[last].requested_range = "1.2.x".into();
    assert_eq!(review(&report).compatibility, Compatibility::Allowed);
    report.findings[0].path_count_is_lower_bound = true;
    assert_eq!(review(&report).compatibility, Compatibility::Unknown);
}

#[test]
fn target_approval_cannot_be_reused_for_a_different_version_or_private_identity() {
    let mut report = sample();
    let plan = package_reviews(&report).remove(0);
    assert!(plan
        .approved_targets(&["npm/sample-lib@1.2.4".into()])
        .is_ok());
    assert!(plan
        .approved_targets(&["npm/sample-lib@1.2.3".into()])
        .is_err());
    assert!(plan.approved_targets(&[]).is_err());
    report.occurrences[2].source_classification =
        philon_radar_core::SourceClassification::PrivateOrInternal;
    assert!(package_reviews(&report)[0].target_keys().is_empty());
}
