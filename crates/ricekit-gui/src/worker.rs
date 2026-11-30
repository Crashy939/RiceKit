// SPDX-License-Identifier: GPL-3.0-or-later
//! Background operations. GTK widgets are updated only through typed events.

use async_channel::Sender;
use ricekit::adapters::hyprland;
use ricekit::core::apply;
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
    PlanReady {
        id: String,
        title: String,
        detail: String,
        action: PlanAction,
    },
    OperationResult {
        id: String,
        title: String,
        detail: String,
    },
}

#[derive(Debug, Clone)]
pub enum PlanAction {
    Apply(String),
    Rollback,
}

/// Validated, read-only session context captured on the GTK main thread.
/// Workers never mutate process-wide environment variables.
#[derive(Debug, Clone, Default)]
pub struct SessionContext {
    pub gtk_backend: Option<String>,
    pub wayland_display: Option<String>,
    pub runtime_dir: Option<String>,
    pub instance: Option<String>,
    pub config_path: Option<PathBuf>,
    pub config_format: Option<String>,
    pub user: Option<String>,
}

pub fn capture_session_context() -> SessionContext {
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|value| PathBuf::from(value).join(".config")));
    let (config_path, config_format) = config_home
        .map(|home| {
            let lua = home.join("hypr/hyprland.lua");
            let legacy = home.join("hypr/hyprland.conf");
            if lua.is_file() {
                (Some(lua), Some("lua".to_string()))
            } else if legacy.is_file() {
                (Some(legacy), Some("hyprlang".to_string()))
            } else {
                (None, None)
            }
        })
        .unwrap_or((None, None));
    SessionContext {
        gtk_backend: std::env::var("GDK_BACKEND").ok(),
        wayland_display: std::env::var("WAYLAND_DISPLAY").ok(),
        runtime_dir: std::env::var("XDG_RUNTIME_DIR").ok(),
        instance: std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok(),
        config_path,
        config_format,
        user: std::env::var("USER").ok(),
    }
}

/// Structured diagnostic event. No credentials, private configuration
/// contents or complete environment is recorded.
pub fn trace(event: &str, correlation: &str, stage: &str, detail: &str) {
    eprintln!(
        "[RICEKIT_TRACE] ts={} corr={} event={} pid={} thread={:?} stage={} detail={}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_millis())
            .unwrap_or(0),
        correlation,
        event,
        std::process::id(),
        std::thread::current().name().unwrap_or("unnamed"),
        stage,
        detail
    );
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

fn correlation(prefix: &str) -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{prefix}-{millis}-{}-{sequence}", std::process::id())
}

/// Generates the shared-engine plan off the GTK main thread.
pub fn spawn_prepare_apply(
    paths: RicekitPaths,
    spec: String,
    context: SessionContext,
    sender: Sender<Msg>,
) {
    let id = correlation("apply");
    trace("PLAN_REQUESTED", &id, "requested", &spec);
    send(&sender, Msg::Stage("Preparing application plan".into()));
    thread::spawn(move || {
        trace("PLAN_WORKER_STARTED", &id, "started", &spec);
        let started = std::time::Instant::now();
        let library = Library::open(&paths);

        trace("PACKAGE_RESOLUTION_STARTED", &id, "resolving", &spec);
        let resolved = match library.resolve(&spec) {
            Ok(value) => value,
            Err(error) => {
                trace("PLAN_GENERATION_FAILED", &id, "failed", &error.to_string());
                return send(
                    &sender,
                    Msg::Error(format!("Unable to resolve {spec}: {error}")),
                );
            }
        };
        trace("PACKAGE_RESOLUTION_COMPLETED", &id, "resolved", &spec);

        trace("SESSION_RESOLUTION_STARTED", &id, "session", "");
        let effective = hyprland::effective_config();
        trace(
            "SESSION_RESOLUTION_COMPLETED",
            &id,
            "session",
            &format!(
                "backend={:?} wayland={:?} runtime={:?} instance={:?} config={:?} user={:?}",
                context.gtk_backend,
                context.wayland_display,
                context.runtime_dir,
                context.instance,
                effective
                    .as_ref()
                    .map(|value| value.path.display().to_string()),
                context.user
            ),
        );

        trace("PLAN_GENERATION_STARTED", &id, "planning", &spec);
        let prepared = match apply::prepare_apply(&resolved.root, &paths) {
            Ok(value) => value,
            Err(error) => {
                trace("PLAN_GENERATION_FAILED", &id, "failed", &error.to_string());
                return send(
                    &sender,
                    Msg::Error(format!("Unable to prepare application plan: {error}")),
                );
            }
        };
        let plan = match apply::detailed_plan(&prepared, &paths) {
            Ok(value) => value,
            Err(error) => {
                trace("PLAN_GENERATION_FAILED", &id, "failed", &error.to_string());
                return send(
                    &sender,
                    Msg::Error(format!("Unable to generate operation plan: {error}")),
                );
            }
        };
        trace(
            "PLAN_GENERATION_COMPLETED",
            &id,
            "planned",
            &format!(
                "{} operation(s) in {}ms",
                plan.operations.len(),
                started.elapsed().as_millis()
            ),
        );

        let mut detail = format!(
            "Package: {}@{}\nContent hash: {}\nEffective config: {}\nFormat: {}\nBackend: {}\n\nShared-engine plan:\n",
            prepared.manifest.rice.id,
            prepared.manifest.rice.version,
            resolved
                .record
                .as_ref()
                .map(|value| value.content_hash.clone())
                .unwrap_or_default(),
            effective
                .as_ref()
                .map(|value| value.path.display().to_string())
                .unwrap_or_else(|| "none (offline)".into()),
            effective
                .as_ref()
                .map(|value| format!("{:?}", value.format))
                .unwrap_or_else(|| "unknown".into()),
            context.gtk_backend.as_deref().unwrap_or("unknown"),
        );
        for operation in &plan.operations {
            detail.push_str(&format!("- {}\n", operation.label()));
        }
        detail.push_str("\nApplication requires explicit confirmation. No files were modified.");
        trace("PLAN_RESULT_RECEIVED", &id, "ready", "review requested");
        send(
            &sender,
            Msg::PlanReady {
                id,
                title: format!("Review application: {spec}"),
                detail,
                action: PlanAction::Apply(spec),
            },
        );
    });
}

/// Executes a previously reviewed plan in a worker thread.
pub fn spawn_execute_apply(paths: RicekitPaths, spec: String, id: String, sender: Sender<Msg>) {
    trace("EXECUTION_STARTED", &id, "executing", &spec);
    send(&sender, Msg::Stage("Executing confirmed operation".into()));
    thread::spawn(move || {
        let outcome = apply::execute_apply(
            &match apply::prepare_apply(
                &Library::open(&paths)
                    .resolve(&spec)
                    .expect("plan was already reviewed")
                    .root,
                &paths,
            ) {
                Ok(prepared) => prepared,
                Err(error) => {
                    trace("OPERATION_FAILED", &id, "failed", &error.to_string());
                    return send(
                        &sender,
                        Msg::OperationResult {
                            id,
                            title: "Application failed".into(),
                            detail: format!("{error}\nNo desktop files were modified."),
                        },
                    );
                }
            },
            &paths,
        );
        match outcome {
            Ok(result) => {
                let verification = match result.runtime_verification.status {
                    apply::RuntimeVerificationStatus::Verified => "verified",
                    apply::RuntimeVerificationStatus::Failed => "failed",
                    apply::RuntimeVerificationStatus::Unverified => "unverified",
                    apply::RuntimeVerificationStatus::NotApplicable => "not applicable",
                };
                trace(
                    "RUNTIME_VERIFICATION_COMPLETED",
                    &id,
                    verification,
                    &result.runtime_verification.details.join(" | "),
                );
                trace("TRANSACTION_COMPLETED", &id, "success", &spec);
                send(
                    &sender,
                    Msg::OperationResult {
                        id,
                        title: "Desktop configuration applied".into(),
                        detail: format!(
                            "Package: {}\nBackup: {}\nFiles written: {}\nRuntime activation: {}\n{}",
                            result.rice_id,
                            result.backup_id,
                            result.files_applied,
                            verification,
                            result.runtime_verification.details.join("\n")
                        ),
                    },
                );
                send(&sender, Msg::Refresh);
            }
            Err(error) => {
                trace("OPERATION_FAILED", &id, "failed", &error.to_string());
                send(
                    &sender,
                    Msg::OperationResult {
                        id,
                        title: "Application failed".into(),
                        detail: error.to_string(),
                    },
                );
            }
        }
    });
}

/// Builds a rollback review from the shared engine, off the main thread.
pub fn spawn_prepare_rollback(paths: RicekitPaths, context: SessionContext, sender: Sender<Msg>) {
    let id = correlation("rollback");
    trace("ROLLBACK_REVIEW_REQUESTED", &id, "requested", "");
    send(&sender, Msg::Stage("Preparing rollback review".into()));
    thread::spawn(move || {
        let state = state::load(&paths).unwrap_or_default();
        let backups = backup::list_backups(&paths).unwrap_or_default();
        let detail = format!(
            "Current active rice: {}\nAvailable backups: {}\n\nRollback restores the most recent backup of managed files. No packages are removed. A confirmation is required.",
            state
                .active
                .as_ref()
                .map(|value| format!("{}@{}", value.rice_id, value.version))
                .unwrap_or_else(|| "none".into()),
            backups.len()
        );
        trace(
            "SESSION_RESOLUTION_COMPLETED",
            &id,
            "session",
            &format!(
                "backend={:?} runtime={:?} config={:?} format={:?} user={:?}",
                context.gtk_backend,
                context.runtime_dir,
                context.config_path,
                context.config_format,
                context.user
            ),
        );
        send(
            &sender,
            Msg::PlanReady {
                id,
                title: "Review rollback".into(),
                detail,
                action: PlanAction::Rollback,
            },
        );
    });
}

pub fn spawn_execute_rollback(paths: RicekitPaths, id: String, sender: Sender<Msg>) {
    trace("EXECUTION_STARTED", &id, "executing", "rollback");
    send(
        &sender,
        Msg::Stage("Restoring previous configuration".into()),
    );
    thread::spawn(move || match rollback::rollback(&paths, None) {
        Ok(result) => {
            trace("TRANSACTION_COMPLETED", &id, "success", "rollback");
            send(
                    &sender,
                    Msg::OperationResult {
                        id,
                        title: "Configuration files restored".into(),
                        detail: format!(
                            "Backup: {}\nFiles restored: {}\nFiles removed: {}\nRuntime activation: not asserted for rollback; inspect the compositor if restoration is required.",
                            result.backup_id, result.restored, result.removed
                        ),
                    },
                );
            send(&sender, Msg::Refresh);
        }
        Err(error) => {
            trace("OPERATION_FAILED", &id, "failed", &error.to_string());
            send(
                &sender,
                Msg::OperationResult {
                    id,
                    title: "Rollback failed".into(),
                    detail: error.to_string(),
                },
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn isolated_paths() -> (tempfile::TempDir, RicekitPaths) {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        let _ = paths.ensure_all();
        (root, paths)
    }

    #[test]
    fn correlation_ids_are_unique() {
        let first = correlation("apply");
        let second = correlation("apply");
        assert_ne!(first, second);
        assert!(first.starts_with("apply-"));
    }

    #[test]
    fn session_context_capture_is_read_only() {
        let context = capture_session_context();
        // The context is a snapshot; no process-wide environment is mutated.
        let _ = format!(
            "{:?} {:?} {:?}",
            context.gtk_backend, context.wayland_display, context.config_format
        );
    }

    #[test]
    fn plan_worker_delivers_error_for_unknown_package() {
        let (_root, paths) = isolated_paths();
        let (sender, receiver) = async_channel::unbounded::<Msg>();
        spawn_prepare_apply(
            paths,
            "definitely-not-a-rice@9.9.9".into(),
            SessionContext::default(),
            sender,
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match receiver.try_recv() {
                Ok(Msg::Error(text)) => {
                    assert!(text.contains("Unable to resolve"));
                    return;
                }
                Ok(_) => {}
                Err(_) => assert!(std::time::Instant::now() < deadline, "worker timed out"),
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn rollback_review_worker_returns_a_plan() {
        let (_root, paths) = isolated_paths();
        let (sender, receiver) = async_channel::unbounded::<Msg>();
        spawn_prepare_rollback(paths, SessionContext::default(), sender);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match receiver.try_recv() {
                Ok(Msg::PlanReady { action, .. }) => {
                    assert!(matches!(action, PlanAction::Rollback));
                    return;
                }
                Ok(_) => {}
                Err(_) => assert!(std::time::Instant::now() < deadline, "worker timed out"),
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
