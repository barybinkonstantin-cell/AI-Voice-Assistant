use anyhow::{Context, Result};
use std::time::Duration;

pub fn client_for_settings(_settings: &crate::settings::AppSettings) -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .context("Failed to initialize HTTP client")
}
