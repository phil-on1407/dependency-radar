use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Supported optional AI provider kinds. All providers are disabled by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    OpenAi,
    Anthropic,
    DeepSeek,
    OpenRouter,
    OpenAiCompatible,
    Gemini,
    Ollama,
    LmStudio,
}

impl ProviderKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI Responses",
            Self::Anthropic => "Anthropic Messages",
            Self::DeepSeek => "DeepSeek",
            Self::OpenRouter => "OpenRouter",
            Self::OpenAiCompatible => "OpenAI-Compatible (Custom)",
            Self::Gemini => "Google Gemini",
            Self::Ollama => "Ollama (Local Loopback)",
            Self::LmStudio => "LM Studio (Local Loopback)",
        }
    }

    pub fn is_local_loopback(self) -> bool {
        matches!(self, Self::Ollama | Self::LmStudio)
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com",
            Self::DeepSeek => "https://api.deepseek.com",
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::OpenAiCompatible => "https://api.example.com/v1",
            Self::Gemini => "https://generativelanguage.googleapis.com",
            Self::Ollama => "http://127.0.0.1:11434/v1",
            Self::LmStudio => "http://127.0.0.1:1234/v1",
        }
    }

    pub fn default_capabilities(self) -> ProviderCapabilities {
        match self {
            Self::OpenAi => ProviderCapabilities {
                supports_structured_output: true,
                supports_model_listing: true,
                requires_api_key: true,
                allows_loopback_http: false,
                supports_usage_accounting: true,
                cost_estimation_available: false,
            },
            Self::Anthropic => ProviderCapabilities {
                supports_structured_output: true,
                supports_model_listing: false,
                requires_api_key: true,
                allows_loopback_http: false,
                supports_usage_accounting: true,
                cost_estimation_available: false,
            },
            Self::DeepSeek => ProviderCapabilities {
                supports_structured_output: false,
                supports_model_listing: true,
                requires_api_key: true,
                allows_loopback_http: false,
                supports_usage_accounting: true,
                cost_estimation_available: false,
            },
            Self::OpenRouter => ProviderCapabilities {
                supports_structured_output: true,
                supports_model_listing: true,
                requires_api_key: true,
                allows_loopback_http: false,
                supports_usage_accounting: true,
                cost_estimation_available: false,
            },
            Self::OpenAiCompatible => ProviderCapabilities {
                supports_structured_output: false,
                supports_model_listing: false,
                requires_api_key: true,
                allows_loopback_http: false,
                supports_usage_accounting: false,
                cost_estimation_available: false,
            },
            Self::Gemini => ProviderCapabilities {
                supports_structured_output: true,
                supports_model_listing: true,
                requires_api_key: true,
                allows_loopback_http: false,
                supports_usage_accounting: true,
                cost_estimation_available: false,
            },
            Self::Ollama | Self::LmStudio => ProviderCapabilities {
                supports_structured_output: false,
                supports_model_listing: true,
                requires_api_key: false,
                allows_loopback_http: true,
                supports_usage_accounting: false,
                cost_estimation_available: false,
            },
        }
    }

    pub fn cost_notice(self) -> &'static str {
        if self.is_local_loopback() {
            "Runs against your explicit local loopback endpoint only. No cloud key is sent and no hosted fallback occurs."
        } else {
            "Requests go directly to your configured provider endpoint using your own key. Your provider bills usage directly; exact cost is unknown unless reported by the provider."
        }
    }

    pub const ALL: [ProviderKind; 8] = [
        Self::OpenAi,
        Self::Anthropic,
        Self::DeepSeek,
        Self::OpenRouter,
        Self::OpenAiCompatible,
        Self::Gemini,
        Self::Ollama,
        Self::LmStudio,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub supports_structured_output: bool,
    pub supports_model_listing: bool,
    pub requires_api_key: bool,
    pub allows_loopback_http: bool,
    pub supports_usage_accounting: bool,
    pub cost_estimation_available: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretStorageMode {
    OsVault,
    SessionMemory,
    Unavailable,
    Locked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderProfile {
    pub profile_id: String,
    pub display_name: String,
    pub kind: ProviderKind,
    pub base_url: String,
    pub model_id: String,
    pub max_output_tokens: u32,
    pub timeout_ms: u64,
    pub enabled: bool,
    pub capabilities: ProviderCapabilities,
}

/// UI-safe summary of an AI profile. NEVER contains raw API keys or secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProfileSummary {
    pub profile_id: String,
    pub display_name: String,
    pub kind: ProviderKind,
    pub base_url: String,
    pub model_id: String,
    pub enabled: bool,
    pub has_key: bool,
    pub secret_origin_bound: bool,
    pub storage_mode: SecretStorageMode,
    pub capabilities: ProviderCapabilities,
    pub cost_notice: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub profile_id: String,
    pub provider: ProviderKind,
    pub endpoint_origin: String,
    pub model_id: String,
    pub cost_notice: String,
    pub message: String,
    pub latency_ms: u64,
}

/// Cooperative cancellation token shared across UI/CLI and provider adapters.
#[derive(Debug, Clone, Default)]
pub struct CancellationHandle {
    flag: Arc<AtomicBool>,
}

impl CancellationHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    pub fn is_canceled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

/// Structured AI errors guaranteed not to embed raw credentials or sensitive provider bodies.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AiError {
    #[error("Credential vault is locked. Unlock it or use session-only memory storage.")]
    VaultLocked,
    #[error("Credential vault is unavailable on this host. Session-only memory storage may be used.")]
    VaultUnavailable,
    #[error("No API key is stored for profile '{0}'.")]
    MissingCredentials(String),
    #[error("Stored API key is bound to a different endpoint origin and cannot be reused after changing '{0}'. Re-enter the key for the new origin.")]
    OriginMismatch(String),
    #[error("Invalid provider endpoint: {0}")]
    InvalidEndpoint(String),
    #[error("Provider attempted a redirect, which is blocked to prevent credential leakage.")]
    RedirectBlocked,
    #[error("Provider request timed out after {0} ms.")]
    Timeout(u64),
    #[error("Provider request was canceled by the user.")]
    Canceled,
    #[error("Provider rejected credentials (HTTP {0}). Verify the key for this endpoint.")]
    AuthDenied(u16),
    #[error("Provider rate limit exceeded (HTTP 429). Retry after waiting.")]
    RateLimited,
    #[error("Provider rejected the selected model '{0}'.")]
    InvalidModel(String),
    #[error("Provider returned an empty response with no generated text.")]
    EmptyResponse,
    #[error("Provider response was truncated ({0}).")]
    TruncatedResponse(String),
    #[error("Provider returned a malformed response: {0}")]
    MalformedResponse(String),
    #[error("Request payload ({actual} bytes) exceeds the allowed limit ({limit} bytes).")]
    PayloadTooLarge { actual: usize, limit: usize },
    #[error("Provider transport error: {0}")]
    TransportError(String),
    #[error("AI output failed grounding validation: {0}")]
    GroundingViolation(String),
    #[error("AI profile '{0}' was not found.")]
    ProfileNotFound(String),
    #[error("AI provider '{0}' is disabled.")]
    ProviderDisabled(String),
}
