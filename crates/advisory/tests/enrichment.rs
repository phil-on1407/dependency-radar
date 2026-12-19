use std::io::Write;

use flate2::write::GzEncoder;
use flate2::Compression;
use philon_radar_advisory::{
    parse_epss_csv_gz, parse_epss_json, parse_kev_json, rank_findings, EnrichmentIndex,
    EnrichmentState,
};
use philon_radar_core::{
    DependencyPath, EdgeKind, EvidenceState, Finding, LocalInstallationState, ReviewStatus,
    SeverityValue,
};

fn make_finding(id: &str, aliases: Vec<&str>, scope: EdgeKind, score: Option<f64>) -> Finding {
    Finding {
        id: format!("fnd_{id}"),
        project_key: "proj".to_string(),
        ecosystem: "npm".to_string(),
        canonical_package: "pkg".to_string(),
        advisory_id: id.to_string(),
        aliases: aliases.into_iter().map(str::to_string).collect(),
        affected_versions: vec!["1.0.0".to_string()],
        affected_occurrence_ids: vec!["occ_1".to_string()],
        affected_paths: vec![DependencyPath {
            route_id: "r1".to_string(),
            direct_parent: "parent".to_string(),
            effective_scope: scope,
            steps: vec!["app".to_string(), "parent".to_string(), "pkg".to_string()],
            occurrence_ids: vec!["root".to_string(), "p".to_string(), "occ_1".to_string()],
            truncated: false,
        }],
        unknown_paths: vec![],
        path_count_is_lower_bound: false,
        evidence_state: EvidenceState::Affected,
        severity: match score {
            Some(s) => SeverityValue::Known {
                scheme: "CVSS_V3".to_string(),
                score: Some(s),
                label: None,
            },
            None => SeverityValue::Unavailable {
                reason: "omitted".to_string(),
            },
        },
        patch_candidates: vec![],
        unknowns: vec![],
        review_status: ReviewStatus::Open,
        local_installation_state: LocalInstallationState::NotChecked,
    }
}

#[test]
fn enriches_multi_alias_zero_score_no_cve_stale_kev_and_gzipped_csv() {
    let kev = parse_kev_json(
        br#"{
          "catalogVersion": "2026.12.01",
          "dateReleased": "2026-12-01T00:00:00Z",
          "vulnerabilities": [
            { "cveID": "CVE-2026-1001", "dateAdded": "2026-11-10", "knownRansomwareCampaignUse": "Known" }
          ]
        }"#,
        1024 * 1024,
        true, // stale catalog
    )
    .unwrap();

    // Legitimate 0.0 score must stay Present(0.0), distinct from Unavailable!
    let epss_json = parse_epss_json(
        br#"{"data":[{"cve":"CVE-2026-2002","epss":"0.0","percentile":"0.01","date":"2026-12-18"}]}"#,
        1024 * 1024,
        false,
    )
    .unwrap();

    // Gzipped CSV bounded decompression test.
    let csv = "#model_version:v2023.03.01,score_date:2026-12-18T00:00:00+0000\ncve,epss,percentile\nCVE-2026-1001,0.92,0.99\n";
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(csv.as_bytes()).unwrap();
    let gz = enc.finish().unwrap();
    let epss_csv = parse_epss_csv_gz(&gz, 4096, false).unwrap();
    assert!((epss_csv.entries["CVE-2026-1001"].probability - 0.92).abs() < 1e-6);

    // Malformed feed fails cleanly without panicking.
    assert!(parse_kev_json(b"{bad", 1024, false).is_err());

    let mut index = EnrichmentIndex {
        kev: Some(kev),
        kev_unavailable_reason: None,
        epss: Some(epss_json),
        epss_unavailable_reason: None,
    };

    let f_kev = make_finding("GHSA-kev-1", vec!["CVE-2026-1001"], EdgeKind::Dev, Some(7.5));
    let f_zero = make_finding("GHSA-zero-2", vec!["CVE-2026-2002"], EdgeKind::Runtime, Some(7.5));
    let f_nocve = make_finding("GHSA-nocve-3", vec![], EdgeKind::Runtime, None);
    let findings = vec![f_nocve, f_zero, f_kev];

    let ranked = rank_findings(&findings, &index);
    // KEV finding sorts first even when dev-only, keeping stale catalog label visible.
    assert_eq!(ranked[0].finding.advisory_id, "GHSA-kev-1");
    assert!(matches!(ranked[0].kev, EnrichmentState::Stale { value: Some(_), .. }));
    assert!(ranked[0].ranking_explanation.contains("stale KEV"));

    // Legitimate 0.0 score stays Present with 0.0 probability.
    let zero_item = ranked.iter().find(|r| r.finding.advisory_id == "GHSA-zero-2").unwrap();
    assert!(matches!(zero_item.epss, EnrichmentState::Present { ref value } if value.probability == 0.0));

    // No-CVE advisory stays visible (never erased) and labeled NotApplicableNoCve.
    let nocve_item = ranked.iter().find(|r| r.finding.advisory_id == "GHSA-nocve-3").unwrap();
    assert!(matches!(nocve_item.kev, EnrichmentState::NotApplicableNoCve));
    assert!(matches!(nocve_item.epss, EnrichmentState::NotApplicableNoCve));

    // Missing enrichment keeps all OSV hits visible with Unavailable state.
    index.kev = None;
    index.epss = None;
    let ranked_missing = rank_findings(&findings, &index);
    assert_eq!(ranked_missing.len(), 3);
    assert!(ranked_missing
        .iter()
        .any(|r| matches!(r.epss, EnrichmentState::Unavailable { .. })));
}
