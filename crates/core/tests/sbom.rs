use philon_radar_core::{sbom::*, EdgeTarget, ProtocolEnvelope, ScanReport, SourceClassification};
#[test]
fn shared_components_and_private_boundaries() {
    let env: ProtocolEnvelope<ScanReport> =
        serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json")).unwrap();
    let mut scan = env.payload;
    let private = export(&scan, "build-a").unwrap();
    assert!(!private.to_string().contains("build-tool"));
    scan.occurrences[1].source_classification = SourceClassification::PublicRegistry;
    let mut edge = scan.edges[0].clone();
    edge.target = EdgeTarget::Occurrence {
        id: scan.occurrences[2].id.clone(),
    };
    scan.edges.push(edge);
    let mut doc = export(&scan, "build-a").unwrap();
    assert!(compare(&scan, "build-b", &doc).is_err());
    let result = compare(&scan, "build-a", &doc).unwrap();
    assert_eq!(result["relationships"], 3);
    assert_eq!(result["onlyInBuild"], serde_json::json!([]));
    doc["dependencies"] = serde_json::json!([]);
    doc["components"][0]["purl"] = "pkg:unknown/test@1".into();
    let r = compare(&scan, "build-a", &doc).unwrap();
    assert_eq!(r["unresolved"], 1);
    assert_eq!(r["graphComplete"], false);
    doc["components"][1]["bom-ref"] = doc["components"][0]["bom-ref"].clone();
    assert!(compare(&scan, "build-a", &doc).is_err());
}

#[test]
fn cyclonedx_17_compares_the_same_inventory_without_copying_metadata() {
    let scan = serde_json::from_str::<ProtocolEnvelope<ScanReport>>(include_str!(
        "../../../examples/protocol/full-scan.v1.json"
    ))
    .unwrap()
    .payload;
    let mut doc = export(&scan, "demo").unwrap();
    assert_eq!(doc["specVersion"], "1.6");
    doc["metadata"]["timestamp"] = "2026-12-01T00:00:00Z".into();
    doc["components"][0]["version"] = "1.2.4".into();
    doc["components"][0]["purl"] = "pkg:npm/sample-lib@1.2.4".into();
    let previous = compare(&scan, "demo", &doc).unwrap();
    doc["specVersion"] = "1.7".into();
    doc["metadata"]["properties"] = serde_json::json!([{"name":"private","value":"SECRET_CANARY"}]);
    let diff = compare(&scan, "demo", &doc).unwrap();
    assert_eq!(diff, previous);
    assert_eq!(
        diff["onlyInBuild"],
        serde_json::json!(["pkg:npm/sample-lib@1.2.4"])
    );
    assert_eq!(
        diff["onlyInLock"],
        serde_json::json!(["pkg:npm/sample-lib@1.2.3"])
    );
    assert_eq!(diff["graphComplete"], true);
    assert!(!diff.to_string().contains("SECRET_CANARY"));
    assert!(compare(&scan, "other", &doc).is_err());
    for unsupported in ["1.5", "1.70", "1.8", "2.0"] {
        doc["specVersion"] = unsupported.into();
        assert!(compare(&scan, "demo", &doc).is_err());
    }
}

#[test]
fn cyclonedx_17_distinguishes_missing_lists_from_empty_lists() {
    let scan = serde_json::from_str::<ProtocolEnvelope<ScanReport>>(include_str!(
        "../../../examples/protocol/full-scan.v1.json"
    ))
    .unwrap()
    .payload;
    let mut doc = serde_json::json!({
        "bomFormat":"CycloneDX","specVersion":"1.7","version":1,
        "metadata":{"timestamp":"2026-12-01T00:00:00Z","component":{"type":"application","name":"demo","bom-ref":"app"}},
        "components":[{"type":"library","name":"unknown","bom-ref":"lib"}],
        "dependencies":[{"ref":"app","dependsOn":["lib"]},{"ref":"lib"}]
    });
    let partial = compare(&scan, "demo", &doc).unwrap();
    assert_eq!(partial["unresolved"], 1);
    assert_eq!(partial["relationships"], 1);
    assert_eq!(partial["graphComplete"], false);
    doc["dependencies"][1]["dependsOn"] = serde_json::json!([]);
    assert_eq!(compare(&scan, "demo", &doc).unwrap()["graphComplete"], true);
    for invalid in [
        serde_json::json!(null),
        serde_json::json!(["unknown"]),
        serde_json::json!(["lib", "lib"]),
    ] {
        doc["dependencies"][0]["dependsOn"] = invalid;
        assert!(compare(&scan, "demo", &doc).is_err());
    }
    doc["dependencies"] = serde_json::json!({});
    assert!(compare(&scan, "demo", &doc).is_err());
}
