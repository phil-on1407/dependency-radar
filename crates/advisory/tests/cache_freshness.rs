use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use philon_radar_advisory::{
    resolve_with_cache, CachePolicy, CachedKeyOutcome, HttpRequest, HttpResponse, HttpTransport,
    OsvBatchClient, RefreshMode, TransportError, DEFAULT_CACHE_TTL_SECS,
};
use philon_radar_core::{FixedClock, LookupKey};
use philon_radar_local::CancellationFlag;
use philon_radar_storage::Storage;

struct MockTransport {
    calls: AtomicUsize,
    responses: Mutex<VecDeque<Result<HttpResponse, TransportError>>>,
}

impl MockTransport {
    fn new(responses: Vec<Result<HttpResponse, TransportError>>) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            responses: Mutex::new(VecDeque::from(responses)),
        }
    }
    fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl HttpTransport for MockTransport {
    fn send(&self, _req: &HttpRequest) -> Result<HttpResponse, TransportError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Err(TransportError::Timeout))
    }
}

fn ok(body: &str) -> Result<HttpResponse, TransportError> {
    Ok(HttpResponse {
        status: 200,
        body: body.as_bytes().to_vec(),
        retry_after_secs: None,
    })
}

#[test]
fn expires_positive_and_empty_entries_and_detects_new_advisory_with_fake_clock() {
    let mut store = Storage::open_in_memory().unwrap();
    let clock = FixedClock::new(1_760_000_000);
    let policy = CachePolicy::default();
    let key_clean = LookupKey::new("npm", "clean-pkg", "1.0.0");
    let key_hit = LookupKey::new("npm", "hit-pkg", "1.0.0");
    let cancel = CancellationFlag::new();

    // 1. Offline cold start sends zero network traffic.
    let mock_offline = MockTransport::new(vec![]);
    let cold = resolve_with_cache(
        &mut store,
        &clock,
        &policy,
        RefreshMode::OfflineOnly,
        std::slice::from_ref(&key_clean),
        Some(&OsvBatchClient::osv_default(&mock_offline)),
        &cancel,
    );
    assert_eq!(mock_offline.call_count(), 0);
    assert!(matches!(
        cold.get("npm/clean-pkg@1.0.0"),
        Some(CachedKeyOutcome::ColdUnavailable { .. })
    ));

    // 2. Populate cache with one empty and one positive result.
    let mock = MockTransport::new(vec![
        ok(r#"{"results":[{"vulns":[]},{"vulns":[{"id":"GHSA-old-1"}]}]}"#),
        // After TTL expiry, clean-pkg receives a NEW advisory with unchanged lockfile!
        ok(r#"{"results":[{"vulns":[{"id":"GHSA-new-2"}]},{"vulns":[]}]}"#),
        // Timeout must NOT overwrite cached entry or be stored as a miss.
        Err(TransportError::Timeout),
    ]);
    let client = OsvBatchClient::osv_default(&mock);

    let first = resolve_with_cache(
        &mut store,
        &clock,
        &policy,
        RefreshMode::UseCache,
        &[key_clean.clone(), key_hit.clone()],
        Some(&client),
        &cancel,
    );
    assert_eq!(mock.call_count(), 1);
    assert!(matches!(
        first.get("npm/clean-pkg@1.0.0"),
        Some(CachedKeyOutcome::Fresh { hits, from_cache: false, .. }) if hits.is_empty()
    ));

    // 3. Within 24h TTL: served directly from cache (zero new HTTP calls).
    clock.advance_secs(3600);
    let second = resolve_with_cache(
        &mut store,
        &clock,
        &policy,
        RefreshMode::UseCache,
        &[key_clean.clone(), key_hit.clone()],
        Some(&client),
        &cancel,
    );
    assert_eq!(mock.call_count(), 1);
    assert!(matches!(
        second.get("npm/clean-pkg@1.0.0"),
        Some(CachedKeyOutcome::Fresh { from_cache: true, .. })
    ));

    // 4. Advance past 24h in OfflineOnly -> returns Stale (zero calls).
    clock.advance_secs(DEFAULT_CACHE_TTL_SECS);
    let stale_offline = resolve_with_cache(
        &mut store,
        &clock,
        &policy,
        RefreshMode::OfflineOnly,
        std::slice::from_ref(&key_hit),
        Some(&client),
        &cancel,
    );
    assert_eq!(mock.call_count(), 1);
    assert!(matches!(
        stale_offline.get("npm/hit-pkg@1.0.0"),
        Some(CachedKeyOutcome::Stale { hits, .. }) if hits.len() == 1
    ));

    // 5. Refresh after expiry -> detects newly disclosed GHSA-new-2 with unchanged lockfile!
    let refreshed = resolve_with_cache(
        &mut store,
        &clock,
        &policy,
        RefreshMode::UseCache,
        &[key_clean.clone(), key_hit.clone()],
        Some(&client),
        &cancel,
    );
    assert_eq!(mock.call_count(), 2);
    assert!(matches!(
        refreshed.get("npm/clean-pkg@1.0.0"),
        Some(CachedKeyOutcome::Fresh { hits, .. }) if hits.len() == 1 && hits[0].id == "GHSA-new-2"
    ));

    // 6. ForceRefresh timeout retains last_known_hits and NEVER caches timeout as clean.
    let failed_refresh = resolve_with_cache(
        &mut store,
        &clock,
        &policy,
        RefreshMode::ForceRefresh,
        std::slice::from_ref(&key_clean),
        Some(&client),
        &cancel,
    );
    assert_eq!(mock.call_count(), 3);
    assert!(matches!(
        failed_refresh.get("npm/clean-pkg@1.0.0"),
        Some(CachedKeyOutcome::Failed { last_known_hits, retryable: true, .. }) if last_known_hits.len() == 1
    ));

    // Cache still holds GHSA-new-2 (timeout did not erase it).
    let after_fail = resolve_with_cache(
        &mut store,
        &clock,
        &policy,
        RefreshMode::OfflineOnly,
        &[key_clean],
        Some(&client),
        &cancel,
    );
    assert!(matches!(
        after_fail.get("npm/clean-pkg@1.0.0"),
        Some(CachedKeyOutcome::Fresh { hits, from_cache: true, .. }) if hits.len() == 1 && hits[0].id == "GHSA-new-2"
    ));
}

#[test]
fn canceled_refresh_keeps_the_last_success_and_invalidates_another_revision() {
    let mut store = Storage::open_in_memory().unwrap();
    let clock = FixedClock::new(1_760_000_000);
    let mut policy = CachePolicy::default();
    let keys = [LookupKey::new("npm", "lib", "1.0.0")];
    let cancel = CancellationFlag::new();
    let transport = MockTransport::new(vec![ok(r#"{"results":[{"vulns":[{"id":"GHSA-old-1"}]}]}"#)]);
    let client = OsvBatchClient::osv_default(&transport);
    resolve_with_cache(&mut store, &clock, &policy, RefreshMode::UseCache, &keys, Some(&client), &cancel);
    cancel.cancel();
    let failed = resolve_with_cache(&mut store, &clock, &policy, RefreshMode::ForceRefresh, &keys, Some(&client), &cancel);
    assert!(matches!(&failed["npm/lib@1.0.0"], CachedKeyOutcome::Failed { last_known_hits, .. } if last_known_hits.len()==1));
    policy.source_revision = "feed-2".into();
    let stale = resolve_with_cache(&mut store, &clock, &policy, RefreshMode::OfflineOnly, &keys, None, &CancellationFlag::new());
    assert!(matches!(&stale["npm/lib@1.0.0"], CachedKeyOutcome::Stale { hits, .. } if hits.len()==1));
    assert_eq!(transport.call_count(), 1);
}
