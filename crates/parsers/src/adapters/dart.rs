use super::*;
pub(super) fn parse(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    let lock = yaml::read(text).ok_or("Unsafe or malformed pub lockfile.")?;
    let pkgs = lock
        .get("packages")
        .and_then(yaml::Node::map)
        .ok_or("Missing Pub packages.")?;
    let manifest = files
        .get("pubspec.yaml")
        .map(|s| yaml::read(s).ok_or("Invalid pubspec.yaml."))
        .transpose()?;
    let name = manifest
        .as_ref()
        .and_then(|m| yfield(m, "name"))
        .unwrap_or("pub-project");
    let root = g.root(name)?;
    let mut ids = BTreeMap::new();
    let mut flat = BTreeSet::new();
    for (n, node) in pkgs {
        let p = node.map().ok_or("Invalid Pub package.")?;
        let source = yfield(p, "source").unwrap_or("");
        let host = p
            .get("description")
            .and_then(yaml::Node::map)
            .and_then(|m| yfield(m, "url"));
        let origin = match source {
            "hosted" if matches!(host, Some("https://pub.dev" | "https://pub.dartlang.org")) => {
                Source::PublicRegistry
            }
            "hosted" => Source::PrivateOrInternal,
            "path" | "sdk" => Source::LocalPath,
            "git" => Source::Git,
            _ => Source::Unknown,
        };
        let v = yfield(p, "version")
            .and_then(semver)
            .ok_or("Invalid Pub release.")?;
        let id = g.add(&format!("{source}:{n}@{v}"), n, Some(v), origin)?;
        let scope = yfield(p, "dependency").unwrap_or("");
        g.last().is_dev = scope == "direct dev";
        match scope {
            "direct main" | "direct dev" => {
                let (key, k) = if scope == "direct dev" {
                    ("dev_dependencies", Kind::Dev)
                } else {
                    ("dependencies", Kind::Runtime)
                };
                let req = manifest
                    .as_ref()
                    .and_then(|m| m.get(key))
                    .and_then(yaml::Node::map)
                    .and_then(|m| yfield(m, n))
                    .unwrap_or(v);
                g.edge(&root, Some(&id), n, req, k, Some(node.line))?;
            }
            _ => {
                flat.insert(n.as_str());
            }
        }
        ids.insert(n.clone(), id);
    }
    if let Some(raw) = files.get("pub-deps.json") {
        let graph = json(raw)?;
        if graph["root"] != name {
            return Err("Pub graph does not match project.");
        }
        for p in items(&graph["packages"]) {
            let parent = string(p, "name")?;
            if parent == name {
                continue;
            }
            let id = ids.get(parent).ok_or("Unknown Pub graph parent.")?;
            if yfield(pkgs[parent].map().unwrap(), "version") != p["version"].as_str() {
                return Err("Pub graph version mismatch.");
            }
            for child in items(&p["dependencies"]).filter_map(Value::as_str) {
                g.edge(id, ids.get(child), child, "locked", Kind::Runtime, None)?;
                flat.remove(child);
            }
        }
    }
    if !flat.is_empty() {
        g.issue(
            "pub_flat",
            "Transitive packages have no known parent. Supply a matching pub-deps.json.",
            None,
        )
    }
    Ok(())
}
