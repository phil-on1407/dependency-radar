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
