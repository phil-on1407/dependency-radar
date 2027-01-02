use super::*;
pub(super) fn normalize(name: &str) -> String {
    name.split(['.', '_', '-'])
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}
pub(super) fn uv(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    let doc = toml_doc(text)?;
    if doc["version"] != 1 {
        return Err("Expected uv.lock format 1.");
    }
    build(g, &doc, files, true)
}
pub(super) fn poetry(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    let doc = toml_doc(text)?;
    if !matches!(
        doc["metadata"]["lock-version"].as_str(),
        Some("2.0" | "2.1")
    ) {
        return Err("Expected Poetry lock format 2.0 or 2.1.");
    }
    build(g, &doc, files, false)
}
fn build(g: &mut Graph, doc: &Value, files: &Files, uv: bool) -> Result<()> {
    let py = files
        .get("pyproject.toml")
        .map(|s| toml_doc(s))
        .transpose()?
        .unwrap_or(Value::Null);
    let pkgs = doc["package"].as_array().ok_or("Missing package list.")?;
    let mut index: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut parents = vec![];
    for p in pkgs {
        let raw = string(p, "name")?;
        let n = normalize(raw);
        let v = string(p, "version")?;
        let src = &p["source"];
        let origin = if src.get("editable").is_some()
            || src.get("virtual").is_some()
            || src.get("directory").is_some()
            || matches!(src["type"].as_str(), Some("directory" | "file"))
        {
            Source::LocalPath
        } else if src.get("git").is_some() || src["type"] == "git" {
            Source::Git
        } else if matches!(
            src["registry"].as_str().or(src["url"].as_str()),
            Some("https://pypi.org/simple" | "https://pypi.org/simple/")
        ) {
            Source::PublicRegistry
        } else if !src.is_null() {
            Source::PrivateOrInternal
        } else {
            Source::Unknown
        };
        let ver = v
            .parse::<pep440_rs::Version>()
            .map_err(|_| "Invalid PEP 440 version.")?
            .to_string();
        let key = format!(
            "{n}@{ver}-{}",
            stable_id(
                "src",
                &[
                    &src.to_string(),
                    &p["markers"].to_string(),
                    &p["resolution-markers"].to_string()
                ]
            )
        );
        let id = g.add(&key, &n, Some(&ver), origin)?;
        g.last().original_name = raw.into();
        if src["editable"] == "." || src["virtual"] == "." {
            g.last().relative_locator.clear();
            g.inv.root_id = Some(id.clone());
        }
        let marks = ["markers", "resolution-markers", "groups", "python-versions"]
            .iter()
            .filter_map(|k| p.get(k))
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        if safe(&marks) {
            g.last().target_platform = Some(marks)
        }
        g.last().is_dev = p["category"] == "dev"
            || (p["groups"].is_array() && !items(&p["groups"]).any(|v| v == "main"));
        index.entry(n.clone()).or_default().push(id.clone());
        index
            .entry(format!("{n}=={ver}"))
            .or_default()
            .push(id.clone());
        parents.push((id, p));
    }
    let mut requests = vec![];
    for (id, p) in parents {
        if uv {
            for (kind, field) in [
                (Kind::Runtime, "dependencies"),
                (Kind::Dev, "dev-dependencies"),
                (Kind::Optional, "optional-dependencies"),
            ] {
                let groups = std::iter::once(("", &p[field]))
                    .chain(fields(&p[field]).map(|(k, v)| (k.as_str(), v)));
                for (group, vals) in groups {
                    for d in items(vals) {
                        let n = normalize(string(d, "name")?);
                        let key = if let Some(v) = d["version"].as_str() {
                            format!("{n}=={v}")
                        } else {
                            n.clone()
                        };
                        requests.push((id.clone(), n, key, format!("{group} {d}"), kind));
                    }
                }
            }
        } else {
            for (n, r) in fields(&p["dependencies"]) {
                requests.push((
                    id.clone(),
                    n.clone(),
                    normalize(n),
                    r.to_string(),
                    Kind::Runtime,
                ))
            }
        }
    }
    if g.inv.root_id.is_none() {
        let id = g.root("python-project")?;
        if py.is_null() {
            g.issue(
                "missing_manifest",
                "Missing pyproject.toml. Root dependencies are unknown.",
                None,
            )
        }
        let tool = &py["tool"]["poetry"];
        for (group, v) in std::iter::once(("main", tool))
            .chain(fields(&tool["group"]).map(|(k, v)| (k.as_str(), v)))
        {
            for (n, r) in fields(&v["dependencies"]) {
                if n != "python" {
                    requests.push((
                        id.clone(),
                        n.clone(),
                        normalize(n),
                        format!("{group} {r}"),
                        if group == "main" {
                            Kind::Runtime
                        } else {
                            Kind::Dev
                        },
                    ))
                }
            }
        }
        for r in items(&py["project"]["dependencies"]).filter_map(Value::as_str) {
            let name = r
                .split(|c: char| !c.is_ascii_alphanumeric() && !"-._".contains(c))
                .next()
                .unwrap_or("");
            requests.push((
                id.clone(),
                name.into(),
                normalize(name),
                r.into(),
                Kind::Runtime,
            ))
        }
    }
    for (id, n, key, req, kind) in requests {
        g.edge(&id, unique(index.get(&key)), &n, &req, kind, None)?;
        if !uv && Some(&id) == g.inv.root_id.as_ref() {
            g.inv.edges.last_mut().unwrap().source_location.file =
                g.path.replace("poetry.lock", "pyproject.toml")
        }
    }
    Ok(())
}
