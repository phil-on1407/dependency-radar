use super::*;
pub(super) fn parse(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    let lock = toml_doc(text)?;
    if !matches!(lock["version"].as_u64(), Some(3 | 4)) {
        return Err("Expected Cargo lock version 3 or 4.");
    }
    let manifest = files
        .get("Cargo.toml")
        .map(|s| toml_doc(s))
        .transpose()?
        .unwrap_or(Value::Null);
    let mut roots = BTreeMap::new();
    if let Some(n) = manifest["package"]["name"].as_str() {
        roots.insert(n.to_string(), (g.dir.clone(), manifest.clone()));
    }
    for (path, raw) in files {
        if let Some(dir) = path.strip_suffix("/Cargo.toml") {
            if items(&manifest["workspace"]["members"])
                .filter_map(Value::as_str)
                .any(|m| {
                    m == dir
                        || m.strip_suffix('*').is_some_and(|prefix| {
                            dir.strip_prefix(prefix)
                                .is_some_and(|tail| !tail.contains('/'))
                        })
                })
            {
                let child = toml_doc(raw)?;
                roots.insert(
                    string(&child["package"], "name")?.to_string(),
                    (dir.into(), child),
                );
            }
        }
    }
    let mut index: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut parents = vec![];
    for p in lock["package"]
        .as_array()
        .ok_or("Missing Cargo packages.")?
    {
        let n = string(p, "name")?;
        let v = string(p, "version")?;
        let src = p["source"].as_str().unwrap_or("");
        let origin = match src {
            "registry+https://github.com/rust-lang/crates.io-index"
            | "sparse+https://index.crates.io/" => Source::PublicRegistry,
            "" => Source::LocalPath,
            s if s.starts_with("git+") => Source::Git,
            _ => Source::PrivateOrInternal,
        };
        let id = g.add(
            &format!("{n}@{v}-{}", stable_id("origin", &[src])),
            n,
            Some(semver(v).ok_or("Invalid Cargo SemVer.")?),
            origin,
        )?;
        let member = roots.get(n).filter(|_| src.is_empty());
        if let Some((ws, _)) = member {
            g.last().workspace = ws.clone();
            g.last().relative_locator.clear();
            g.inv.root_id.get_or_insert(id.clone());
        }
        for key in [n.into(), format!("{n} {v}"), format!("{n} {v} ({src})")] {
            index.entry(key).or_default().push(id.clone());
        }
        parents.push((id, p, member));
    }
    if g.inv.root_id.is_none() {
        g.issue(
            "missing_manifest",
            "Cannot establish Cargo workspace membership.",
            None,
        )
    }
    for (id, p, member) in parents {
        for dep in items(&p["dependencies"]) {
            let key = dep.as_str().ok_or("Invalid Cargo dependency.")?;
            let n = key
                .split_whitespace()
                .next()
                .ok_or("Empty Cargo reference.")?;
            let target = unique(index.get(key));
            let mut kind = Kind::Runtime;
            let mut req = key.split(" (").next().unwrap().to_string();
            if let Some((_, m)) = member {
                for (cfg, table) in std::iter::once(("", m))
                    .chain(fields(&m["target"]).map(|(k, v)| (k.as_str(), v)))
                {
                    for (section, k) in [
                        ("dependencies", Kind::Runtime),
                        ("dev-dependencies", Kind::Dev),
                        ("build-dependencies", Kind::Build),
                    ] {
                        if let Some(d) = table[section].get(n) {
                            let constraint =
                                d.as_str().or_else(|| d["version"].as_str()).unwrap_or("*");
                            if let Some(v) = key.split_whitespace().nth(1) {
                                if let (Ok(r), Ok(v)) = (
                                    semver::VersionReq::parse(constraint),
                                    semver::Version::parse(v),
                                ) {
                                    if !r.matches(&v) {
                                        continue;
                                    }
                                }
                            }
                            kind = if d["optional"] == true {
                                Kind::Optional
                            } else {
                                k
                            };
                            req = if cfg.is_empty() {
                                constraint.into()
                            } else {
                                format!("{constraint} [{cfg}, activation unknown]")
                            };
                        }
                    }
                }
            }
            g.edge(&id, target, n, &req, kind, None)?;
        }
    }
    Ok(())
}
