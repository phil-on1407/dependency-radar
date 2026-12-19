use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::secrets::{normalize_origin, SecretStore};
use crate::types::{
    AiError, AiProfileSummary, CancellationHandle, ConnectionTestResult, ProviderCapabilities,
    ProviderKind, ProviderProfile,
};

pub const DEFAULT_TIMEOUT_MS: u64 = 15_000;
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;

/// Abstract HTTP transport so CI tests never make live paid AI requests.
#[derive(Debug, Clone)]
pub struct AiHttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone)]
pub struct AiHttpResponse {
    pub status: u16,
    pub body: String,
    pub location: Option<String>,
}

pub trait AiTransport: Send + Sync {
    fn send(
        &self,
        req: &AiHttpRequest,
        cancel: &CancellationHandle,
    ) -> Result<AiHttpResponse, AiError>;
}

/// Production HTTP transport enforcing disabled redirects (`redirects(0)`) and explicit timeouts.
#[derive(Default)]
pub struct UreqAiTransport;

impl AiTransport for UreqAiTransport {
    fn send(
        &self,
        req: &AiHttpRequest,
        cancel: &CancellationHandle,
    ) -> Result<AiHttpResponse, AiError> {
        if cancel.is_canceled() {
            return Err(AiError::Canceled);
        }
        if req.body.len() > MAX_REQUEST_BYTES {
            return Err(AiError::PayloadTooLarge {
                actual: req.body.len(),
                limit: MAX_REQUEST_BYTES,
            });
        }

        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_millis(req.timeout_ms.max(1_000)))
            .build();

        let mut request = agent.request(&req.method, &req.url);
        for (name, val) in &req.headers {
            request = request.set(name, val);
        }

        let resp = if req.body.is_empty() {
            request.call()
        } else {
            request.send_string(&req.body)
        };

        if cancel.is_canceled() {
            return Err(AiError::Canceled);
        }

        match resp {
            Ok(r) => {
                let status = r.status();
                let location = r.header("location").map(|s| s.to_string());
                let body = r
                    .into_string()
                    .map_err(|_| AiError::MalformedResponse("unreadable response body".to_string()))?;
                if (300..400).contains(&status) {
                    return Err(AiError::RedirectBlocked);
                }
                Ok(AiHttpResponse {
                    status,
                    body,
                    location,
                })
            }
            Err(ureq::Error::Status(status, r)) => {
                if (300..400).contains(&status) {
                    return Err(AiError::RedirectBlocked);
                }
                let location = r.header("location").map(|s| s.to_string());
                let body = r.into_string().unwrap_or_default();
                Ok(AiHttpResponse {
                    status,
                    body,
                    location,
                })
            }
            Err(ureq::Error::Transport(t)) => {
                let kind = t.kind();
                if matches!(kind, ureq::ErrorKind::Io) {
                    return Err(AiError::TransportError(
                        "connection failed or server unavailable".to_string(),
                    ));
                }
                Err(AiError::TransportError(
                    "network error while contacting configured endpoint".to_string(),
                ))
            }
        }
    }
}

/// Manages per-provider profiles independently. Zero network calls happen on construction.
#[derive(Debug, Clone)]
pub struct ProviderRegistry {
    profiles: BTreeMap<String, ProviderProfile>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        let mut profiles = BTreeMap::new();
        for kind in ProviderKind::ALL {
            let id = match kind {
                ProviderKind::OpenAi => "openai",
                ProviderKind::Anthropic => "anthropic",
                ProviderKind::DeepSeek => "deepseek",
                ProviderKind::OpenRouter => "openrouter",
                ProviderKind::OpenAiCompatible => "openai_compatible",
                ProviderKind::Gemini => "gemini",
                ProviderKind::Ollama => "ollama",
                ProviderKind::LmStudio => "lm_studio",
            };
            profiles.insert(
                id.to_string(),
                ProviderProfile {
                    profile_id: id.to_string(),
                    display_name: kind.display_name().to_string(),
                    kind,
                    base_url: kind.default_base_url().to_string(),
                    model_id: String::new(),
                    max_output_tokens: 1_024,
                    timeout_ms: DEFAULT_TIMEOUT_MS,
                    enabled: false,
                    capabilities: kind.default_capabilities(),
                },
            );
        }
        Self { profiles }
    }
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list_profiles(&self) -> Vec<ProviderProfile> {
        self.profiles.values().cloned().collect()
    }

    pub fn get_profile(&self, profile_id: &str) -> Result<ProviderProfile, AiError> {
        self.profiles
            .get(profile_id)
            .cloned()
            .ok_or_else(|| AiError::ProfileNotFound(profile_id.to_string()))
    }

    /// Saves or updates a profile after strictly validating its endpoint scheme/origin.
    pub fn save_profile(&mut self, profile: ProviderProfile) -> Result<ProviderProfile, AiError> {
        let allow_http = profile.kind.is_local_loopback();
        let _origin = normalize_origin(&profile.base_url, allow_http)?;
        self.profiles
            .insert(profile.profile_id.clone(), profile.clone());
        Ok(profile)
    }

    /// Returns UI-safe summaries containing zero raw API keys.
    pub fn summarize(&self, secrets: &dyn SecretStore) -> Vec<AiProfileSummary> {
        self.profiles
            .values()
            .map(|p| {
                let allow_http = p.kind.is_local_loopback();
                let current_origin = normalize_origin(&p.base_url, allow_http).ok();
                let has_key = secrets.has_secret(&p.profile_id);
                let bound = secrets.bound_origin(&p.profile_id);
                let secret_origin_bound = match (bound, current_origin) {
                    (Some(b), Some(c)) => b == c,
                    _ => false,
                };
                AiProfileSummary {
                    profile_id: p.profile_id.clone(),
                    display_name: p.display_name.clone(),
                    kind: p.kind,
                    base_url: p.base_url.clone(),
                    model_id: p.model_id.clone(),
                    enabled: p.enabled,
                    has_key,
                    secret_origin_bound,
                    storage_mode: secrets.storage_mode(),
                    capabilities: p.capabilities.clone(),
                    cost_notice: p.kind.cost_notice().to_string(),
                }
            })
            .collect()
    }

    /// Stores a secret bound strictly to the profile's current normalized origin.
    pub fn set_secret_for_profile(
        &self,
        profile_id: &str,
        raw_secret: String,
        secrets: &dyn SecretStore,
    ) -> Result<String, AiError> {
        let profile = self.get_profile(profile_id)?;
        let origin = normalize_origin(&profile.base_url, profile.kind.is_local_loopback())?;
        secrets.set_secret(profile_id, raw_secret, &origin)?;
        Ok(origin)
    }

    /// Executes an explicit, user-initiated connection probe without leaking secrets in errors.
    pub fn test_connection(
        &self,
        profile_id: &str,
        secrets: &dyn SecretStore,
        transport: &dyn AiTransport,
        cancel: &CancellationHandle,
    ) -> Result<ConnectionTestResult, AiError> {
        if cancel.is_canceled() {
            return Err(AiError::Canceled);
        }
        let profile = self.get_profile(profile_id)?;
        let origin = normalize_origin(&profile.base_url, profile.kind.is_local_loopback())?;

        let mut headers = vec![("Accept".to_string(), "application/json".to_string())];
        if profile.capabilities.requires_api_key && !profile.kind.is_local_loopback() {
            let key = secrets.get_secret_for_origin(profile_id, &origin)?;
            match profile.kind {
                ProviderKind::Anthropic => {
                    headers.push(("x-api-key".to_string(), key.as_str().to_string()));
                    headers.push(("anthropic-version".to_string(), "2023-06-01".to_string()));
                }
                ProviderKind::Gemini => {
                    headers.push(("x-goog-api-key".to_string(), key.as_str().to_string()));
                }
                _ => {
                    headers.push((
                        "Authorization".to_string(),
                        format!("Bearer {}", key.as_str()),
                    ));
                }
            }
        }

        let probe_url = format!("{}/models", profile.base_url.trim_end_matches('/'));
        let req = AiHttpRequest {
            method: "GET".to_string(),
            url: probe_url,
            headers,
            body: String::new(),
            timeout_ms: profile.timeout_ms,
        };

        let start = Instant::now();
        let resp = transport.send(&req, cancel)?;
        let latency_ms = start.elapsed().as_millis() as u64;

        match resp.status {
            200..=299 => Ok(ConnectionTestResult {
                ok: true,
                profile_id: profile.profile_id,
                provider: profile.kind,
                endpoint_origin: origin,
                model_id: profile.model_id,
                cost_notice: profile.kind.cost_notice().to_string(),
                message: "Connection verified with configured endpoint.".to_string(),
                latency_ms,
            }),
            401 | 403 => Err(AiError::AuthDenied(resp.status)),
            429 => Err(AiError::RateLimited),
            300..=399 => Err(AiError::RedirectBlocked),
            status => Err(AiError::TransportError(format!(
                "endpoint returned HTTP {status}"
            ))),
        }
    }
}

/// Static capability table across all supported presets for UI disclosure and docs.
pub fn provider_capability_table() -> Vec<(ProviderKind, &'static str, ProviderCapabilities)> {
    ProviderKind::ALL
        .iter()
        .map(|&k| (k, k.display_name(), k.default_capabilities()))
        .collect()
}
