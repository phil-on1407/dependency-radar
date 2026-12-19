use serde_json::{json, Value};

use crate::providers::{map_http_status_error, AiCompletionRequest, AiCompletionResult, StopReason, TokenUsage};
use crate::registry::{AiHttpRequest, AiTransport, MAX_REQUEST_BYTES};
use crate::secrets::{normalize_origin, SecretStore};
use crate::types::{AiError, CancellationHandle, ProviderKind, ProviderProfile};

pub const ANTHROPIC_API_VERSION: &str = "2023-06-01";

pub fn resolve_messages_url(base_url: &str) -> Result<String, AiError> {
    let _ = normalize_origin(base_url, false)?;
    let trimmed = base_url.trim_end_matches('/');
    if trimmed.ends_with("/v1") {
        Ok(format!("{trimmed}/messages"))
    } else {
        Ok(format!("{trimmed}/v1/messages"))
    }
}

pub fn serialize_anthropic_messages_request(req: &AiCompletionRequest) -> Result<String, AiError> {
    if req.model_id.trim().is_empty() {
        return Err(AiError::InvalidModel("model ID is empty".to_string()));
    }
    let body = json!({
        "model": req.model_id.trim(),
        "max_tokens": req.max_output_tokens,
        "system": req.system_prompt,
        "messages": [
            { "role": "user", "content": req.user_prompt }
        ]
    });
    let serialized = serde_json::to_string(&body)
        .map_err(|_| AiError::MalformedResponse("failed to serialize request".to_string()))?;
    if serialized.len() > MAX_REQUEST_BYTES {
        return Err(AiError::PayloadTooLarge {
            actual: serialized.len(),
            limit: MAX_REQUEST_BYTES,
        });
    }
    Ok(serialized)
}

pub fn parse_anthropic_messages_body(body: &str, requested_model: &str) -> Result<AiCompletionResult, AiError> {
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| AiError::MalformedResponse("invalid JSON from Anthropic Messages API".to_string()))?;

    let stop_reason = match parsed.get("stop_reason").and_then(Value::as_str) {
        Some("end_turn") | Some("stop_sequence") | None => StopReason::Complete,
        Some("max_tokens") => StopReason::MaxTokens,
        Some(other) => StopReason::Other(other.to_string()),
    };

    let mut text_parts = Vec::new();
    if let Some(contents) = parsed.get("content").and_then(Value::as_array) {
        for block in contents {
            if block.get("type").and_then(Value::as_str) == Some("text") {
                if let Some(t) = block.get("text").and_then(Value::as_str) {
                    text_parts.push(t);
                }
            }
        }
    }
    let text = text_parts.join("\n").trim().to_string();
    if text.is_empty() {
        return Err(AiError::EmptyResponse);
    }
    if matches!(stop_reason, StopReason::MaxTokens) {
        return Err(AiError::TruncatedResponse("max_tokens reached".to_string()));
    }

    let usage = parsed.get("usage").and_then(|u| {
        Some(TokenUsage {
            input_tokens: u.get("input_tokens")?.as_u64()?,
            output_tokens: u.get("output_tokens")?.as_u64()?,
        })
    });

    let model_id = parsed
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(requested_model)
        .to_string();

    Ok(AiCompletionResult {
        text,
        model_id,
        stop_reason,
        usage,
        provider_kind: ProviderKind::Anthropic,
        estimated_cost_usd: None,
    })
}

pub struct AnthropicMessagesAdapter;

impl AnthropicMessagesAdapter {
    pub fn complete(
        profile: &ProviderProfile,
        req: &AiCompletionRequest,
        secrets: &dyn SecretStore,
        transport: &dyn AiTransport,
        cancel: &CancellationHandle,
    ) -> Result<AiCompletionResult, AiError> {
        if cancel.is_canceled() {
            return Err(AiError::Canceled);
        }
        let origin = normalize_origin(&profile.base_url, false)?;
        let url = resolve_messages_url(&profile.base_url)?;
        let api_key = secrets.get_secret_for_origin(&profile.profile_id, &origin)?;
        let body = serialize_anthropic_messages_request(req)?;

        let http_req = AiHttpRequest {
            method: "POST".to_string(),
            url,
            headers: vec![
                ("x-api-key".to_string(), api_key.as_str().to_string()),
                ("anthropic-version".to_string(), ANTHROPIC_API_VERSION.to_string()),
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Accept".to_string(), "application/json".to_string()),
            ],
            body,
            timeout_ms: profile.timeout_ms,
        };

        let resp = transport.send(&http_req, cancel)?;
        if !(200..=299).contains(&resp.status) {
            return Err(map_http_status_error(resp.status, &resp.body, &req.model_id));
        }
        parse_anthropic_messages_body(&resp.body, &req.model_id)
    }
}
