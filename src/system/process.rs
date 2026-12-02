// SPDX-License-Identifier: GPL-3.0-or-later
//! Process and command helpers.
//!
//! Commands are always spawned with an explicit program and argument list;
//! no string is ever handed to a shell.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::error::{Result, RiceKitError};

/// Runs a program directly and returns its output.
pub fn run(program: &str, args: &[&str]) -> Result<Output> {
    Command::new(program).args(args).output().map_err(|error| {
        RiceKitError::System(format!(
            "cannot run '{program}': {error}. Is it installed and in PATH?"
        ))
    })
}

/// Returns true when an executable with the given name exists in `PATH`.
pub fn command_exists(name: &str) -> bool {
    let Some(path_variable) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_variable).any(|directory| {
        let candidate = directory.join(name);
        match fs::metadata(&candidate) {
            Ok(metadata) => metadata.is_file() && metadata.permissions().mode() & 0o111 != 0,
            Err(_) => false,
        }
    })
}

/// Resolves a program name to its full path, if present.
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_variable = std::env::var_os("PATH")?;
    std::env::split_paths(&path_variable).find_map(|directory| {
        let candidate = directory.join(name);
        match fs::metadata(&candidate) {
            Ok(metadata) if metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 => {
                Some(candidate)
            }
            _ => None,
        }
    })
}

/// Returns true when a process with exactly this name is running.
pub fn is_running(name: &str) -> bool {
    if !command_exists("pgrep") {
        return false;
    }
    let Ok(output) = run("pgrep", &["-x", name]) else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<u32>().ok())
        .any(|pid| !process_is_zombie(pid))
}

/// Stable identity of a RiceKit-managed process (CORE-002).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ManagedIdentity {
    pub pid: u32,
    pub component: String,
    pub start_ticks: u64,
    pub exe: String,
    pub boot_id: String,
    pub user: String,
    pub session: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManagedOutcome {
    Stopped,
    AlreadyExited,
    StaleRecordReconciled,
    IdentityMismatch,
    Failed(String),
}

fn identity_file(paths: &super::filesystem::RicekitPaths, name: &str) -> PathBuf {
    paths
        .state_dir()
        .join("components")
        .join(format!("{name}.identity.json"))
}

fn current_boot_id() -> String {
    fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn process_is_zombie(pid: u32) -> bool {
    let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some(after_comm) = stat.rfind(')') else {
        return false;
    };
    stat[after_comm + 1..]
        .split_whitespace()
        .next()
        .map(|state| state == "Z")
        .unwrap_or(false)
}

fn process_start_ticks(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after_comm = stat.rfind(')')? + 1;
    stat[after_comm..].split_whitespace().nth(19)?.parse().ok()
}

fn process_exe(pid: u32) -> String {
    fs::read_link(format!("/proc/{pid}/exe"))
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn process_user(pid: u32) -> String {
    let environ = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
    for entry in environ.split(|byte| *byte == 0) {
        if let Some(value) = entry.strip_prefix(b"USER=") {
            return String::from_utf8_lossy(value).into_owned();
        }
    }
    String::new()
}

fn write_identity(
    paths: &super::filesystem::RicekitPaths,
    identity: &ManagedIdentity,
) -> Result<()> {
    let path = identity_file(paths, &identity.component);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(
        &temporary,
        serde_json::to_string(identity).map_err(|error| {
            RiceKitError::System(format!("cannot serialize managed identity: {error}"))
        })?,
    )?;
    fs::rename(&temporary, &path)?;
    Ok(())
}

pub fn managed_identity(
    paths: &super::filesystem::RicekitPaths,
    name: &str,
) -> Option<ManagedIdentity> {
    serde_json::from_str(&fs::read_to_string(identity_file(paths, name)).ok()?).ok()
}

/// Verifies every recorded attribute against the running process.
pub fn verify_identity(identity: &ManagedIdentity) -> bool {
    let proc = Path::new("/proc").join(identity.pid.to_string());
    if !proc.exists() || process_is_zombie(identity.pid) {
        return false;
    }
    let Ok(environ) = fs::read(proc.join("environ")) else {
        return false;
    };
    let component_marker = format!("RICEKIT_COMPONENT={}", identity.component);
    if !environ
        .split(|byte| *byte == 0)
        .any(|entry| entry == b"RICEKIT_MANAGED=1")
        || !environ
            .split(|byte| *byte == 0)
            .any(|entry| entry == component_marker.as_bytes())
    {
        return false;
    }
    let cmdline = fs::read_to_string(proc.join("cmdline"))
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !cmdline.contains(&identity.component.to_ascii_lowercase()) {
        return false;
    }
    if !identity.exe.is_empty() && process_exe(identity.pid) != identity.exe {
        return false;
    }
    if identity.start_ticks != 0 && process_start_ticks(identity.pid) != Some(identity.start_ticks)
    {
        return false;
    }
    if !identity.boot_id.is_empty() && current_boot_id() != identity.boot_id {
        return false;
    }
    if !identity.user.is_empty() && process_user(identity.pid) != identity.user {
        return false;
    }
    true
}

fn remove_records(paths: &super::filesystem::RicekitPaths, name: &str) {
    let _ = fs::remove_file(identity_file(paths, name));
    let _ = fs::remove_file(managed_pid_file(paths, name));
}

/// Reconciles a record whose process is no longer running.
pub fn reconcile_stale(paths: &super::filesystem::RicekitPaths, name: &str) -> ManagedOutcome {
    if managed_pid_running(paths, name) {
        return ManagedOutcome::Stopped;
    }
    remove_records(paths, name);
    ManagedOutcome::StaleRecordReconciled
}

/// Removes ownership records that no longer describe a verified process.
///
/// Recovery calls this after reconciling components so an interrupted startup
/// cannot leave a stale PID or identity file behind. A record is only removed
/// when no matching verified process exists; live ownership is never touched.
pub fn prune_stale_records(paths: &super::filesystem::RicekitPaths) -> usize {
    let directory = paths.state_dir().join("components");
    let Ok(entries) = fs::read_dir(&directory) else {
        return 0;
    };
    let mut names = std::collections::BTreeSet::new();
    for entry in entries.flatten() {
        let Some(file) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        if let Some(name) = file
            .strip_suffix(".identity.json")
            .or_else(|| file.strip_suffix(".pid"))
        {
            names.insert(name.to_string());
        }
    }
    let mut removed = 0usize;
    for name in names {
        if managed_pid_running(paths, &name) {
            continue;
        }
        // A marked process without a persisted identity is an interrupted
        // startup. It is stopped before its record is discarded.
        stop_marked_orphans(&name);
        remove_records(paths, &name);
        removed += 1;
    }
    removed
}

/// Bounded observation of a newly started component.
pub fn verify_startup(paths: &super::filesystem::RicekitPaths, name: &str) -> Result<()> {
    // A process that exits immediately can still look alive for a few
    // milliseconds after spawn. Observe a short window before declaring
    // startup verified.
    std::thread::sleep(std::time::Duration::from_millis(3000));
    for _ in 0..20 {
        if let Some(identity) = managed_identity(paths, name) {
            if verify_identity(&identity) {
                return Ok(());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    remove_records(paths, name);
    Err(RiceKitError::System(format!(
        "{name} exited during startup verification; no managed process was recorded"
    )))
}

/// Path of the PID file for a component started by RiceKit.
pub fn managed_pid_file(paths: &super::filesystem::RicekitPaths, name: &str) -> PathBuf {
    paths
        .state_dir()
        .join("components")
        .join(format!("{name}.pid"))
}

/// Finds processes that carry RiceKit's ownership markers but have no
/// persisted identity record, for example after an interrupted startup.
///
/// Only processes with both `RICEKIT_MANAGED=1` and the matching
/// `RICEKIT_COMPONENT` marker are considered. Their identity is rebuilt from
/// `/proc` and verified before any action is taken.
fn marked_identities(component: Option<&str>) -> Vec<ManagedIdentity> {
    let mut identities = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return identities;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|value| value.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(environ) = fs::read(format!("/proc/{pid}/environ")) else {
            continue;
        };
        let mut marked = false;
        let mut found_component: Option<String> = None;
        for value in environ.split(|byte| *byte == 0) {
            if value == b"RICEKIT_MANAGED=1" {
                marked = true;
            }
            if let Ok(text) = std::str::from_utf8(value) {
                if let Some(name) = text.strip_prefix("RICEKIT_COMPONENT=") {
                    if component.map(|wanted| wanted == name).unwrap_or(true) {
                        found_component = Some(name.to_string());
                    }
                }
            }
        }
        let Some(name) = found_component else {
            continue;
        };
        if !marked {
            continue;
        }
        let cmdline = fs::read_to_string(format!("/proc/{pid}/cmdline"))
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !cmdline.contains(&name.to_ascii_lowercase()) {
            continue;
        }
        identities.push(ManagedIdentity {
            pid,
            component: name,
            start_ticks: process_start_ticks(pid).unwrap_or(0),
            exe: process_exe(pid),
            boot_id: current_boot_id(),
            user: process_user(pid),
            session: None,
        });
    }
    identities
}

/// Terminates marked but unrecorded processes for this component. Returns how
/// many were stopped. A process without RiceKit markers is never touched.
fn stop_marked_identities(identities: Vec<ManagedIdentity>) -> usize {
    let mut stopped = 0usize;
    for identity in identities {
        if !verify_identity(&identity) {
            continue;
        }
        if deliver_verified_signal(&identity, "TERM", open_pidfd).is_ok() {
            for _ in 0..40 {
                if !Path::new("/proc").join(identity.pid.to_string()).exists()
                    || process_is_zombie(identity.pid)
                {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            stopped += 1;
        }
    }
    stopped
}

fn stop_marked_orphans(component: &str) -> usize {
    stop_marked_identities(marked_identities(Some(component)))
}

/// Stops marked RiceKit processes whose component is not part of the recovered
/// desktop. Used by recovery to remove an interrupted, unrecorded startup.
pub fn stop_marked_except(allowed: &[String]) -> usize {
    let identities = marked_identities(None)
        .into_iter()
        .filter(|identity| {
            // Only registered desktop components can be managed. This also
            // keeps unrelated test processes that happen to carry the marker
            // environment out of recovery.
            crate::adapters::is_supported(&identity.component)
                && !allowed.contains(&identity.component)
        })
        .collect();
    stop_marked_identities(identities)
}

/// Spawns a managed process and records its PID. Refuses to duplicate a
/// process that RiceKit already started.
pub fn spawn_managed(
    paths: &super::filesystem::RicekitPaths,
    name: &str,
    program: &str,
    args: &[&str],
) -> Result<bool> {
    if managed_pid_running(paths, name) {
        return Ok(false);
    }
    if is_running(name) {
        // A marked process without a persisted identity is an interrupted
        // RiceKit startup. It is stopped by descriptor before a clean start.
        let stopped = stop_marked_orphans(name);
        if stopped == 0 && is_running(name) {
            // Starting a second instance would create an untracked duplicate.
            // Ownership cannot be established for a process RiceKit did not
            // start, so the operation is blocked instead.
            return Err(RiceKitError::System(format!(
                "an unmanaged {name} process is already running; refusing to create a duplicate"
            )));
        }
    }
    let child = Command::new(program)
        .args(args)
        .env("RICEKIT_MANAGED", "1")
        .env("RICEKIT_COMPONENT", name)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| {
            RiceKitError::System(format!("cannot start {name} ({program}): {error}"))
        })?;
    let path = managed_pid_file(paths, name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, child.id().to_string())?;
    crate::system::faults::fault("BEFORE_PROCESS_IDENTITY_PERSISTENCE")?;
    let identity = ManagedIdentity {
        pid: child.id(),
        component: name.to_string(),
        start_ticks: process_start_ticks(child.id()).unwrap_or(0),
        exe: process_exe(child.id()),
        boot_id: current_boot_id(),
        user: process_user(child.id()),
        session: std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok(),
    };
    write_identity(paths, &identity)?;
    Ok(true)
}

/// Names for which an ownership record exists on disk.
///
/// Records are returned even when the process is no longer running: callers
/// must verify each identity before acting. This is used by recovery to stop
/// obsolete managed components that are still alive.
pub fn managed_component_names(paths: &super::filesystem::RicekitPaths) -> Vec<String> {
    let directory = paths.state_dir().join("components");
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(&directory) {
        for entry in entries.flatten() {
            if let Some(file) = entry.file_name().to_str() {
                if let Some(name) = file.strip_suffix(".identity.json") {
                    names.push(name.to_string());
                }
            }
        }
    }
    names.sort();
    names
}

/// Returns true when the recorded PID still belongs to a RiceKit-managed
/// process with the expected executable name.
pub fn managed_pid_running(paths: &super::filesystem::RicekitPaths, name: &str) -> bool {
    managed_identity(paths, name)
        .as_ref()
        .map(verify_identity)
        .unwrap_or(false)
}

/// Stable reference to the exact process instance that was verified.
///
/// `pidfd_open` pins the kernel process object, so a signal cannot be
/// delivered to a later process that reuses the same numeric PID.
fn open_pidfd(pid: u32) -> Option<std::fs::File> {
    let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0u32) };
    if raw < 0 {
        return None;
    }
    Some(unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(raw as i32) })
}

fn pidfd_signal(file: &std::fs::File, signal_name: &str) -> Result<()> {
    let number = match signal_name {
        "TERM" => libc::SIGTERM,
        "USR2" => libc::SIGUSR2,
        other => {
            return Err(RiceKitError::System(format!(
                "unsupported signal '{other}' for managed component"
            )))
        }
    };
    let fd = std::os::fd::AsRawFd::as_raw_fd(file);
    let result = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd,
            number,
            std::ptr::null::<libc::siginfo_t>(),
            0u32,
        )
    };
    if result < 0 {
        Err(RiceKitError::System(format!(
            "stable process reference rejected signal {signal_name}: {}",
            std::io::Error::last_os_error()
        )))
    } else {
        Ok(())
    }
}

/// Result of an attempt to signal a verified managed process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignalDelivery {
    Delivered,
    NotRunning,
}

/// Delivers a signal only through a stable process descriptor.
///
/// There is deliberately no numeric-PID fallback. When a stable reference
/// cannot be obtained the operation fails conservatively instead of risking a
/// signal to a reused PID.
fn deliver_verified_signal<F>(
    identity: &ManagedIdentity,
    signal_name: &str,
    open: F,
) -> Result<SignalDelivery>
where
    F: FnOnce(u32) -> Option<std::fs::File>,
{
    if !Path::new("/proc").join(identity.pid.to_string()).exists()
        || process_is_zombie(identity.pid)
    {
        return Ok(SignalDelivery::NotRunning);
    }
    if !verify_identity(identity) {
        return Err(RiceKitError::System(format!(
            "managed component {} no longer matches pid {}; refusing to signal",
            identity.component, identity.pid
        )));
    }
    let file = open(identity.pid).ok_or_else(|| {
        RiceKitError::System(format!(
            "no stable process reference for managed component {} (pid {}); \
             refusing unsafe numeric-PID signalling",
            identity.component, identity.pid
        ))
    })?;
    // The descriptor pins one kernel process instance. Verify again through
    // the pinned target before delivering anything.
    if !verify_identity(identity) {
        return Err(RiceKitError::System(format!(
            "managed component {} identity changed before signalling pid {}",
            identity.component, identity.pid
        )));
    }
    pidfd_signal(&file, signal_name)?;
    Ok(SignalDelivery::Delivered)
}

/// Sends a signal only to a RiceKit-managed process, never by process name.
pub fn signal_managed(
    paths: &super::filesystem::RicekitPaths,
    name: &str,
    signal_name: &str,
) -> Result<bool> {
    let Some(identity) = managed_identity(paths, name) else {
        return Ok(false);
    };
    match deliver_verified_signal(&identity, signal_name, open_pidfd)? {
        SignalDelivery::Delivered => Ok(true),
        SignalDelivery::NotRunning => Ok(false),
    }
}

/// Stops a RiceKit-managed process and removes its PID file.
pub fn stop_managed(paths: &super::filesystem::RicekitPaths, name: &str) -> Result<ManagedOutcome> {
    let Some(identity) = managed_identity(paths, name) else {
        // A legacy PID-only record cannot establish ownership. Reconcile it
        // only when no matching process is running.
        if let Ok(contents) = fs::read_to_string(managed_pid_file(paths, name)) {
            if let Ok(pid) = contents.trim().parse::<u32>() {
                if Path::new("/proc").join(pid.to_string()).exists() {
                    return Ok(ManagedOutcome::IdentityMismatch);
                }
            }
        }
        remove_records(paths, name);
        return Ok(ManagedOutcome::StaleRecordReconciled);
    };
    if !Path::new("/proc").join(identity.pid.to_string()).exists()
        || process_is_zombie(identity.pid)
    {
        // An already-exited process is reconciled without sending a signal.
        remove_records(paths, name);
        return Ok(ManagedOutcome::AlreadyExited);
    }
    if !verify_identity(&identity) {
        // Never signal a process whose recorded identity no longer matches.
        return Ok(ManagedOutcome::IdentityMismatch);
    }
    let pid = identity.pid;
    match deliver_verified_signal(&identity, "TERM", open_pidfd)? {
        SignalDelivery::Delivered => {}
        SignalDelivery::NotRunning => {
            remove_records(paths, name);
            return Ok(ManagedOutcome::AlreadyExited);
        }
    }
    crate::system::faults::fault("AFTER_TERMINATION_REQUEST")?;
    crate::system::faults::fault("BEFORE_TERMINATION_VERIFICATION")?;
    for _ in 0..40 {
        if !Path::new("/proc").join(pid.to_string()).exists() || process_is_zombie(pid) {
            remove_records(paths, name);
            return Ok(ManagedOutcome::Stopped);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // Keep the ownership record: an unresolved managed process must be
    // recoverable and must not be forgotten.
    Ok(ManagedOutcome::Failed(format!(
        "verified managed {name} (pid {pid}) did not exit within the shutdown timeout"
    )))
}

/// Best-effort lookup of the current user name.
pub fn current_username() -> String {
    for key in ["USER", "LOGNAME"] {
        if let Ok(value) = std::env::var(key) {
            if !value.is_empty() {
                return value;
            }
        }
    }
    "unknown".to_string()
}

/// Returns true when the effective user id is root.
///
/// Parses `/proc/self/status` so no extra crate (or unsafe call) is needed.
pub fn is_root() -> bool {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                let fields: Vec<&str> = rest.split_whitespace().collect();
                if let Some(effective) = fields.get(1) {
                    return *effective == "0";
                }
            }
        }
    }
    std::env::var("USER")
        .map(|user| user == "root")
        .unwrap_or(false)
}

/// Returns true when `path` is writable by the current process.
pub fn is_writable(path: &Path) -> bool {
    // `access(2)` is not exposed by std; creating and removing a probe file
    // is portable enough for a diagnostics check.
    let probe = path.join(format!(".ricekit-write-probe-{}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    fn spawn_sleep() -> Child {
        let child = Command::new("sleep")
            .arg("60")
            .env("RICEKIT_MANAGED", "1")
            .env("RICEKIT_COMPONENT", "sleep")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("sleep must be available in the test environment");
        // `spawn` returns before exec completes. Identity captured from the
        // pre-exec image would disagree with the process a moment later, so
        // wait until the new image is observable.
        let cmdline = Path::new("/proc")
            .join(child.id().to_string())
            .join("cmdline");
        for _ in 0..200 {
            if fs::read_to_string(&cmdline)
                .map(|value| value.contains("sleep"))
                .unwrap_or(false)
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        child
    }

    fn identity_for(child: &Child) -> ManagedIdentity {
        ManagedIdentity {
            pid: child.id(),
            component: "sleep".to_string(),
            start_ticks: process_start_ticks(child.id()).unwrap_or(0),
            exe: process_exe(child.id()),
            boot_id: current_boot_id(),
            user: String::new(),
            session: None,
        }
    }

    fn alive(pid: u32) -> bool {
        Path::new("/proc").join(pid.to_string()).exists() && !process_is_zombie(pid)
    }

    fn test_paths(root: &Path) -> super::super::filesystem::RicekitPaths {
        let paths = super::super::filesystem::RicekitPaths::new(
            root.join("config"),
            root.join("data"),
            root.join("state"),
            root.join("cache"),
        );
        paths.ensure_all().unwrap();
        paths
    }

    #[test]
    fn verified_managed_process_is_signalled_through_pidfd() {
        let mut child = spawn_sleep();
        let identity = identity_for(&child);
        assert!(alive(child.id()));
        assert_eq!(
            deliver_verified_signal(&identity, "TERM", open_pidfd).unwrap(),
            SignalDelivery::Delivered
        );
        let status = child.wait().unwrap();
        assert!(!status.success());
    }

    #[test]
    fn pidfd_open_failure_refuses_to_signal() {
        let mut child = spawn_sleep();
        let identity = identity_for(&child);
        let error = deliver_verified_signal(&identity, "TERM", |_| None).unwrap_err();
        assert!(
            error.to_string().contains("refusing unsafe numeric-PID"),
            "unexpected error: {error}"
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(alive(child.id()), "no signal may be sent without pidfd");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn identity_mismatch_is_never_signalled() {
        let mut child = spawn_sleep();
        let mut identity = identity_for(&child);
        identity.component = "waybar".to_string();
        let error = deliver_verified_signal(&identity, "TERM", open_pidfd).unwrap_err();
        assert!(error.to_string().contains("no longer matches"));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(alive(child.id()));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn reused_pid_cannot_receive_a_signal() {
        let mut child = spawn_sleep();
        let mut identity = identity_for(&child);
        // Same numeric PID, different process instance.
        identity.start_ticks = identity.start_ticks.saturating_add(1);
        let error = deliver_verified_signal(&identity, "TERM", open_pidfd).unwrap_err();
        assert!(error.to_string().contains("no longer matches"));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(alive(child.id()));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn exited_process_is_reconciled_without_a_signal() {
        let mut child = spawn_sleep();
        let identity = identity_for(&child);
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(
            deliver_verified_signal(&identity, "TERM", open_pidfd).unwrap(),
            SignalDelivery::NotRunning
        );
        assert!(!identity_file(
            &test_paths(Path::new("/tmp/nonexistent-ricekit-test")),
            "sleep"
        )
        .exists());
    }

    #[test]
    fn stop_of_an_exited_managed_process_preserves_safety_and_cleans_records() {
        let root = tempfile::tempdir().unwrap();
        let paths = test_paths(root.path());
        let directory = paths.state_dir().join("components");
        fs::create_dir_all(&directory).unwrap();
        let identity = serde_json::json!({
            "pid": 999999,
            "component": "sleep",
            "start_ticks": 1,
            "exe": "/usr/bin/sleep",
            "boot_id": current_boot_id(),
            "user": "",
            "session": null
        });
        fs::write(directory.join("sleep.identity.json"), identity.to_string()).unwrap();
        assert_eq!(
            stop_managed(&paths, "sleep").unwrap(),
            ManagedOutcome::AlreadyExited
        );
        assert!(!directory.join("sleep.identity.json").exists());
    }

    #[test]
    fn stale_ownership_records_are_pruned() {
        let root = tempfile::tempdir().unwrap();
        let paths = test_paths(root.path());
        let identity = ManagedIdentity {
            pid: 999_999,
            component: "prunetest".to_string(),
            start_ticks: 0,
            exe: String::new(),
            boot_id: String::new(),
            user: String::new(),
            session: None,
        };
        write_identity(&paths, &identity).unwrap();
        let pid_file = managed_pid_file(&paths, "prunetest");
        fs::write(&pid_file, "999999").unwrap();
        assert_eq!(prune_stale_records(&paths), 1);
        assert!(!pid_file.exists());
        assert!(managed_identity(&paths, "prunetest").is_none());
    }

    #[test]
    fn unmanaged_process_is_not_signalled() {
        let root = tempfile::tempdir().unwrap();
        let paths = test_paths(root.path());
        let mut child = spawn_sleep();
        // No RiceKit ownership record exists for this process.
        assert!(!signal_managed(&paths, "sleep", "TERM").unwrap());
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(alive(child.id()));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn managed_signal_paths_have_no_numeric_kill_fallback() {
        let source = include_str!("process.rs");
        let signal_block = source
            .split("pub fn signal_managed")
            .nth(1)
            .unwrap()
            .split("pub fn stop_managed")
            .next()
            .unwrap();
        assert!(!signal_block.contains("run(\"kill\""));
        let stop_block = source
            .split("pub fn stop_managed")
            .nth(1)
            .unwrap()
            .split("/// Best-effort lookup")
            .next()
            .unwrap();
        assert!(!stop_block.contains("run(\"kill\""));
        assert!(!stop_block.contains("Command::new(\"kill\")"));
    }
}
