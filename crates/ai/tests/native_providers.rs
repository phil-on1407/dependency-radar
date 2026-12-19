use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use philon_radar_ai::{
    AiCompletionRequest, AiError, AiHttpRequest, AiHttpResponse, AiTransport,
    AnthropicMessagesAdapter, CancellationHandle, OpenAiResponsesAdapter, ProviderRegistry,
    SessionSecretStore, StopReason, MAX_REQUEST_BYTES,
};

fn fixture(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ai")
        .join(name);
    fs::read_to_string(p).expect("read AI fixture")
}

struct RecordingTransport {
    status: u16,
    body: String,
    captured: Mutex<Option<AiHttpRequest>>,
}

impl AiTransport for RecordingTransport {
    fn send(
        &self,
        req: &AiHttpRequest,
        cancel: &CancellationHandle,
    ) -> Result<AiHttpResponse, AiError> {
        if cancel.is_canceled() {
            return Err(AiError::Canceled);
        }
        *self.captured.lock().unwrap() = Some(req.clone());
        Ok(AiHttpResponse {
            status: self.status,
            body: self.body.clone(),
            location: None,
        })
    }
}

fn sample_req(model: &str) -> AiCompletionRequest {
    AiCompletionRequest {
        model_id: model.to_string(),
        system_prompt: "Respond strictly with JSON.".to_string(),
        user_prompt: "Explain GHSA-35jh-r3h4-6jhm for lodash 4.17.20.".to_string(),
        max_output_tokens: 512,
        require_json_object: true,
    }
}

#[test]
fn openai_responses_adapter_covers_all_fixtures_and_guards() {
    let reg = ProviderRegistry::new();
    let secrets = SessionSecretStore::new();
    reg.set_secret_for_profile("openai", "sk-CANARY-OPENAI".to_string(), &secrets)
        .unwrap();
    let profile = reg.get_profile("openai").unwrap();
    let req = sample_req("gpt-4.1-mini");

    let ok_t = RecordingTransport {
        status: 200,
        body: fixture("openai-success.json"),
        captured: Mutex::new(None),
    };
    let res = OpenAiResponsesAdapter::complete(&profile, &req, &secrets, &ok_t, &CancellationHandle::new()).unwrap();
    assert_eq!(res.stop_reason, StopReason::Complete);
    assert_eq!(res.usage.unwrap().output_tokens, 24);
    assert!(res.estimated_cost_usd.is_none());
    let sent = ok_t.captured.lock().unwrap().clone().unwrap();
    assert_eq!(sent.url, "https://api.openai.com/v1/responses");
    assert!(sent.headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer sk-CANARY-OPENAI"));

    let trunc_t = RecordingTransport { status: 200, body: fixture("openai-truncated.json"), captured: Mutex::new(None) };
    assert!(matches!(OpenAiResponsesAdapter::complete(&profile, &req, &secrets, &trunc_t, &CancellationHandle::new()), Err(AiError::TruncatedResponse(_))));

    let empty_t = RecordingTransport { status: 200, body: fixture("openai-empty.json"), captured: Mutex::new(None) };
    assert_eq!(OpenAiResponsesAdapter::complete(&profile, &req, &secrets, &empty_t, &CancellationHandle::new()), Err(AiError::EmptyResponse));

    let err401_t = RecordingTransport { status: 401, body: fixture("openai-error-401.json"), captured: Mutex::new(None) };
    let e401 = OpenAiResponsesAdapter::complete(&profile, &req, &secrets, &err401_t, &CancellationHandle::new()).unwrap_err();
    assert_eq!(e401, AiError::AuthDenied(401));
    assert!(!e401.to_string().contains("sk-CANARY-LEAK"));

    let err429_t = RecordingTransport { status: 429, body: fixture("openai-error-429.json"), captured: Mutex::new(None) };
    assert_eq!(OpenAiResponsesAdapter::complete(&profile, &req, &secrets, &err429_t, &CancellationHandle::new()), Err(AiError::RateLimited));

    let err_model_t = RecordingTransport { status: 404, body: fixture("openai-error-model.json"), captured: Mutex::new(None) };
    assert!(matches!(OpenAiResponsesAdapter::complete(&profile, &req, &secrets, &err_model_t, &CancellationHandle::new()), Err(AiError::InvalidModel(_))));

    let cancel = CancellationHandle::new();
    cancel.cancel();
    assert_eq!(OpenAiResponsesAdapter::complete(&profile, &req, &secrets, &ok_t, &cancel), Err(AiError::Canceled));

    let mut huge = req.clone();
    huge.user_prompt = "x".repeat(MAX_REQUEST_BYTES + 10);
    assert!(matches!(OpenAiResponsesAdapter::complete(&profile, &huge, &secrets, &ok_t, &CancellationHandle::new()), Err(AiError::PayloadTooLarge { .. })));
}

#[test]
fn anthropic_messages_adapter_covers_all_fixtures_and_guards() {
    let reg = ProviderRegistry::new();
    let secrets = SessionSecretStore::new();
    reg.set_secret_for_profile("anthropic", "sk-ant-CANARY-ANTH".to_string(), &secrets)
        .unwrap();
    let profile = reg.get_profile("anthropic").unwrap();
    let req = sample_req("claude-3-7-sonnet");

    let ok_t = RecordingTransport {
        status: 200,
        body: fixture("anthropic-success.json"),
        captured: Mutex::new(None),
    };
    let res = AnthropicMessagesAdapter::complete(&profile, &req, &secrets, &ok_t, &CancellationHandle::new()).unwrap();
    assert_eq!(res.stop_reason, StopReason::Complete);
    assert_eq!(res.usage.unwrap().input_tokens, 110);
    assert!(res.estimated_cost_usd.is_none());
    let sent = ok_t.captured.lock().unwrap().clone().unwrap();
    assert_eq!(sent.url, "https://api.anthropic.com/v1/messages");
    assert!(sent.headers.iter().any(|(k, v)| k == "x-api-key" && v == "sk-ant-CANARY-ANTH"));
    assert!(sent.headers.iter().any(|(k, v)| k == "anthropic-version" && v == "2023-06-01"));

    let trunc_t = RecordingTransport { status: 200, body: fixture("anthropic-truncated.json"), captured: Mutex::new(None) };
    assert!(matches!(AnthropicMessagesAdapter::complete(&profile, &req, &secrets, &trunc_t, &CancellationHandle::new()), Err(AiError::TruncatedResponse(_))));

    let empty_t = RecordingTransport { status: 200, body: fixture("anthropic-empty.json"), captured: Mutex::new(None) };
    assert_eq!(AnthropicMessagesAdapter::complete(&profile, &req, &secrets, &empty_t, &CancellationHandle::new()), Err(AiError::EmptyResponse));

    let err401_t = RecordingTransport { status: 401, body: fixture("anthropic-error-401.json"), captured: Mutex::new(None) };
    let e401 = AnthropicMessagesAdapter::complete(&profile, &req, &secrets, &err401_t, &CancellationHandle::new()).unwrap_err();
    assert_eq!(e401, AiError::AuthDenied(401));
    assert!(!e401.to_string().contains("sk-ant-CANARY-LEAK"));

    let err429_t = RecordingTransport { status: 429, body: fixture("anthropic-error-429.json"), captured: Mutex::new(None) };
    assert_eq!(AnthropicMessagesAdapter::complete(&profile, &req, &secrets, &err429_t, &CancellationHandle::new()), Err(AiError::RateLimited));

    let err_model_t = RecordingTransport { status: 404, body: fixture("anthropic-error-model.json"), captured: Mutex::new(None) };
    assert!(matches!(AnthropicMessagesAdapter::complete(&profile, &req, &secrets, &err_model_t, &CancellationHandle::new()), Err(AiError::InvalidModel(_))));
}
