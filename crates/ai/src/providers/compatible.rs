use serde_json::{json, Value};

use crate::providers::{map_http_status_error, AiCompletionRequest, AiCompletionResult, StopReason, TokenUsage};
use crate::registry::{AiHttpRequest, AiTransport, MAX_REQUEST_BYTES};
use crate::secrets::{normalize_origin, SecretStore};
use crate::types::{AiError, CancellationHandle, ProviderProfile};

/// Normalizes base URLs with or without trailing `/v1` or `/` without ever doubling `/v1/v1`.
pub fn normalize_chat_completions_url(base_url: &str, allow_loopback_http: bool) -> Result<String, AiError> {
    let _ = normalize_origin(base_url, allow_loopback_http)?;
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.ends_with("/chat/completions") {
        Ok(trimmed.to_string())
    } else if trimmed.ends_with("/v1") {
        Ok(format!("{trimmed}/chat/completions"))
    } else {
        Ok(format!("{trimmed}/v1/chat/completions"))
    }
}

pub fn serialize_chat_completions_request(
    req: &AiCompletionRequest,
    supports_structured_output: bool,
) -> Result<String, AiError> {
    if req.model_id.trim().is_empty() {
        return Err(AiError::InvalidModel("model ID is empty".to_string()));
    }
    let mut body = json!({
        "model": req.model_id.trim(),
        "max_tokens": req.max_output_tokens,
        "messages": [
            { "role": "system", "content": req.system_prompt },
            { "role": "user", "content": req.user_prompt }
        ]
    });
    // Only attach structured output parameter when the profile declares support.
    if req.require_json_object && supports_structured_output {
        body["response_format"] = json!({ "type": "json_object" });
    }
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

pub fn parse_chat_completions_body(
    body: &str,
    requested_model: &str,
    profile: &ProviderProfile,
) -> Result<AiCompletionResult, AiError> {
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| AiError::MalformedResponse("invalid JSON from chat-completions endpoint".to_string()))?;

    let choice = parsed
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .ok_or(AiError::EmptyResponse)?;

    let finish_reason = choice.get("finish_reason").and_then(Value::as_str);
    let stop_reason = match finish_reason {
        Some("stop") | None => StopReason::Complete,
        Some("length") => StopReason::MaxTokens,
        Some("content_filter") => StopReason::ContentFilter,
        Some(other) => StopReason::Other(other.to_string()),
    };

    let text = choice
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();

    if text.is_empty() {
        return Err(AiError::EmptyResponse);
    }
    if matches!(stop_reason, StopReason::MaxTokens) {
        return Err(AiError::TruncatedResponse("finish_reason=length".to_string()));
    }

    let usage = parsed.get("usage").and_then(|u| {
        Some(TokenUsage {
            input_tokens: u.get("prompt_tokens")?.as_u64()?,
            output_tokens: u.get("completion_tokens")?.as_u64()?,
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
        provider_kind: profile.kind,
        // Unknown cost remains None — never invented.
        estimated_cost_usd: None,
    })
}

pub struct ChatCompletionsAdapter;

impl ChatCompletionsAdapter {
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
        let allow_http = profile.kind.is_local_loopback();
        let origin = normalize_origin(&profile.base_url, allow_http)?;
        let url = normalize_chat_completions_url(&profile.base_url, allow_http)?;

        let mut headers = vec![
            ("Content-Type".to_string(), "application/json".to_string()),
            ("Accept".to_string(), "application/json".to_string()),
        ];

        // Cloud keys are strictly NEVER attached to local loopback profiles.
        if profile.capabilities.requires_api_key && !allow_http {
            let api_key = secrets.get_secret_for_origin(&profile.profile_id, &origin)?;
            headers.push(("Authorization".to_string(), format!("Bearer {}", api_key.as_str())));
        }

        let body = serialize_chat_completions_request(req, profile.capabilities.supports_structured_output)?;

        let http_req = AiHttpRequest {
            method: "POST".to_string(),
            url,
            headers,
            body,
            timeout_ms: profile.timeout_ms,
        };

        let resp = transport.send(&http_req, cancel)?;
        if (300..400).contains(&resp.status) || resp.location.is_some() {
            return Err(AiError::RedirectBlocked);
        }
        if !(200..=299).contains(&resp.status) {
            return Err(map_http_status_error(resp.status, &resp.body, &req.model_id));
        }
        parse_chat_completions_body(&resp.body, &req.model_id, profile)
    }
}
