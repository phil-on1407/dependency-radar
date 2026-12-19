use super::*;
fn directives(text: &str) -> Vec<(usize, &str, Vec<&str>, bool)> {
    let mut block = "";
    let mut out = vec![];
    for (i, line) in text.lines().enumerate() {
        let mut words = line.split("//").next().unwrap().split_whitespace();
        let Some(first) = words.next() else { continue };
        if first == ")" {
            block = "";
            continue;
        }
        let (key, args) = if block.is_empty() {
            (first, words.collect::<Vec<_>>())
        } else {
            (block, std::iter::once(first).chain(words).collect())
        };
        if args == ["("] {
            block = key;
            continue;
        }
        out.push((i + 1, key, args, line.contains("// indirect")));
    }
    out
}
/// Entries are matched against discovered directories only, never opened as paths.
pub fn go_workspace_members(text:&str)->Vec<Option<String>> {
    directives(text).into_iter().filter(|(_,k,_,_)| *k=="use").map(|(_,_,args,_)| {
        let [path] = args.as_slice() else { return None };
        let path=path.trim_matches('"').trim_end_matches('/');
        if path=="." {return Some(".".into());}
        validate_relative_path(path.strip_prefix("./").unwrap_or(path)).ok()
    }).collect()
}

pub(super) fn parse(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    let lines = directives(text);
    let module = *lines
        .iter()
        .find(|l| l.1 == "module")
        .and_then(|l| l.2.first())
        .ok_or("Missing Go module declaration.")?;
    let root = g.root(module)?;
    let mut replacements = BTreeMap::new();
    let mut excluded = BTreeSet::new();
    let work = files
        .get("go.work").or_else(||files.get("member:go.work"))
        .map(|s| directives(s))
        .unwrap_or_default();
    if files.contains_key("go.work")
        && !work
            .iter()
            .any(|l| l.1 == "use" && matches!(l.2.first(), Some(&"." | &"./")))
    {
        g.issue(
            "go_workspace",
            "Module is not listed in this workspace.",
            None,
        )
    }
    for (_, k, args, _) in lines.iter().chain(&work) {
        match (*k, args.as_slice()) {
            ("replace", [from, rest @ ..]) => {
                let (version, to) = match rest {
                    ["=>", to @ ..] => ("", to),
                    [ver, "=>", to @ ..] => (*ver, to),
                    _ => return Err("Malformed Go replacement."),
                };
                if !(1..=2).contains(&to.len()) {
                    return Err("Invalid replacement target.");
                }
                replacements.insert((*from, version), to);
            }
            ("exclude", [name, v]) => {
                excluded.insert((*name, *v));
            }
            ("go" | "toolchain", [v]) if safe(v) => {
                    g.last().target_platform = Some(format!("Declared {k} {v}"));
            }
            _ => {}
        }
    }
    let list = files
        .get("go-build-list.json")
        .map(|s| json(s))
        .transpose()?
        .unwrap_or(Value::Null);
    let mut selected = BTreeMap::new();
    if list["mainModule"] == module && list["workspace"] == "." {
        for m in items(&list["modules"]) {
            let name = string(m, "Path")?;
            if selected.insert(name, m).is_some() {
                return Err("Duplicate Go build list entry.");
            }
        }
    } else {
        g.issue(
            "go_selection",
            "No matching Go build list. Requirements and checksums do not prove selection.",
            None,
        )
    }
    let sums: BTreeSet<_> = files
        .get("go.sum")
        .into_iter()
        .flat_map(|s| s.lines())
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?, w.next()?))
        })
        .collect();
    let mut required = BTreeMap::new();
    for (line, k, args, indirect) in &lines {
        if *k == "require" {
            let [name, v] = args.as_slice() else {
                return Err("Invalid Go requirement.");
            };
            required.insert(*name, (*v, *line, *indirect));
        }
    }
    for &key in selected.keys() {
        if key != module {
            required.entry(key).or_insert(("", 0, true));
        }
    }
    for (name, (req, line, indirect)) in required {
        let m = selected.get(name).copied().unwrap_or(&Value::Null);
        let selected_v = m["Version"].as_str().unwrap_or(req);
        let change = replacements
            .get(&(name, selected_v))
            .or_else(|| replacements.get(&(name, "")))
            .copied();
        let replacement = &m["Replace"];
        let local = matches!(change, Some([_]))
            || replacement.get("Path").is_some() && replacement.get("Version").is_none();
        let effective = if local {
            name
        } else {
            replacement["Path"]
                .as_str()
                .or_else(|| change.map(|a| a[0]))
                .unwrap_or(name)
        };
        let ver = if local || excluded.contains(&(name, selected_v)) {
            None
        } else if let Some([to, v]) = change {
            if replacement["Path"] == *to && replacement["Version"] == *v {
                Some(*v)
            } else {
                None
            }
        } else {
            replacement["Version"].as_str().or(m["Version"].as_str())
        }
        .filter(|v| v.strip_prefix('v').and_then(semver).is_some());
        if ver.is_none() {
            g.issue(
                "go_unresolved",
                "Local replacement, excluded version or missing build selection.",
                Some(line.max(1) as u32),
            )
        }
        let hash = if sums.contains(&(effective, ver.unwrap_or(""))) {
            "checksum listed"
        } else {
            "no checksum"
        };
        let id = g.add(
            &format!("{name} ({hash})"),
            effective,
            ver,
            if local {
                Source::LocalPath
            } else {
                Source::Unknown
            },
        )?;
        g.last().original_name = name.into();
        if !indirect {
            g.edge(
                &root,
                Some(&id),
                name,
                req,
                Kind::Runtime,
                Some(line as u32),
            )?
        }
    }
    Ok(())
}
