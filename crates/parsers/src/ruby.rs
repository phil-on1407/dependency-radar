use std::collections::BTreeMap;

use philon_radar_core::{
    stable_id, validate_relative_path, DependencyEdge, DiagnosticIssue, DiagnosticLevel,
    EdgeConfidence, EdgeKind, EdgeTarget, Occurrence, RelativeSourceLocation, ResolvedVersion,
    SourceClassification,
};

use crate::ParsedInventory;

pub const RUBY_PARSER_VERSION: &str = "rubygems-lock/0.1.0";
const MAX_LINES: usize = 50_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Gem,
    Git,
    Path,
    Platforms,
    Dependencies,
    BundledWith,
}

fn classify_gem_remote(remote: &str) -> SourceClassification {
    let lower = remote.trim().to_ascii_lowercase();
    if lower == "https://rubygems.org/" || lower == "https://rubygems.org" {
        SourceClassification::PublicRegistry
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        // Non-rubygems.org remotes are conservative Unknown/Private to prevent leaking private gem names.
        SourceClassification::PrivateOrInternal
    } else {
        SourceClassification::Unknown
    }
}

/// Splits `nokogiri (1.16.5-arm64-darwin)` into `(name, base_version, platform_variant)`.
fn parse_gem_spec_header(trimmed: &str) -> Option<(String, String, Option<String>)> {
    let open = trimmed.find(" (")?;
    let close = trimmed.rfind(')')?;
    if close <= open + 2 {
        return None;
    }
    let name = trimmed[..open].trim().to_string();
    let inside = trimmed[open + 2..close].trim();
    if name.is_empty() || inside.is_empty() {
        return None;
    }
    // Check for platform suffix after the first hyphen that is NOT part of a numeric prerelease.
    // Standard Bundler platform specs look like `1.16.5-arm64-darwin` or `1.16.5-x86_64-linux`.
    if let Some((ver, plat)) = inside.split_once('-') {
        if !plat.is_empty() && plat.chars().any(|c| c.is_ascii_alphabetic()) {
            // Distinguish `7.2.0-rc1` (short prerelease) from platform suffixes like `arm64-darwin` or `java`.
            let is_platform = plat.contains('-')
                || matches!(
                    plat,
                    "java" | "jruby" | "mswin32" | "mswin64" | "mingw32" | "x64" | "universal"
                );
            if is_platform {
                return Some((name, ver.to_string(), Some(plat.to_string())));
            }
        }
    }
    Some((name, inside.to_string(), None))
}

/// Bounded data-only reader for Bundler `Gemfile.lock`.
/// NEVER evaluates `Gemfile` or invokes Ruby/Bundler.
/// Marks dependency group as `EdgeKind::Unknown` when absent in lock data.
pub fn parse_gemfile_lock(
    project_key: &str,
    lockfile_text: &str,
    lockfile_rel_path: &str,
) -> ParsedInventory {
    let mut issues = Vec::new();
    let safe_path = match validate_relative_path(lockfile_rel_path) {
        Ok(p) => p,
        Err(err) => {
            issues.push(DiagnosticIssue {
                code: "invalid_lockfile_path".to_string(),
                level: DiagnosticLevel::Error,
                message: err.to_string(),
                location: None,
                retryable: false,
            });
            return ParsedInventory {
                project_name: "ruby-project".to_string(),
                parser_version: RUBY_PARSER_VERSION.to_string(),
                root_id: None,
                occurrences: vec![],
                edges: vec![],
                reverse_edges: BTreeMap::new(),
                issues,
            };
        }
    };

    let workspace = safe_path
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap_or_else(|| ".".to_string());

    let root_id = stable_id("occ", &[project_key, &workspace, "rubygems-root"]);
    let mut occurrences = vec![Occurrence {
        id: root_id.clone(),
        relative_locator: String::new(),
        workspace: workspace.clone(),
        ecosystem: "RubyGems".to_string(),
        original_name: "ruby-project".to_string(),
        canonical_name: "ruby-project".to_string(),
        version: ResolvedVersion::Unresolved {
            constraint: None,
            reason: "Gemfile.lock root project has no version".to_string(),
        },
        source_classification: SourceClassification::LocalPath,
        target_platform: None,
        observation: None,
        is_dev: false,
        is_optional: false,
    }];

    let mut edges: Vec<DependencyEdge> = Vec::new();
    let mut reverse_edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut occ_ids_by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut platforms: Vec<String> = Vec::new();
    let mut section = Section::None;
    let mut current_source = SourceClassification::Unknown;
    let mut current_spec_id: Option<String> = None;
    let mut seen_known_header = false;
    let mut raw_pending_edges: Vec<(String, String, String, u32)> = Vec::new();

    for (idx, line) in lockfile_text.lines().enumerate() {
        if idx >= MAX_LINES {
            issues.push(DiagnosticIssue {
                code: "ruby_lockfile_truncated".to_string(),
                level: DiagnosticLevel::Warning,
                message: format!("Stopped parsing '{safe_path}' after {MAX_LINES} lines."),
                location: None,
                retryable: false,
            });
            break;
        }
        let line_no = (idx + 1) as u32;
        let trimmed_end = line.trim_end();
        if trimmed_end.is_empty() {
            continue;
        }
        let indent = line.bytes().take_while(|&b| b == b' ').count();
        let trimmed = trimmed_end.trim();

        if indent == 0 {
            current_spec_id = None;
            section = match trimmed {
                "GEM" => {
                    seen_known_header = true;
                    current_source = SourceClassification::Unknown;
                    Section::Gem
                }
                "GIT" => {
                    seen_known_header = true;
                    current_source = SourceClassification::Git;
                    Section::Git
                }
                "PATH" => {
                    seen_known_header = true;
                    current_source = SourceClassification::LocalPath;
                    Section::Path
                }
                "PLATFORMS" => {
                    seen_known_header = true;
                    Section::Platforms
                }
                "DEPENDENCIES" => {
                    seen_known_header = true;
                    Section::Dependencies
                }
                "BUNDLED WITH" => {
                    seen_known_header = true;
                    Section::BundledWith
                }
                _ => {
                    issues.push(DiagnosticIssue {
                        code: "ruby_unknown_section".to_string(),
                        level: DiagnosticLevel::Warning,
                        message: format!("Unrecognized Gemfile.lock section '{trimmed}' at line {line_no}."),
                        location: Some(RelativeSourceLocation {
                            file: safe_path.clone(),
                            line: Some(line_no),
                            column: Some(1),
                            locator: None,
                        }),
                        retryable: false,
                    });
                    Section::None
                }
            };
            continue;
        }

        match section {
            Section::Gem | Section::Git | Section::Path => {
                if indent == 2 {
                    if section == Section::Gem {
                        if let Some(remote) = trimmed.strip_prefix("remote:") {
                            current_source = classify_gem_remote(remote);
                        }
                    }
                    continue;
                }
                if indent == 4 {
                    if let Some((name, version, platform)) = parse_gem_spec_header(trimmed) {
                        let plat_label = platform.clone().unwrap_or_else(|| "ruby".to_string());
                        let locator = format!("{safe_path}:{name}@{version}#{plat_label}");
                        let occ_id = stable_id("occ", &[project_key, &workspace, "RubyGems", &locator]);
                        occurrences.push(Occurrence {
                            id: occ_id.clone(),
                            relative_locator: locator,
                            workspace: workspace.clone(),
                            ecosystem: "RubyGems".to_string(),
                            original_name: name.clone(),
                            canonical_name: name.clone(),
                            version: ResolvedVersion::Exact { value: version },
                            source_classification: current_source,
                            target_platform: platform,
                            observation: None,
                            is_dev: false,
                            is_optional: false,
                        });
                        occ_ids_by_name.entry(name).or_default().push(occ_id.clone());
                        current_spec_id = Some(occ_id);
                    }
                    continue;
                }
                if indent >= 6 {
                    if let Some(parent_id) = &current_spec_id {
                        let (dep_name, dep_range) = match trimmed.split_once(" (") {
                            Some((n, r)) => (n.trim().to_string(), r.trim_end_matches(')').to_string()),
                            None => (trimmed.to_string(), "*".to_string()),
                        };
                        if !dep_name.is_empty() {
                            raw_pending_edges.push((parent_id.clone(), dep_name, dep_range, line_no));
                        }
                    }
                }
            }
            Section::Platforms => {
                platforms.push(trimmed.to_string());
            }
            Section::Dependencies => {
                let cleaned = trimmed.trim_end_matches('!');
                let (dep_name, dep_range) = match cleaned.split_once(" (") {
                    Some((n, r)) => (n.trim().to_string(), r.trim_end_matches(')').to_string()),
                    None => (cleaned.to_string(), "*".to_string()),
                };
                if !dep_name.is_empty() {
                    raw_pending_edges.push((root_id.clone(), dep_name, dep_range, line_no));
                }
            }
            Section::BundledWith | Section::None => {}
        }
    }

    if !seen_known_header {
        issues.push(DiagnosticIssue {
            code: "ruby_malformed_lockfile".to_string(),
            level: DiagnosticLevel::Error,
            message: format!("'{safe_path}' does not contain recognized Gemfile.lock sections."),
            location: None,
            retryable: false,
        });
        return ParsedInventory {
            project_name: "ruby-project".to_string(),
            parser_version: RUBY_PARSER_VERSION.to_string(),
            root_id: None,
            occurrences: vec![],
            edges: vec![],
            reverse_edges: BTreeMap::new(),
            issues,
        };
    }

    for (parent_id, dep_name, dep_range, line_no) in raw_pending_edges {
        let loc = RelativeSourceLocation {
            file: safe_path.clone(),
            line: Some(line_no),
            column: Some(1),
            locator: None,
        };
        if let Some(targets) = occ_ids_by_name.get(&dep_name) {
            for target_id in targets {
                edges.push(DependencyEdge {
                    parent_id: parent_id.clone(),
                    target: EdgeTarget::Occurrence {
                        id: target_id.clone(),
                    },
                    requested_name: dep_name.clone(),
                    requested_range: dep_range.clone(),
                    // Bundler lockfiles do not record Gemfile group (dev/test/prod).
                    kind: EdgeKind::Unknown,
                    source_location: loc.clone(),
                    confidence: EdgeConfidence::Exact,
                });
                reverse_edges
                    .entry(target_id.clone())
                    .or_default()
                    .push(parent_id.clone());
            }
        } else {
            edges.push(DependencyEdge {
                parent_id,
                target: EdgeTarget::Unresolved {
                    reason: format!("Gem '{dep_name}' is missing from lockfile specs"),
                },
                requested_name: dep_name,
                requested_range: dep_range,
                kind: EdgeKind::Unknown,
                source_location: loc,
                confidence: EdgeConfidence::Unknown,
            });
        }
    }

    ParsedInventory {
        project_name: if workspace == "." {
            "ruby-project".to_string()
        } else {
            workspace
        },
        parser_version: RUBY_PARSER_VERSION.to_string(),
        root_id: Some(root_id),
        occurrences,
        edges,
        reverse_edges,
        issues,
    }
}
