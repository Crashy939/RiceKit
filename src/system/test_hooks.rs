// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-only instrumentation points (VERIFY-002).
//!
//! Hooks are compiled only in debug/test builds. The release binary has no
//! hook code and cannot be paused by environment variables. A rice manifest
//! can never activate a hook: only the process environment can.

#[cfg(debug_assertions)]
use std::fs;
#[cfg(debug_assertions)]
use std::path::Path;
#[cfg(debug_assertions)]
use std::thread;
#[cfg(debug_assertions)]
use std::time::{Duration, Instant};

/// Waits at `point` when `RICEKIT_TEST_HOOK` matches it.
///
/// The test harness creates the env var `RICEKIT_TEST_HOOK_FILE`; this
/// function writes a ready marker and waits for `<file>.release`. A timeout
/// prevents a forgotten harness from hanging the process forever.
#[cfg(debug_assertions)]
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
#[cfg(debug_assertions)]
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

#[cfg(debug_assertions)]
fn wait_with_marker(path: &Path, label: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, label);
    let release = path.with_extension("release");
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if release.exists() {
            return;
        }
        thread::sleep(Duration::from_millis(2));
    }
    tracing::warn!(point = label, "test hook timed out; continuing");
}

#[cfg(not(debug_assertions))]
pub fn wait_at(_point: &str) {}

#[cfg(not(debug_assertions))]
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
