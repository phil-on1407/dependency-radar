//! One bounded private pipe from the trusted editor host. Never take secrets on argv.
use philon_radar_ai::{
    execute_grounded_action, preview_action, AiActionKind, AiRequestPreview, CancellationHandle,
    ProviderRegistry, SessionSecretStore, UreqAiTransport,
};
use philon_radar_core::{ScanMode, ScanReport};
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
#[cfg_attr(test,derive(Clone))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    report: ScanReport,
    finding_id: String,
    version: String,
    provider: String,
    model: String,
    reviewed: Option<AiRequestPreview>,
    secret: Option<String>,
    complete: bool,
}

fn explain(
    req: Request,
    transport: &dyn philon_radar_ai::AiTransport,
) -> Result<serde_json::Value, String> {
    if req.report.scan.mode != ScanMode::AuthorizedOnline
        || req.report.scan.canceled
        || req.model.is_empty()
        || req.model.len() > 128
        || !req
            .model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
        || req.model.contains("..")
    {
        return Err("Select a confirmed online finding and a valid model.".into());
    }
    let mut registry = ProviderRegistry::new();
    let mut profile = registry
        .get_profile(&req.provider)
        .map_err(|_| "Invalid profile.")?;
    if profile.kind == philon_radar_ai::ProviderKind::OpenAiCompatible {
        return Err("Choose a fixed provider origin.".into());
    }
    profile.model_id = req.model;
    profile.enabled = true;
    registry
        .save_profile(profile.clone())
        .map_err(|_| "Invalid provider.")?;
    let action = AiActionKind::ExplainRisk;
    let mut input = philon_radar_ai::evidence::finding_evidence(
        &req.report,
        &req.finding_id,
        &req.version,
        action,
    )?;
    if !req.complete {
        input
            .known_unknowns
            .push("Partial coverage. Other dependencies remain unchecked.".into());
    }
    input
        .known_unknowns
        .push("No verified upgrade target. Do not propose a fixed version.".into());
    let preview = preview_action(&profile, action, &input);
    let Some(reviewed) = req.reviewed else {
        if req.secret.is_some() {
            return Err("Preview must not contain credentials.".into());
        }
        return serde_json::to_value(preview).map_err(|_| "Cannot prepare preview.".into());
    };
    if reviewed != preview {
        return Err("Review the changed evidence again.".into());
    }
    let secrets = SessionSecretStore::new();
    if profile.kind.is_local_loopback() {
        if req.secret.is_some() {
            return Err("Local profiles do not accept cloud keys.".into());
        }
    } else {
        registry
            .set_secret_for_profile(
                &req.provider,
                req.secret.ok_or("No editor key configured.")?,
                &secrets,
            )
            .map_err(|_| "Invalid editor credential.")?;
    }
    let response = execute_grounded_action(
        &profile,
        action,
        &input,
        &secrets,
        transport,
        &CancellationHandle::new(),
    )
    .map_err(|_| "No verified draft returned.")?;
    serde_json::to_value(response).map_err(|_| "Cannot encode draft.".into())
}

pub fn run() -> Result<u8, String> {
    let req = serde_json::from_reader(std::io::stdin().lock().take(16 * 1024 * 1024))
        .map_err(|_| "Invalid editor request.")?;
    super::write_json(&explain(req, &UreqAiTransport)?)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Offline;
    impl philon_radar_ai::AiTransport for Offline {
        fn send(
            &self,
            _: &philon_radar_ai::AiHttpRequest,
            _: &CancellationHandle,
        ) -> Result<philon_radar_ai::AiHttpResponse, philon_radar_ai::AiError> {
            panic!("No provider request expected")
        }
    }
    #[test]
    fn editor_requires_matching_reviewed_public_evidence() {
        let env: philon_radar_core::ProtocolEnvelope<ScanReport> =
            serde_json::from_str(include_str!("../../../examples/protocol/full-scan.v1.json"))
                .unwrap();
        let mut req = Request {
            finding_id: env.payload.findings[0].id.clone(),
            report: env.payload,
            version: "1.2.3".into(),
            provider: "openai".into(),
            model: "test".into(),
            reviewed: None,
            secret: None,
            complete: false,
        };
        req.report.scan.mode = ScanMode::AuthorizedOnline;
        req.report.scan.is_sample = false;
        let preview = explain(req.clone(),&Offline).unwrap();
        assert!(preview.to_string().contains("sample-lib"));
        assert!(!preview.to_string().contains("build-tool"));
        req.reviewed = Some(serde_json::from_value(preview).unwrap());
        req.model = "changed".into();
        assert!(explain(req, &Offline).is_err());
    }
}
