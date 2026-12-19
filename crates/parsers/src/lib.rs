//! Data-only inventory parsers for Dependency Radar.

pub mod npm;

pub use npm::{parse_npm_v3, ParsedInventory, DEFAULT_MAX_PATHS_PER_TARGET, NPM_V3_PARSER_VERSION};

pub fn supported_formats() -> &'static [&'static str] {
    &["npm-lockfile-v3"]
}
