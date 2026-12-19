use std::collections::BTreeSet;

use semver::Version;

use crate::osv::details::DetailedAdvisoryRecord;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeEvaluation {
    pub affected: bool,
    /// Only exact `fixed` events from the matching `(ecosystem, canonical_package)` populate this.
    /// Never populated from `last_affected`, `limit`, or another package's entry.
    pub fixed_versions: Vec<String>,
    pub conflict_with_batch: bool,
    pub conflict_note: Option<String>,
}

fn parse_ver(s: &str) -> Option<Version> {
    Version::parse(s.trim()).ok()
}

/// Evaluates whether `version_str` falls within affected ranges or explicit versions for
/// the exact `(ecosystem, canonical_package)` pair.
pub fn evaluate_affected_version(
    record: &DetailedAdvisoryRecord,
    ecosystem: &str,
    canonical_package: &str,
    version_str: &str,
    batch_matched: bool,
) -> RangeEvaluation {
    let target_ver = parse_ver(version_str);
    let mut is_affected = false;
    let mut fixed_set: BTreeSet<String> = BTreeSet::new();

    // Check explicit versions lists scoped strictly to matching ecosystem and package.
    for (eco, pkg, versions) in &record.explicit_versions {
        if eco.eq_ignore_ascii_case(ecosystem) && pkg.eq_ignore_ascii_case(canonical_package)
            && versions.iter().any(|v| v == version_str) {
            is_affected = true;
        }
    }

    for aff in &record.advisory.affected {
        if !aff.ecosystem.eq_ignore_ascii_case(ecosystem)
            || !aff.package_name.eq_ignore_ascii_case(canonical_package)
        {
            continue;
        }
        for range in &aff.ranges {
            if !range.range_type.eq_ignore_ascii_case("SEMVER") {
                continue;
            }
            let mut branch_active = false;
            let mut branch_has_open_interval = false;

            for ev in &range.events {
                if let Some(intro) = &ev.introduced {
                    if intro == "0" {
                        branch_active = true;
                        branch_has_open_interval = true;
                    } else if let (Some(cur), Some(iv)) = (&target_ver, parse_ver(intro)) {
                        if cur >= &iv {
                            branch_active = true;
                            branch_has_open_interval = true;
                        }
                    }
                }
                if let Some(fixed) = &ev.fixed {
                    // Only `fixed` events produce candidate patch versions.
                    fixed_set.insert(fixed.clone());
                    if branch_active {
                        if let (Some(cur), Some(fv)) = (&target_ver, parse_ver(fixed)) {
                            if cur >= &fv {
                                branch_active = false;
                                branch_has_open_interval = false;
                            }
                        }
                    }
                }
                if let Some(last_aff) = &ev.last_affected {
                    if branch_active {
                        if let (Some(cur), Some(lv)) = (&target_ver, parse_ver(last_aff)) {
                            if cur > &lv {
                                branch_active = false;
                                branch_has_open_interval = false;
                            }
                        }
                    }
                }
            }
            if branch_active && branch_has_open_interval {
                is_affected = true;
            }
        }
    }

    if let Some(matched) = matches_record(record, ecosystem, canonical_package, version_str) {
        is_affected = matched;
    }
    let conflict_with_batch = batch_matched != is_affected;
    let conflict_note = if conflict_with_batch {
        Some(format!(
            "range_interpretation_conflict: batch_matched={batch_matched} vs local_eval={is_affected} for {ecosystem}/{canonical_package}@{version_str}. Flagged for human review."
        ))
    } else {
        None
    };

    RangeEvaluation {
        affected: is_affected,
        fixed_versions: fixed_set.into_iter().collect(),
        conflict_with_batch,
        conflict_note,
    }
}

// Only compare ranges whose ordering rules are known. Unknown input cannot
// establish a negative result in the offline index.
fn compare(eco: &str, a: &str, b: &str) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;
    fn numbers(v: &str) -> Option<[u64; 4]> {
        let mut parts = [0; 4];
        for (i, n) in v.split('.').enumerate() {
            *parts.get_mut(i)? = n.parse().ok()?
        }
        Some(parts)
    }
    match eco {
        "PyPI" => Some(a.parse::<pep440_rs::Version>().ok()?.cmp(&b.parse().ok()?)),
        "Maven" | "RubyGems" => Some(numbers(a)?.cmp(&numbers(b)?)),
        "NuGet" | "Packagist" => {
            let parse = |s: &str| {
                let s = s.trim_start_matches('v').split('+').next()?;
                let (base, pre) = s.split_once('-').unwrap_or((s, ""));
                if eco == "Packagist" && !pre.is_empty() {
                    return None;
                }
                let pre = semver::Prerelease::new(&pre.to_ascii_lowercase()).ok()?;
                Some((numbers(base)?, pre))
            };
            Some(parse(a)?.cmp(&parse(b)?))
        }
        "Go" | "npm" | "crates.io" | "Pub" => {
            let parse = |v: &str| {
                Version::parse(if eco == "Go" {
                    v.trim_start_matches('v')
                } else {
                    v
                })
                .ok()
            };
            let (a, b) = (parse(a)?, parse(b)?);
            if eco == "Pub" && (!a.build.is_empty() || !b.build.is_empty()) {
                return None;
            }
            Some(a.cmp_precedence(&b))
        }
        _ => None::<Ordering>,
    }
}
pub(crate) fn matches_record(
    record: &DetailedAdvisoryRecord,
    eco: &str,
    name: &str,
    v: &str,
) -> Option<bool> {
    let mut evaluated = false;
    let mut unknown = false;
    for (e, n, versions) in &record.explicit_versions {
        if e == eco && n == name {
            evaluated = true;
            if versions
                .iter()
                .any(|s| s == v || compare(eco, s, v).is_some_and(|o| o.is_eq()))
            {
                return Some(true);
            }
        }
    }
    if record
        .limits_seen
        .iter()
        .any(|(e, n, _)| e == eco && n == name)
    {
        return None;
    }
    for entry in record
        .advisory
        .affected
        .iter()
        .filter(|a| a.ecosystem == eco && a.package_name == name)
    {
        for range in &entry.ranges {
            if !matches!(range.range_type.as_str(), "SEMVER" | "ECOSYSTEM")
                || range.events.is_empty()
            {
                unknown = true;
                continue;
            }
            let mut active = false;
            let mut open = false;
            for event in &range.events {
                match (&event.introduced, &event.fixed, &event.last_affected) {
                    (Some(i), None, None) if !open => {
                        open = true;
                        active = i == "0" || !compare(eco, v, i)?.is_lt()
                    }
                    (None, Some(f), None) if open => {
                        open = false;
                        if active && compare(eco, v, f)?.is_lt() {
                            return Some(true);
                        }
                        active = false
                    }
                    (None, None, Some(l)) if open => {
                        open = false;
                        if active && !compare(eco, v, l)?.is_gt() {
                            return Some(true);
                        }
                        active = false
                    }
                    _ => return None,
                }
            }
            if active {
                return Some(true);
            }
            evaluated = true;
        }
    }
    (evaluated && !unknown).then_some(false)
}
#[test]
fn ecosystem_ordering() {
    for (eco, a, b) in [
        ("PyPI", "1.0rc1", "1.0.post1"),
        ("NuGet", "1.2.0-beta.1", "1.2.0.1"),
        ("Maven", "1.9", "1.10"),
        ("Packagist", "v1.9.9", "1.10.0"),
        ("Go", "v1.0.0-20240506070809-123456789abc", "v1.0.0"),
        ("Pub", "1.0.0-rc", "1.0.0"),
        ("crates.io", "1.9.0", "1.10.0"),
    ] {
        assert!(compare(eco, a, b).unwrap().is_lt(), "{eco}")
    }
}
