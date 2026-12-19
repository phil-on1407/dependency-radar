use crate::providers::compatible::ChatCompletionsAdapter;
use crate::providers::{AiCompletionRequest, AiCompletionResult};
use crate::registry::AiTransport;
use crate::secrets::{is_verified_loopback_host, normalize_origin, SessionSecretStore};
use crate::types::{AiError, CancellationHandle, ProviderProfile};
use url::Url;

/// Explicit loopback-only adapter for user-started Ollama and LM Studio endpoints.
/// - Allows plain `http://` ONLY for verified loopback (`127.0.0.1`, `[::1]`, `localhost`).
/// - NEVER attaches cloud API keys.
/// - NEVER probes ports automatically.
/// - NEVER falls back to hosted providers when the local server is unavailable.
pub struct LocalInferenceAdapter;

impl LocalInferenceAdapter {
    pub fn complete(
        profile: &ProviderProfile,
        req: &AiCompletionRequest,
        transport: &dyn AiTransport,
        cancel: &CancellationHandle,
    ) -> Result<AiCompletionResult, AiError> {
        if !profile.kind.is_local_loopback() {
            return Err(AiError::InvalidEndpoint(
                "local adapter requires Ollama or LM Studio profile".to_string(),
            ));
        }
        let parsed = Url::parse(profile.base_url.trim())
            .map_err(|e| AiError::InvalidEndpoint(format!("invalid local URL: {e}")))?;
        let host = parsed
            .host_str()
            .ok_or_else(|| AiError::InvalidEndpoint("missing host".to_string()))?;
        if !is_verified_loopback_host(host) {
            return Err(AiError::InvalidEndpoint(
                "local inference endpoints must target verified loopback (127.0.0.1, ::1, or localhost)"
                    .to_string(),
            ));
        }
        let _ = normalize_origin(&profile.base_url, true)?;

        // Explicitly pass an empty secret store so cloud keys can never leak to local servers.
        let empty_secrets = SessionSecretStore::new();
        ChatCompletionsAdapter::complete(profile, req, &empty_secrets, transport, cancel)
    }
}
