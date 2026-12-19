use std::collections::VecDeque;
use std::sync::Mutex;

use philon_radar_advisory::{
    BatchKeyStatus, HttpRequest, HttpResponse, HttpTransport, OsvBatchClient, OsvBatchConfig,
    TransportError,
};
use philon_radar_core::LookupKey;
use philon_radar_local::CancellationFlag;

struct ReplayTransport {
    responses: Mutex<VecDeque<Result<HttpResponse, TransportError>>>,
    requests: Mutex<Vec<HttpRequest>>,
    cancel_on_req: Option<(usize, CancellationFlag)>,
}

impl ReplayTransport {
    fn new(responses: Vec<Result<HttpResponse, TransportError>>) -> Self {
        Self {
            responses: Mutex::new(VecDeque::from(responses)),
            requests: Mutex::new(Vec::new()),
            cancel_on_req: None,
        }
    }
}

impl HttpTransport for ReplayTransport {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError> {
        let count = {
            let mut reqs = self.requests.lock().unwrap();
            reqs.push(request.clone());
            reqs.len()
        };
        if let Some((idx, flag)) = &self.cancel_on_req {
            if count == *idx {
                flag.cancel();
            }
        }
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(TransportError::Timeout))
    }
}

fn ok_json(body: &str) -> Result<HttpResponse, TransportError> {
    Ok(HttpResponse {
        status: 200,
        body: body.as_bytes().to_vec(),
        retry_after_secs: None,
    })
}

#[test]
fn replays_four_key_batch_where_keys_two_and_four_paginate_and_four_fails() {
    let transport = ReplayTransport::new(vec![
        ok_json(
            r#"{
              "results": [
                { "vulns": [] },
                { "vulns": [{ "id": "GHSA-key2-p1" }], "next_page_token": "tok2" },
                { "vulns": [{ "id": "GHSA-key3-only" }] },
                { "vulns": [{ "id": "GHSA-key4-p1" }], "next_page_token": "tok4" }
              ]
            }"#,
        ),
        ok_json(
            r#"{
              "results": [
                { "vulns": [{ "id": "GHSA-key2-p2" }] },
                { "vulns": [{ "id": "GHSA-key4-p1" }], "next_page_token": "tok4" }
              ]
            }"#,
        ),
    ]);

    let client = OsvBatchClient::osv_default(&transport);
    let keys = vec![
        LookupKey::new("npm", "pkg-one", "1.0.0"),
        LookupKey::new("npm", "pkg-two", "2.0.0"),
        LookupKey::new("npm", "pkg-three", "3.0.0"),
        LookupKey::new("npm", "pkg-four", "4.0.0"),
        LookupKey::new("npm", "pkg-two", "2.0.0"),
    ];

    let report = client.query_batch(&keys, &CancellationFlag::new());
    assert!(!report.complete);
    assert_eq!(report.requests_sent, 2);
    assert_eq!(report.input_to_key.len(), 5);
    assert_eq!(report.input_to_key[1], report.input_to_key[4]);

    match report.by_key.get("npm/pkg-one@1.0.0").unwrap() {
        BatchKeyStatus::Complete { hits } => assert!(hits.is_empty()),
        other => panic!("expected Complete empty, got {other:?}"),
    }
    match report.by_key.get("npm/pkg-two@2.0.0").unwrap() {
        BatchKeyStatus::Complete { hits } => {
            let ids: Vec<_> = hits.iter().map(|h| h.id.as_str()).collect();
            assert_eq!(ids, vec!["GHSA-key2-p1", "GHSA-key2-p2"]);
        }
        other => panic!("expected Complete 2 hits, got {other:?}"),
    }
    match report.by_key.get("npm/pkg-four@4.0.0").unwrap() {
        BatchKeyStatus::Incomplete {
            partial_hits,
            reason,
            ..
        } => {
            assert_eq!(partial_hits.len(), 1);
            assert_eq!(partial_hits[0].id, "GHSA-key4-p1");
            assert_eq!(reason, "repeated_page_token");
        }
        other => panic!("expected Incomplete for key4, got {other:?}"),
    }
}

#[test]
fn rejects_short_results_invalid_json_rate_limits_and_handles_cancellation() {
    let t_short = ReplayTransport::new(vec![ok_json(r#"{"results": [{"vulns": []}]}"#)]);
    let c_short = OsvBatchClient::osv_default(&t_short);
    let r_short = c_short.query_batch(
        &[
            LookupKey::new("npm", "a", "1.0.0"),
            LookupKey::new("npm", "b", "1.0.0"),
        ],
        &CancellationFlag::new(),
    );
    assert!(!r_short.complete);
    assert!(matches!(
        r_short.by_key.get("npm/a@1.0.0"),
        Some(BatchKeyStatus::Incomplete { reason, .. }) if reason.contains("batch_length_mismatch")
    ));

    let t_bad = ReplayTransport::new(vec![ok_json("{not-json")]);
    let r_bad = OsvBatchClient::osv_default(&t_bad)
        .query_batch(&[LookupKey::new("npm", "a", "1.0.0")], &CancellationFlag::new());
    assert!(!r_bad.complete);
    assert!(matches!(
        r_bad.by_key.get("npm/a@1.0.0"),
        Some(BatchKeyStatus::Incomplete { reason, .. }) if reason == "invalid_json_response"
    ));

    let t_429 = ReplayTransport::new(vec![Ok(HttpResponse {
        status: 429,
        body: b"rate limited".to_vec(),
        retry_after_secs: Some(30),
    })]);
    let r_429 = OsvBatchClient::osv_default(&t_429)
        .query_batch(&[LookupKey::new("npm", "a", "1.0.0")], &CancellationFlag::new());
    assert!(matches!(
        r_429.by_key.get("npm/a@1.0.0"),
        Some(BatchKeyStatus::Incomplete {
            retryable: true,
            retry_after_secs: Some(30),
            ..
        })
    ));

    let flag = CancellationFlag::new();
    let t_cancel = ReplayTransport {
        responses: Mutex::new(VecDeque::from(vec![ok_json(
            r#"{"results": [{"vulns": [{"id": "GHSA-c1"}]}]}"#,
        )])),
        requests: Mutex::new(Vec::new()),
        cancel_on_req: Some((1, flag.clone())),
    };
    let c_cancel = OsvBatchClient::new(
        "https://api.osv.dev",
        &t_cancel,
        OsvBatchConfig {
            max_batch_size: 1,
            max_pages_per_key: 5,
        },
    )
    .unwrap();
    let r_cancel = c_cancel.query_batch(
        &[
            LookupKey::new("npm", "first", "1.0.0"),
            LookupKey::new("npm", "second", "1.0.0"),
        ],
        &flag,
    );
    assert!(r_cancel.canceled);
    assert!(!r_cancel.complete);
    assert_eq!(r_cancel.requests_sent, 1);
    assert!(matches!(
        r_cancel.by_key.get("npm/second@1.0.0"),
        Some(BatchKeyStatus::Canceled { .. })
    ));
}
