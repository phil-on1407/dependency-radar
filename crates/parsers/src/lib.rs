//! Data-only inventory parsers for Dependency Radar.

pub mod npm;

pub use npm::{
    parse_npm_lockfile, parse_npm_v3, parse_npm_workspace_lockfiles, ParsedInventory,
    DEFAULT_MAX_PATHS_PER_TARGET, NPM_PARSER_VERSION, NPM_V3_PARSER_VERSION,
};

pub fn supported_formats() -> &'static [&'static str] {
    &["npm-lockfile-v2", "npm-lockfile-v3"]
}
