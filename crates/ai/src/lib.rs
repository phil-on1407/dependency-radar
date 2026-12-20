//! Optional, user-initiated, user-key AI boundary for Dependency Radar.
//! All deterministic scanning, evidence matching, and comparison run without this crate.

pub mod actions;
pub mod evidence;
pub mod providers;
pub mod redaction;
pub mod registry;
pub mod secrets;
pub mod types;

pub use actions::{
    dispatch_completion, execute_grounded_action, preview_action, validate_grounded_response,
    AiActionKind, GroundedAiResponse,
};

pub use providers::{
    anthropic::AnthropicMessagesAdapter, compatible::ChatCompletionsAdapter,
    gemini::GeminiAdapter, local::LocalInferenceAdapter, openai::OpenAiResponsesAdapter,
    AiCompletionRequest, AiCompletionResult, StopReason, TokenUsage,
};

pub use redaction::{
    build_redacted_preview, redact_untrusted_text, sanitize_evidence_input, AiEvidenceInput,
    AiRequestPreview,
};
pub use registry::{
    provider_capability_table, AiHttpRequest, AiHttpResponse, AiTransport, ProviderRegistry,
    UreqAiTransport, DEFAULT_TIMEOUT_MS, MAX_REQUEST_BYTES,
};
pub use secrets::{
    is_verified_loopback_host, normalize_origin, OriginBoundSecret, SecretStore,
    SessionSecretStore, SimulatedVaultStore,
};
pub use types::{
    AiError, AiProfileSummary, CancellationHandle, ConnectionTestResult, ProviderCapabilities,
    ProviderKind, ProviderProfile, SecretStorageMode,
};
pub mod vault;
