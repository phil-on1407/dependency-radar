use super::*;
pub(super) fn parse(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    let lock = json(text)?;
    let mut names = BTreeMap::new();
    let mut providers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut parents = vec![];
    for field in ["packages", "packages-dev"] {
        if field == "packages-dev" && lock[field].is_null() {
            continue;
        }
        for pkg in lock[field]
            .as_array()
            .ok_or("Expected Composer packages.")?
        {
            let name = string(pkg, "name")?.to_ascii_lowercase();
            let raw = string(pkg, "version")?;
            let version = raw.trim_start_matches('v');
            let dev = field == "packages-dev";
            let exact = if version.starts_with("dev-") || version.ends_with("-dev") {
                None
            } else {
                semver(version)
            };
            let origin = match pkg["dist"]["url"].as_str() {
                Some(s)
                    if s.starts_with("https://repo.packagist.org/")
                        || s.starts_with("https://packagist.org/") =>
                {
                    Source::PublicRegistry
                }
                _ if pkg["source"]["type"] == "git" => Source::Git,
                Some(_) => Source::PrivateOrInternal,
                None => Source::Unknown,
            };
            let alias = lock["aliases"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|a| a["package"] == name)
                .and_then(|a| a["alias"].as_str())
                .unwrap_or("");
            let id = g.add(
                format!("{name}@{raw} {alias}").trim_end(),
                &name,
                exact,
                origin,
            )?;
            g.last().is_dev = dev;
            if exact.is_none() {
                g.issue(
                    "composer_branch",
                    "Development branch or unsupported version. Exact release unknown.",
                    None,
                )
            }
            if names.insert(name, id.clone()).is_some() {
                return Err("Duplicate Composer package.");
            }
            for (key, _) in fields(&pkg["provide"]).chain(fields(&pkg["replace"])) {
                providers
                    .entry(key.to_ascii_lowercase())
                    .or_default()
                    .insert(id.clone());
            }
            parents.push((id, pkg, false));
        }
    }
    let manifest = files.get("composer.json").map(|s| json(s)).transpose()?;
    if let Some(m) = &manifest {
        parents.push((g.root("composer-project")?, m, true))
    } else {
        g.issue(
            "missing_manifest",
            "Missing composer.json. Direct requirements are unknown.",
            None,
        )
    }
    for (parent, pkg, root) in parents {
        for (key, kind) in [("require", Kind::Runtime), ("require-dev", Kind::Dev)] {
            if !root && kind == Kind::Dev {
                continue;
            }
            for (n, req) in fields(&pkg[key]) {
                let name = n.to_ascii_lowercase();
                let range = req.as_str().ok_or("Invalid Composer constraint.")?;
                let platform = !name.contains('/');
                let target = names.get(&name).or_else(|| {
                    providers
                        .get(&name)
                        .filter(|set| set.len() == 1)
                        .and_then(|set| set.first())
                });
                if platform {
                    let loc = RelativeSourceLocation::new(
                        if root {
                            g.path.replace("composer.lock", "composer.json")
                        } else {
                            g.path.clone()
                        },
                        None,
                        None,
                        Some(name.clone()),
                    )
                    .ok();
                    g.inv.issues.push(DiagnosticIssue {
                        code: "composer_platform".into(),
                        message: format!(
                            "Platform requirement {name} {} was not checked.",
                            if safe(range) { range } else { "unknown" }
                        ),
                        level: DiagnosticLevel::Info,
                        location: loc,
                        retryable: false,
                    });
                    continue;
                }
                g.edge(&parent, target, &name, range, kind, None)?;
                if root {
                    g.inv.edges.last_mut().unwrap().source_location.file =
                        g.path.replace("composer.lock", "composer.json")
                }
            }
        }
    }
    Ok(())
}
