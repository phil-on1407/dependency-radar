use super::*;
fn version(raw: &str) -> Option<String> {
    let raw = raw.split('+').next()?;
    let (base, suffix) = raw.split_once('-').unwrap_or((raw, ""));
    let mut parts: Vec<_> = base
        .split('.')
        .map(str::parse::<u32>)
        .collect::<std::result::Result<_, _>>()
        .ok()?;
    if parts.len() > 4 {
        return None;
    }
    if parts.len() == 4 && parts[3] == 0 {
        parts.pop();
    }
    while parts.len() < 3 {
        parts.push(0)
    }
    let mut s = parts
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".");
    if !suffix.is_empty() {
        semver::Prerelease::new(suffix).ok()?;
        s.push('-');
        s.push_str(&suffix.to_ascii_lowercase());
    }
    Some(s)
}
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
pub(super) fn parse(g: &mut Graph, text: &str, _: &Files) -> Result<()> {
    let doc = json(text)?;
    if !matches!(doc["version"].as_u64(), Some(1 | 2)) || !doc["dependencies"].is_object() {
        return Err("Expected NuGet package lock format 1 or 2.");
    }
    for (target, packages) in fields(&doc["dependencies"]) {
        if !safe(target) || !packages.is_object() {
            return Err("Invalid NuGet framework.");
        }
        let root = g.root(target)?;
        let mut ids = BTreeMap::new();
        for (name, p) in fields(packages) {
            if !valid(name) {
                return Err("Invalid NuGet name.");
            }
            let n = name.to_ascii_lowercase();
            let v = p["resolved"].as_str().and_then(version);
            let source = match p["source"].as_str() {
                Some("https://api.nuget.org/v3/index.json") => Source::PublicRegistry,
                Some(_) => Source::PrivateOrInternal,
                None if p["type"] == "Project" => Source::LocalPath,
                _ => Source::Unknown,
            };
            if v.is_none() {
                g.issue(
                    "nuget_unresolved",
                    "No resolved NuGet release in this target.",
                    None,
                )
            }
            let id = g.add(&format!("{target}:{n}"), &n, v.as_deref(), source)?;
            g.last().original_name = name.clone();
            g.last().target_platform = Some(target.clone());
            if ids.insert(n, id).is_some() {
                return Err("Duplicate NuGet package in framework.");
            }
        }
        for (name, p) in fields(packages) {
            let id = &ids[&name.to_ascii_lowercase()];
            if p["type"] == "Direct" {
                g.edge(
                    &root,
                    Some(id),
                    name,
                    p["requested"].as_str().unwrap_or("*"),
                    Kind::Runtime,
                    None,
                )?
            }
            for (dep, range) in fields(&p["dependencies"]) {
                g.edge(
                    id,
                    ids.get(&dep.to_ascii_lowercase()),
                    dep,
                    range.as_str().unwrap_or("*"),
                    Kind::Runtime,
                    None,
                )?
            }
        }
    }
    Ok(())
}

// Explicit import only. Whitelist coordinates and dependency keys, dropping paths,
// restore settings, packageFolders and all source metadata.
pub fn assets(text: &str) -> Result<Value> {
    if text.len() > 16 * 1024 * 1024 {
        return Err("Assets file exceeds size limit.");
    }
    let doc = json(text)?;
    if doc["version"] != 3 || !doc["targets"].is_object() {
        return Err("Expected project.assets.json version 3.");
    }
    let mut out = vec![];
    for (target, pkgs) in fields(&doc["targets"]) {
        if !target.split('/').all(valid) {
            return Err("Invalid framework key.");
        }
        for (key, p) in fields(pkgs) {
            if p["type"] != "package" {
                continue;
            }
            let (name, raw) = key.split_once('/').ok_or("Invalid assets coordinate.")?;
            if !valid(name) {
                return Err("Unsafe package name.");
            }
            out.push(serde_json::json!({"target":target,"package":name.to_ascii_lowercase(),"version":version(raw),"dependencies":fields(&p["dependencies"]).map(|(n,_)|n).filter(|n|valid(n)).collect::<Vec<_>>() }));
        }
    }
    Ok(serde_json::json!({"schemaVersion":"1.0.0","ecosystem":"NuGet","inventory":out}))
}
#[test]
fn assets_drop_private_paths() {
    let v=assets(r#"{"version":3,"packageFolders":{"/CANARY":{}},"targets":{"net8.0":{"LIB/1.0":{"type":"package","path":"/CANARY"}}}}"#).unwrap();
    assert!(!v.to_string().contains("CANARY"));
    assert_eq!(v["inventory"][0]["version"], "1.0.0");
}
