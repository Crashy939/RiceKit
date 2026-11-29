// SPDX-License-Identifier: GPL-3.0-or-later
//! HTTPS transport with streaming downloads and strict URL policy (REMOTE-008).

use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::AgentBuilder;
use url::Url;

use crate::error::{Result, RiceKitError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const CHUNK: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchInfo {
    pub sha256: String,
    pub size: u64,
    pub final_url: String,
}

fn debug_allows_http(url: &Url) -> bool {
    #[cfg(debug_assertions)]
    {
        std::env::var("RICEKIT_TEST_ALLOW_HTTP").as_deref() == Ok("1")
            && matches!(url.host_str(), Some("127.0.0.1") | Some("localhost"))
    }
    #[cfg(not(debug_assertions))]
    let _ = url;
    #[cfg(not(debug_assertions))]
    false
}

/// Validates a catalog URL without performing any network operation.
pub fn validate_catalog_url(raw: &str) -> Result<Url> {
    let url = Url::parse(raw)
        .map_err(|error| RiceKitError::Validation(format!("invalid repository URL: {error}")))?;
    if url.scheme() != "https" && !debug_allows_http(&url) {
        return Err(RiceKitError::security(
            "remote repositories require HTTPS (test-only localhost HTTP is disabled in release builds)",
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(RiceKitError::security(
            "URLs with embedded credentials are not allowed",
        ));
    }
    if url.fragment().is_some() {
        return Err(RiceKitError::Validation(
            "URL fragments are not allowed".into(),
        ));
    }
    for segment in url.path_segments().into_iter().flatten() {
        if segment == ".." || segment == "." {
            return Err(RiceKitError::security("URL path traversal is not allowed"));
        }
    }
    Ok(url)
}

fn agent() -> ureq::Agent {
    AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(READ_TIMEOUT)
        .redirects(3)
        .build()
}

/// Streams a remote resource to `destination`, hashing bytes as they arrive.
pub fn fetch_to_file(url: &str, destination: &Path, max_bytes: u64) -> Result<FetchInfo> {
    validate_catalog_url(url)?;
    let response = agent()
        .get(url)
        .call()
        .map_err(|error| RiceKitError::System(format!("HTTP request failed: {error}")))?;
    if response.status() < 200 || response.status() >= 300 {
        return Err(RiceKitError::System(format!(
            "HTTP status {} for {url}",
            response.status()
        )));
    }
    let final_url = response.get_url().to_string();
    let final_parsed = Url::parse(&final_url)
        .map_err(|error| RiceKitError::System(format!("invalid redirect target: {error}")))?;
    if final_parsed.scheme() != "https" && !debug_allows_http(&final_parsed) {
        return Err(RiceKitError::security(
            "redirect to a non-HTTPS origin rejected",
        ));
    }
    if let Some(value) = response.header("content-length") {
        let declared: u64 = value.parse().unwrap_or(0);
        if declared > max_bytes {
            return Err(RiceKitError::Validation(format!(
                "declared content length {declared} exceeds limit {max_bytes}"
            )));
        }
    }

    let mut file = BufWriter::new(File::create(destination)?);
    let mut reader = response.into_reader();
    let mut digest = Sha256::new();
    let mut buffer = [0u8; CHUNK];
    let mut total = 0u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| RiceKitError::System(format!("download interrupted: {error}")))?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > max_bytes {
            return Err(RiceKitError::Validation(format!(
                "download exceeds limit {max_bytes} bytes"
            )));
        }
        digest.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
    }
    file.flush()?;
    Ok(FetchInfo {
        sha256: super::signature::hex(&digest.finalize()),
        size: total,
        final_url,
    })
}

/// Fetches a small catalog into memory (bounded by `max_bytes`).
pub fn fetch_bounded(url: &str, max_bytes: u64) -> Result<Vec<u8>> {
    validate_catalog_url(url)?;
    let response = agent()
        .get(url)
        .call()
        .map_err(|error| RiceKitError::System(format!("HTTP request failed: {error}")))?;
    if response.status() < 200 || response.status() >= 300 {
        return Err(RiceKitError::System(format!(
            "HTTP status {}",
            response.status()
        )));
    }
    let mut reader = response.into_reader().take(max_bytes + 1);
    let mut output = Vec::new();
    reader.read_to_end(&mut output)?;
    if output.len() as u64 > max_bytes {
        return Err(RiceKitError::Validation(
            "remote response exceeds size limit".to_string(),
        ));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_urls() {
        assert!(validate_catalog_url("http://example.org/index.toml").is_err());
        assert!(validate_catalog_url("https://user:pass@example.org/index.toml").is_err());
        assert!(validate_catalog_url("file:///etc/passwd").is_err());
        assert!(validate_catalog_url("https://example.org/index.toml").is_ok());
    }
}
