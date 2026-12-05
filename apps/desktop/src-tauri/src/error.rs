//! The app's error type. Its kinds are the `ApiErrorKind` values of `docs/api.md`; commands
//! turn it into the `ApiError` DTO at the boundary.

use serde::Serialize;

use crate::sources::SourceError;

/// What went wrong, as the UI distinguishes it. Serialized as in `docs/api.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorKind {
    InvalidInput,
    Network,
    RateLimited,
    SourceUnavailable,
    SourceFormat,
    Storage,
    Internal,
}

/// An error with a kind for the UI and an English message for logs and the details tooltip.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("no connection to the stats source: {0}")]
    Network(String),
    #[error("the stats source is rate limiting us; try again later")]
    RateLimited,
    #[error("the stats source is unavailable (HTTP {0})")]
    SourceUnavailable(u16),
    #[error("the stats source changed its format: {0}")]
    SourceFormat(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::InvalidInput(_) => ErrorKind::InvalidInput,
            Self::Network(_) => ErrorKind::Network,
            Self::RateLimited => ErrorKind::RateLimited,
            Self::SourceUnavailable(_) => ErrorKind::SourceUnavailable,
            Self::SourceFormat(_) => ErrorKind::SourceFormat,
            Self::Storage(_) => ErrorKind::Storage,
            Self::Internal(_) => ErrorKind::Internal,
        }
    }
}

/// The error a command rejects with (`ApiError` in docs/api.md). Built only at the command
/// boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApiError {
    pub kind: ErrorKind,
    pub message: String,
}

impl From<AppError> for ApiError {
    fn from(error: AppError) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<SourceError> for AppError {
    fn from(error: SourceError) -> Self {
        match error {
            SourceError::Network(cause) => Self::Network(cause.to_string()),
            SourceError::Client(cause) => Self::Internal(cause.to_string()),
            SourceError::RateLimited { .. } => Self::RateLimited,
            SourceError::Status(status) if status >= 500 => Self::SourceUnavailable(status),
            // A 4xx other than 429 means our request no longer fits the source's API.
            SourceError::Status(status) => {
                Self::SourceFormat(format!("request rejected with HTTP {status}"))
            }
            SourceError::Format(detail) => Self::SourceFormat(detail),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind_of(error: SourceError) -> ErrorKind {
        AppError::from(error).kind()
    }

    #[test]
    fn maps_source_statuses_to_kinds() {
        assert_eq!(
            kind_of(SourceError::RateLimited { retry_after: None }),
            ErrorKind::RateLimited
        );
        assert_eq!(
            kind_of(SourceError::Status(503)),
            ErrorKind::SourceUnavailable
        );
        assert_eq!(
            kind_of(SourceError::Status(500)),
            ErrorKind::SourceUnavailable
        );
        assert_eq!(kind_of(SourceError::Status(404)), ErrorKind::SourceFormat);
        assert_eq!(kind_of(SourceError::Status(422)), ErrorKind::SourceFormat);
    }

    #[test]
    fn maps_a_format_error() {
        let error = AppError::from(SourceError::Format("not an array".to_owned()));
        assert_eq!(error.kind(), ErrorKind::SourceFormat);
        assert!(error.to_string().contains("not an array"));
    }

    #[test]
    fn serializes_an_api_error_as_in_the_contract() -> Result<(), serde_json::Error> {
        let error = ApiError::from(AppError::RateLimited);
        assert_eq!(
            serde_json::to_string(&error)?,
            r#"{"kind":"rate-limited","message":"the stats source is rate limiting us; try again later"}"#
        );
        Ok(())
    }

    #[test]
    fn serializes_kinds_as_in_the_contract() -> Result<(), serde_json::Error> {
        assert_eq!(
            serde_json::to_string(&ErrorKind::RateLimited)?,
            r#""rate-limited""#
        );
        assert_eq!(
            serde_json::to_string(&ErrorKind::SourceUnavailable)?,
            r#""source-unavailable""#
        );
        assert_eq!(
            serde_json::to_string(&ErrorKind::InvalidInput)?,
            r#""invalid-input""#
        );
        Ok(())
    }
}
