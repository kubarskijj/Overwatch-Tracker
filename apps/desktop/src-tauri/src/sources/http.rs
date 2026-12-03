//! The HTTP client every source uses: generic User-Agent and timeouts in one place.

use std::time::Duration;

use super::SourceError;

/// Names the app without anything about the user (CLAUDE.md → Data: respect the source).
pub const USER_AGENT: &str = concat!("ow-meta/", env!("CARGO_PKG_VERSION"));
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// OverFast answers in under 1.5 s even uncached (ADR 0001); beyond this it is not coming.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Builds the shared client. Fails only if the TLS backend cannot start.
pub fn build_client() -> Result<reqwest::Client, SourceError> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(SourceError::Network)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_is_generic() {
        assert!(USER_AGENT.starts_with("ow-meta/"));
        assert!(!USER_AGENT.contains('@'));
    }

    #[test]
    fn builds_the_client() {
        assert!(build_client().is_ok());
    }
}
