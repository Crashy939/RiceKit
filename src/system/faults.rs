// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic fault points for dedicated integration-test builds.
//!
//! Ordinary release builds compile every function here to a no-op. Faults are
//! requested only through the process environment of a test harness; neither
//! a rice manifest nor user configuration can activate them.

use crate::error::Result;
#[cfg(feature = "integration-test")]
use crate::error::RiceKitError;
#[cfg(feature = "integration-test")]
use std::path::Path;

#[cfg(feature = "integration-test")]
fn configured(point: &str) -> Option<(String, String)> {
    let requested = std::env::var("RICEKIT_TEST_FAULT").ok()?;
    if requested != point {
        return None;
    }
    let file = std::env::var("RICEKIT_TEST_FAULT_FILE").ok()?;
    let done = format!("{file}.done");
    if Path::new(&done).exists() {
        // One-shot: recovery and subsequent operations are never faulted.
        return None;
    }
    Some((file, done))
}

#[cfg(feature = "integration-test")]
fn reach(point: &str) -> Option<Result<()>> {
    let (file, done) = configured(point)?;
    if let Some(parent) = Path::new(&file).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&file, point);
    let mode = std::env::var("RICEKIT_TEST_FAULT_MODE").unwrap_or_else(|_| "pause".into());
    let release = format!("{file}.release");
    let timeout_seconds = std::env::var("RICEKIT_TEST_FAULT_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| (1..=300).contains(value))
        .unwrap_or(20);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_seconds);
    while !Path::new(&release).exists() && std::time::Instant::now() < deadline {
        if mode == "kill" {
            std::process::abort();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = std::fs::write(&done, point);
    if mode == "error" {
        Some(Err(RiceKitError::Apply(format!(
            "injected fault at {point}"
        ))))
    } else {
        Some(Ok(()))
    }
}

/// Pauses at a fault point and optionally returns an injected error.
pub fn fault(point: &str) -> Result<()> {
    #[cfg(feature = "integration-test")]
    if let Some(result) = reach(point) {
        return result;
    }
    let _ = point;
    Ok(())
}

/// Records that a fault point was reached without changing control flow.
pub fn reached(point: &str) {
    #[cfg(feature = "integration-test")]
    if let Some((file, done)) = configured(point) {
        let _ = std::fs::write(&file, point);
        let _ = std::fs::write(&done, point);
    }
    let _ = point;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faults_are_noops_without_configuration() {
        // No RICEKIT_TEST_FAULT is set by the test runner.
        assert!(fault("BEFORE_TRANSACTION_COMMIT").is_ok());
        reached("BEFORE_TRANSACTION_COMMIT");
    }
}
