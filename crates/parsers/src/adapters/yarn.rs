use super::*;

#[derive(Default)]
struct Entry {
    selectors: Vec<String>,
    version: String,
    resolution: String,
    deps: Vec<(String, String, Kind, u32)>,
    line: u32,
}
fn unquote(s: &str) -> &str {
    s.trim().trim_matches('"')
}
fn classic(text: &str) -> Result<Vec<Entry>> {
    let mut entries = vec![];
    let mut kind = Kind::Runtime;
    for (i, line) in text.lines().enumerate() {
        let row = line.trim();
        if row.is_empty() || row.starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') {
            let selectors = row
                .strip_suffix(':')
                .ok_or("Malformed Yarn descriptor.")?
                .split(", ")
                .map(|s| unquote(s).to_string())
                .collect();
            entries.push(Entry {
                selectors,
                line: i as u32 + 1,
                ..Default::default()
            });
            continue;
        }
        let e = entries.last_mut().ok_or("Missing Yarn descriptor.")?;
        if line.starts_with("    ") {
            let (n, v) = row.split_once(' ').ok_or("Invalid Yarn dependency.")?;
            e.deps
                .push((unquote(n).into(), unquote(v).into(), kind, i as u32 + 1));
        } else if let Some(v) = row.strip_prefix("version ") {
            e.version = unquote(v).into()
        } else if let Some(url) = row.strip_prefix("resolved ") {
            e.resolution = unquote(url).into()
        } else if row.ends_with(':') {
            kind = if row == "optionalDependencies:" {
                Kind::Optional
            } else {
                Kind::Runtime
            }
        }
    }
    Ok(entries)
}
fn modern(text: &str) -> Result<Vec<Entry>> {
    let map = yaml::read(text).ok_or("Malformed or unsafe Yarn YAML.")?;
    if !matches!(
        map.get("__metadata")
            .and_then(yaml::Node::map)
            .and_then(|m| yfield(m, "version")),
        Some("4" | "6" | "8")
    ) {
        return Err("Unsupported Yarn metadata version.");
    }
    let mut entries = vec![];
    for (key, node) in &map {
        if key == "__metadata" {
            continue;
        }
        let d = node.map().ok_or("Invalid Yarn entry.")?;
        let mut e = Entry {
            selectors: key.split(", ").map(String::from).collect(),
            version: yfield(d, "version").unwrap_or("").into(),
            resolution: yfield(d, "resolution")
                .ok_or("Missing Yarn resolution.")?
                .into(),
            line: node.line,
            deps: vec![],
        };
        for (n, v) in d
            .get("dependencies")
            .and_then(yaml::Node::map)
            .into_iter()
            .flatten()
        {
            let optional = d
                .get("dependenciesMeta")
                .and_then(yaml::Node::map)
                .and_then(|m| m.get(n))
                .and_then(yaml::Node::map)
                .and_then(|m| yfield(m, "optional"))
                == Some("true");
            e.deps.push((
                n.clone(),
                v.scalar().ok_or("Invalid Yarn request.")?.into(),
                if optional {
                    Kind::Optional
                } else {
                    Kind::Runtime
                },
                v.line,
            ));
        }
        entries.push(e)
    }
    Ok(entries)
}
fn split(s: &str) -> Result<(&str, &str)> {
    let pos = s
        .char_indices()
        .skip(1)
        .find(|(_, c)| *c == '@')
        .ok_or("Invalid Yarn selector.")?
        .0;
    Ok((&s[..pos], &s[pos + 1..]))
}
pub(super) fn parse(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    let old = text.lines().any(|l| l.trim() == "# yarn lockfile v1");
    let entries = if old { classic(text)? } else { modern(text)? };
    let manifest = files.get("package.json").map(|s| json(s)).transpose()?;
    if manifest.is_none() {
        g.issue(
            "missing_manifest",
            "Missing package.json. Root requests cannot be verified.",
            None,
        )
    }
    let mut ids = BTreeMap::new();
    let mut parents = vec![];
    let root = g.root("yarn-project")?;
    for e in &entries {
        let (name, protocol) = if old {
            let (name, spec) = split(&e.selectors[0])?;
            if let Some(alias) = spec.strip_prefix("npm:") {
                split(alias)?
            } else {
                (name, spec)
            }
        } else {
            split(&e.resolution)?
        };
        let id = if protocol == "workspace:." {
            root.clone()
        } else if let Some(path) = protocol.strip_prefix("workspace:") {
            validate_relative_path(path).map_err(|_| "Invalid workspace locator.")?;
            let id = g.root(name)?;
            g.last().workspace = if g.dir == "." {
                path.into()
            } else {
                format!("{}/{path}", g.dir)
            };
            id
        } else {
            let registry = if old {
                !protocol.contains(':')
            } else {
                protocol.starts_with("npm:")
                    || protocol.starts_with("virtual:") && protocol.contains("#npm:")
            };
            let origin = if registry
                && old
                && ["registry.yarnpkg.com", "registry.npmjs.org"]
                    .iter()
                    .any(|host| {
                        e.resolution
                            .starts_with(&format!("https://{host}/{name}/-/"))
                    }) {
                Source::PublicRegistry
            } else if protocol.starts_with("portal:") || protocol.starts_with("link:") {
                Source::LocalPath
            } else {
                Source::Unknown
            };
            if !registry || semver(&e.version).is_none() {
                g.issue(
                    "yarn_isolated",
                    "Non-registry or unresolved Yarn locator retained for local inspection.",
                    Some(e.line),
                )
            }
            let key = if old {
                format!(
                    "{name}@{}-{}",
                    e.version,
                    stable_id("selector", &[&e.selectors[0]])
                )
            } else {
                e.resolution.clone()
            };
            g.add(&key, name, semver(&e.version), origin)?
        };
        for d in e.selectors.iter().chain((!old).then_some(&e.resolution)) {
            if ids
                .insert(d.clone(), id.clone())
                .is_some_and(|prev| prev != id)
            {
                return Err("Conflicting Yarn descriptors.");
            }
        }
        parents.push(id);
    }
    let resolve = |n: &str, v: &str| {
        ids.get(&format!("{n}@{v}"))
            .or_else(|| ids.get(&format!("{n}@npm:{v}")))
    };
    for (e, id) in entries.iter().zip(parents) {
        if id == root {
            continue;
        }
        for (n, v, k, line) in &e.deps {
            g.edge(&id, resolve(n, v), n, v, *k, Some(*line))?
        }
    }
    if let Some(m) = manifest {
        for (field, kind) in [
            ("dependencies", Kind::Runtime),
            ("devDependencies", Kind::Dev),
            ("optionalDependencies", Kind::Optional),
        ] {
            for (n, v) in fields(&m[field]) {
                let req = v.as_str().ok_or("Invalid Yarn manifest request.")?;
                let locked = entries
                    .iter()
                    .find(|e| e.resolution.ends_with("@workspace:."))
                    .and_then(|e| e.deps.iter().find(|d| d.0 == *n));
                let target = resolve(n, req).or_else(|| locked.and_then(|d| resolve(n, &d.1)));
                g.edge(&root, target, n, req, kind, locked.map(|d| d.3))?;
                if locked.is_none() {
                    g.inv.edges.last_mut().unwrap().source_location.file =
                        g.path.replace("yarn.lock", "package.json")
                }
            }
        }
    }
    Ok(())
}
