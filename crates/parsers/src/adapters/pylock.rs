use super::*;

fn name(p: &Value) -> Result<String> {
    let raw = string(p, "name")?;
    if raw.len() > 256
        || !raw.starts_with(|c: char| c.is_ascii_alphanumeric())
        || !raw.ends_with(|c: char| c.is_ascii_alphanumeric())
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err("Invalid Python package name.");
    }
    Ok(python::normalize(raw))
}

fn version(p: &Value) -> Result<Option<String>> {
    p.get("version")
        .map(|v| {
            v.as_str()
                .filter(|s| s.len() <= 256)
                .and_then(|s| s.parse::<pep440_rs::Version>().ok())
                .map(|v| v.to_string())
                .ok_or("Invalid PEP 440 version.")
        })
        .transpose()
}

fn origin(p: &Value) -> Source {
    if p.get("directory").is_some() {
        return Source::LocalPath;
    }
    if let Some(vcs) = p.get("vcs") {
        return if vcs["type"] == "git" {
            Source::Git
        } else {
            Source::Unknown
        };
    }
    if p.get("archive").is_some() || p["version"].as_str().is_some_and(|v| v.contains('+')) {
        return Source::Unknown;
    }
    if let Some(index) = p.get("index") {
        if !matches!(
            index.as_str(),
            Some("https://pypi.org/simple" | "https://pypi.org/simple/")
        ) {
            return Source::PrivateOrInternal;
        }
    }
    // A path can override a URL. Require every artifact to agree on the public host.
    let mut artifacts = p
        .get("sdist")
        .into_iter()
        .chain(items(&p["wheels"]))
        .peekable();
    if artifacts.peek().is_some()
        && artifacts.all(|a| {
            a.get("path").is_none()
                && a["url"]
                    .as_str()
                    .is_some_and(|url| url.starts_with("https://files.pythonhosted.org/packages/"))
        })
    {
        Source::PublicRegistry
    } else {
        Source::Unknown
    }
}

pub(super) fn parse(g: &mut Graph, text: &str, _: &Files) -> Result<()> {
    let mut doc = toml_doc(text)?;
    if doc["lock-version"] != "1.0" {
        return Err("Expected pylock format 1.0.");
    }
    if string(&doc, "created-by")?.is_empty() {
        return Err("Missing pylock creator.");
    }
    let packages = doc
        .get_mut("packages")
        .and_then(Value::as_array_mut)
        .ok_or("Missing pylock packages.")?;
    if packages.is_empty() {
        return Err("No pylock packages to inspect.");
    }
    let mut index: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut missing_lists = false;
    for p in packages.iter_mut() {
        let n = name(p)?;
        let v = version(p)?;
        // Exporters may reorder wheels without changing the package or its source.
        if let Some(wheels) = p.get_mut("wheels") {
            wheels
                .as_array_mut()
                .ok_or("Invalid pylock wheels.")?
                .sort_by_cached_key(Value::to_string);
        }
        let marker = p.get("marker").map(|_| string(p, "marker")).transpose()?;
        let identity = [
            "index",
            "directory",
            "vcs",
            "archive",
            "sdist",
            "wheels",
            "marker",
            "requires-python",
        ]
        .map(|key| p[key].to_string());
        let source = stable_id("source", &identity.each_ref().map(String::as_str));
        let key = format!("{n}@{}-{source}", v.as_deref().unwrap_or("unknown"));
        let id = g.add(&key, &n, v.as_deref(), origin(p))?;
        g.last().original_name = string(p, "name")?.into();
        g.last().target_platform = marker.filter(|s| safe(s)).map(str::to_owned);
        if let Some(ver) = v {
            index
                .entry(format!("{n}=={ver}"))
                .or_default()
                .push(id.clone());
        } else {
            g.issue("pylock_version", "Package has no locked version.", None);
        }
        index.entry(n).or_default().push(id);
    }

    for (i, p) in packages.iter().enumerate() {
        let Some(deps) = p.get("dependencies") else {
            missing_lists = true;
            continue;
        };
        let parent = g.inv.occurrences[i].id.clone();
        for dep in deps.as_array().ok_or("Invalid pylock dependency list.")? {
            let n = name(dep)?;
            let v = version(dep)?;
            let selector = v
                .as_ref()
                .map_or_else(|| n.clone(), |ver| format!("{n}=={ver}"));
            let target = if fields(dep).all(|(k, _)| matches!(k.as_str(), "name" | "version")) {
                unique(index.get(&selector))
            } else {
                None
            };
            g.edge(&parent, target, &n, "unspecified", Kind::Unknown, None)?;
        }
    }
    if missing_lists {
        g.issue(
            "pylock_dependencies",
            "Some pylock packages omit dependency lists. Parent relationships are incomplete.",
            None,
        );
    }
    Ok(())
}
