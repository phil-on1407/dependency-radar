//! Project-scoped, revocable OSV transport for explicit portfolio refreshes.
use philon_radar_advisory::{
    BatchKeyStatus, DetailFetchOutcome, HttpRequest, HttpResponse, HttpTransport, OsvBatchClient,
    OsvDetailClient, TransportError, UreqHttpTransport,
};
use philon_radar_core::{
    Advisory, AdvisoryLookup, LookupError, LookupKey, LookupResult, ProjectConsentPolicy,
    SourceFreshness, SourceStatus,
};
use philon_radar_local::CancellationFlag;
use philon_radar_storage::Storage;
use std::{collections::BTreeMap, path::Path};

pub struct Live<'a> {
    pub db: &'a Path,
    pub policy: &'a ProjectConsentPolicy,
    pub cancel: &'a CancellationFlag,
}
impl HttpTransport for Live<'_> {
    fn send(&self, req: &HttpRequest) -> Result<HttpResponse, TransportError> {
        let current = Storage::open(self.db)
            .ok()
            .and_then(|s| crate::portfolio::consent(&s, &self.policy.project_key));
        if self.cancel.is_canceled() || current.as_ref() != Some(self.policy) {
            return Err(TransportError::Network(
                "Permission expired or revoked.".into(),
            ));
        }
        UreqHttpTransport::default().send(req)
    }
}
impl AdvisoryLookup for Live<'_> {
    fn source_status(&self) -> SourceStatus {
        SourceStatus {
            source_id: "osv".into(),
            display_name: "OSV".into(),
            revision: None,
            freshness: SourceFreshness::Fresh,
            updated_at: Some(chrono::Utc::now().to_rfc3339()),
            is_sample: false,
            note: None,
        }
    }
    fn query_keys(&self, keys: &[LookupKey]) -> BTreeMap<String, LookupResult> {
        if keys
            .iter()
            .any(|k| !self.policy.approved_keys.contains(&k.formatted()))
        {
            return BTreeMap::new();
        }
        OsvBatchClient::osv_default(self)
            .query_batch(keys, self.cancel)
            .by_key
            .into_iter()
            .map(|(key, v)| {
                let result = match v {
                    BatchKeyStatus::Complete { hits } => LookupResult::Ok {
                        advisory_ids: hits.into_iter().map(|h| h.id).collect(),
                    },
                    BatchKeyStatus::Incomplete { partial_hits, retryable, .. } => LookupResult::Partial {
                        advisory_ids: partial_hits.into_iter().map(|hit| hit.id).collect(),
                        reason: "Incomplete OSV response. Additional matches may be missing.".into(),
                        retryable,
                    },
                    BatchKeyStatus::Canceled { .. } => LookupResult::Failed {
                        reason: "Incomplete OSV response.".into(),
                        retryable: true,
                    },
                };
                (key, result)
            })
            .collect()
    }
    fn fetch_advisory(&self, id: &str) -> Result<Advisory, LookupError> {
        match OsvDetailClient::osv_default(self).fetch_advisory(id) {
            DetailFetchOutcome::Found(r) if r.advisory.id == id => Ok(r.advisory),
            _ => Err(LookupError::NotFound { id: id.into() }),
        }
    }
    fn retry_key(&self, key: &LookupKey) -> LookupResult {
        self.query_keys(std::slice::from_ref(key))
            .remove(&key.formatted())
            .unwrap_or(LookupResult::Failed {
                reason: "Lookup unavailable.".into(),
                retryable: true,
            })
    }
}
