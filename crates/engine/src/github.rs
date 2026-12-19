//! User-initiated, anonymous reads of a public repository's default branch.
//! The remote tree supplies object IDs, never request destinations or local paths.
use philon_radar_core::{stable_id, validate_relative_path};
use philon_radar_local::{
    discovery::supported_input, CancellationFlag, DiscoveredEntryStatus, DiscoveredFile,
    DiscoveryPreview,
};
use serde::Deserialize;
use std::{collections::BTreeMap, io::Read, time::Duration};

const MIB: u64 = 1024 * 1024;
pub struct Repository(String);
#[derive(Deserialize)]
struct Tree {
    truncated: bool,
    tree: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    path: String,
    mode: String,
    sha: String,
    size: Option<u64>,
}
pub(crate) struct Download {
    pub preview: DiscoveryPreview,
    pub files: BTreeMap<String, String>,
}
impl Repository {
    pub fn parse(url: &str) -> Result<Self, String> {
        let error =
            "Use a public https://github.com/owner/repository URL without a branch or query.";
        let path = url
            .trim()
            .trim_end_matches('/')
            .strip_prefix("https://github.com/")
            .ok_or(error)?;
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, repo) = path.split_once('/').ok_or(error)?;
        if owner.is_empty()
            || owner.len() > 39
            || repo.is_empty()
            || repo.len() > 100
            || matches!(repo, "." | "..")
            || !owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || !repo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(error.into());
        }
        Ok(Self(path.to_ascii_lowercase()))
    }
    pub fn name(&self) -> &str {
        &self.0
    }
    pub fn url(&self) -> String {
        format!("https://github.com/{}", self.0)
    }
    pub fn key(&self) -> String {
        stable_id("github", &[&self.0])
    }

    pub(crate) fn download(
        &self,
        cancel: &CancellationFlag,
        progress: impl FnMut(usize, usize),
    ) -> Result<Download, String> {
        let client = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_secs(20))
            .build();
        self.read(cancel,progress,|suffix,limit|{
            let accept=if suffix.starts_with("blobs/") {"application/vnd.github.raw+json"}else{"application/vnd.github+json"};
            let url=format!("https://api.github.com/repos/{}/git/{suffix}",self.0);
            let resp=client.get(&url).set("Accept",accept).set("User-Agent","Dependency-Radar")
                .call().map_err(|e|match e{
                    ureq::Error::Status(403|429,_)=>"GitHub refused the request or its anonymous rate limit was reached. Retry later.",
                    ureq::Error::Status(404|409,_)=>"Public repository or default branch unavailable. Check the URL.",
                    _=>"Cannot read GitHub. Check network access and retry."
                })?;
            if resp.status()!=200 {return Err("GitHub redirect or unexpected response. Use the canonical URL.".into());}
            let mut bytes=Vec::new();
            resp.into_reader().take(limit+1).read_to_end(&mut bytes).map_err(|_|"Incomplete GitHub download.")?;
            if bytes.len() as u64>limit{return Err("GitHub response exceeds the size limit.".into());}
            String::from_utf8(bytes).map_err(|_|"Expected UTF-8 dependency metadata.".into())
        })
    }

    fn read(
        &self,
        cancel: &CancellationFlag,
        mut progress: impl FnMut(usize, usize),
        mut get: impl FnMut(&str, u64) -> Result<String, String>,
    ) -> Result<Download, String> {
        if cancel.is_canceled() {
            return Err("Import canceled.".into());
        }
        let tree: Tree = serde_json::from_str(&get("trees/HEAD?recursive=1", 16 * MIB)?)
            .map_err(|_| "Invalid GitHub tree.")?;
        if tree.truncated {
            return Err("GitHub returned a partial tree. Use a local checkout instead.".into());
        }
        let mut selected = Vec::new();
        let mut skipped = std::collections::BTreeSet::new();
        let mut total = 0;
        let inspected = tree.tree.len();
        for item in tree.tree {
            if let Some((root, _)) = item.path.split_once('/') {
                if philon_radar_local::discovery::outside_project_scope(root) {
                    skipped.insert(root.to_owned());
                    continue;
                }
            }
            let Some(format) = supported_input(&item.path) else {
                continue;
            };
            validate_relative_path(&item.path).map_err(|_| "Invalid dependency path.")?;
            if !matches!(item.mode.as_str(), "100644" | "100755") {
                return Err(
                    "Linked dependency files are unsupported. Inspect a local checkout.".into(),
                );
            }
            let size = item.size.ok_or("Missing GitHub blob size.")?;
            if item.sha.len() != 40 || !item.sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Invalid GitHub blob identifier.".into());
            }
            if size > 16 * MIB || selected.len() >= 50 || total + size > 64 * MIB {
                return Err("Import exceeds 50 files, 16 MiB per file or 64 MiB total. Scan a local checkout.".into());
            }
            total += size;
            selected.push((item, format, size));
        }
        if selected.is_empty() {
            return Err("No supported dependency files on the default branch.".into());
        }
        selected.sort_by(|a, b| a.0.path.cmp(&b.0.path));
        let mut files = BTreeMap::new();
        let mut supported_files = Vec::new();
        let count = selected.len();
        progress(0, count);
        for (item, format, size) in selected {
            if cancel.is_canceled() {
                return Err("Import canceled.".into());
            }
            let content = get(&format!("blobs/{}", item.sha), size)?;
            if content.len() as u64 != size || files.insert(item.path.clone(), content).is_some() {
                return Err("Invalid or duplicate dependency file. Retry the import.".into());
            }
            supported_files.push(DiscoveredFile {
                relative_path: item.path,
                format: Some(format),
                size_bytes: Some(size),
                status: DiscoveredEntryStatus::Supported,
                reason: None,
            });
            progress(files.len(), count);
        }
        Ok(Download {
            files,
            preview: DiscoveryPreview {
                root_display_name: self.0.clone(),
                projects: vec![],
                supported_files,
                unsupported_files: vec![],
                excluded_entries: skipped.into_iter().map(|relative_path| DiscoveredFile {
                    relative_path, format:None, status:DiscoveredEntryStatus::Excluded,
                    size_bytes:None, reason:Some("Excluded default directory.".into()),
                }).collect(),
                unavailable_entries: vec![],
                files_inspected: inspected,
                canceled: cancel.is_canceled(),
                issues: vec![],
            },
        })
    }
}

/// Repository URLs are stored in the project mapping, outside portable scan reports.
pub fn available(key: &str, root: &str) -> bool {
    if key.starts_with("github_") {
        Repository::parse(root).is_ok_and(|repo| repo.key() == key)
    } else {
        std::path::Path::new(root).is_dir()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_only_selected_blob_ids_and_fails_closed_on_incomplete_trees() {
        let repo = Repository::parse("https://github.com/example/repo").unwrap();
        let sha = "a".repeat(40);
        let tree = serde_json::json!({"truncated":false,"tree":
            (["a/package.json","a/.env","a/src/app.js","examples/web/package.json","fixtures/package.json","vendor/foo/package.json","node_modules/bar/package.json"].map(|path|
            serde_json::json!({"path":path,"mode":"100644","sha":sha,"size":2})))});
        let flag = CancellationFlag::new();
        let mut calls = 0;
        let loaded = repo
            .read(
                &flag,
                |_, _| {},
                |path, _| {
                    calls += 1;
                    if calls == 1 {
                        return Ok(tree.to_string());
                    }
                    assert_eq!(path, format!("blobs/{sha}"));
                    Ok("{}".into())
                },
            )
            .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(loaded.files.len(), 1);
        for (field, value) in [
            ("mode", "120000"),
            ("path", "../package.json"),
            ("sha", "../outside"),
        ] {
            let mut bad = tree.clone();
            bad["tree"][0][field] = value.into();
            assert!(repo
                .read(&flag, |_, _| {}, |_, _| Ok(bad.to_string()))
                .is_err());
        }
        assert!(repo
            .read(
                &flag,
                |_, _| {},
                |_, _| Ok(r#"{"tree":[],"truncated":true}"#.into())
            )
            .is_err());
        flag.cancel();
        assert!(repo
            .read(&flag, |_, _| {}, |_, _| panic!("canceled"))
            .is_err());
    }
}
