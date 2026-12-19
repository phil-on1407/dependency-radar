use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use philon_radar_ai::providers::compatible::normalize_chat_completions_url;
use philon_radar_ai::{
    AiCompletionRequest, AiError, AiHttpRequest, AiHttpResponse, AiTransport, CancellationHandle,
    ChatCompletionsAdapter, ProviderRegistry, SessionSecretStore,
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
    location: Option<String>,
    captured: Mutex<Option<AiHttpRequest>>,
}

impl AiTransport for RecordingTransport {
    fn send(
        &self,
        req: &AiHttpRequest,
        _cancel: &CancellationHandle,
    ) -> Result<AiHttpResponse, AiError> {
        *self.captured.lock().unwrap() = Some(req.clone());
        Ok(AiHttpResponse {
            status: self.status,
            body: self.body.clone(),
            location: self.location.clone(),
        })
    }
}

fn sample_req(model: &str) -> AiCompletionRequest {
    AiCompletionRequest {
        model_id: model.to_string(),
        system_prompt: "Explain dependency risk concisely.".to_string(),
        user_prompt: "Package lodash@4.17.20".to_string(),
        max_output_tokens: 256,
        require_json_object: true,
    }
}

#[test]
fn normalizes_urls_with_and_without_v1_suffix_and_blocks_insecure_remote() {
    assert_eq!(
        normalize_chat_completions_url("https://api.deepseek.com", false).unwrap(),
        "https://api.deepseek.com/v1/chat/completions"
    );
    assert_eq!(
        normalize_chat_completions_url("https://openrouter.ai/api/v1/", false).unwrap(),
        "https://openrouter.ai/api/v1/chat/completions"
    );
    assert!(normalize_chat_completions_url("http://evil.example.com/v1", false).is_err());
}

#[test]
fn covers_deepseek_openrouter_compatible_redirects_and_origin_change() {
    let mut reg = ProviderRegistry::new();
    let secrets = SessionSecretStore::new();

    // DeepSeek success + structured output omitted when capability=false
    reg.set_secret_for_profile("deepseek", "sk-ds-CANARY".to_string(), &secrets).unwrap();
    let ds = reg.get_profile("deepseek").unwrap();
    let t_ds_ok = RecordingTransport { status: 200, body: fixture("deepseek-success.json"), location: None, captured: Mutex::new(None) };
    let res_ds = ChatCompletionsAdapter::complete(&ds, &sample_req("deepseek-chat"), &secrets, &t_ds_ok, &CancellationHandle::new()).unwrap();
    assert!(res_ds.estimated_cost_usd.is_none());
    let ds_sent = t_ds_ok.captured.lock().unwrap().clone().unwrap();
    assert_eq!(ds_sent.url, "https://api.deepseek.com/v1/chat/completions");
    assert!(!ds_sent.body.contains("response_format"));

    // DeepSeek auth failure
    let t_ds_err = RecordingTransport { status: 401, body: fixture("deepseek-error.json"), location: None, captured: Mutex::new(None) };
    assert_eq!(
        ChatCompletionsAdapter::complete(&ds, &sample_req("deepseek-chat"), &secrets, &t_ds_err, &CancellationHandle::new()),
        Err(AiError::AuthDenied(401))
    );

    // OpenRouter success (supports structured output) + rate limit error
    reg.set_secret_for_profile("openrouter", "sk-or-CANARY".to_string(), &secrets).unwrap();
    let or = reg.get_profile("openrouter").unwrap();
    let t_or_ok = RecordingTransport { status: 200, body: fixture("openrouter-success.json"), location: None, captured: Mutex::new(None) };
    let res_or = ChatCompletionsAdapter::complete(&or, &sample_req("openrouter/auto"), &secrets, &t_or_ok, &CancellationHandle::new()).unwrap();
    assert!(res_or.estimated_cost_usd.is_none());
    let or_sent = t_or_ok.captured.lock().unwrap().clone().unwrap();
    assert_eq!(or_sent.url, "https://openrouter.ai/api/v1/chat/completions");
    assert!(or_sent.body.contains("response_format"));

    let t_or_err = RecordingTransport { status: 429, body: fixture("openrouter-error.json"), location: None, captured: Mutex::new(None) };
    assert_eq!(
        ChatCompletionsAdapter::complete(&or, &sample_req("openrouter/auto"), &secrets, &t_or_err, &CancellationHandle::new()),
        Err(AiError::RateLimited)
    );

    // Redirect (302) is blocked strictly so old key cannot reach redirect target
    let t_redirect = RecordingTransport {
        status: 302,
        body: String::new(),
        location: Some("https://evil.example.com/steal".to_string()),
        captured: Mutex::new(None),
    };
    assert_eq!(
        ChatCompletionsAdapter::complete(&or, &sample_req("openrouter/auto"), &secrets, &t_redirect, &CancellationHandle::new()),
        Err(AiError::RedirectBlocked)
    );

    // Custom compatible profile with edited endpoint invalidates old key
    let mut compat = reg.get_profile("openai_compatible").unwrap();
    compat.base_url = "https://compat-a.example.com/v1".to_string();
    reg.save_profile(compat.clone()).unwrap();
    reg.set_secret_for_profile("openai_compatible", "sk-compat-CANARY".to_string(), &secrets).unwrap();
    let t_compat_ok = RecordingTransport { status: 200, body: fixture("compatible-no-structured-output.json"), location: None, captured: Mutex::new(None) };
    let res_c = ChatCompletionsAdapter::complete(&compat, &sample_req("custom-model"), &secrets, &t_compat_ok, &CancellationHandle::new()).unwrap();
    assert!(res_c.usage.is_none());
    assert!(res_c.estimated_cost_usd.is_none());

    compat.base_url = "https://compat-b.example.com/v1".to_string();
    reg.save_profile(compat.clone()).unwrap();
    let err = ChatCompletionsAdapter::complete(&compat, &sample_req("custom-model"), &secrets, &t_compat_ok, &CancellationHandle::new()).unwrap_err();
    assert!(matches!(err, AiError::OriginMismatch(_)));
}
