use philon_radar_advisory::{
    evaluate_affected_version, normalize_advisories_for_package, parse_osv_vuln_json,
    validate_advisory_id, validate_reference_url, DetailFetchOutcome, DetailedAdvisoryRecord,
    HttpRequest, HttpResponse, HttpTransport, OsvDetailClient, TransportError,
};

struct MissingTransport;
impl HttpTransport for MissingTransport {
    fn send(&self, _req: &HttpRequest) -> Result<HttpResponse, TransportError> {
        Ok(HttpResponse {
            status: 404,
            body: b"not found".to_vec(),
            retry_after_secs: None,
        })
    }
}

fn parse_found(json: &str) -> DetailedAdvisoryRecord {
    match parse_osv_vuln_json(json.as_bytes(), "fallback") {
        DetailFetchOutcome::Found(rec) => *rec,
        DetailFetchOutcome::Missing { reason, .. } => panic!("expected Found, got Missing: {reason}"),
    }
}

#[test]
fn validates_ids_urls_and_keeps_missing_detail_visible() {
    assert!(validate_advisory_id("GHSA-35jh-r3h4-6jhm").is_ok());
    assert!(validate_advisory_id("../secret").is_err());
    assert!(validate_advisory_id("a/b").is_err());
    assert!(validate_reference_url("https://github.com/advisories/GHSA-1").is_some());
    assert!(validate_reference_url("javascript:alert(1)").is_none());
    assert!(validate_reference_url("http://insecure.example").is_none());
    assert!(validate_reference_url("https://user:pass@example.com").is_none());

    let client = OsvDetailClient::osv_default(&MissingTransport);
    match client.fetch_advisory("GHSA-missing-1") {
        DetailFetchOutcome::Missing { advisory_id, reason, .. } => {
            assert_eq!(advisory_id, "GHSA-missing-1");
            assert_eq!(reason, "detail_http_404");
        }
        _ => panic!("expected Missing outcome"),
    }
}

#[test]
fn keeps_ecosystems_separate_preserves_active_peer_and_no_cve_and_flags_disputed() {
    let npm_withdrawn = parse_found(
        r#"{
          "id": "GHSA-aaaa-1111-bbbb",
          "withdrawn": "2025-05-01T00:00:00Z",
          "aliases": ["CVE-2025-1111"],
          "related": ["GHSA-rel-9999"],
          "affected": [{ "package": { "ecosystem": "npm", "name": "shared-name" } }],
          "references": [
            { "type": "ADVISORY", "url": "https://github.com/advisories/GHSA-aaaa-1111-bbbb" },
            { "type": "WEB", "url": "javascript:alert(1)" }
          ]
        }"#,
    );
    assert_eq!(npm_withdrawn.advisory.references.len(), 1);

    let npm_active_peer = parse_found(
        r#"{
          "id": "NPM-PEER-0001",
          "aliases": ["CVE-2025-1111"],
          "affected": [{ "package": { "ecosystem": "npm", "name": "shared-name" } }]
        }"#,
    );
    let pypi_same_name = parse_found(
        r#"{
          "id": "PYSEC-2025-99",
          "aliases": ["CVE-2025-9999"],
          "affected": [{ "package": { "ecosystem": "PyPI", "name": "shared-name" } }]
        }"#,
    );
    let no_cve = parse_found(
        r#"{
          "id": "GHSA-nocv-0001-0001",
          "affected": [{ "package": { "ecosystem": "npm", "name": "shared-name" } }]
        }"#,
    );

    let npm_groups = normalize_advisories_for_package(
        "npm",
        "shared-name",
        &[npm_withdrawn, npm_active_peer, pypi_same_name.clone(), no_cve],
    );
    assert_eq!(npm_groups.len(), 2);

    // Withdrawn alias + active peer stays active and keeps withdrawal history visible!
    let peer_group = npm_groups.iter().find(|g| g.has_cve).unwrap();
    assert!(peer_group.is_active());
    assert_eq!(peer_group.withdrawn_ids, vec!["GHSA-aaaa-1111-bbbb"]);
    assert_eq!(peer_group.active_ids, vec!["NPM-PEER-0001"]);
    assert_eq!(peer_group.related_ids, vec!["GHSA-rel-9999"]);
    assert!(!peer_group.aliases.contains(&"GHSA-rel-9999".to_string()));
    assert!(peer_group.review_required);

    // No-CVE advisory is retained distinctly.
    let nocve_group = npm_groups.iter().find(|g| !g.has_cve).unwrap();
    assert_eq!(nocve_group.primary_id, "GHSA-nocv-0001-0001");

    // PyPI package with identical name stays completely separate.
    let pypi_groups = normalize_advisories_for_package("PyPI", "shared-name", &[pypi_same_name]);
    assert_eq!(pypi_groups.len(), 1);
    assert_eq!(pypi_groups[0].primary_id, "PYSEC-2025-99");
}

#[test]
fn evaluates_multiple_branches_no_invented_patch_and_detects_conflicts() {
    let multi_branch = parse_found(
        r#"{
          "id": "GHSA-multi-fix",
          "affected": [
            {
              "package": { "ecosystem": "npm", "name": "target-pkg" },
              "ranges": [
                {
                  "type": "SEMVER",
                  "events": [{ "introduced": "1.0.0" }, { "fixed": "1.2.4" }]
                },
                {
                  "type": "SEMVER",
                  "events": [{ "introduced": "2.0.0" }, { "fixed": "2.1.0" }]
                }
              ]
            },
            {
              "package": { "ecosystem": "npm", "name": "other-pkg" },
              "ranges": [
                {
                  "type": "SEMVER",
                  "events": [{ "introduced": "0" }, { "fixed": "9.9.9" }]
                }
              ]
            }
          ]
        }"#,
    );

    let eval_hit = evaluate_affected_version(&multi_branch, "npm", "target-pkg", "1.2.3", true);
    assert!(eval_hit.affected);
    assert!(!eval_hit.conflict_with_batch);
    // Must NEVER include 9.9.9 from other-pkg!
    assert_eq!(eval_hit.fixed_versions, vec!["1.2.4", "2.1.0"]);

    let eval_clean = evaluate_affected_version(&multi_branch, "npm", "target-pkg", "1.2.4", false);
    assert!(!eval_clean.affected);

    // Conflict between OSV batch and local range flags review.
    let eval_conflict = evaluate_affected_version(&multi_branch, "npm", "target-pkg", "1.2.4", true);
    assert!(eval_conflict.conflict_with_batch);
    assert!(eval_conflict
        .conflict_note
        .as_deref()
        .unwrap_or("")
        .contains("range_interpretation_conflict"));

    // last_affected and limit must NEVER invent a candidate patch version!
    let last_aff = parse_found(
        r#"{
          "id": "GHSA-no-fix",
          "affected": [{
            "package": { "ecosystem": "npm", "name": "nofix-pkg" },
            "ranges": [{
              "type": "SEMVER",
              "events": [{ "introduced": "0" }, { "last_affected": "1.5.0" }, { "limit": "2.0.0" }]
            }]
          }]
        }"#,
    );
    let nofix_eval = evaluate_affected_version(&last_aff, "npm", "nofix-pkg", "1.4.0", true);
    assert!(nofix_eval.affected);
    assert!(nofix_eval.fixed_versions.is_empty());
}

#[test]
fn osv_vectors_yield_base_scores_without_losing_the_original_text() {
    use philon_radar_core::SeverityValue;
    for (scheme, raw, expected) in [
        ("CVSS_V3","CVSS:3.0/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H", Some(9.8)),
        ("CVSS_V3","CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H", Some(7.5)),
        ("CVSS_V4","CVSS:4.0/AV:N/AC:L/AT:N/PR:N/UI:N/VC:H/VI:H/VA:H/SC:H/SI:H/SA:H/E:P", Some(10.0)),
        ("CVSS_V3","CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:N", Some(0.0)),
        ("CVSS_V4","CVSS:4.0/AV:N", None),
        ("CVSS_V3","8.3", Some(8.3)),
        ("CVSS_V3","NaN", None),
        ("CVSS_V3","11.0", None),
    ] {
        let record=parse_found(&serde_json::json!({"id":"TEST-1","severity":[{"type":scheme,"score":raw}]}).to_string());
        assert_eq!(record.advisory.severities[0],SeverityValue::Known{scheme:scheme.into(),score:expected,label:Some(raw.into())});
    }
}
