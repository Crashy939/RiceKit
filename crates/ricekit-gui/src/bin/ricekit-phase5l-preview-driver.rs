// SPDX-License-Identifier: GPL-3.0-or-later
//! Private Gate C integration driver for the production preview worker.
//!
//! This binary is available only with the `integration-test` feature and is
//! never part of ordinary RiceKit artifacts. It calls the same public decode
//! path used by the GUI, including its helper deadline and process-group
//! cancellation.

use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

fn main() {
    let mut arguments = std::env::args_os();
    let _program = arguments.next();
    let mode = arguments
        .next()
        .unwrap_or_else(|| "deadline".into())
        .to_string_lossy()
        .into_owned();
    let path = arguments
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| "/tmp/ricekit-phase5l-preview.png".into());

    let cancelled = Arc::new(AtomicBool::new(false));
    let cancel_after_ms = arguments
        .next()
        .and_then(|value| value.to_str()?.parse::<u64>().ok())
        .unwrap_or(1_000);
    if mode == "cancel" {
        let trigger = Arc::clone(&cancelled);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(cancel_after_ms));
            trigger.store(true, Ordering::SeqCst);
        });
    }

    let started = Instant::now();
    let result = ricekit_gui::preview::decode(&path, cancelled);
    println!(
        "mode={} elapsed_ms={} result={result:?}",
        mode,
        started.elapsed().as_millis()
    );
    if result.is_ok() {
        std::process::exit(0);
    }
}
