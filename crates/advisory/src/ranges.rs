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
        if eco.eq_ignore_ascii_case(ecosystem) && pkg.eq_ignore_ascii_case(canonical_package) {
            if versions.iter().any(|v| v == version_str) {
                is_affected = true;
            }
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
