use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::Mutex;

use url::Url;
use zeroize::Zeroizing;

use crate::types::{AiError, SecretStorageMode};

/// Validates and normalizes an endpoint URL into its exact `scheme://host[:port]` origin.
/// - Remote hosts strictly require `https://`.
/// - Plain `http://` is permitted ONLY for verified loopback hosts (`127.0.0.1`, `::1`, `localhost`)
///   when `allow_loopback_http` is `true`.
/// - Embedded credentials (`user:pass@host`) and non-http(s) schemes are rejected.
pub fn normalize_origin(raw_url: &str, allow_loopback_http: bool) -> Result<String, AiError> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(AiError::InvalidEndpoint("endpoint URL is empty".to_string()));
    }
    let parsed = Url::parse(trimmed)
        .map_err(|e| AiError::InvalidEndpoint(format!("invalid URL syntax: {e}")))?;

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AiError::InvalidEndpoint(
            "embedded URL credentials are forbidden".to_string(),
        ));
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| AiError::InvalidEndpoint("missing host".to_string()))?;

    let is_loopback = is_verified_loopback_host(host);
    match parsed.scheme() {
        "https" => {}
        "http" if allow_loopback_http && is_loopback => {}
        "http" => {
            return Err(AiError::InvalidEndpoint(
                "plain HTTP is allowed only for explicit loopback local inference endpoints"
                    .to_string(),
            ));
        }
        other => {
            return Err(AiError::InvalidEndpoint(format!(
                "unsupported URL scheme '{other}'"
            )));
        }
    }

    let port = parsed.port();
    let default_port = if parsed.scheme() == "https" { 443 } else { 80 };
    let formatted_host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_ascii_lowercase()
    };

    match port {
        Some(p) if p != default_port => Ok(format!("{}://{formatted_host}:{p}", parsed.scheme())),
        _ => Ok(format!("{}://{formatted_host}", parsed.scheme())),
    }
}

pub fn is_verified_loopback_host(host: &str) -> bool {
    let stripped = host.trim_start_matches('[').trim_end_matches(']');
    if stripped.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match stripped.parse::<IpAddr>() {
        Ok(ip) => ip.is_loopback(),
        Err(_) => false,
    }
}

/// An in-memory secret bound to one exact normalized endpoint origin.
/// Automatically zeroized on drop or replacement.
pub struct OriginBoundSecret {
    secret: Zeroizing<String>,
    bound_origin: String,
}

impl OriginBoundSecret {
    pub fn new(raw_secret: String, bound_origin: String) -> Self {
        Self {
            secret: Zeroizing::new(raw_secret),
            bound_origin,
        }
    }

    pub fn bound_origin(&self) -> &str {
        &self.bound_origin
    }

    pub fn reveal_for_origin(&self, expected_origin: &str) -> Result<Zeroizing<String>, AiError> {
        if self.bound_origin != expected_origin {
            return Err(AiError::OriginMismatch(expected_origin.to_string()));
        }
        Ok(Zeroizing::new(self.secret.as_str().to_string()))
    }
}

/// Abstract secret storage boundary. Keys never leave this trusted Rust boundary to UI, CLI args, or SQLite.
pub trait SecretStore: Send + Sync {
    fn storage_mode(&self) -> SecretStorageMode;
    fn set_secret(
        &self,
        profile_id: &str,
        raw_secret: String,
        bound_origin: &str,
    ) -> Result<(), AiError>;
    fn get_secret_for_origin(
        &self,
        profile_id: &str,
        expected_origin: &str,
    ) -> Result<Zeroizing<String>, AiError>;
    fn has_secret(&self, profile_id: &str) -> bool;
    fn bound_origin(&self, profile_id: &str) -> Option<String>;
    fn delete_secret(&self, profile_id: &str) -> Result<bool, AiError>;
}

/// Process-lifetime in-memory secret store with automatic zeroization on drop or deletion.
#[derive(Default)]
pub struct SessionSecretStore {
    inner: Mutex<BTreeMap<String, OriginBoundSecret>>,
}

impl SessionSecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for SessionSecretStore {
    fn storage_mode(&self) -> SecretStorageMode {
        SecretStorageMode::SessionMemory
    }

    fn set_secret(
        &self,
        profile_id: &str,
        raw_secret: String,
        bound_origin: &str,
    ) -> Result<(), AiError> {
        let trimmed = raw_secret.trim().to_string();
        if trimmed.is_empty() {
            return Err(AiError::MissingCredentials(profile_id.to_string()));
        }
        let mut map = self
            .inner
            .lock()
            .map_err(|_| AiError::VaultUnavailable)?;
        map.insert(
            profile_id.to_string(),
            OriginBoundSecret::new(trimmed, bound_origin.to_string()),
        );
        Ok(())
    }

    fn get_secret_for_origin(
        &self,
        profile_id: &str,
        expected_origin: &str,
    ) -> Result<Zeroizing<String>, AiError> {
        let map = self
            .inner
            .lock()
            .map_err(|_| AiError::VaultUnavailable)?;
        let entry = map
            .get(profile_id)
            .ok_or_else(|| AiError::MissingCredentials(profile_id.to_string()))?;
        entry.reveal_for_origin(expected_origin)
    }

    fn has_secret(&self, profile_id: &str) -> bool {
        self.inner
            .lock()
            .map(|m| m.contains_key(profile_id))
            .unwrap_or(false)
    }

    fn bound_origin(&self, profile_id: &str) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|m| m.get(profile_id).map(|s| s.bound_origin().to_string()))
    }

    fn delete_secret(&self, profile_id: &str) -> Result<bool, AiError> {
        let mut map = self
            .inner
            .lock()
            .map_err(|_| AiError::VaultUnavailable)?;
        Ok(map.remove(profile_id).is_some())
    }
}

/// Deterministic test vault simulating OS vault states (unlocked, locked, unavailable).
pub struct SimulatedVaultStore {
    mode: Mutex<SecretStorageMode>,
    inner: SessionSecretStore,
}

impl SimulatedVaultStore {
    pub fn new(mode: SecretStorageMode) -> Self {
        Self {
            mode: Mutex::new(mode),
            inner: SessionSecretStore::new(),
        }
    }

    pub fn set_mode(&self, mode: SecretStorageMode) {
        if let Ok(mut guard) = self.mode.lock() {
            *guard = mode;
        }
    }

    fn ensure_accessible(&self) -> Result<(), AiError> {
        let mode = *self.mode.lock().map_err(|_| AiError::VaultUnavailable)?;
        match mode {
            SecretStorageMode::Locked => Err(AiError::VaultLocked),
            SecretStorageMode::Unavailable => Err(AiError::VaultUnavailable),
            SecretStorageMode::OsVault | SecretStorageMode::SessionMemory => Ok(()),
        }
    }
}

impl SecretStore for SimulatedVaultStore {
    fn storage_mode(&self) -> SecretStorageMode {
        self.mode
            .lock()
            .map(|m| *m)
            .unwrap_or(SecretStorageMode::Unavailable)
    }

    fn set_secret(
        &self,
        profile_id: &str,
        raw_secret: String,
        bound_origin: &str,
    ) -> Result<(), AiError> {
        self.ensure_accessible()?;
        self.inner.set_secret(profile_id, raw_secret, bound_origin)
    }

    fn get_secret_for_origin(
        &self,
        profile_id: &str,
        expected_origin: &str,
    ) -> Result<Zeroizing<String>, AiError> {
        self.ensure_accessible()?;
        self.inner.get_secret_for_origin(profile_id, expected_origin)
    }

    fn has_secret(&self, profile_id: &str) -> bool {
        self.ensure_accessible().is_ok() && self.inner.has_secret(profile_id)
    }

    fn bound_origin(&self, profile_id: &str) -> Option<String> {
        self.ensure_accessible().ok()?;
        self.inner.bound_origin(profile_id)
    }

    fn delete_secret(&self, profile_id: &str) -> Result<bool, AiError> {
        self.ensure_accessible()?;
        self.inner.delete_secret(profile_id)
    }
}
