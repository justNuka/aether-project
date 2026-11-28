//! Platform-independent foundation status shared with desktop clients.
#![forbid(unsafe_code)]

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundationStatus {
    pub version: &'static str,
    pub platform: &'static str,
    pub shell_integration: bool,
    pub telemetry: bool,
}

pub fn foundation_status() -> FoundationStatus {
    FoundationStatus {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        shell_integration: false,
        telemetry: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foundation_defaults_to_read_only_and_offline() {
        let status = foundation_status();
        assert_eq!(status.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(status.platform, std::env::consts::OS);
        assert!(!status.shell_integration);
        assert!(!status.telemetry);
    }
}
