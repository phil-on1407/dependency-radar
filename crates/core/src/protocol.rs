use schemars::JsonSchema;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use thiserror::Error;

pub const PROTOCOL_SCHEMA_VERSION: &str = "1.0.0";
pub const PROTOCOL_MAJOR: u32 = 1;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("Invalid JSON payload: {0}")]
    InvalidJson(String),
    #[error("Invalid schema version '{version}': expected MAJOR.MINOR.PATCH")]
    InvalidSchemaVersion { version: String },
    #[error("Unsupported protocol major version '{version}' (supported major: {supported_major})")]
    UnsupportedMajorVersion {
        version: String,
        supported_major: u32,
    },
    #[error("Invalid relative source path '{path}': {reason}")]
    InvalidRelativePath { path: String, reason: &'static str },
}

/// Validates a portable relative POSIX path. Rejects absolute paths, drive letters,
/// UNC prefixes, parent traversal (`..`), backslashes, empty values, and NUL bytes.
pub fn validate_relative_path(path: &str) -> Result<String, ProtocolError> {
    if path.is_empty() {
        return Err(ProtocolError::InvalidRelativePath {
            path: path.to_string(),
            reason: "path must not be empty",
        });
    }
    if path.contains('\0') {
        return Err(ProtocolError::InvalidRelativePath {
            path: path.to_string(),
            reason: "path must not contain NUL bytes",
        });
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(ProtocolError::InvalidRelativePath {
            path: path.to_string(),
            reason: "absolute and UNC paths are forbidden",
        });
    }
    // Reject Windows drive-letter prefixes such as "C:" or "C:/foo".
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(ProtocolError::InvalidRelativePath {
            path: path.to_string(),
            reason: "drive-letter paths are forbidden",
        });
    }
    if path.contains('\\') {
        return Err(ProtocolError::InvalidRelativePath {
            path: path.to_string(),
            reason: "use POSIX forward slashes only",
        });
    }
    for segment in path.split('/') {
        if segment == ".." {
            return Err(ProtocolError::InvalidRelativePath {
                path: path.to_string(),
                reason: "parent directory traversal ('..') is forbidden",
            });
        }
    }
    Ok(path.to_string())
}

/// Checks that a schema version string is valid SemVer and matches `PROTOCOL_MAJOR`.
pub fn validate_schema_version(version: &str) -> Result<semver::Version, ProtocolError> {
    let parsed = semver::Version::parse(version).map_err(|_| ProtocolError::InvalidSchemaVersion {
        version: version.to_string(),
    })?;
    if parsed.major != u64::from(PROTOCOL_MAJOR) {
        return Err(ProtocolError::UnsupportedMajorVersion {
            version: version.to_string(),
            supported_major: PROTOCOL_MAJOR,
        });
    }
    Ok(parsed)
}

/// Validated portable relative source location. Never stores absolute host paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RelativeSourceLocation {
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
}

impl RelativeSourceLocation {
    pub fn new(
        file: impl AsRef<str>,
        line: Option<u32>,
        column: Option<u32>,
        locator: Option<String>,
    ) -> Result<Self, ProtocolError> {
        let validated = validate_relative_path(file.as_ref())?;
        Ok(Self {
            file: validated,
            line,
            column,
            locator,
        })
    }

    pub fn validate(&self) -> Result<(), ProtocolError> {
        validate_relative_path(&self.file)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EnvelopeStatus {
    Completed,
    Incomplete,
    Canceled,
    Failed,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticLevel {
    Info,
    Warning,
    Error,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub level: DiagnosticLevel,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<RelativeSourceLocation>,
    pub retryable: bool,
}

/// Top-level versioned JSON envelope shared across CLI, desktop, and editor integration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolEnvelope<T> {
    pub schema_version: String,
    pub request_id: String,
    pub scan_id: String,
    pub status: EnvelopeStatus,
    pub coverage: crate::model::CoverageSummary,
    pub payload: T,
    pub issues: Vec<DiagnosticIssue>,
}

impl<T> ProtocolEnvelope<T> {
    pub fn validate_header(&self) -> Result<(), ProtocolError> {
        validate_schema_version(&self.schema_version)?;
        for issue in &self.issues {
            if let Some(location) = &issue.location {
                location.validate()?;
            }
        }
        Ok(())
    }
}

/// Parses and validates a `ProtocolEnvelope` header before returning the typed envelope.
pub fn parse_protocol_envelope<T: DeserializeOwned>(
    input: &str,
) -> Result<ProtocolEnvelope<T>, ProtocolError> {
    // First inspect the schemaVersion before failing on potential payload changes across majors.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct VersionPeek {
        schema_version: String,
    }
    let peek: VersionPeek =
        serde_json::from_str(input).map_err(|err| ProtocolError::InvalidJson(err.to_string()))?;
    validate_schema_version(&peek.schema_version)?;

    let envelope: ProtocolEnvelope<T> =
        serde_json::from_str(input).map_err(|err| ProtocolError::InvalidJson(err.to_string()))?;
    envelope.validate_header()?;
    Ok(envelope)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProgressStage {
    Discovering,
    Parsing,
    Resolving,
    QueryingAdvisories,
    Analyzing,
    Persisting,
    Completed,
    Canceled,
    #[serde(other)]
    Unknown,
}

/// Versioned progress event shape for optional negotiated JSON-lines streaming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub schema_version: String,
    pub request_id: String,
    pub scan_id: String,
    pub sequence: u64,
    pub stage: ProgressStage,
    pub completed: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    pub message: String,
}
