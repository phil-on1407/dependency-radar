use std::collections::{BTreeMap, BTreeSet};

use crate::osv::details::DetailedAdvisoryRecord;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedAdvisoryGroup {
    pub ecosystem: String,
    pub canonical_package: String,
    pub primary_id: String,
    pub active_ids: Vec<String>,
    pub withdrawn_ids: Vec<String>,
    pub aliases: Vec<String>,
    pub related_ids: Vec<String>,
    pub has_cve: bool,
    pub disputed_alias: bool,
    pub review_required: bool,
    pub review_notes: Vec<String>,
}

impl NormalizedAdvisoryGroup {
    /// A group remains active if ANY record in the alias cluster is not withdrawn.
    pub fn is_active(&self) -> bool {
        !self.active_ids.is_empty()
    }
}

/// Conservatively groups advisory records strictly within `(ecosystem, canonical_package)`.
/// Keeps `related` IDs separate from `aliases`, retains no-CVE records, preserves active peers
/// when one alias is withdrawn, and flags disputed alias mappings for review.
pub fn normalize_advisories_for_package(
    ecosystem: &str,
    canonical_package: &str,
    records: &[DetailedAdvisoryRecord],
) -> Vec<NormalizedAdvisoryGroup> {
    let relevant: Vec<&DetailedAdvisoryRecord> = records
        .iter()
        .filter(|rec| {
            rec.advisory.affected.iter().any(|aff| {
                aff.ecosystem.eq_ignore_ascii_case(ecosystem)
                    && aff.package_name.eq_ignore_ascii_case(canonical_package)
            })
        })
        .collect();

    // Build conservative connected components only via explicit `aliases` (never `related`).
    let mut id_to_aliases: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for rec in &relevant {
        let mut set = BTreeSet::new();
        set.insert(rec.advisory.id.clone());
        for a in &rec.advisory.aliases {
            set.insert(a.clone());
        }
        id_to_aliases.insert(rec.advisory.id.clone(), set);
    }

    // Track if an alias is claimed by records whose own alias sets disagree.
    let mut alias_owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rec in &relevant {
        for a in &rec.advisory.aliases {
            alias_owners
                .entry(a.clone())
                .or_default()
                .push(rec.advisory.id.clone());
        }
    }

    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut groups: Vec<NormalizedAdvisoryGroup> = Vec::new();

    for rec in &relevant {
        if visited.contains(&rec.advisory.id) {
            continue;
        }
        let mut cluster: Vec<&DetailedAdvisoryRecord> = Vec::new();
        let mut stack: Vec<String> = vec![rec.advisory.id.clone()];
        let mut cluster_tokens: BTreeSet<String> = BTreeSet::new();

        while let Some(cur_id) = stack.pop() {
            if !visited.insert(cur_id.clone()) {
                continue;
            }
            if let Some(found) = relevant.iter().find(|r| r.advisory.id == cur_id) {
                cluster.push(*found);
                cluster_tokens.insert(found.advisory.id.clone());
                for alias in &found.advisory.aliases {
                    cluster_tokens.insert(alias.clone());
                    for other in &relevant {
                        if !visited.contains(&other.advisory.id)
                            && (other.advisory.id == *alias
                                || other.advisory.aliases.contains(alias))
                        {
                            stack.push(other.advisory.id.clone());
                        }
                    }
                }
            }
        }

        let mut active_ids = Vec::new();
        let mut withdrawn_ids = Vec::new();
        let mut related_set = BTreeSet::new();
        let mut review_notes = Vec::new();
        let mut disputed_alias = false;

        for r in &cluster {
            if r.advisory.withdrawn.is_some() {
                withdrawn_ids.push(r.advisory.id.clone());
            } else {
                active_ids.push(r.advisory.id.clone());
            }
            for rel in &r.related_ids {
                related_set.insert(rel.clone());
            }
        }

        // Flag disputed alias if two records in the same cluster disagree on mutual aliasing.
        if cluster.len() > 1 {
            for r in &cluster {
                for other in &cluster {
                    if r.advisory.id == other.advisory.id {
                        continue;
                    }
                    let r_claims = r.advisory.aliases.contains(&other.advisory.id)
                        || r.advisory
                            .aliases
                            .iter()
                            .any(|a| other.advisory.aliases.contains(a));
                    let o_claims = other.advisory.aliases.contains(&r.advisory.id)
                        || other
                            .advisory
                            .aliases
                            .iter()
                            .any(|a| r.advisory.aliases.contains(a));
                    if r_claims != o_claims {
                        disputed_alias = true;
                    }
                }
            }
        }

        // Also flag if a non-withdrawn peer shares a cluster with a withdrawn record.
        if !withdrawn_ids.is_empty() && !active_ids.is_empty() {
            review_notes.push(format!(
                "Withdrawn record(s) [{}] kept visible because peer record(s) [{}] remain active.",
                withdrawn_ids.join(", "),
                active_ids.join(", ")
            ));
        }
        if disputed_alias {
            review_notes.push("Disputed or asymmetric alias mapping detected; review manually.".to_string());
        }

        active_ids.sort();
        withdrawn_ids.sort();

        // Pick GHSA or first sorted active ID as primary ID deterministically.
        let primary_id = active_ids
            .first()
            .or_else(|| withdrawn_ids.first())
            .cloned()
            .unwrap_or_else(|| rec.advisory.id.clone());

        let aliases: Vec<String> = cluster_tokens
            .into_iter()
            .filter(|id| id != &primary_id)
            .collect();
        let has_cve = primary_id.starts_with("CVE-") || aliases.iter().any(|a| a.starts_with("CVE-"));

        groups.push(NormalizedAdvisoryGroup {
            ecosystem: ecosystem.to_string(),
            canonical_package: canonical_package.to_string(),
            primary_id,
            active_ids,
            withdrawn_ids,
            aliases,
            related_ids: related_set.into_iter().collect(),
            has_cve,
            disputed_alias,
            review_required: disputed_alias || (!review_notes.is_empty()),
            review_notes,
        });
    }

    groups.sort_by(|a, b| a.primary_id.cmp(&b.primary_id));
    groups
}
