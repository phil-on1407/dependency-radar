use philon_radar_advisory::offline::*;
use philon_radar_core::{AdvisoryLookup, LookupKey, LookupResult};
use philon_radar_local::CancellationFlag;

fn feed(withdrawn: bool) -> Vec<u8> {
    let mut record = serde_json::json!({"id":"GHSA-35jh-r3h4-6jhm","modified":"2026-12-18T00:00:00Z","affected":[{"package":{"ecosystem":"npm","name":"lodash"},"ranges":[{"type":"SEMVER","events":[{"introduced":"0"},{"fixed":"4.17.21"}]}]}]});
    if withdrawn {
        record["withdrawn"] = "2026-12-18T00:00:00Z".into()
    }
    serde_json::to_vec(&serde_json::json!({"source":"OSV","ecosystem":"npm","generated":"2026-12-18T00:00:00Z","license":"Synthetic","complete":true,"records":[record]})).unwrap()
}
#[test]
fn generation_rollback_and_matching() {
    let mut db = Index::open(":memory:").unwrap();
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-19T00:00:00Z")
        .unwrap()
        .timestamp();
    let data = feed(false);
    let digest = preview(&data, now).unwrap().sha256;
    let flag = CancellationFlag::new();
    assert!(db.import(&data, &digest, now, 1, &flag).is_err());
    db.import(&data, &digest, now, BUDGET, &flag).unwrap();
    let mut incomplete: serde_json::Value = serde_json::from_slice(&data).unwrap();
    incomplete["complete"] = false.into();
    for bad in [
        b"PK../escape".as_slice(),
        b"\x1f\x8b",
        incomplete.to_string().as_bytes(),
    ] {
        assert!(preview(bad, now).is_err())
    }
    let withdrawn = feed(true);
    let sha = preview(&withdrawn, now).unwrap().sha256;
    flag.cancel();
    assert!(db.import(&withdrawn, &sha, now, BUDGET, &flag).is_err());
    assert!(db
        .import(&withdrawn, &digest, now, BUDGET, &CancellationFlag::new())
        .is_err());
    let k = LookupKey::new("npm", "lodash", "4.17.20");
    let flag = CancellationFlag::new();
    let keys = [k.clone()];
    let lookup = db.load_for(now, &keys, &flag).unwrap();
    assert_eq!(
        lookup.retry_key(&k),
        LookupResult::Ok {
            advisory_ids: vec!["GHSA-35jh-r3h4-6jhm".into()]
        }
    );
    assert_eq!(
        lookup.retry_key(&LookupKey::new("npm", "lodash", "4.17.21")),
        LookupResult::Ok {
            advisory_ids: vec![]
        }
    );
    assert!(matches!(
        lookup.retry_key(&LookupKey::new("PyPI", "lodash", "4.17.20")),
        LookupResult::Failed { .. }
    ));
    assert!(matches!(
        db.load_for(now + 9 * 86400, &keys, &flag)
            .unwrap()
            .retry_key(&k),
        LookupResult::Failed { .. }
    ));
    db.import(&withdrawn, &sha, now, BUDGET, &CancellationFlag::new())
        .unwrap();
    assert_eq!(
        db.load_for(now, &keys, &flag).unwrap().retry_key(&k),
        LookupResult::Ok {
            advisory_ids: vec![]
        }
    );
    assert_eq!(db.history(now).unwrap().len(), 2);
    db.clear().unwrap();
    assert!(db.load_for(now, &keys, &flag).is_err());
}

#[test]
fn refreshing_one_ecosystem_never_evicts_another() {
    let mut db = Index::open(":memory:").unwrap();
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-19T00:00:00Z")
        .unwrap()
        .timestamp();
    let npm = feed(false);
    let ruby = String::from_utf8(npm.clone())
        .unwrap()
        .replace("npm", "RubyGems")
        .replace("GHSA-35jh-r3h4-6jhm", "GHSA-0000-0000-0002")
        .into_bytes();
    for data in [&npm, &ruby, &ruby, &ruby, &ruby] {
        let digest = preview(data, now).unwrap().sha256;
        db.import(data, &digest, now, BUDGET, &CancellationFlag::new())
            .unwrap();
    }
    let history = db.history(now).unwrap();
    assert_eq!(history.len(), 4);
    assert_eq!(history.iter().filter(|r| r.active).count(), 2);
    let keys = ["npm", "RubyGems"].map(|eco| LookupKey::new(eco, "lodash", "4.17.20"));
    let lookup = db.load_for(now, &keys, &CancellationFlag::new()).unwrap();
    for (eco, id) in [
        ("npm", "GHSA-35jh-r3h4-6jhm"),
        ("RubyGems", "GHSA-0000-0000-0002"),
    ] {
        assert_eq!(
            lookup.retry_key(&LookupKey::new(eco, "lodash", "4.17.20")),
            LookupResult::Ok {
                advisory_ids: vec![id.into()]
            }
        );
    }
}

#[test]
fn active_feeds_survive_budget_failure_and_conflicting_ids_never_share_details() {
    let mut db = Index::open(":memory:").unwrap();
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-19T00:00:00Z")
        .unwrap()
        .timestamp();
    let flag = CancellationFlag::new();
    let mut npm = feed(false);
    let ruby = String::from_utf8(npm.clone())
        .unwrap()
        .replace("npm", "RubyGems")
        .into_bytes();
    let cap = ruby.len() * 4;
    npm.resize(cap, b' ');
    let original = preview(&npm, now).unwrap().sha256;
    db.import(&npm, &original, now, BUDGET, &flag).unwrap();
    let digest = preview(&ruby, now).unwrap().sha256;
    assert!(db.import(&ruby, &digest, now, cap, &flag).is_err());
    let history = db.history(now).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].sha256, original);
    db.import(&ruby, &digest, now, BUDGET, &flag).unwrap();
    let keys = ["npm", "RubyGems"].map(|eco| LookupKey::new(eco, "lodash", "4.17.20"));
    assert!(db.load_for(now, &keys, &flag).is_err());
    let only_npm = db.load_for(now, &keys[..1], &flag).unwrap();
    assert_eq!(only_npm.source_status().revision, Some(original));
    assert!(matches!(
        only_npm.retry_key(&keys[1]),
        LookupResult::Failed { .. }
    ));
}
