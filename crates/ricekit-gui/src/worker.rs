// SPDX-License-Identifier: GPL-3.0-or-later
//! Background operation workers. GTK widgets are updated only through events.

use async_channel::Sender;
use ricekit::core::{backup, state, transaction};
use ricekit::library::Library;
use ricekit::system::filesystem::RicekitPaths;
use std::path::PathBuf;
use std::thread;

#[derive(Debug, Clone)]
pub enum Msg {
    Stage(String),
    Done(String),
    Error(String),
}

pub fn spawn_verify(paths: RicekitPaths, spec: String, sender: Sender<Msg>) {
    thread::spawn(move || {
        let _ = sender.send_blocking(Msg::Stage("Verifying package".into()));
        let library = Library::open(&paths);
        match library.verify(&spec) {
            Ok(report) if report.issues.is_empty() => {
                let _ = sender.send_blocking(Msg::Done(format!(
                    "Integrity verified: {} files",
                    report.files
                )));
            }
            Ok(report) => {
                let _ = sender.send_blocking(Msg::Error(format!(
                    "Integrity check failed: {}",
                    report.issues.join(", ")
                )));
            }
            Err(error) => {
                let _ = sender.send_blocking(Msg::Error(error.to_string()));
            }
        }
    });
}

pub fn spawn_import(paths: RicekitPaths, source: PathBuf, sender: Sender<Msg>) {
    thread::spawn(move || {
        let _ = sender.send_blocking(Msg::Stage("Validating package".into()));
        let library = Library::open(&paths);
        match library.import(&source, false) {
            Ok(outcome) => {
                let _ = sender.send_blocking(Msg::Stage("Package integrity verified".into()));
                let _ = sender.send_blocking(Msg::Done(format!(
                    "Imported {}@{} ({} files)",
                    outcome.id, outcome.version, outcome.files
                )));
            }
            Err(error) => {
                let _ = sender.send_blocking(Msg::Error(error.to_string()));
            }
        }
    });
}

pub fn spawn_apply(paths: RicekitPaths, spec: String, sender: Sender<Msg>) {
    thread::spawn(move || {
        let _ = sender.send_blocking(Msg::Stage("Validating package".into()));
        let library = Library::open(&paths);
        let resolved = match library.resolve(&spec) {
            Ok(resolved) => resolved,
            Err(error) => {
                let _ = sender.send_blocking(Msg::Error(error.to_string()));
                return;
            }
        };
        let _ = sender.send_blocking(Msg::Stage("Checking dependencies".into()));
        let prepared = match ricekit::core::apply::prepare_apply(&resolved.root, &paths) {
            Ok(prepared) => prepared,
            Err(error) => {
                let _ = sender.send_blocking(Msg::Error(error.to_string()));
                return;
            }
        };
        let _ = sender.send_blocking(Msg::Stage("Preparing backup".into()));
        let _ = sender.send_blocking(Msg::Stage("Applying configuration".into()));
        let _ = sender.send_blocking(Msg::Stage("Activating components".into()));
        let _ = sender.send_blocking(Msg::Stage("Verifying changes".into()));
        match ricekit::core::apply::execute_apply(&prepared, &paths) {
            Ok(outcome) => {
                let _ = sender.send_blocking(Msg::Stage("Committing transaction".into()));
                let _ = sender.send_blocking(Msg::Done(format!(
                    "Applied {} successfully. Backup: {}",
                    outcome.rice_id, outcome.backup_id
                )));
            }
            Err(error) => {
                let _ = sender.send_blocking(Msg::Error(error.to_string()));
            }
        }
    });
}

pub fn spawn_diagnostics(paths: RicekitPaths, sender: Sender<Msg>) {
    thread::spawn(move || {
        let _ = sender.send_blocking(Msg::Stage("Running diagnostics".into()));
        match ricekit::system::doctor(&paths) {
            Ok(report) => {
                let ready = if report.ready { "ready" } else { "not ready" };
                let _ = sender.send_blocking(Msg::Done(format!(
                    "System {ready}: {} checks",
                    report.diagnostics.len()
                )));
            }
            Err(error) => {
                let _ = sender.send_blocking(Msg::Error(error.to_string()));
            }
        }
    });
}

pub fn snapshot_status(paths: &RicekitPaths) -> String {
    let current = state::load(paths).ok().and_then(|state| state.active);
    match current {
        Some(active) => format!("Active: {} {}", active.rice_id, active.version),
        None => "No active rice.".to_string(),
    }
}

pub fn pending_transactions(paths: &RicekitPaths) -> usize {
    transaction::pending(paths)
        .map(|items| items.len())
        .unwrap_or(0)
}

pub fn backup_count(paths: &RicekitPaths) -> usize {
    backup::list_backups(paths)
        .map(|items| items.len())
        .unwrap_or(0)
}
