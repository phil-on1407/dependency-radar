pub mod anthropic;
pub mod compatible;
pub mod gemini;
pub mod local;
pub mod openai;

use serde::{Deserialize, Serialize};

use crate::types::{AiError, ProviderKind};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Complete,
    MaxTokens,
    Safety,
    ContentFilter,
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCompletionRequest {
    pub model_id: String,
    pub system_prompt: String,
    pub user_prompt: String,
    pub max_output_tokens: u32,
    pub require_json_object: bool,
}

/// Unified validated internal result returned by every provider protocol adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCompletionResult {
    pub text: String,
    pub model_id: String,
    pub stop_reason: StopReason,
    pub usage: Option<TokenUsage>,
    pub provider_kind: ProviderKind,
    /// Unknown cost remains `None` — never fabricated locally.
    pub estimated_cost_usd: Option<String>,
}

/// Maps HTTP error statuses into structured categories without echoing sensitive provider bodies.
pub fn map_http_status_error(status: u16, body: &str, model_id: &str) -> AiError {
    match status {
        300..=399 => AiError::RedirectBlocked,
        401 | 403 => AiError::AuthDenied(status),
        429 => AiError::RateLimited,
        404 => AiError::InvalidModel(model_id.to_string()),
        400 => {
            let lower = body.to_ascii_lowercase();
            if lower.contains("model") && (lower.contains("not found") || lower.contains("invalid") || lower.contains("does not exist")) {
                AiError::InvalidModel(model_id.to_string())
            } else {
                AiError::TransportError("provider rejected request (HTTP 400)".to_string())
            }
        }
        s => AiError::TransportError(format!("provider returned HTTP {s}")),
    }
}
