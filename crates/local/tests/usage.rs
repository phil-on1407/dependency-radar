use philon_radar_local::usage::review;
use std::fs;
#[test]
fn static_evidence_is_scoped_and_opt_in() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("app.test.ts"),"import { run as task } from 'lib';\nconst alias=task;\nalias('CANARY_SECRET');\nfunction unrelated(task:()=>void){task()}\nimport(dynamicName)").unwrap();
    fs::write(root.join("broken.js"), "function (").unwrap();
    fs::write(root.join("unused.js"), "import unused from 'lib';").unwrap();
    fs::write(root.join("other.ts"), "const task = () => 1; task()").unwrap();
    assert_eq!(
        review(&root.join("missing"), "lib", false).unwrap().files,
        0
    );
    let r = review(root, "lib", true).unwrap();
    assert_eq!(r.skipped, 1);
    assert_eq!(r.references.iter().filter(|e| e.kind == "call").count(), 1);
    assert!(r.references.iter().any(|e| e.line == 3 && e.test_only));
    assert!(r.references.iter().any(|e| e.kind == "dynamic"));
    assert_eq!(
        r.references.iter().filter(|e| e.kind == "import").count(),
        2
    );
    assert!(!serde_json::to_string(&r).unwrap().contains("CANARY"));
}
