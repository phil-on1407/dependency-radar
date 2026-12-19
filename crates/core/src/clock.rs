use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Injected clock abstraction keeping cache expiry and freshness checks deterministic in tests.
pub trait Clock: Send + Sync {
    fn now_epoch_secs(&self) -> i64;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_epoch_secs(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone)]
pub struct FixedClock {
    epoch_secs: Arc<AtomicI64>,
}

impl FixedClock {
    pub fn new(epoch_secs: i64) -> Self {
        Self {
            epoch_secs: Arc::new(AtomicI64::new(epoch_secs)),
        }
    }

    pub fn set(&self, epoch_secs: i64) {
        self.epoch_secs.store(epoch_secs, Ordering::SeqCst);
    }

    pub fn advance_secs(&self, delta: i64) {
        self.epoch_secs.fetch_add(delta, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_epoch_secs(&self) -> i64 {
        self.epoch_secs.load(Ordering::SeqCst)
    }
}
