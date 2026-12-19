use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Configurable product identity and attribution metadata.
/// The display name and package namespace remain provisional per context/DECISIONS.md.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BrandIdentity {
    pub display_name: String,
    pub namespace: String,
    pub app_identifier: String,
    pub creator: String,
    pub creator_url: String,
    pub support_url: String,
    pub license: String,
}

impl Default for BrandIdentity {
    fn default() -> Self {
        Self {
            display_name: "Dependency Radar".to_string(),
            namespace: "philon-radar".to_string(),
            app_identifier: "net.philon.radar".to_string(),
            creator: "Phil On".to_string(),
            creator_url: "https://philon.net".to_string(),
            support_url: "https://ko-fi.com/philon1988".to_string(),
            license: "Apache-2.0".to_string(),
        }
    }
}

/// Runtime application version and protocol information returned by both CLI and desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub brand: BrandIdentity,
    pub version: String,
    pub protocol_major: u32,
    pub protocol_schema_version: String,
    pub local_only_default: bool,
}

/// Returns the default application identity and version metadata.
pub fn app_info() -> AppInfo {
    AppInfo {
        brand: BrandIdentity::default(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_major: 1,
        protocol_schema_version: "1.0.0".to_string(),
        local_only_default: true,
    }
}

/// Builds an `AppInfo` using a custom `BrandIdentity` override.
pub fn app_info_with_brand(brand: BrandIdentity) -> AppInfo {
    AppInfo {
        brand,
        ..app_info()
    }
}

/// Validates an external URL opened only on intentional user click.
/// Strictly permits `https://` URLs with no embedded credentials, control chars, or tracking params.
pub fn validate_external_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if !trimmed.starts_with("https://") {
        return Err(format!("Blocked external URL scheme: only https:// links are allowed (got '{trimmed}')."));
    }
    if trimmed.contains('\n') || trimmed.contains('\r') || trimmed.contains('\0') {
        return Err("Blocked external URL containing control characters.".to_string());
    }
    let after_scheme = &trimmed["https://".len()..];
    let authority = after_scheme.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains(' ') {
        return Err("Blocked external URL with invalid authority or embedded credentials.".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("utm_") || lower.contains("fbclid=") || lower.contains("gclid=") {
        return Err("Blocked external URL containing tracking query parameters.".to_string());
    }
    Ok(trimmed.to_string())
}

/// Injectable opener trait so desktop tests assert exact destinations without launching a browser.
pub trait ExternalUrlOpener {
    fn open(&self, url: &str) -> Result<(), String>;
}

pub fn open_validated_external_url(url: &str, opener: &dyn ExternalUrlOpener) -> Result<String, String> {
    let safe = validate_external_url(url)?;
    opener.open(&safe)?;
    Ok(safe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct MockOpener(RefCell<Vec<String>>);
    impl ExternalUrlOpener for MockOpener {
        fn open(&self, url: &str) -> Result<(), String> {
            self.0.borrow_mut().push(url.to_string());
            Ok(())
        }
    }

    #[test]
    fn validates_creator_and_support_links_and_denies_other_schemes() {
        let opener = MockOpener(RefCell::new(Vec::new()));
        let brand = BrandIdentity::default();
        assert_eq!(open_validated_external_url(&brand.creator_url, &opener).unwrap(), "https://philon.net");
        assert_eq!(open_validated_external_url(&brand.support_url, &opener).unwrap(), "https://ko-fi.com/philon1988");
        assert_eq!(opener.0.borrow().len(), 2);

        for bad in [
            "http://philon.net",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hi",
            "mailto:test@example.com",
            "https://user:pass@philon.net",
            "https://philon.net/?utm_source=app",
        ] {
            assert!(open_validated_external_url(bad, &opener).is_err(), "expected denial for {bad}");
        }
        assert_eq!(opener.0.borrow().len(), 2);
    }
}
