// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-only instrumentation points (VERIFY-002).
//!
//! Hooks are compiled only in debug/test builds. The release binary has no
//! hook code and cannot be paused by environment variables. A rice manifest
//! can never activate a hook: only the process environment can.

#[cfg(any(debug_assertions, feature = "integration-test"))]
use std::fs;
#[cfg(any(debug_assertions, feature = "integration-test"))]
use std::path::Path;
#[cfg(any(debug_assertions, feature = "integration-test"))]
use std::thread;
#[cfg(any(debug_assertions, feature = "integration-test"))]
use std::time::{Duration, Instant};

/// Waits at `point` when `RICEKIT_TEST_HOOK` matches it.
///
/// The test harness creates the env var `RICEKIT_TEST_HOOK_FILE`; this
/// function writes a ready marker and waits for `<file>.release`. A timeout
/// prevents a forgotten harness from hanging the process forever.
#[cfg(any(debug_assertions, feature = "integration-test"))]
pub fn wait_at(point: &str) {
    let Ok(expected) = std::env::var("RICEKIT_TEST_HOOK") else {
        return;
    };
    if expected != point {
        return;
    }
    let Some(path) = std::env::var_os("RICEKIT_TEST_HOOK_FILE") else {
        return;
    };
    wait_with_marker(Path::new(&path), point);
}

/// Waits at a numbered operation (used for batch-recovery tests).
#[cfg(any(debug_assertions, feature = "integration-test"))]
pub fn wait_at_operation(point: &str, index: usize) {
    let Ok(expected) = std::env::var("RICEKIT_TEST_HOOK_OP") else {
        return;
    };
    if expected != index.to_string() {
        return;
    }
    let Some(path) = std::env::var_os("RICEKIT_TEST_HOOK_FILE") else {
        return;
    };
    wait_with_marker(Path::new(&path), &format!("{point}:{index}"));
}

#[cfg(any(debug_assertions, feature = "integration-test"))]
fn wait_with_marker(path: &Path, label: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, label);
    let release = path.with_extension("release");
    // Manual graphical validation may need longer than the historical
    // coordinator window.  This remains debug/integration-only; ordinary
    // release binaries do not compile the waiting hook.
    let timeout_secs = std::env::var("RICEKIT_TEST_HOOK_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(10);
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    while Instant::now() < deadline {
        let released = if let Ok(expected) = std::env::var("RICEKIT_TEST_HOOK_RELEASE_CONTENT") {
            fs::read_to_string(&release)
                .map(|contents| contents.trim().starts_with(&expected))
                .unwrap_or(false)
        } else {
            release.exists()
        };
        if released {
            return;
        }
        thread::sleep(Duration::from_millis(2));
    }
    tracing::warn!(point = label, "test hook timed out; continuing");
}

/// Appends an integration-only timing marker when the harness provides a
/// destination.  Ordinary release builds compile this to a no-op.
#[cfg(any(debug_assertions, feature = "integration-test"))]
pub fn record_timing(stage: &str, value: usize) {
    let Some(path) = std::env::var_os("RICEKIT_TEST_TIMING_FILE") else {
        return;
    };
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros();
    if let Some(parent) = Path::new(&path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    use std::io::Write;
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{timestamp}\t{stage}\t{value}");
    }
}

#[cfg(not(any(debug_assertions, feature = "integration-test")))]
pub fn record_timing(_stage: &str, _value: usize) {}

#[cfg(not(any(debug_assertions, feature = "integration-test")))]
pub fn wait_at(_point: &str) {}

#[cfg(not(any(debug_assertions, feature = "integration-test")))]
pub fn wait_at_operation(_point: &str, _index: usize) {}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;

    #[test]
    fn hooks_are_noops_without_environment() {
        // No env vars are set by the test runner for these names.
        std::env::remove_var("RICEKIT_TEST_HOOK");
        std::env::remove_var("RICEKIT_TEST_HOOK_OP");
        wait_at("anything");
        wait_at_operation("anything", 1);
    }
}
