use philon_radar_core::{build_upgrade_plan, ProtocolEnvelope, ScanReport};

#[test]
fn limits_candidates_to_the_locked_release_branch_and_ecosystem() {
    let mut envelope: ProtocolEnvelope<ScanReport> =
        serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json")).unwrap();
    let report = &mut envelope.payload;
    let advisory = &mut report.advisories[0];
    let mut other = advisory.affected[0].clone();
    other.ecosystem = "PyPI".into();
    other.ranges[0].events[1].fixed = Some("1.2.5".into());
    let mut newer = advisory.affected[0].clone();
    newer.ranges[0].events[0].introduced = Some("2.0.0".into());
    newer.ranges[0].events[1].fixed = Some("2.1.0".into());
    advisory.affected.insert(0, newer);
    advisory.affected.insert(0, other);
    report.derive_patch_candidates();
    assert_eq!(report.findings[0].patch_candidates.len(), 1);
    assert_eq!(
        report.findings[0].patch_candidates[0].target_version,
        "1.2.4"
    );
    let plan = build_upgrade_plan(report, None, None);
    let targets: Vec<_> = plan.groups[0]
        .candidates
        .iter()
        .map(|c| c.target_version.as_str())
        .collect();
    assert_eq!(targets, ["1.2.4"]);
}
