use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use philon_radar_ai::{
    build_redacted_preview, normalize_origin, AiError, AiEvidenceInput, AiHttpRequest,
    AiHttpResponse, AiTransport, CancellationHandle, ProviderKind, ProviderRegistry, SecretStore,
    SecretStorageMode, SessionSecretStore, SimulatedVaultStore,
};

struct MockTransport {
    calls: Arc<AtomicUsize>,
    status: u16,
    body: String,
    location: Option<String>,
}

impl AiTransport for MockTransport {
    fn send(
        &self,
        _req: &AiHttpRequest,
        cancel: &CancellationHandle,
    ) -> Result<AiHttpResponse, AiError> {
        if cancel.is_canceled() {
            return Err(AiError::Canceled);
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(AiHttpResponse {
            status: self.status,
            body: self.body.clone(),
            location: self.location.clone(),
        })
    }
}

#[test]
fn handles_vault_states_origin_binding_deletion_and_multi_profile_isolation() {
    let reg = ProviderRegistry::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let transport = MockTransport {
        calls: calls.clone(),
        status: 200,
        body: r#"{"data":[]}"#.to_string(),
        location: None,
    };

    // Zero outbound calls on startup / initialization.
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(reg.list_profiles().iter().all(|p| !p.enabled));

    // Locked and unavailable vault states fail cleanly.
    let vault = SimulatedVaultStore::new(SecretStorageMode::Locked);
    assert_eq!(
        reg.set_secret_for_profile("openai", "sk-CANARY-LOCKED-111".to_string(), &vault),
        Err(AiError::VaultLocked)
    );
    vault.set_mode(SecretStorageMode::Unavailable);
    assert_eq!(
        reg.set_secret_for_profile("openai", "sk-CANARY-UNAVAIL-222".to_string(), &vault),
        Err(AiError::VaultUnavailable)
    );

    // Fallback to session-only memory store works and never leaks raw key in summaries.
    let session = SessionSecretStore::new();
    let canary_openai = "sk-CANARY-OPENAI-999";
    let canary_anthropic = "sk-ant-CANARY-ANTH-888";
    reg.set_secret_for_profile("openai", canary_openai.to_string(), &session)
        .unwrap();
    reg.set_secret_for_profile("anthropic", canary_anthropic.to_string(), &session)
        .unwrap();

    let summaries = reg.summarize(&session);
    let summary_json = serde_json::to_string(&summaries).unwrap();
    assert!(!summary_json.contains(canary_openai));
    assert!(!summary_json.contains(canary_anthropic));

    // Multi-profile isolation: OpenAI key works for OpenAI origin, NOT Anthropic origin.
    let openai_summary = summaries.iter().find(|s| s.profile_id == "openai").unwrap();
    assert!(openai_summary.has_key);
    assert!(openai_summary.secret_origin_bound);

    // Changing endpoint origin MUST block reuse of the old secret.
    let mut reg_mut = reg.clone();
    let mut profile = reg_mut.get_profile("openai").unwrap();
    profile.base_url = "https://other-host.example.com/v1".to_string();
    reg_mut.save_profile(profile).unwrap();

    let err = reg_mut
        .test_connection("openai", &session, &transport, &CancellationHandle::new())
        .unwrap_err();
    assert!(matches!(err, AiError::OriginMismatch(_)));
    assert!(!err.to_string().contains(canary_openai));
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    // Cancellation prevents request dispatch.
    let cancel = CancellationHandle::new();
    cancel.cancel();
    let c_err = reg
        .test_connection("openai", &session, &transport, &cancel)
        .unwrap_err();
    assert_eq!(c_err, AiError::Canceled);
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    // Wrong key (401) returns AuthDenied without echoing secret.
    let bad_auth = MockTransport {
        calls: calls.clone(),
        status: 401,
        body: format!("invalid api key {canary_openai}"),
        location: None,
    };
    let auth_err = reg
        .test_connection("openai", &session, &bad_auth, &CancellationHandle::new())
        .unwrap_err();
    assert_eq!(auth_err, AiError::AuthDenied(401));
    assert!(!auth_err.to_string().contains(canary_openai));

    // Credential deletion clears stored secret independently.
    assert!(session.delete_secret("openai").unwrap());
    assert!(!session.has_secret("openai"));
    assert!(session.has_secret("anthropic"));
}

#[test]
fn redacts_paths_secrets_and_private_packages_from_preview_and_validates_origins() {
    assert_eq!(
        normalize_origin("https://api.openai.com/v1", false).unwrap(),
        "https://api.openai.com"
    );
    assert!(normalize_origin("http://api.openai.com/v1", false).is_err());
    assert!(normalize_origin("http://127.0.0.1:11434/v1", true).is_ok());
    assert!(normalize_origin("http://192.168.1.50:11434/v1", true).is_err());
    assert!(normalize_origin("https://user:pass@api.openai.com/v1", false).is_err());

    let input = AiEvidenceInput {
        action: "explain_risk".to_string(),
        ecosystem: "npm".to_string(),
        public_package: "@private-org/secret-pkg".to_string(),
        exact_version: "1.2.3".to_string(),
        evidence_ids: vec!["GHSA-1111-2222-3333".to_string()],
        advisory_summaries: vec![
            "Found in /Users/secret/proj with key sk-CANARY-999 and Bearer tok_abc".to_string(),
        ],
        patch_candidates: vec!["1.2.4".to_string()],
        abstract_scope: "runtime".to_string(),
        known_unknowns: vec!["Reachability unknown".to_string()],
        approved_sources: vec![
            "https://osv.dev/vulnerability/GHSA-1111-2222-3333".to_string(),
            "http://insecure.example.com/bad".to_string(),
        ],
        has_usage_evidence: false,
        has_release_notes: false,
    };

    let preview = build_redacted_preview(
        ProviderKind::OpenAi,
        "https://api.openai.com/v1/responses",
        "gpt-4.1-mini",
        &input,
    );

    assert!(!preview.redacted_payload_json.contains("@private-org/secret-pkg"));
    assert!(!preview.redacted_payload_json.contains("/Users/secret/proj"));
    assert!(!preview.redacted_payload_json.contains("sk-CANARY-999"));
    assert!(!preview.redacted_payload_json.contains("tok_abc"));
    assert!(!preview.redacted_payload_json.contains("http://insecure.example.com"));
    assert!(preview.redacted_payload_json.contains("[REDACTED_PACKAGE]"));
    assert!(preview.redacted_payload_json.contains("https://osv.dev/vulnerability/GHSA-1111-2222-3333"));
}
