use crate::{stable_id, EdgeTarget, Occurrence, ScanReport, SourceClassification};
use packageurl::PackageUrl;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, String>;

const TYPES: &[(&str, &str)] = &[
    ("npm", "npm"),
    ("PyPI", "pypi"),
    ("crates.io", "cargo"),
    ("RubyGems", "gem"),
    ("Go", "golang"),
    ("Packagist", "composer"),
    ("Pub", "pub"),
    ("Maven", "maven"),
    ("NuGet", "nuget"),
];
fn safe(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 256
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._+@".contains(&b))
        && !v.contains("..")
}
fn purl(o: &Occurrence) -> Option<String> {
    if o.source_classification != SourceClassification::PublicRegistry {
        return None;
    }
    let ty = TYPES.iter().find(|(e, _)| *e == o.ecosystem)?.1;
    let v = o.version.exact_value()?;
    let (namespace, n) = o
        .canonical_name
        .rsplit_once(if ty == "maven" { ':' } else { '/' })
        .unwrap_or(("", &o.canonical_name));
    if !safe(n) || !safe(v) || (!namespace.is_empty() && !namespace.split('/').all(safe)) {
        return None;
    }
    let mut p = PackageUrl::new(ty, n).ok()?;
    if !namespace.is_empty() {
        p.with_namespace(namespace);
    }
    p.with_version(v);
    Some(p.to_string())
}
pub fn export(scan: &ScanReport, artifact: &str) -> Result<Value> {
    if !safe(artifact) {
        return Err("Use a short artifact label without paths.".into());
    }
    let mut components = vec![];
    let mut refs = BTreeMap::new();
    let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    graph.insert("application".into(), BTreeSet::new());
    for o in &scan.occurrences {
        if o.relative_locator.is_empty() {
            refs.insert(&o.id, "application".to_string());
            continue;
        }
        if let Some(p) = purl(o) {
            let id = stable_id("component", &[&p, &o.id]);
            components.push(json!({"type":"library","name":o.canonical_name,"version":o.version.exact_value(),"bom-ref":id,"purl":p,"scope":if o.is_optional{"optional"}else{"required"}}));
            refs.insert(&o.id, id.clone());
            graph.insert(id, BTreeSet::new());
        }
    }
    for e in &scan.edges {
        if let EdgeTarget::Occurrence { id } = &e.target {
            if let (Some(a), Some(b)) = (refs.get(&e.parent_id), refs.get(id)) {
                if a != b {
                    graph.get_mut(a).unwrap().insert(b.clone());
                }
            }
        }
    }
    let deps: Vec<_> = graph
        .iter()
        .map(|(k, v)| json!({"ref":k,"dependsOn":v}))
        .collect();
    Ok(
        json!({"bomFormat":"CycloneDX","specVersion":"1.6","version":1,
 "metadata":{"timestamp":chrono::Utc::now().to_rfc3339(),"component":{"type":"application","name":artifact,"bom-ref":"application"},"properties":[{"name":"philon:scope","value":"public lockfile inventory"}]},
 "components":components,"dependencies":deps}),
    )
}
fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.is_empty() && s.len() < 1024)
        .ok_or_else(|| format!("Missing or invalid {k}."))
}
pub fn compare(scan: &ScanReport, artifact: &str, doc: &Value) -> Result<Value> {
    let meta = &doc["metadata"];
    let app = &meta["component"];
    if doc["bomFormat"] != "CycloneDX"
        || !matches!(doc["specVersion"].as_str(), Some("1.6" | "1.7"))
        || !safe(artifact)
        || app["name"] != artifact
    {
        return Err("Expected a CycloneDX 1.6 or 1.7 document for the selected artifact.".into());
    }
    let generated = field(meta, "timestamp")?;
    chrono::DateTime::parse_from_rfc3339(generated).map_err(|_| "Invalid generation time.")?;
    let mut refs = BTreeSet::from([field(app, "bom-ref")?]);
    let mut build = BTreeSet::new();
    let mut unresolved = 0;
    let components = doc["components"].as_array().ok_or("Missing components.")?;
    if components.len() > 50000 {
        return Err("Too many components.".into());
    }
    for c in components {
        if !refs.insert(field(c, "bom-ref")?) {
            return Err("Duplicate component reference.".into());
        }
        let parsed = c["purl"]
            .as_str()
            .and_then(|s| s.parse::<PackageUrl>().ok());
        if let Some(p) = parsed.filter(|p| {
            TYPES.iter().any(|(_, t)| *t == p.ty())
                && p.version().is_some_and(safe)
                && p.qualifiers().is_empty()
                && p.subpath().is_none()
                && safe(p.name())
                && p.namespace().is_none_or(|ns| ns.split('/').all(safe))
                && c["version"].as_str() == p.version()
        }) {
            build.insert(p.to_string());
        } else {
            unresolved += 1
        }
    }
    let mut seen = BTreeSet::new();
    let mut count = 0;
    let dependencies = match doc.get("dependencies") {
        None => &[][..],
        Some(rows) => rows.as_array().ok_or("Invalid dependencies.")?.as_slice(),
    };
    let mut explicit_lists = true;
    for row in dependencies {
        let id = field(row, "ref")?;
        if !refs.contains(id) || !seen.insert(id) {
            return Err("Unknown or duplicate dependency reference.".into());
        }
        let Some(list) = row.get("dependsOn") else {
            explicit_lists = false;
            continue;
        };
        let mut children = BTreeSet::new();
        for child in list.as_array().ok_or("Invalid dependency list.")? {
            let child = child.as_str().ok_or("Invalid reference.")?;
            if !refs.contains(child) || !children.insert(child) {
                return Err("Unknown or duplicate component reference.".into());
            }
            count += 1;
        }
    }
    let locked: BTreeSet<_> = scan.occurrences.iter().filter_map(purl).collect();
    Ok(
        json!({"schemaVersion":"1.0.0","artifact":artifact,"generated":generated,"scope":"Build inventory only. Runtime execution is unknown.","components":components.len(),"unresolved":unresolved,"relationships":count,"graphComplete":explicit_lists && seen==refs,
 "onlyInBuild":build.difference(&locked).collect::<Vec<_>>(),"onlyInLock":locked.difference(&build).collect::<Vec<_>>() }),
    )
}
