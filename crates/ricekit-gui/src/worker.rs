// SPDX-License-Identifier: GPL-3.0-or-later
//! Background operations. GTK widgets are updated only through typed events.

use async_channel::Sender;
use ricekit::core::{backup, recovery, rollback, state, transaction, LibraryLock};
use ricekit::dependencies::{resolver as dep_resolver, Dependencies};
use ricekit::library::Library;
use ricekit::remote::{self, resolver as remote_resolver, Remote};
use ricekit::rotation;
use ricekit::system::filesystem::RicekitPaths;
use std::path::PathBuf;
use std::thread;

#[derive(Debug, Clone)]
pub enum Msg {
    Stage(String),
    Done(String),
    Error(String),
    Refresh,
}

fn send(sender: &Sender<Msg>, message: Msg) {
    let _ = sender.send_blocking(message);
}

pub fn spawn_verify(paths: RicekitPaths, spec: String, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Verifying package".into()));
        let library = Library::open(&paths);
        match library.verify(&spec) {
            Ok(report) if report.issues.is_empty() => send(
                &sender,
                Msg::Done(format!("Integrity verified: {} files", report.files)),
            ),
            Ok(report) => send(
                &sender,
                Msg::Error(format!(
                    "Integrity check failed: {}",
                    report.issues.join(", ")
                )),
            ),
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_import(paths: RicekitPaths, source: PathBuf, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Validating package".into()));
        let library = Library::open(&paths);
        match library.import(&source, false) {
            Ok(outcome) => {
                send(&sender, Msg::Stage("Package integrity verified".into()));
                send(
                    &sender,
                    Msg::Done(format!(
                        "Imported {}@{} ({} files)",
                        outcome.id, outcome.version, outcome.files
                    )),
                );
                send(&sender, Msg::Refresh);
            }
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_export(paths: RicekitPaths, spec: String, destination: PathBuf, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Verifying package".into()));
        let library = Library::open(&paths);
        match library.export(&spec, &destination) {
            Ok(files) => send(&sender, Msg::Done(format!("Exported {files} file(s)"))),
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_apply(paths: RicekitPaths, spec: String, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Validating package".into()));
        let library = Library::open(&paths);
        let resolved = match library.resolve(&spec) {
            Ok(resolved) => resolved,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
        send(&sender, Msg::Stage("Checking dependencies".into()));
        let prepared = match ricekit::core::apply::prepare_apply(&resolved.root, &paths) {
            Ok(prepared) => prepared,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
        send(&sender, Msg::Stage("Preparing backup".into()));
        send(&sender, Msg::Stage("Applying configuration".into()));
        send(&sender, Msg::Stage("Activating components".into()));
        send(&sender, Msg::Stage("Verifying changes".into()));
        match ricekit::core::apply::execute_apply(&prepared, &paths) {
            Ok(outcome) => {
                send(&sender, Msg::Stage("Committing transaction".into()));
                send(
                    &sender,
                    Msg::Done(format!(
                        "Applied {} successfully. Backup: {}",
                        outcome.rice_id, outcome.backup_id
                    )),
                );
                send(&sender, Msg::Refresh);
            }
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_rollback(paths: RicekitPaths, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Preparing rollback".into()));
        match rollback::rollback(&paths, None) {
            Ok(outcome) => {
                send(
                    &sender,
                    Msg::Done(format!(
                        "Restored backup {}. {} restored, {} removed",
                        outcome.backup_id, outcome.restored, outcome.removed
                    )),
                );
                send(&sender, Msg::Refresh);
            }
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_recover(paths: RicekitPaths, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Inspecting transactions".into()));
        let mut messages = Vec::new();
        match recovery::recover_all(&paths, false) {
            Ok(items) => {
                for item in items {
                    messages.push(format!(
                        "{}: {:?}",
                        item.transaction_id, item.actions_executed
                    ));
                }
            }
            Err(error) => messages.push(error.to_string()),
        }
        match rotation::recovery::recover(&paths, false) {
            Ok(items) => messages.extend(items),
            Err(error) => messages.push(error.to_string()),
        }
        if messages.is_empty() {
            send(&sender, Msg::Done("No pending recovery operations.".into()));
        } else {
            send(&sender, Msg::Done(messages.join(" | ")));
        }
        send(&sender, Msg::Refresh);
    });
}

pub fn spawn_sync(paths: RicekitPaths, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Downloading catalogs".into()));
        let remote = Remote::open(&paths);
        match remote.sync(None) {
            Ok(outcomes) => {
                let text = outcomes
                    .iter()
                    .map(|item| format!("{}: {}", item.repository, item.status))
                    .collect::<Vec<_>>()
                    .join(", ");
                send(&sender, Msg::Done(format!("Synchronized: {text}")));
            }
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
        send(&sender, Msg::Refresh);
    });
}

pub fn spawn_download(paths: RicekitPaths, spec: String, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Resolving remote package".into()));
        let reference = match remote_resolver::parse_ref(&spec) {
            Ok(reference) => reference,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
        send(
            &sender,
            Msg::Stage("Downloading and verifying archive".into()),
        );
        let remote = Remote::open(&paths);
        match remote.download(&reference, false) {
            Ok(outcome) => {
                send(
                    &sender,
                    Msg::Done(format!("Imported {}/{}", outcome.repository, outcome.id)),
                );
                send(&sender, Msg::Refresh);
            }
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_dependency_check(paths: RicekitPaths, spec: String, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Checking dependencies".into()));
        let library = Library::open(&paths);
        let info = match library.info(&spec) {
            Ok((_, manifest)) => {
                let deps = match Dependencies::open(&paths) {
                    Ok(deps) => deps,
                    Err(error) => return send(&sender, Msg::Error(error.to_string())),
                };
                let backend = match deps.backend() {
                    Ok(backend) => backend,
                    Err(error) => return send(&sender, Msg::Error(error.to_string())),
                };
                match dep_resolver::resolve(backend.as_ref(), &manifest) {
                    Ok(report) => format!(
                        "Required {}/{}; optional {}/{}; {}",
                        report.required_satisfied,
                        report.required.len(),
                        report.optional_satisfied,
                        report.optional.len(),
                        report.status
                    ),
                    Err(error) => error.to_string(),
                }
            }
            Err(error) => error.to_string(),
        };
        send(&sender, Msg::Done(info));
    });
}

pub fn spawn_diagnostics(paths: RicekitPaths, sender: Sender<Msg>) {
    thread::spawn(move || {
        send(&sender, Msg::Stage("Running diagnostics".into()));
        match ricekit::system::doctor(&paths) {
            Ok(report) => send(
                &sender,
                Msg::Done(format!(
                    "System {}: {} checks",
                    if report.ready { "ready" } else { "not ready" },
                    report.diagnostics.len()
                )),
            ),
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn snapshot_status(paths: &RicekitPaths) -> String {
    match state::load(paths).ok().and_then(|state| state.active) {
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

pub fn repo_add(paths: &RicekitPaths, id: &str, url: &str) -> ricekit::error::Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut repositories = remote::repository::Repositories::load(paths)?;
    repositories.add(remote::repository::RepositoryRecord {
        id: id.to_string(),
        name: id.to_string(),
        url: url.to_string(),
        enabled: true,
        priority: 100,
        signature_required: true,
        trusted_key: None,
        last_sync: None,
        last_error: None,
    })?;
    repositories.save(paths)
}

pub fn repo_toggle(paths: &RicekitPaths, id: &str, enabled: bool) -> ricekit::error::Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut repositories = remote::repository::Repositories::load(paths)?;
    let record = repositories.find_mut(id).ok_or_else(|| {
        ricekit::error::RiceKitError::Validation(format!("repository not found: {id}"))
    })?;
    record.enabled = enabled;
    repositories.save(paths)
}

pub fn trust_add(
    paths: &RicekitPaths,
    repo: &str,
    material: &str,
) -> ricekit::error::Result<String> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut store = remote::trust::TrustStore::load(paths)?;
    let key = store.add(material, repo)?;
    store.save(paths)?;
    Ok(format!("{} {}", key.id, key.fingerprint))
}

pub fn trust_remove(paths: &RicekitPaths, id: &str) -> ricekit::error::Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut store = remote::trust::TrustStore::load(paths)?;
    store.remove(id);
    store.save(paths)
}
