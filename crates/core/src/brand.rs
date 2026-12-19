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
