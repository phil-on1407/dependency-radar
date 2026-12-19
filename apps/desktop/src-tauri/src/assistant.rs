use super::*;
use philon_radar_core::{EvidenceState, SourceClassification};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub profile_id: String,
    pub action: AiActionKind,
    pub scan_id: String,
    pub finding_id: String,
    pub version: String,
}

impl Selection {
    fn prepare(&self, state: &DesktopState) -> Result<(ProviderProfile, AiEvidenceInput), String> {
        let profile = state
            .ai_registry
            .lock()
            .map_err(|_| "Provider unavailable.")?
            .get_profile(&self.profile_id)
            .map_err(|_| "Unknown provider.")?;
        if !profile.enabled || profile.model_id.trim().is_empty() {
            return Err("Save a provider and model in Settings first.".into());
        }
        let stored = state
            .open_storage()?
            .get_scan(&self.scan_id)
            .map_err(|_| "Snapshot unavailable.")?
            .ok_or("Missing snapshot.")?;
        let mut input = self.evidence(&stored.payload)?;
        let review = upgrades::review(state, &self.scan_id, &stored.payload, &self.finding_id)?;
        self.attach_review(&mut input, &review)?;
        if !stored.coverage.complete {
            input
                .known_unknowns
                .push("Scan coverage is partial. Other dependencies remain unchecked.".into());
        }
        Ok((profile, input))
    }

    pub(super) fn attach_review(
        &self,
        input: &mut AiEvidenceInput,
        review: &upgrades::Review,
    ) -> Result<(), String> {
        use philon_radar_core::CandidateRecheckStatus;
        let row = review
            .plan
            .releases
            .iter()
            .find(|r| r.current == self.version && r.public)
            .ok_or("No public release selected.")?;
        let result = row.target.as_ref().and_then(|v| review.checks.get(v));
        let status=match result{
            Some(CandidateRecheckStatus::CleanVerified)=>"No advisory matches returned for the target.",
            Some(CandidateRecheckStatus::HasOtherAdvisories{..})=>"The checked target is affected. Do not recommend it.",
            _ if self.action==AiActionKind::SuggestUpgrade=>return Err("Use Review fixes to recheck this release before requesting an upgrade explanation.".into()),
            _=>"No current target check. Do not propose any fixed version.",
        };
        input.advisory_summaries.push(format!("{} recorded advisory IDs for this release. {} Parent constraints: {:?}. Major change: {}.",
            row.advisory_ids.len(),status,row.compatibility,row.major));
        if let Some(time) = review.checked_at {
            input
                .advisory_summaries
                .push(format!("Advisory recheck time (Unix seconds): {time}."));
        }
        if review.recommended.contains(&self.version) {
            input.patch_candidates.extend(row.target.iter().cloned());
        } else {
            input.known_unknowns.push("No upgrade is recommended. Explain the blocker or missing evidence without naming an alternative version.".into());
        }
        input.known_unknowns.push(
            "Registry availability, installation and test results have not been verified.".into(),
        );
        Ok(())
    }

    pub(super) fn evidence(&self, report: &ScanReport) -> Result<AiEvidenceInput, String> {
        let f = report
            .findings
            .iter()
            .find(|f| {
                f.id == self.finding_id
                    && f.evidence_state == EvidenceState::Affected
                    && f.affected_versions.contains(&self.version)
            })
            .ok_or("Select a confirmed finding.")?;
        if report.scan.is_sample
            || !report.occurrences.iter().any(|o| {
                f.affected_occurrence_ids.contains(&o.id)
                    && o.ecosystem == f.ecosystem
                    && o.canonical_name == f.canonical_package
                    && o.version.exact_value() == Some(self.version.as_str())
                    && o.source_classification == SourceClassification::PublicRegistry
            })
        {
            return Err("AI requires confirmed public package evidence.".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for related in report.findings.iter().filter(|item| {
            item.ecosystem == f.ecosystem
                && item.canonical_package == f.canonical_package
                && item.evidence_state == EvidenceState::Affected
                && item.affected_versions.contains(&self.version)
        }) {
            ids.insert(related.advisory_id.clone());
            ids.extend(
                related
                    .aliases
                    .iter()
                    .filter(|id| id.starts_with("CVE-"))
                    .cloned(),
            );
        }
        if !ids
            .iter()
            .all(|id| id.len() <= 128 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        {
            return Err("Unsupported advisory identifier.".into());
        }
        let scope = f
            .affected_paths
            .iter()
            .filter(|path| {
                path.occurrence_ids.last().is_some_and(|id| {
                    report
                        .occurrences
                        .iter()
                        .any(|o| &o.id == id && o.version.exact_value() == Some(&self.version))
                })
            })
            .map(|p| format!("{:?}", p.effective_scope))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
        Ok(AiEvidenceInput {
            action: self.action.slug().to_string(),
            ecosystem: f.ecosystem.clone(),
            public_package: f.canonical_package.clone(),
            exact_version: self.version.clone(),
            evidence_ids: ids.into_iter().collect(),
            advisory_summaries: vec![],
            patch_candidates: vec![],
            abstract_scope: scope,
            known_unknowns: vec!["Runtime reachability and deployment are unverified.".into()],
            approved_sources: vec![],
            has_usage_evidence: false,
            has_release_notes: false,
        })
    }
}

#[tauri::command]
pub fn preview_ai_action(
    state: tauri::State<'_, DesktopState>,
    selection: Selection,
) -> Result<AiRequestPreview, String> {
    let (profile, input) = selection.prepare(&state)?;
    Ok(preview_action(&profile, selection.action, &input))
}

#[tauri::command]
pub fn cancel_ai_action(state: tauri::State<'_, DesktopState>, job_id: String) {
    if let Ok(jobs) = state.ai_jobs.lock() {
        if let Some(cancel) = jobs.get(&job_id) {
            cancel.cancel();
        }
    }
}

#[tauri::command]
pub async fn run_ai_action(
    state: tauri::State<'_, DesktopState>,
    selection: Selection,
    reviewed: AiRequestPreview,
    job_id: String,
) -> Result<GroundedAiResponse, String> {
    let (profile, input) = selection.prepare(&state)?;
    if preview_action(&profile, selection.action, &input) != reviewed {
        return Err("Selection changed. Review a new preview.".into());
    }
    let cancel = CancellationHandle::new();
    {
        let mut jobs = state.ai_jobs.lock().map_err(|_| "Assistant unavailable.")?;
        if !jobs.is_empty() {
            return Err("Another AI request is still finishing.".into());
        }
        jobs.insert(job_id.clone(), cancel.clone());
    }
    let secrets = state.ai_secrets.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let draft = execute_grounded_action(
            &profile,
            selection.action,
            &input,
            secrets.as_ref(),
            &UreqAiTransport,
            &cancel,
        );
        if cancel.is_canceled() {
            return Err("Request canceled.".into());
        }
        draft.map_err(|_| {
            "No verified draft returned. Check the provider, model and evidence.".to_string()
        })
    })
    .await;
    state
        .ai_jobs
        .lock()
        .map_err(|_| "Assistant unavailable.")?
        .remove(&job_id);
    result.map_err(|_| "Assistant interrupted.")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_is_derived_from_saved_public_occurrences_only() {
        let mut env: ProtocolEnvelope<ScanReport> = serde_json::from_str(include_str!(
            "../../../../examples/protocol/full-scan.v1.json"
        ))
        .unwrap();
        let select = Selection {
            profile_id: "deepseek".into(),
            action: AiActionKind::DraftIssue,
            scan_id: env.scan_id.clone(),
            finding_id: env.payload.findings[0].id.clone(),
            version: "1.2.3".into(),
        };
        assert!(select.evidence(&env.payload).is_err());
        env.payload.scan.is_sample = false;
        let input = select.evidence(&env.payload).unwrap();
        let payload = serde_json::to_string(&input).unwrap();
        assert!(payload.contains("draft_issue") && payload.contains("sample-lib"));
        assert!(!payload.contains("example-app") && !payload.contains("build-tool"));
        env.payload.occurrences[2].source_classification = SourceClassification::Unknown;
        assert!(select.evidence(&env.payload).is_err());
    }
}
