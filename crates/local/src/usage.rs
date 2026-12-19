//! Local-only syntactic evidence. No source text is retained in the result.
use serde::Serialize;
use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    time::{Duration, Instant},
};
use tree_sitter::{Node, ParseOptions, Parser};

#[derive(Serialize, Default)]
pub struct Review {
    pub files: usize,
    pub skipped: usize,
    pub references: Vec<Reference>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    pub file: String,
    pub line: usize,
    pub kind: &'static str,
    pub test_only: bool,
}
fn walk(
    node: Node,
    source: &[u8],
    package: &str,
    bindings: &mut BTreeSet<String>,
    depth: usize,
    emit: &mut impl FnMut(&'static str, usize),
) -> bool {
    if depth > 96 {
        return false;
    }
    let line = node.start_position().row + 1;
    let text = |n: Node| n.utf8_text(source).unwrap_or("");
    let matches = |s: &str| {
        let s = s.trim_matches(['\'', '"']);
        s == package
            || s.strip_prefix(package)
                .is_some_and(|rest| rest.starts_with('/'))
    };
    match node.kind() {
        "import_statement" => {
            if node
                .child_by_field_name("source")
                .is_some_and(|s| matches(text(s)))
            {
                emit("import", line);
                let mut nodes = vec![node];
                while let Some(n) = nodes.pop() {
                    match n.kind() {
                        "import_specifier" => {
                            if let Some(b) = n
                                .child_by_field_name("alias")
                                .or_else(|| n.child_by_field_name("name"))
                            {
                                bindings.insert(text(b).into());
                            }
                        }
                        "identifier" => {
                            bindings.insert(text(n).into());
                        }
                        _ => {
                            let mut c = n.walk();
                            nodes.extend(n.named_children(&mut c));
                        }
                    }
                }
            }
            return true;
        }
        "variable_declarator" => {
            if let Some(name) = node
                .child_by_field_name("name")
                .filter(|n| n.kind() == "identifier")
            {
                if node
                    .child_by_field_name("value")
                    .is_some_and(|v| v.kind() == "identifier" && bindings.contains(text(v)))
                {
                    bindings.insert(text(name).into());
                    emit("alias", line)
                } else {
                    bindings.remove(text(name));
                }
            }
        }
        "call_expression" => {
            if let Some(f) = node.child_by_field_name("function") {
                let callee = text(f);
                if callee == "import" || callee == "require" {
                    let arg = node
                        .child_by_field_name("arguments")
                        .and_then(|a| a.named_child(0));
                    if let Some(s) = arg.filter(|n| n.kind() == "string") {
                        if matches(text(s)) {
                            emit("import", line)
                        }
                    } else {
                        emit("dynamic", line)
                    }
                } else if bindings.contains(callee.split('.').next().unwrap_or("")) {
                    emit("call", line)
                }
            }
        }
        _ => {}
    }
    let scope = matches!(
        node.kind(),
        "statement_block"
            | "function_declaration"
            | "function_expression"
            | "arrow_function"
            | "method_definition"
    );
    let mut inner;
    let bindings = if scope {
        inner = bindings.clone();
        if let Some(params) = node
            .child_by_field_name("parameters")
            .or_else(|| node.child_by_field_name("parameter"))
        {
            for name in text(params).split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$') {
                inner.remove(name);
            }
        }
        &mut inner
    } else {
        bindings
    };
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if !walk(child, source, package, bindings, depth + 1, emit) {
            return false;
        }
    }
    true
}
pub fn review(root: &Path, package: &str, enabled: bool) -> Result<Review, String> {
    let mut out = Review::default();
    if !enabled {
        return Ok(out);
    }
    if package.is_empty() || package.len() > 214 {
        return Err("Select one npm package.".into());
    }
    let base = fs::canonicalize(root).map_err(|_| "Cannot open project.")?;
    let mut stack = vec![(base.clone(), 0)];
    let mut remaining = 10000;
    let mut bytes = 0;
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut parser = Parser::new();
    while let Some((dir, depth)) = stack.pop() {
        if depth > 16 || !fs::canonicalize(&dir).is_ok_and(|d| d.starts_with(&base)) {
            out.skipped += 1;
            continue;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            out.skipped += 1;
            continue;
        };
        for item in entries {
            if remaining == 0
                || bytes >= 16 * 1024 * 1024
                || out.files >= 1000
                || out.references.len() >= 2000
                || Instant::now() > deadline
            {
                out.skipped += 1;
                return Ok(out);
            }
            remaining -= 1;
            let Ok(entry) = item else {
                out.skipped += 1;
                continue;
            };
            let path = entry.path();
            let Ok(ty) = entry.file_type() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if ty.is_symlink()
                || name.starts_with('.')
                || crate::discovery::is_sensitive_filename(&name)
            {
                continue;
            }
            if ty.is_dir() {
                if !crate::discovery::is_ignored_dir(&name) {
                    stack.push((path, depth + 1))
                }
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !ty.is_file() || !matches!(ext, "js" | "jsx" | "ts" | "tsx" | "cjs" | "mjs") {
                continue;
            }
            let Some(rel) = path
                .strip_prefix(&base)
                .ok()
                .and_then(Path::to_str)
                .map(|s| s.replace('\\', "/"))
            else {
                continue;
            };
            let Ok(src) = crate::read_bounded_file(&base, &rel, 256 * 1024) else {
                out.skipped += 1;
                continue;
            };
            bytes += src.len();
            out.files += 1;
            let lang = if ext == "ts" {
                tree_sitter_typescript::LANGUAGE_TYPESCRIPT
            } else {
                tree_sitter_typescript::LANGUAGE_TSX
            };
            parser
                .set_language(&lang.into())
                .map_err(|_| "Syntax parser unavailable.")?;
            let mut stop = |_: &tree_sitter::ParseState| Instant::now() > deadline;
            let Some(tree) = parser.parse_with_options(
                &mut |i, _| src.as_bytes().get(i..).unwrap_or_default(),
                None,
                Some(ParseOptions::new().progress_callback(&mut stop)),
            ) else {
                out.skipped += 1;
                break;
            };
            let test_only = rel.split('/').any(|n| {
                matches!(n, "test" | "tests" | "__tests__")
                    || n.contains(".test.")
                    || n.contains(".spec.")
            });
            let root = tree.root_node();
            if root.has_error()
                || !walk(
                    root,
                    src.as_bytes(),
                    package,
                    &mut BTreeSet::new(),
                    0,
                    &mut |kind, line| {
                        if out.references.len() < 2000 {
                            out.references.push(Reference {
                                file: rel.clone(),
                                line,
                                kind,
                                test_only,
                            })
                        }
                    },
                )
            {
                out.skipped += 1
            }
        }
    }
    out.references
        .sort_by(|a, b| a.file.cmp(&b.file).then(a.line.cmp(&b.line)));
    Ok(out)
}
