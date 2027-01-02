//! Data-only inventory parsers for Dependency Radar.

mod adapters;
pub use adapters::{parse_adjacent, assets, go_workspace_members};
pub mod npm;
pub mod pnpm;
pub mod ruby;

pub use npm::{
    parse_npm_lockfile, parse_npm_v3, parse_npm_workspace_lockfiles, ParsedInventory,
    DEFAULT_MAX_PATHS_PER_TARGET, NPM_PARSER_VERSION, NPM_V3_PARSER_VERSION,
};
pub use pnpm::{parse_pnpm_lockfile, PNPM_PARSER_VERSION};
pub use ruby::{parse_gemfile_lock, RUBY_PARSER_VERSION};

pub fn supported_formats() -> &'static [&'static str] {
    &["npm-lockfile-v2", "npm-lockfile-v3", "rubygems-lock", "pnpm-lockfile-v9","composer-2","uv-1","pylock-1.0","poetry-2","cargo-3-4","go-mod","maven-4","gradle-lock","nuget-1-2","pub-hosted","yarn-classic-modern"]
}
