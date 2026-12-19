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
