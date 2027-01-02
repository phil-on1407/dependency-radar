use philon_radar_core::{
    EdgeKind, EdgeTarget, ProtocolEnvelope, ScanMode, ScanReport, SourceClassification as Source,
};
use philon_radar_engine::{run_repository_scan, RepositoryScanOptions};
use philon_radar_local::CancellationFlag;
use std::{collections::BTreeSet, fs, path::Path};

fn scan(path: &Path) -> ProtocolEnvelope<ScanReport> {
    run_repository_scan(RepositoryScanOptions {
        root: path,
        mode: ScanMode::LocalOnly,
        check_installed: false,
        destination: "",
        consent_policy: None,
        lookup: None,
        storage: None,
        cancel: &CancellationFlag::new(),
    })
    .unwrap()
}

fn check(folder: &str, lock: &str, expected: &str) -> ProtocolEnvelope<ScanReport> {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(folder);
    let target = root.join("stack");
    fs::create_dir(&target).unwrap();
    for f in fs::read_dir(fixture).unwrap() {
        let f = f.unwrap();
        if f.path().is_file() {
            fs::copy(f.path(), target.join(f.file_name())).unwrap();
        }
    }
    fs::write(
        root.join("package-lock.json"),
        include_str!("../../../fixtures/npm/v2-no-double-count/package-lock.json"),
    )
    .unwrap();
    let a = scan(root);
    let b = scan(root);
    assert!(
        a.payload
            .occurrences
            .iter()
            .any(|o| o.canonical_name == expected),
        "{folder}: {:?}",
        a.issues
    );
    assert_eq!(a.payload.occurrences, b.payload.occurrences);
    assert_eq!(a.payload.edges, b.payload.edges);
    let ids: BTreeSet<_> = a.payload.occurrences.iter().map(|o| &o.id).collect();
    assert_eq!(ids.len(), a.payload.occurrences.len());
    for e in &a.payload.edges {
        assert!(ids.contains(&e.parent_id));
        e.source_location.validate().unwrap();
        if let EdgeTarget::Occurrence { id } = &e.target {
            assert!(ids.contains(id));
        }
    }
    fs::write(target.join(lock), "[bad").unwrap();
    let bad = scan(root);
    assert!(!bad.coverage.complete, "{folder}: {:?}", bad.issues);
    assert!(bad
        .payload
        .occurrences
        .iter()
        .any(|o| o.canonical_name == "mini-util"));
    a
}

#[test]
fn yarn() {
    let a = check("yarn/classic", "yarn.lock", "real");
    assert!(a.coverage.complete, "{:?}", a.issues);
    assert!(a
        .payload
        .edges
        .iter()
        .any(|e| e.requested_name == "alias" && e.kind == EdgeKind::Runtime));
    let b = check("yarn/modern", "yarn.lock", "a");
    assert!(b
        .payload
        .occurrences
        .iter()
        .any(|o| o.relative_locator.contains("virtual:hash")));
    assert!(b
        .payload
        .occurrences
        .iter()
        .any(|o| o.canonical_name == "b" && o.source_classification != Source::PublicRegistry));
    let t = tempfile::tempdir().unwrap();
    fs::write(
        t.path().join("yarn.lock"),
        include_str!("../../../fixtures/yarn/classic/yarn.lock"),
    )
    .unwrap();
    assert!(!scan(t.path()).coverage.complete);
}
#[test]
fn composer() {
    let a = check("composer", "composer.lock", "vendor/core");
    let edges = &a.payload.edges;
    assert!(edges
        .iter()
        .any(|e| e.requested_name == "vendor/old"
            && matches!(e.target, EdgeTarget::Occurrence { .. })));
    assert!(edges
        .iter()
        .any(|e| e.requested_name == "virtual/log"
            && matches!(e.target, EdgeTarget::Unresolved { .. })));
    assert!(a.payload.occurrences.iter().any(|o| o.is_dev
        && o.source_classification == Source::Git
        && o.version.exact_value().is_none()));
    assert!(!a
        .payload
        .occurrences
        .iter()
        .any(|o| o.canonical_name == "php"));
}
#[test]
fn python() {
    let a = check("python/uv", "uv.lock", "my-lib");
    assert_eq!(
        a.payload
            .occurrences
            .iter()
            .filter(|o| o.canonical_name == "my-lib")
            .count(),
        2
    );
    assert!(a
        .payload
        .edges
        .iter()
        .any(|e| e.requested_range.contains("3.12") && e.requested_range.contains("speed")));
    let b = check("python/poetry", "poetry.lock", "my-lib");
    assert!(b.payload.edges.iter().any(|e| e.kind == EdgeKind::Dev));
}
#[test]
fn cargo() {
    let a = check("cargo", "Cargo.lock", "lib");
    assert_eq!(
        a.payload
            .occurrences
            .iter()
            .filter(
                |o| o.ecosystem == "crates.io" && o.source_classification == Source::PublicRegistry
            )
            .count(),
        2
    );
    assert!(a
        .payload
        .edges
        .iter()
        .any(|e| e.kind == EdgeKind::Optional && e.requested_range.contains("cfg(windows)")));
    assert!(a
        .payload
        .occurrences
        .iter()
        .any(|o| o.canonical_name == "local" && o.source_classification == Source::LocalPath));
    assert!(a
        .payload
        .occurrences
        .iter()
        .any(|o| o.source_classification == Source::Git));
}
#[test]
fn go() {
    let a = check("go", "go.mod", "example.test/fork");
    assert!(a
        .payload
        .occurrences
        .iter()
        .any(|o| o.version.exact_value() == Some("v1.1.0-20240506070809-123456789abc")));
    assert!(!a
        .payload
        .occurrences
        .iter()
        .any(|o| o.canonical_name == "example.test/unused"));
    let tmp = tempfile::tempdir().unwrap();
    fs::write(
        tmp.path().join("go.mod"),
        "module example.test/wrong\nrequire example.test/old v1.0.0",
    )
    .unwrap();
    fs::write(
        tmp.path().join("go-build-list.json"),
        include_str!("../../../fixtures/go/go-build-list.json"),
    )
    .unwrap();
    let b = scan(tmp.path());
    assert!(!b.coverage.complete);
    assert!(b
        .payload
        .occurrences
        .iter()
        .all(|o| o.version.exact_value().is_none()));
}
#[test]
fn jvm() {
    let a = check("jvm", "pom.xml", "org.test:lib");
    assert!(a.payload.edges.iter().any(|e| e.kind == EdgeKind::Dev
        && e.requested_range.contains("[1.0,2.0)")
        && e.requested_range.contains("skip:x")));
    assert!(!a
        .payload
        .occurrences
        .iter()
        .any(|o| o.canonical_name == "org.test:bom"));
    assert!(a
        .payload
        .occurrences
        .iter()
        .any(|o| o.target_platform.as_deref() == Some("compileClasspath,runtimeClasspath")));
    let t = tempfile::tempdir().unwrap();
    fs::write(
        t.path().join("pom.xml"),
        "<!DOCTYPE project [<!ENTITY x SYSTEM 'file:///CANARY'>]><project>&x;</project>",
    )
    .unwrap();
    assert!(!scan(t.path()).coverage.complete);
}
#[test]
fn nuget() {
    let a = check("nuget", "packages.lock.json", "lib");
    assert_eq!(
        a.payload
            .occurrences
            .iter()
            .filter(|o| o.canonical_name == "lib")
            .count(),
        2
    );
    assert!(a
        .payload
        .occurrences
        .iter()
        .any(|o| o.target_platform.as_deref() == Some("net8.0/linux-x64")));
    assert!(a.payload.edges.iter().any(|e| e.requested_range == "1.*"));
    assert!(!serde_json::to_string(&a).unwrap().contains("CANARY"));
}
#[test]
fn dart() {
    let a = check("pub", "pubspec.lock", "lint");
    let p = &a.payload;
    assert!(p.occurrences.iter().any(|o| o.canonical_name == "lint"
        && o.is_dev
        && o.source_classification == Source::PublicRegistry));
    assert!(p
        .occurrences
        .iter()
        .any(|o| o.canonical_name == "internal"
            && o.source_classification == Source::PrivateOrInternal));
    assert!(!p.edges.iter().any(|e| e.requested_name == "internal"));
    assert!(!a.coverage.complete);
}

#[test]
fn nested_go_member_honors_workspace_replacement_without_crossing_to_a_sibling() {
    let dir=tempfile::tempdir().unwrap();
    let root=dir.path();
    fs::write(root.join("go.work"),"go 1.23\nuse (\n ./service\n ./missing\n)\nreplace example.test/lib => ./local").unwrap();
    for folder in ["service","sibling"] {
        let path=root.join(folder);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("go.mod"),"module example.test/main\nrequire example.test/lib v1.0.0").unwrap();
        fs::write(path.join("go-build-list.json"),r#"{"mainModule":"example.test/main","workspace":".","modules":[{"Path":"example.test/lib","Version":"v1.0.0"}]}"#).unwrap();
    }
    let env=scan(root);
    let lib=|ws:&str|env.payload.occurrences.iter().find(|o|o.canonical_name=="example.test/lib" && o.workspace==ws).unwrap();
    assert_eq!(lib("service").source_classification,Source::LocalPath);
    assert_eq!(lib("service").version.exact_value(),None);
    assert_eq!(lib("sibling").version.exact_value(),Some("v1.0.0"));
    assert!(env.issues.iter().any(|i|i.code=="go_workspace_member"));
}

#[test]
fn resolved_maven_graph_requires_all_declared_versions_and_connected_edges() {
    let dir=tempfile::tempdir().unwrap();
    let root=dir.path();
    fs::write(root.join("pom.xml"),include_str!("../../../fixtures/jvm/pom.xml")).unwrap();
    fs::write(root.join("package-lock.json"),include_str!("../../../fixtures/npm/v2-no-double-count/package-lock.json")).unwrap();
    let graph=root.join("jvm-graph.json");
    fs::write(&graph,r#"{"format":1,"build":"maven","versions":{"org.test:lib":"1.2.0","org.test:child":"2.0.0"},"edges":[{"from":"org.test:lib","to":"org.test:child"}]}"#).unwrap();
    let env=scan(root);
    assert!(env.coverage.complete,"{:?}",env.issues);
    assert!(env.payload.occurrences.iter().any(|o|o.canonical_name=="org.test:child" && o.version.exact_value()==Some("2.0.0")));
    fs::write(&graph,r#"{"format":1,"build":"maven","versions":{"org.test:lib":"1.2.0","org.test:orphan":"2.0.0"},"edges":[]}"#).unwrap();
    assert!(!scan(root).coverage.complete);
}

#[test]
fn pylock_scopes_names_to_each_file_and_keeps_marker_variants() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let data = include_str!("../../../fixtures/python/pylock/pylock.toml");
    fs::write(root.join("pyproject.toml"), "[project]\nname='app'").unwrap();
    fs::write(root.join("pylock.toml"), data).unwrap();
    fs::write(root.join("pylock.test-1.toml"), data).unwrap();
    for name in ["pylock..toml", "pylock.a.b.toml", "pylock.env.toml.bak"] {
        fs::write(root.join(name), "not a lock").unwrap();
        assert!(philon_radar_local::discovery::supported_input(name).is_none());
    }
    let a = scan(root);
    assert!(a.coverage.complete, "{:?}", a.issues);
    assert_eq!(a.payload.occurrences.len(), 4);
    assert_eq!(a.payload.edges.len(), 2);
    for edge in &a.payload.edges {
        let EdgeTarget::Occurrence { id } = &edge.target else { panic!() };
        let child = a.payload.occurrences.iter().find(|o| &o.id == id).unwrap();
        assert_eq!(child.canonical_name, "mini-util");
        assert!(child.relative_locator.starts_with(&edge.source_location.file));
        assert_eq!(edge.kind, EdgeKind::Unknown);
    }
    let extra = r#"
[[packages]]
name = "mini-util"
version = "2.0"
marker = "python_version >= '3.12'"
dependencies = []
directory = {path = "CANARY_LOCAL"}
"#;
    let path = root.join("pylock.toml");
    fs::write(&path, format!("{data}{extra}")).unwrap();
    let b = scan(root);
    assert!(!b.coverage.complete);
    assert!(b.payload.edges.iter().any(|e| matches!(e.target, EdgeTarget::Unresolved { .. })));
    assert!(b.payload.occurrences.iter().any(|o| o.source_classification == Source::LocalPath
        && o.target_platform.as_deref() == Some("python_version >= '3.12'")));
    let explicit = data.replace("{name = \"mini-util\"}", "{name = \"mini-util\", version = \"1.2.3\"}");
    fs::write(&path, format!("{explicit}{extra}")).unwrap();
    let c = scan(root);
    assert!(c.coverage.complete, "{:?}", c.issues);
    assert_eq!(b.payload.occurrences, c.payload.occurrences);
    assert!(!serde_json::to_string(&c).unwrap().contains("CANARY_LOCAL"));
}

#[test]
fn pylock_incomplete_evidence_keeps_other_inventory() {
    let dir = tempfile::tempdir().unwrap();
    let data = include_str!("../../../fixtures/python/pylock/pylock.toml");
    fs::write(dir.path().join("pylock.toml"), data).unwrap();
    for bad in [
        "[bad".into(),
        data.replace("1.0\"", "2.0\""),
        data.replace("1.2.3", "bad-version"),
        data.replace("dependencies = []", ""),
        data.replace("dependencies = []", "dependencies = false"),
        data.replace("{name = \"mini-util\"}", "{name = \"mini-util\", index = \"CANARY\"}"),
        data.replace("{name = \"mini-util\"}", "{name = \"missing\"}"),
        data.replace("app-lib", "untrusted/name"),
        format!("{data}\n[[packages]]\nname='mini-util'\nversion='1.2.3'\ndependencies=[]\n"),
    ] {
        fs::write(dir.path().join("pylock.dev.toml"), bad).unwrap();
        let a = scan(dir.path());
        assert!(!a.coverage.complete);
        assert!(a.issues.iter().any(|i| i.location.as_ref().is_some_and(|l| l.file == "pylock.dev.toml")));
        assert_eq!(a.payload.occurrences.iter().filter(|o| o.relative_locator.starts_with("pylock.toml#")).count(), 2);
        assert!(!serde_json::to_string(&a).unwrap().contains("CANARY"));
    }
}

#[test]
fn pylock_replacement_preserves_source_and_rejects_incomplete_input() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir(&root).unwrap();
    let file = "pylock.ci.toml";
    let data = include_str!("../../../fixtures/python/pylock/pylock.toml");
    fs::write(root.join(file), data).unwrap();
    let base = scan(&root);
    let new = dir.path().join(file);
    let compare = || philon_radar_engine::replacement::compare(&base.payload, &root, file, &new);
    fs::write(&new, data.replace("1.2.3", "1.2.4")).unwrap();
    let diff = compare().unwrap();
    assert!(diff.added.iter().any(|s| s.contains("PyPI/mini-util@1.2.4")));
    fs::write(&new, data.replace("dependencies = []", "")).unwrap();
    assert!(compare().is_err());
    assert_eq!(fs::read_to_string(root.join(file)).unwrap(), data);
}

#[test]
fn pylock_preserves_identity_across_reordering_and_rejects_duplicate_records() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pylock.toml");
    let header = "lock-version='1.0'\ncreated-by='fixture'\n";
    let a = "[[packages]]\nname='a'\nversion='1'\ndependencies=[{name='b'}]\n";
    let b = "[[packages]]\nname='b'\nversion='1'\ndependencies=[{name='a'}]\n";
    let wheel1 = "{url='https://files.pythonhosted.org/packages/a-1-x.whl'}";
    let wheel2 = "{url='https://files.pythonhosted.org/packages/a-1-y.whl'}";
    let ids = |data| {
        fs::write(&file, data).unwrap();
        let result = scan(dir.path());
        assert_eq!(result.payload.edges.len(), 2);
        result.payload.occurrences.into_iter().map(|o| o.id).collect::<BTreeSet<_>>()
    };
    let one = format!("{header}{a}wheels=[{wheel1},{wheel2}]\n{b}");
    let two = format!("{header}{b}{a}wheels=[{wheel2},{wheel1}]\n");
    assert_eq!(ids(one.clone()), ids(two));
    fs::write(&file, format!("{one}{b}")).unwrap();
    assert!(!scan(dir.path()).coverage.complete);
}
