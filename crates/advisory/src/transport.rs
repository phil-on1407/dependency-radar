use std::io::Read;
use std::time::Duration;

use thiserror::Error;

pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
pub const DEFAULT_TIMEOUT_MS: u64 = 15_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub body: Option<String>,
    pub content_type: Option<String>,
    pub timeout_ms: u64,
}

impl HttpRequest {
    pub fn post_json(url: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            method: "POST".to_string(),
            url: url.into(),
            body: Some(body.into()),
            content_type: Some("application/json".to_string()),
            timeout_ms: DEFAULT_TIMEOUT_MS,
        }
    }

    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: "GET".to_string(),
            url: url.into(),
            body: None,
            content_type: None,
            timeout_ms: DEFAULT_TIMEOUT_MS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
    pub retry_after_secs: Option<u64>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TransportError {
    #[error("Request timed out")]
    Timeout,
    #[error("Network transport error: {0}")]
    Network(String),
    #[error("Response exceeded maximum allowed size ({limit} bytes)")]
    ResponseTooLarge { limit: usize },
    #[error("Unexpected HTTP redirect blocked for privacy boundary")]
    RedirectBlocked,
}

/// Injectable HTTP transport so CI and unit tests replay deterministic fixtures without network.
pub trait HttpTransport: Send + Sync {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError>;
}

/// Production HTTPS transport enforcing zero redirects and bounded response bodies.
pub struct UreqHttpTransport {
    max_response_bytes: usize,
}

impl Default for UreqHttpTransport {
    fn default() -> Self {
        Self {
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
        }
    }
}

impl UreqHttpTransport {
    pub fn new(max_response_bytes: usize) -> Self {
        Self { max_response_bytes }
    }
}

impl HttpTransport for UreqHttpTransport {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError> {
        let agent = ureq::AgentBuilder::new()
            .redirects(0)
            .timeout(Duration::from_millis(request.timeout_ms))
            .build();

        let mut req = agent.request(&request.method, &request.url);
        if let Some(ct) = &request.content_type {
            req = req.set("Content-Type", ct);
        }

        let response = match &request.body {
            Some(body) => req.send_string(body),
            None => req.call(),
        };

        let resp = match response {
            Ok(r) => r,
            Err(ureq::Error::Status(status, r)) => {
                if (300..400).contains(&status) {
                    return Err(TransportError::RedirectBlocked);
                }
                r
            }
            Err(ureq::Error::Transport(t)) => {
                if t.kind() == ureq::ErrorKind::Io && t.to_string().to_ascii_lowercase().contains("timed out") {
                    return Err(TransportError::Timeout);
                }
                return Err(TransportError::Network(format!("{:?}", t.kind())));
            }
        };

        let status = resp.status();
        let retry_after_secs = resp
            .header("Retry-After")
            .and_then(|v| v.trim().parse::<u64>().ok());

        let mut buf = Vec::new();
        resp.into_reader()
            .take((self.max_response_bytes + 1) as u64)
            .read_to_end(&mut buf)
            .map_err(|_| TransportError::Network("read_failed".to_string()))?;
        if buf.len() > self.max_response_bytes {
            return Err(TransportError::ResponseTooLarge {
                limit: self.max_response_bytes,
            });
        }

        Ok(HttpResponse {
            status,
            body: buf,
            retry_after_secs,
        })
    }
}
