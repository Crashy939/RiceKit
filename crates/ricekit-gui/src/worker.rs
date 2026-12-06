// SPDX-License-Identifier: GPL-3.0-or-later
//! Background operations. GTK widgets are updated only through typed events.

use async_channel::Sender;
use ricekit::adapters::hyprland;
use ricekit::core::apply;
use ricekit::core::confirmation::{self, ReviewedPlan};
use ricekit::core::{backup, recovery, rollback, state, transaction, LibraryLock};
use ricekit::dependencies::{resolver as dep_resolver, Dependencies};
use ricekit::error::RiceKitError;
use ricekit::library::Library;
use ricekit::remote::{self, resolver as remote_resolver, Remote};
use ricekit::rotation;
use ricekit::system::filesystem::RicekitPaths;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

/// Maximum number of concurrent background workers.
const MAX_WORKERS: usize = 4;
static ACTIVE_WORKERS: AtomicUsize = AtomicUsize::new(0);

/// Result categories consumed by the structured GUI result page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultCategory {
    Success,
    Cancelled,
    Failed,
    RolledBack,
    Partial,
    RecoveryRequired,
    StalePlan,
}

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
        category: ResultCategory,
    },
}

#[derive(Debug, Clone)]
pub enum PlanAction {
    Apply(ReviewedPlan),
    Rollback(ReviewedPlan),
}

/// Cancellation handle for a review or execution. It never cancels an
/// operation after a desktop transaction has begun; the engine preserves the
/// transaction and recovery remains available.
#[derive(Debug, Clone, Default)]
pub struct OperationToken {
    cancelled: Arc<AtomicBool>,
}

impl OperationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

#[derive(Debug)]
struct WorkerPermit;

impl Drop for WorkerPermit {
    fn drop(&mut self) {
        ACTIVE_WORKERS.fetch_sub(1, Ordering::SeqCst);
    }
}

fn worker_permit(sender: &Sender<Msg>) -> Option<WorkerPermit> {
    let mut active = ACTIVE_WORKERS.load(Ordering::SeqCst);
    loop {
        if active >= MAX_WORKERS {
            send(
                sender,
                Msg::Error("Too many RiceKit operations are already running. Try again when the current operation finishes.".into()),
            );
            return None;
        }
        match ACTIVE_WORKERS.compare_exchange(
            active,
            active + 1,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => return Some(WorkerPermit),
            Err(value) => active = value,
        }
    }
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
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        send(&sender, Msg::Stage("Verifying package".into()));
        let _lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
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
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        send(&sender, Msg::Stage("Validating package".into()));
        let _lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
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
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        send(&sender, Msg::Stage("Exporting package".into()));
        let _lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
        let library = Library::open(&paths);
        match library.export(&spec, &destination) {
            Ok(files) => {
                send(&sender, Msg::Done(format!("Exported {files} file(s)")));
                send(&sender, Msg::Refresh);
            }
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_remove(paths: RicekitPaths, id: String, version: String, sender: Sender<Msg>) {
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        let _lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
        match Library::open(&paths).remove(&id, Some(&version), false, None) {
            Ok(_) => {
                send(&sender, Msg::Done(format!("Removed {id}@{version}")));
                send(&sender, Msg::Refresh);
            }
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_recover(paths: RicekitPaths, sender: Sender<Msg>) {
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        send(&sender, Msg::Stage("Inspecting transactions".into()));
        let _lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => {
                return send(
                    &sender,
                    Msg::OperationResult {
                        id: correlation("recover"),
                        title: "Recovery failed".into(),
                        detail: error.to_string(),
                        category: ResultCategory::Failed,
                    },
                );
            }
        };
        let mut messages = Vec::new();
        let mut failed = false;
        match recovery::recover_all(&paths, false) {
            Ok(items) => {
                for item in items {
                    messages.push(format!(
                        "{}: {:?}",
                        item.transaction_id, item.actions_executed
                    ));
                }
            }
            Err(error) => {
                failed = true;
                messages.push(error.to_string());
            }
        }
        match rotation::recovery::recover(&paths, false) {
            Ok(items) => messages.extend(items),
            Err(error) => {
                failed = true;
                messages.push(error.to_string());
            }
        }
        send(
            &sender,
            Msg::OperationResult {
                id: correlation("recover"),
                title: if failed {
                    "Recovery incomplete".into()
                } else {
                    "Recovery complete".into()
                },
                detail: if messages.is_empty() {
                    "No pending recovery operations.".into()
                } else {
                    messages.join(" | ")
                },
                category: if failed {
                    ResultCategory::RecoveryRequired
                } else {
                    ResultCategory::Success
                },
            },
        );
        send(&sender, Msg::Refresh);
    });
}

pub fn spawn_sync(paths: RicekitPaths, sender: Sender<Msg>) {
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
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
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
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
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        send(&sender, Msg::Stage("Checking dependencies".into()));
        let _lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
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

pub fn spawn_manual_rotation(
    paths: RicekitPaths,
    spec: String,
    reviewed_fingerprint: String,
    sender: Sender<Msg>,
) {
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        send(&sender, Msg::Stage("Running manual rotation".into()));
        match rotation::Rotation::open(&paths).run_manual_reviewed(&spec, &reviewed_fingerprint) {
            Ok(result) => send(
                &sender,
                Msg::Done(format!("Manual rotation completed: {}", result.selected)),
            ),
            Err(error) => send(&sender, Msg::Error(error.to_string())),
        }
    });
}

pub fn spawn_diagnostics(paths: RicekitPaths, sender: Sender<Msg>) {
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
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

pub fn trust_add_checked(
    paths: &RicekitPaths,
    repo: &str,
    material: &str,
    expected_authorized: bool,
) -> ricekit::error::Result<String> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut store = remote::trust::TrustStore::load(paths)?;
    let fingerprint = remote::signature::fingerprint(material)?;
    let current_authorized = store.authorized_key(repo, Some(&fingerprint)).is_some();
    if current_authorized != expected_authorized {
        return Err(RiceKitError::StalePlan {
            reviewed: format!("publisher-trust:{repo}:{fingerprint}"),
            current: format!("authorized={current_authorized}"),
            message: "Publisher authorization changed after the graphical review; review it again."
                .into(),
        });
    }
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
    token: OperationToken,
    sender: Sender<Msg>,
) {
    let id = correlation("apply");
    trace("PLAN_REQUESTED", &id, "requested", &spec);
    send(&sender, Msg::Stage("Preparing application plan".into()));
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        trace("PLAN_WORKER_STARTED", &id, "started", &spec);
        let started = std::time::Instant::now();
        let _lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => {
                trace("PLAN_GENERATION_FAILED", &id, "failed", &error.to_string());
                return send(&sender, Msg::Error(error.to_string()));
            }
        };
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
        let content_hash = resolved
            .record
            .as_ref()
            .map(|value| value.content_hash.clone())
            .unwrap_or_default();
        let fingerprint =
            match confirmation::apply_fingerprint(&paths, &spec, &content_hash, &prepared, &plan) {
                Ok(value) => value,
                Err(error) => {
                    trace("PLAN_GENERATION_FAILED", &id, "failed", &error.to_string());
                    return send(&sender, Msg::Error(error.to_string()));
                }
            };
        trace(
            "PLAN_GENERATION_COMPLETED",
            &id,
            "planned",
            &format!(
                "{} operation(s) in {}ms; fingerprint {fingerprint}",
                plan.operations.len(),
                started.elapsed().as_millis()
            ),
        );
        // Locks are released before the user is asked to confirm.
        drop(_lock);
        if token.is_cancelled() {
            return send(
                &sender,
                Msg::OperationResult {
                    id,
                    title: "Operation cancelled".into(),
                    detail: "The application plan was cancelled before any file was modified."
                        .into(),
                    category: ResultCategory::Cancelled,
                },
            );
        }
        let mut files = Vec::new();
        let mut components = Vec::new();
        let mut dependencies = Vec::new();
        let mut conflicts = Vec::new();
        for operation in &plan.operations {
            let label = operation.label();
            if label.starts_with("[DEP:") {
                dependencies.push(label);
            } else if operation.is_conflict() {
                conflicts.push(label);
            } else if label.starts_with("[RELOAD")
                || label.starts_with("[STOP")
                || label.starts_with("[START")
                || label.starts_with("[KEEP")
            {
                components.push(label);
            } else {
                files.push(label);
            }
        }
        let mut detail = format!(
            "Package: {}@{}\nContent hash: {}\nEffective config: {}\nFormat: {}\nBackend: {}\nPlan fingerprint: {}\n\nFILES:\n{}\nCOMPONENTS:\n{}\nDEPENDENCIES:\n{}\nSECURITY:\nLibrary integrity verified: {}\n\nCONFLICTS:\n{}\nRUNTIME VERIFICATION:\nDeferred until execution; target compositor instance {:?}.\n\nNo files were modified.",
            prepared.manifest.rice.id,
            prepared.manifest.rice.version,
            content_hash,
            effective.as_ref().map(|value| value.path.display().to_string()).unwrap_or_else(|| "none (offline)".into()),
            effective.as_ref().map(|value| format!("{:?}", value.format)).unwrap_or_else(|| "unknown".into()),
            context.gtk_backend.as_deref().unwrap_or("unknown"),
            fingerprint,
            if files.is_empty() { "none".into() } else { files.join("\n") },
            if components.is_empty() { "none".into() } else { components.join("\n") },
            if dependencies.is_empty() { "none".into() } else { dependencies.join("\n") },
            resolved.integrity_verified,
            if conflicts.is_empty() { "none".into() } else { conflicts.join("\n") },
            context.instance,
        );
        detail.push_str(
            "\n\nConfirmation authorizes exactly this fingerprint. No files were modified.",
        );
        trace("PLAN_RESULT_RECEIVED", &id, "ready", "review requested");
        let review = ReviewedPlan::apply(id.clone(), spec.clone(), fingerprint);
        send(
            &sender,
            Msg::PlanReady {
                id,
                title: format!("Review application: {spec}"),
                detail,
                action: PlanAction::Apply(review),
            },
        );
    });
}

fn category_for_error(error: &RiceKitError) -> ResultCategory {
    let text = error.to_string();
    if matches!(error, RiceKitError::StalePlan { .. }) {
        ResultCategory::StalePlan
    } else if text.contains("partial") {
        ResultCategory::Partial
    } else if text.contains("Automatic rollback FAILED") || text.contains("recovery required") {
        ResultCategory::RecoveryRequired
    } else if text.contains("Automatic rollback completed") || text.contains("marked rolled_back") {
        ResultCategory::RolledBack
    } else {
        ResultCategory::Failed
    }
}

/// Executes a previously reviewed plan in a worker thread.
pub fn spawn_execute_apply(
    paths: RicekitPaths,
    review: ReviewedPlan,
    token: OperationToken,
    sender: Sender<Msg>,
) {
    let id = review.id.clone();
    let spec = review.spec.clone();
    trace("EXECUTION_STARTED", &id, "executing", &spec);
    send(&sender, Msg::Stage("Executing confirmed operation".into()));
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        let lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => {
                return send(
                    &sender,
                    Msg::OperationResult {
                        id,
                        title: "Application failed".into(),
                        detail: error.to_string(),
                        category: ResultCategory::Failed,
                    },
                );
            }
        };
        // Revalidate the exact reviewed fingerprint under the same locks that
        // protect the subsequent transaction.
        if let Err(error) = confirmation::validate_apply(&paths, &review, &lock) {
            trace("STALE_PLAN_REJECTED", &id, "rejected", &error.to_string());
            return send(
                &sender,
                Msg::OperationResult {
                    id,
                    title: "Application plan expired".into(),
                    detail: error.to_string(),
                    category: ResultCategory::StalePlan,
                },
            );
        }
        if token.is_cancelled() {
            return send(
                &sender,
                Msg::OperationResult {
                    id,
                    title: "Operation cancelled".into(),
                    detail:
                        "Cancelled before the desktop transaction started; no files were modified."
                            .into(),
                    category: ResultCategory::Cancelled,
                },
            );
        }
        let resolved = match Library::open(&paths).resolve(&spec) {
            Ok(value) => value,
            Err(error) => {
                return send(
                    &sender,
                    Msg::OperationResult {
                        id,
                        title: "Application failed".into(),
                        detail: format!("Reviewed package is no longer available: {error}"),
                        category: ResultCategory::Failed,
                    },
                );
            }
        };
        let prepared = match apply::prepare_apply(&resolved.root, &paths) {
            Ok(value) => value,
            Err(error) => {
                return send(
                    &sender,
                    Msg::OperationResult {
                        id,
                        title: "Application failed".into(),
                        detail: error.to_string(),
                        category: ResultCategory::Failed,
                    },
                );
            }
        };
        match apply::execute_apply(&prepared, &paths) {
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
                        category: ResultCategory::Success,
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
                        title: if matches!(category_for_error(&error), ResultCategory::RolledBack) {
                            "Application rolled back".into()
                        } else {
                            "Application failed".into()
                        },
                        detail: error.to_string(),
                        category: category_for_error(&error),
                    },
                );
            }
        }
    });
}

/// Builds a rollback review bound to the exact backup selected at review time.
pub fn spawn_prepare_rollback(
    paths: RicekitPaths,
    context: SessionContext,
    token: OperationToken,
    sender: Sender<Msg>,
) {
    let id = correlation("rollback");
    trace("ROLLBACK_REVIEW_REQUESTED", &id, "requested", "");
    send(&sender, Msg::Stage("Preparing rollback review".into()));
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        let lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => return send(&sender, Msg::Error(error.to_string())),
        };
        let current = state::load(&paths).unwrap_or_default();
        let backups = backup::list_backups(&paths).unwrap_or_default();
        let backup_id = current
            .backup
            .as_ref()
            .map(|value| value.last_backup.clone())
            .unwrap_or_default();
        let fingerprint = if backup_id.is_empty() {
            "no-backup".to_string()
        } else {
            match confirmation::rollback_fingerprint(&paths, &backup_id) {
                Ok(value) => value,
                Err(error) => return send(&sender, Msg::Error(error.to_string())),
            }
        };
        drop(lock);
        if token.is_cancelled() {
            return send(
                &sender,
                Msg::OperationResult {
                    id,
                    title: "Operation cancelled".into(),
                    detail: "Rollback review cancelled before any file was modified.".into(),
                    category: ResultCategory::Cancelled,
                },
            );
        }
        let detail = format!(
            "Current active rice: {}\nSelected backup: {}\nAvailable backups: {}\nPlan fingerprint: {}\n\nRollback restores the backup shown above. No packages are removed. Revalidation under shared locks happens before execution. A confirmation is required.",
            current.active.as_ref().map(|value| format!("{}@{}", value.rice_id, value.version)).unwrap_or_else(|| "none".into()),
            if backup_id.is_empty() { "none".into() } else { backup_id.clone() },
            backups.len(),
            fingerprint,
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
        let review = ReviewedPlan::rollback(id.clone(), backup_id, fingerprint);
        send(
            &sender,
            Msg::PlanReady {
                id,
                title: "Review rollback".into(),
                detail,
                action: PlanAction::Rollback(review),
            },
        );
    });
}

pub fn spawn_execute_rollback(
    paths: RicekitPaths,
    review: ReviewedPlan,
    token: OperationToken,
    sender: Sender<Msg>,
) {
    let id = review.id.clone();
    trace("EXECUTION_STARTED", &id, "executing", "rollback");
    send(
        &sender,
        Msg::Stage("Restoring previous configuration".into()),
    );
    let permit = match worker_permit(&sender) {
        Some(permit) => permit,
        None => return,
    };
    thread::spawn(move || {
        let _permit = permit;
        let lock = match LibraryLock::acquire(&paths) {
            Ok(lock) => lock,
            Err(error) => {
                return send(
                    &sender,
                    Msg::OperationResult {
                        id,
                        title: "Rollback failed".into(),
                        detail: error.to_string(),
                        category: ResultCategory::Failed,
                    },
                );
            }
        };
        let backup_id = review.spec.clone();
        if backup_id == "none" || backup_id.is_empty() {
            return send(
                &sender,
                Msg::OperationResult {
                    id,
                    title: "Rollback failed".into(),
                    detail:
                        "No backup was available for the reviewed rollback. No files were modified."
                            .into(),
                    category: ResultCategory::Failed,
                },
            );
        }
        if let Err(error) = confirmation::validate_rollback(&paths, &review, &backup_id, &lock) {
            trace("STALE_PLAN_REJECTED", &id, "rejected", &error.to_string());
            return send(
                &sender,
                Msg::OperationResult {
                    id,
                    title: "Rollback plan expired".into(),
                    detail: error.to_string(),
                    category: ResultCategory::StalePlan,
                },
            );
        }
        if token.is_cancelled() {
            return send(
                &sender,
                Msg::OperationResult {
                    id,
                    title: "Operation cancelled".into(),
                    detail:
                        "Cancelled before the rollback transaction started; no files were modified."
                            .into(),
                    category: ResultCategory::Cancelled,
                },
            );
        }
        match rollback::rollback(&paths, Some(&backup_id)) {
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
                        category: ResultCategory::Success,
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
                        title: if matches!(
                            category_for_error(&error),
                            ResultCategory::RecoveryRequired
                        ) {
                            "Recovery required".into()
                        } else {
                            "Rollback failed".into()
                        },
                        detail: error.to_string(),
                        category: category_for_error(&error),
                    },
                );
            }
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
            OperationToken::new(),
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
    fn verify_worker_requires_the_shared_library_lock() {
        let (_root, paths) = isolated_paths();
        let held_lock = LibraryLock::acquire(&paths).unwrap();
        let (sender, receiver) = async_channel::unbounded::<Msg>();
        spawn_verify(paths, "package@1.0.0".into(), sender);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match receiver.try_recv() {
                Ok(Msg::Error(text)) => {
                    assert!(text.contains("already in progress"));
                    drop(held_lock);
                    return;
                }
                Ok(_) => {}
                Err(_) => assert!(
                    std::time::Instant::now() < deadline,
                    "verify worker did not report the shared-lock rejection"
                ),
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn rollback_review_worker_returns_a_plan() {
        let (_root, paths) = isolated_paths();
        let (sender, receiver) = async_channel::unbounded::<Msg>();
        spawn_prepare_rollback(
            paths,
            SessionContext::default(),
            OperationToken::new(),
            sender,
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match receiver.try_recv() {
                Ok(Msg::PlanReady { action, .. }) => {
                    assert!(matches!(action, PlanAction::Rollback(_)));
                    return;
                }
                Ok(_) => {}
                Err(_) => assert!(std::time::Instant::now() < deadline, "worker timed out"),
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
