use serde_json::{json, Value};

use crate::providers::{map_http_status_error, AiCompletionRequest, AiCompletionResult, StopReason, TokenUsage};
use crate::registry::{AiHttpRequest, AiTransport, MAX_REQUEST_BYTES};
use crate::secrets::{normalize_origin, SecretStore};
use crate::types::{AiError, CancellationHandle, ProviderKind, ProviderProfile};

pub fn resolve_responses_url(base_url: &str) -> Result<String, AiError> {
    let _ = normalize_origin(base_url, false)?;
    let trimmed = base_url.trim_end_matches('/');
    if trimmed.ends_with("/v1") {
        Ok(format!("{trimmed}/responses"))
    } else {
        Ok(format!("{trimmed}/v1/responses"))
    }
}

pub fn serialize_openai_responses_request(req: &AiCompletionRequest) -> Result<String, AiError> {
    if req.model_id.trim().is_empty() {
        return Err(AiError::InvalidModel("model ID is empty".to_string()));
    }
    let mut body = json!({
        "model": req.model_id.trim(),
        "instructions": req.system_prompt,
        "input": req.user_prompt,
        "max_output_tokens": req.max_output_tokens,
    });
    if req.require_json_object {
        body["text"] = json!({ "format": { "type": "json_object" } });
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

pub fn parse_openai_responses_body(body: &str, requested_model: &str) -> Result<AiCompletionResult, AiError> {
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| AiError::MalformedResponse("invalid JSON from OpenAI Responses API".to_string()))?;

    let status = parsed.get("status").and_then(Value::as_str).unwrap_or("completed");
    let stop_reason = if status == "incomplete" {
        let reason = parsed
            .get("incomplete_details")
            .and_then(|d| d.get("reason"))
            .and_then(Value::as_str)
            .unwrap_or("incomplete");
        if reason == "max_output_tokens" {
            StopReason::MaxTokens
        } else if reason == "content_filter" {
            StopReason::ContentFilter
        } else {
            StopReason::Other(reason.to_string())
        }
    } else {
        StopReason::Complete
    };

    let mut text_parts = Vec::new();
    if let Some(outputs) = parsed.get("output").and_then(Value::as_array) {
        for item in outputs {
            if let Some(contents) = item.get("content").and_then(Value::as_array) {
                for c in contents {
                    if let Some(t) = c.get("text").and_then(Value::as_str) {
                        text_parts.push(t);
                    }
                }
            }
        }
    }
    let text = text_parts.join("\n").trim().to_string();
    if text.is_empty() {
        return Err(AiError::EmptyResponse);
    }
    if matches!(stop_reason, StopReason::MaxTokens) {
        return Err(AiError::TruncatedResponse("max_output_tokens reached".to_string()));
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
        provider_kind: ProviderKind::OpenAi,
        estimated_cost_usd: None,
    })
}

pub struct OpenAiResponsesAdapter;

impl OpenAiResponsesAdapter {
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
        let url = resolve_responses_url(&profile.base_url)?;
        let api_key = secrets.get_secret_for_origin(&profile.profile_id, &origin)?;
        let body = serialize_openai_responses_request(req)?;

        let http_req = AiHttpRequest {
            method: "POST".to_string(),
            url,
            headers: vec![
                ("Authorization".to_string(), format!("Bearer {}", api_key.as_str())),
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
        parse_openai_responses_body(&resp.body, &req.model_id)
    }
}
