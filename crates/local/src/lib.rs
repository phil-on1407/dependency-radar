pub mod discovery;
pub mod drift;

pub use discovery::{
    discover_repository, read_bounded_file, CancellationFlag, DiscoveredEntryStatus,
    DiscoveredFile, DiscoveredProject, DiscoveryLimits, DiscoveryPreview, LocalError,
    RecognizedFormat,
};
pub use drift::{observe_installed_npm, DriftSummary};
