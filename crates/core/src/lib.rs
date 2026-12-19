pub mod brand;

pub use brand::{app_info, app_info_with_brand, AppInfo, BrandIdentity};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_app_info_matches_decisions() {
        let info = app_info();
        assert_eq!(info.brand.display_name, "Dependency Radar");
        assert_eq!(info.brand.namespace, "philon-radar");
        assert_eq!(info.brand.creator, "Phil On");
        assert_eq!(info.brand.creator_url, "https://philon.net");
        assert_eq!(info.brand.support_url, "https://ko-fi.com/philon1988");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.protocol_major, 1);
        assert!(info.local_only_default);
    }

    #[test]
    fn brand_identity_is_configurable() {
        let custom = BrandIdentity {
            display_name: "Custom Radar".to_string(),
            namespace: "custom-radar".to_string(),
            ..BrandIdentity::default()
        };
        let info = app_info_with_brand(custom);
        assert_eq!(info.brand.display_name, "Custom Radar");
        assert_eq!(info.brand.namespace, "custom-radar");
        assert_eq!(info.brand.creator, "Phil On");
    }
}
