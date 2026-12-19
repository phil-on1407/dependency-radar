use serde_json::{json, Value};

use crate::providers::{map_http_status_error, AiCompletionRequest, AiCompletionResult, StopReason, TokenUsage};
use crate::registry::{AiHttpRequest, AiTransport, MAX_REQUEST_BYTES};
use crate::secrets::{normalize_origin, SecretStore};
use crate::types::{AiError, CancellationHandle, ProviderKind, ProviderProfile};

pub fn resolve_gemini_url(base_url: &str, model_id: &str) -> Result<String, AiError> {
    let _ = normalize_origin(base_url, false)?;
    let model = model_id.trim();
    if model.is_empty() || model.contains('/') || model.contains('?') || model.contains('#') {
        return Err(AiError::InvalidModel(model.to_string()));
    }
    let trimmed = base_url.trim().trim_end_matches('/');
    Ok(format!("{trimmed}/v1beta/models/{model}:generateContent"))
}

pub fn serialize_gemini_request(req: &AiCompletionRequest) -> Result<String, AiError> {
    if req.model_id.trim().is_empty() {
        return Err(AiError::InvalidModel("model ID is empty".to_string()));
    }
    let mut gen_cfg = json!({ "maxOutputTokens": req.max_output_tokens });
    if req.require_json_object {
        gen_cfg["responseMimeType"] = json!("application/json");
    }
    let body = json!({
        "system_instruction": { "parts": [{ "text": req.system_prompt }] },
        "contents": [{ "role": "user", "parts": [{ "text": req.user_prompt }] }],
        "generationConfig": gen_cfg,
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

pub fn parse_gemini_body(body: &str, requested_model: &str) -> Result<AiCompletionResult, AiError> {
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| AiError::MalformedResponse("invalid JSON from Gemini API".to_string()))?;

    let candidate = parsed
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .ok_or(AiError::EmptyResponse)?;

    let finish = candidate.get("finishReason").and_then(Value::as_str);
    let stop_reason = match finish {
        Some("STOP") | None => StopReason::Complete,
        Some("MAX_TOKENS") => StopReason::MaxTokens,
        Some("SAFETY") => StopReason::Safety,
        Some("RECITATION") => StopReason::ContentFilter,
        Some(other) => StopReason::Other(other.to_string()),
    };

    if matches!(stop_reason, StopReason::Safety | StopReason::ContentFilter) {
        return Err(AiError::TruncatedResponse(format!(
            "stopped due to {finish:?}"
        )));
    }

    let mut parts = Vec::new();
    if let Some(arr) = candidate
        .get("content")
        .and_then(|c| c.get("parts"))
        .and_then(Value::as_array)
    {
        for p in arr {
            if let Some(t) = p.get("text").and_then(Value::as_str) {
                parts.push(t);
            }
        }
    }
    let text = parts.join("\n").trim().to_string();
    if text.is_empty() {
        return Err(AiError::EmptyResponse);
    }
    if matches!(stop_reason, StopReason::MaxTokens) {
        return Err(AiError::TruncatedResponse("MAX_TOKENS reached".to_string()));
    }

    let usage = parsed.get("usageMetadata").and_then(|u| {
        Some(TokenUsage {
            input_tokens: u.get("promptTokenCount")?.as_u64()?,
            output_tokens: u.get("candidatesTokenCount")?.as_u64()?,
        })
    });

    Ok(AiCompletionResult {
        text,
        model_id: requested_model.to_string(),
        stop_reason,
        usage,
        provider_kind: ProviderKind::Gemini,
        estimated_cost_usd: None,
    })
}

pub struct GeminiAdapter;

impl GeminiAdapter {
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
        let url = resolve_gemini_url(&profile.base_url, &req.model_id)?;
        let api_key = secrets.get_secret_for_origin(&profile.profile_id, &origin)?;
        let body = serialize_gemini_request(req)?;

        // Key is sent exclusively via header — never query string — so logs/proxies cannot leak it.
        let http_req = AiHttpRequest {
            method: "POST".to_string(),
            url,
            headers: vec![
                ("x-goog-api-key".to_string(), api_key.as_str().to_string()),
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Accept".to_string(), "application/json".to_string()),
            ],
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
        parse_gemini_body(&resp.body, &req.model_id)
    }
}
