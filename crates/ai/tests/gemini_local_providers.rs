use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use philon_radar_ai::{
    AiCompletionRequest, AiError, AiHttpRequest, AiHttpResponse, AiTransport, CancellationHandle,
    GeminiAdapter, LocalInferenceAdapter, ProviderRegistry, SessionSecretStore,
};

fn fixture(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ai")
        .join(name);
    fs::read_to_string(p).expect("read AI fixture")
}

struct MockTransport {
    status: u16,
    body: String,
    fail_unavailable: bool,
    captured: Mutex<Option<AiHttpRequest>>,
}

impl AiTransport for MockTransport {
    fn send(
        &self,
        req: &AiHttpRequest,
        _cancel: &CancellationHandle,
    ) -> Result<AiHttpResponse, AiError> {
        *self.captured.lock().unwrap() = Some(req.clone());
        if self.fail_unavailable {
            return Err(AiError::TransportError(
                "connection failed or server unavailable".to_string(),
            ));
        }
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
        system_prompt: "Return concise JSON.".to_string(),
        user_prompt: "Package lodash@4.17.20".to_string(),
        max_output_tokens: 256,
        require_json_object: true,
    }
}

#[test]
fn gemini_adapter_uses_header_auth_handles_safety_malformed_and_denied_model() {
    let reg = ProviderRegistry::new();
    let secrets = SessionSecretStore::new();
    reg.set_secret_for_profile("gemini", "AIza-CANARY-GEMINI".to_string(), &secrets).unwrap();
    let profile = reg.get_profile("gemini").unwrap();

    let ok_t = MockTransport { status: 200, body: fixture("gemini-success.json"), fail_unavailable: false, captured: Mutex::new(None) };
    let res = GeminiAdapter::complete(&profile, &sample_req("gemini-2.5-flash"), &secrets, &ok_t, &CancellationHandle::new()).unwrap();
    assert_eq!(res.usage.unwrap().input_tokens, 80);
    let sent = ok_t.captured.lock().unwrap().clone().unwrap();
    assert!(!sent.url.contains("AIza-CANARY-GEMINI"), "key must never appear in query string");
    assert!(sent.headers.iter().any(|(k, v)| k == "x-goog-api-key" && v == "AIza-CANARY-GEMINI"));

    let safety_t = MockTransport { status: 200, body: fixture("gemini-safety.json"), fail_unavailable: false, captured: Mutex::new(None) };
    assert!(matches!(
        GeminiAdapter::complete(&profile, &sample_req("gemini-2.5-flash"), &secrets, &safety_t, &CancellationHandle::new()),
        Err(AiError::TruncatedResponse(_))
    ));

    let bad_json_t = MockTransport { status: 200, body: "{not-json".to_string(), fail_unavailable: false, captured: Mutex::new(None) };
    assert!(matches!(
        GeminiAdapter::complete(&profile, &sample_req("gemini-2.5-flash"), &secrets, &bad_json_t, &CancellationHandle::new()),
        Err(AiError::MalformedResponse(_))
    ));

    let denied_model_t = MockTransport { status: 404, body: fixture("gemini-error-model.json"), fail_unavailable: false, captured: Mutex::new(None) };
    assert!(matches!(
        GeminiAdapter::complete(&profile, &sample_req("missing-model"), &secrets, &denied_model_t, &CancellationHandle::new()),
        Err(AiError::InvalidModel(_))
    ));
}

#[test]
fn local_loopback_profiles_require_no_key_block_remote_http_and_never_fallback() {
    let reg = ProviderRegistry::new();
    let ollama = reg.get_profile("ollama").unwrap();
    let lmstudio = reg.get_profile("lm_studio").unwrap();
    let ok_t = MockTransport { status: 200, body: fixture("local-success.json"), fail_unavailable: false, captured: Mutex::new(None) };

    // No-key loopback succeeds for both Ollama and LM Studio without Authorization header.
    let res_o = LocalInferenceAdapter::complete(&ollama, &sample_req("llama3.2"), &ok_t, &CancellationHandle::new()).unwrap();
    assert!(res_o.text.contains("Local loopback"));
    let sent_o = ok_t.captured.lock().unwrap().clone().unwrap();
    assert!(!sent_o.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("authorization")));

    let res_lm = LocalInferenceAdapter::complete(&lmstudio, &sample_req("local-model"), &ok_t, &CancellationHandle::new()).unwrap();
    assert!(res_lm.estimated_cost_usd.is_none());

    // Local server unavailable returns TransportError cleanly (zero hosted fallback).
    let down_t = MockTransport { status: 0, body: String::new(), fail_unavailable: true, captured: Mutex::new(None) };
    assert!(matches!(
        LocalInferenceAdapter::complete(&ollama, &sample_req("llama3.2"), &down_t, &CancellationHandle::new()),
        Err(AiError::TransportError(_))
    ));

    // Non-loopback plain HTTP is strictly rejected.
    let mut bad_remote = ollama.clone();
    bad_remote.base_url = "http://192.168.1.10:11434/v1".to_string();
    assert!(matches!(
        LocalInferenceAdapter::complete(&bad_remote, &sample_req("llama3.2"), &ok_t, &CancellationHandle::new()),
        Err(AiError::InvalidEndpoint(_))
    ));
}
