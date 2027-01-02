use crate::{pnpm::yaml, ParsedInventory};
use philon_radar_core::{
    stable_id, validate_relative_path, DependencyEdge, DiagnosticIssue, DiagnosticLevel,
    EdgeConfidence, EdgeKind as Kind, EdgeTarget, Occurrence, RelativeSourceLocation,
    ResolvedVersion, SourceClassification as Source,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod cargo;
mod composer;
mod go;
pub use go::go_workspace_members;
mod jvm;
mod nuget;
mod python;
mod pylock;
pub use nuget::assets;
mod dart;
mod yarn;

type Files = BTreeMap<String, String>;
type Result<T> = std::result::Result<T, &'static str>;
type Reader = fn(&mut Graph, &str, &Files) -> Result<()>;
const READERS: &[(&str, &str, &str, Reader)] = &[
    ("pubspec.lock", "Pub", "pub-hosted", dart::parse),
    ("packages.lock.json", "NuGet", "nuget-1-2", nuget::parse),
    ("pom.xml", "Maven", "maven-4", jvm::pom),
    ("gradle.lockfile", "Maven", "gradle-lock", jvm::gradle),
    ("go.mod", "Go", "go-mod", go::parse),
    ("Cargo.lock", "crates.io", "cargo-3-4", cargo::parse),
    ("uv.lock", "PyPI", "uv-1", python::uv),
    ("poetry.lock", "PyPI", "poetry-2", python::poetry),
    ("composer.lock", "Packagist", "composer-2", composer::parse),
    ("yarn.lock", "npm", "yarn-v1-modern", yarn::parse),
];

pub fn parse_adjacent(project: &str, dir: &str, files: &Files) -> Vec<ParsedInventory> {
    let mut out = vec![];
    let pylocks = files.keys()
        .filter(|name| philon_radar_core::is_pylock_filename(name))
        .map(|name| (name.as_str(), "PyPI", "pylock-1.0", pylock::parse as Reader));
    for (file, eco, parser, read) in READERS.iter().copied().chain(pylocks) {
        let Some(text) = files.get(file) else {
            continue;
        };
        let path = if dir == "." {
            file.to_string()
        } else {
            format!("{dir}/{file}")
        };
        if validate_relative_path(&path).is_err() {
            continue;
        }
        let mut g = Graph {
            path,
            project: project.into(),
            dir: dir.into(),
            eco: eco.into(),
            ids: BTreeSet::new(),
            inv: ParsedInventory {
                parser_version: format!("{parser}/1"),
                project_name: "workspace".into(),
                root_id: None,
                occurrences: vec![],
                edges: vec![],
                reverse_edges: BTreeMap::new(),
                issues: vec![],
            },
        };
        let result = if text.len() > 16 * 1024 * 1024
            || text.lines().take(200001).count() > 200000
            || text.contains('\0')
        {
            Err("Input exceeds reader limits.")
        } else {
            read(&mut g, text, files)
        };
        if let Err(reason) = result {
            g.issue("invalid_lockfile", reason, None);
        }
        out.push(g.inv);
    }
    out
}

struct Graph {
    project: String,
    dir: String,
    path: String,
    eco: String,
    ids: BTreeSet<String>,
    inv: ParsedInventory,
}

fn safe(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 512
        && !s.contains("://")
        && !s.contains(['\\', '\n', '\r', '\0'])
        && !s.starts_with('/')
        && !s.contains("../")
        && !s.starts_with("file:")
}

impl Graph {
    fn issue(&mut self, code: &str, reason: &str, line: Option<u32>) {
        if self.inv.issues.len() < 1000 {
            self.inv.issues.push(DiagnosticIssue {
                code: code.into(),
                level: DiagnosticLevel::Error,
                message: reason.into(),
                location: RelativeSourceLocation::new(&self.path, line, None, None).ok(),
                retryable: false,
            })
        }
    }
    fn add(&mut self, key: &str, name: &str, v: Option<&str>, origin: Source) -> Result<String> {
        if !safe(name) || self.inv.occurrences.len() >= 50000 {
            return Err("Invalid package identity or too many packages.");
        }
        let id = stable_id("occ", &[&self.project, &self.path, key]);
        if !self.ids.insert(id.clone()) {
            return Err("Duplicate package identity.");
        }
        let version = match v.filter(|s| safe(s)) {
            Some(value) => ResolvedVersion::Exact {
                value: value.into(),
            },
            None => ResolvedVersion::Unresolved {
                constraint: None,
                reason: "No verified exact version.".into(),
            },
        };
        let locator = if safe(key) { key } else { &id };
        self.inv.occurrences.push(Occurrence {
            id: id.clone(),
            relative_locator: format!("{}#{locator}", self.path),
            workspace: self.dir.clone(),
            ecosystem: self.eco.clone(),
            original_name: name.into(),
            canonical_name: name.into(),
            version,
            source_classification: origin,
            target_platform: None,
            observation: None,
            is_dev: false,
            is_optional: false,
        });
        Ok(id)
    }
    fn last(&mut self) -> &mut Occurrence {
        self.inv.occurrences.last_mut().unwrap()
    }
    fn root(&mut self, name: &str) -> Result<String> {
        let id = self.add(&format!("root:{name}"), name, None, Source::LocalPath)?;
        self.last().relative_locator.clear();
        self.inv.root_id.get_or_insert(id.clone());
        Ok(id)
    }
    fn edge(
        &mut self,
        parent: &str,
        id: Option<&String>,
        name: &str,
        range: &str,
        kind: Kind,
        line: Option<u32>,
    ) -> Result<()> {
        if self.inv.edges.len() >= 100000 || !safe(name) {
            return Err("Invalid reference or too many dependencies.");
        }
        let (target, confidence) = if let Some(id) = id {
            self.inv
                .reverse_edges
                .entry(id.clone())
                .or_default()
                .push(parent.into());
            (
                EdgeTarget::Occurrence { id: id.clone() },
                EdgeConfidence::Exact,
            )
        } else {
            let reason="Missing or ambiguous dependency target. Check the manifest and resolution evidence.";
            self.issue("unresolved_reference", &format!("{name} — {reason}"), line);
            (
                EdgeTarget::Unresolved {
                    reason: reason.into(),
                },
                EdgeConfidence::Partial,
            )
        };
        self.inv.edges.push(DependencyEdge {
            parent_id: parent.into(),
            target,
            requested_name: name.into(),
            requested_range: if safe(range) {
                range.into()
            } else {
                "unspecified".into()
            },
            kind,
            source_location: RelativeSourceLocation::new(&self.path, line, None, Some(name.into()))
                .unwrap(),
            confidence,
        });
        Ok(())
    }
}
fn json(raw: &str) -> Result<Value> {
    serde_json::from_str(raw).map_err(|_| "Invalid dependency JSON.")
}
fn string<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key].as_str().ok_or("Missing package field.")
}
fn fields(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}
fn semver(v: &str) -> Option<&str> {
    semver::Version::parse(v).ok().map(|_| v)
}
fn yfield<'a>(map: &'a yaml::Mapping, name: &str) -> Option<&'a str> {
    map.get(name)?.scalar()
}
fn toml_doc(raw: &str) -> Result<Value> {
    toml::from_str(raw).map_err(|_| "Invalid dependency TOML.")
}
fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn unique(list: Option<&Vec<String>>) -> Option<&String> {
    list.filter(|v| v.len() == 1)?.first()
}
