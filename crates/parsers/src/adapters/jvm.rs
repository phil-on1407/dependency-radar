use super::*;
use roxmltree::Node;
fn child<'a, 'b>(node: Node<'a, 'b>, key: &str) -> Option<Node<'a, 'b>> {
    node.children().find(|n| n.has_tag_name(key))
}
fn val<'a>(node: Node<'a, '_>, key: &str) -> &'a str {
    child(node, key).and_then(|n| n.text()).unwrap_or("").trim()
}
fn coordinate(d: Node) -> String {
    format!("{}:{}", val(d, "groupId"), val(d, "artifactId"))
}
pub(super) fn pom(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    if text.contains("<!DOCTYPE") {
        return Err("DTD declarations are forbidden.");
    }
    let doc = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 100000,
        },
    )
    .map_err(|_| "Invalid or unsafe Maven XML.")?;
    let project = doc.root_element();
    if !project.has_tag_name("project") || val(project, "modelVersion") != "4.0.0" {
        return Err("Expected Maven POM 4.0.0.");
    }
    let root = g.root("maven-project")?;
    let mut ids = BTreeMap::new();
    if let Some(m) = child(project, "dependencyManagement") {
        for d in m.descendants().filter(|n| n.has_tag_name("dependency")) {
            let name = coordinate(d);
            if safe(&name) {
                g.inv.issues.push(DiagnosticIssue {
                    code: "maven_management".into(),
                    message: format!("Managed constraint {name} is not a selected dependency."),
                    level: DiagnosticLevel::Info,
                    location: RelativeSourceLocation::new(
                        &g.path,
                        Some(doc.text_pos_at(d.range().start).row),
                        None,
                        None,
                    )
                    .ok(),
                    retryable: false,
                })
            }
        }
    }
    for d in child(project, "dependencies")
        .into_iter()
        .flat_map(|n| n.children())
        .filter(|n| n.has_tag_name("dependency"))
    {
        let name = coordinate(d);
        let v = val(d, "version");
        let v = v
            .strip_prefix("${")
            .and_then(|s| s.strip_suffix('}'))
            .and_then(|k| child(project, "properties").map(|p| val(p, k)))
            .unwrap_or(v);
        let scope = val(d, "scope");
        let classifier = val(d, "classifier");
        let line = Some(doc.text_pos_at(d.range().start).row);
        let excludes = d
            .descendants()
            .filter(|n| n.has_tag_name("exclusion"))
            .map(coordinate)
            .collect::<Vec<_>>()
            .join(",");
        let id = g.add(
            &format!("{name}:{classifier}:{scope}"),
            &name,
            None,
            Source::Unknown,
        )?;
        let req = format!("{v} scope={scope} classifier={classifier} excluded={excludes}");
        g.edge(
            &root,
            Some(&id),
            &name,
            &req,
            match scope {
                "test" => Kind::Dev,
                "provided" => Kind::Build,
                _ => Kind::Runtime,
            },
            line,
        )?;
        g.inv.edges.last_mut().unwrap().confidence = EdgeConfidence::Partial;
        ids.insert(name, id);
    }
    if !graph(g, files, "maven", &root, &mut ids)? {
        g.issue(
            "maven_declaration",
            "POM declarations cannot establish resolved versions. Supply jvm-graph.json.",
            None,
        )
    }
    Ok(())
}
pub(super) fn gradle(g: &mut Graph, text: &str, files: &Files) -> Result<()> {
    let root = g.root("gradle-project")?;
    let mut ids = BTreeMap::new();
    for l in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("empty="))
    {
        let (coord, configs) = l.split_once('=').ok_or("Malformed Gradle lock.")?;
        let (name, v) = coord.rsplit_once(':').ok_or("Missing Gradle version.")?;
        if !name.contains(':') || !safe(v) || v.contains(['+', '[', '(', ']', ')']) {
            return Err("Invalid Gradle coordinate.");
        }
        let id = g.add(coord, name, Some(v), Source::Unknown)?;
        if safe(configs) {
            g.last().target_platform = Some(configs.into())
        }
        ids.insert(coord.into(), id);
    }
    if !graph(g, files, "gradle", &root, &mut ids)? {
        g.issue(
            "gradle_flat",
            "Gradle lock records configurations without parentage.",
            None,
        )
    }
    Ok(())
}
fn graph(
    g: &mut Graph,
    files: &Files,
    build: &str,
    root: &str,
    ids: &mut BTreeMap<String, String>,
) -> Result<bool> {
    let Some(file) = files.get("jvm-graph.json") else {
        return Ok(false);
    };
    let doc = json(file)?;
    if doc["format"] != 1 || doc["build"] != build {
        return Ok(false);
    }
    if build == "maven" {
        for (name, value) in fields(&doc["versions"]) {
            let v = value
                .as_str()
                .filter(|v| safe(v) && !v.contains(['[', '(', ']', ')', '$']))
                .ok_or("Invalid resolved version.")?;
            if let Some(id) = ids.get(name) {
                if let Some(occ) = g.inv.occurrences.iter_mut().find(|o| &o.id == id) {
                    occ.version = ResolvedVersion::Exact { value: v.into() }
                }
            } else {
                ids.insert(name.clone(), g.add(name, name, Some(v), Source::Unknown)?);
            }
        }
        if g.inv
            .occurrences
            .iter()
            .any(|o| !o.relative_locator.is_empty() && o.version.exact_value().is_none())
        {
            return Err("Incomplete Maven version map.");
        }
    } else {
        for r in doc["roots"].as_array().ok_or("Missing Gradle roots.")? {
            let n = r.as_str().ok_or("Invalid root.")?;
            g.edge(root, ids.get(n), n, "locked", Kind::Runtime, None)?;
        }
    }
    for e in doc["edges"].as_array().ok_or("Missing JVM edges.")? {
        let from = string(e, "from")?;
        let to = string(e, "to")?;
        g.edge(
            ids.get(from).ok_or("Unknown JVM parent.")?,
            ids.get(to),
            to,
            "locked",
            Kind::Runtime,
            None,
        )?;
    }
    // A detached subgraph (including a cycle) cannot prove the full dependency paths.
    let mut children:BTreeMap<&str,Vec<&str>>=BTreeMap::new();
    for edge in &g.inv.edges {
        if let EdgeTarget::Occurrence { id }=&edge.target {
            children.entry(&edge.parent_id).or_default().push(id);
        }
    }
    let mut seen=BTreeSet::new();
    let mut queue=vec![root];
    while let Some(parent)=queue.pop() {
        if seen.insert(parent) {
            if let Some(next)=children.get(parent) {queue.extend(next);}
        }
    }
    if ids.values().any(|id|!seen.contains(id.as_str())) {
        g.issue("jvm_unreachable","The saved graph contains dependencies without a path from this build root.",None);
    }
    Ok(true)
}
