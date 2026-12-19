pub mod cache;
pub mod normalize;
pub mod osv;
pub mod ranges;
pub mod transport;

pub use cache::{resolve_with_cache, CachePolicy, CachedKeyOutcome, RefreshMode, DEFAULT_CACHE_TTL_SECS};

pub use normalize::{normalize_advisories_for_package, NormalizedAdvisoryGroup};
pub use osv::{
    parse_osv_vuln_json, validate_advisory_id, validate_reference_url, BatchHit, BatchKeyStatus,
    BatchLookupReport, DetailFetchOutcome, DetailedAdvisoryRecord, OsvBatchClient, OsvBatchConfig,
    OsvDetailClient,
};
pub use ranges::{evaluate_affected_version, RangeEvaluation};
pub use transport::{HttpRequest, HttpResponse, HttpTransport, TransportError, UreqHttpTransport};
