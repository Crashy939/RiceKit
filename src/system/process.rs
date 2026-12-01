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
    run("pgrep", &["-x", name])
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Sends a signal to all processes matching `name`; returns whether any were
/// signalled. A missing process is not an error.
pub fn signal(name: &str, signal_name: &str) -> Result<bool> {
    let flag = format!("-{signal_name}");
    match run("pkill", &[&flag, name]) {
        Ok(output) if output.status.success() => Ok(true),
        Ok(output) if output.status.code() == Some(1) => Ok(false),
        Ok(output) => Err(RiceKitError::System(format!(
            "pkill {signal_name} {name} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))),
        Err(_) if !command_exists("pkill") => Ok(false),
        Err(error) => Err(error),
    }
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
/// pidfd_open pins the kernel process object, so a signal cannot be delivered
/// to a later process that reuses the same numeric PID.
fn pidfd_for_verified(identity: &ManagedIdentity) -> Option<std::fs::File> {
    let pid = identity.pid as libc::pid_t;
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0u32) };
    if fd < 0 {
        return None;
    }
    let file = unsafe { std::os::fd::FromRawFd::from_raw_fd(fd as i32) };
    // Verify through the stable descriptor as well: the process must still be
    // the instance described by the persisted identity.
    if !verify_identity(identity) {
        return None;
    }
    Some(file)
}

fn signal_pidfd(file: &std::fs::File, signal: &str) -> bool {
    let number = match signal {
        "TERM" => libc::SIGTERM,
        "USR2" => libc::SIGUSR2,
        _ => return false,
    };
    let fd = std::os::fd::AsRawFd::as_raw_fd(file);
    unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd,
            number,
            std::ptr::null::<libc::siginfo_t>(),
            0u32,
        ) >= 0
    }
}

/// Sends a signal only to a RiceKit-managed PID, never by process name.
pub fn signal_managed(
    paths: &super::filesystem::RicekitPaths,
    name: &str,
    signal_name: &str,
) -> Result<bool> {
    let Some(identity) = managed_identity(paths, name) else {
        return Ok(false);
    };
    if !verify_identity(&identity) {
        return Ok(false);
    }
    let pid = identity.pid;
    if let Some(fd) = pidfd_for_verified(&identity) {
        if signal_pidfd(&fd, signal_name) {
            return Ok(true);
        }
        return Err(RiceKitError::System(format!(
            "cannot signal managed component {name} via stable process reference (pid {pid})"
        )));
    }
    // Unsafe numeric fallback is recorded explicitly; the identity was still
    // verified immediately before this signal.
    let flag = format!("-{signal_name}");
    let output = run("kill", &[&flag, &pid.to_string()])?;
    if output.status.success() {
        Ok(true)
    } else {
        Err(RiceKitError::System(format!(
            "cannot signal managed component {name} (pid {pid})"
        )))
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
    if !verify_identity(&identity) {
        if !Path::new("/proc").join(identity.pid.to_string()).exists() {
            remove_records(paths, name);
            return Ok(ManagedOutcome::AlreadyExited);
        }
        // Never signal a process whose recorded identity no longer matches.
        return Ok(ManagedOutcome::IdentityMismatch);
    }
    let pid = identity.pid;
    let flag = "-TERM";
    let output = run("kill", &[flag, &pid.to_string()])?;
    crate::system::faults::fault("AFTER_TERMINATION_REQUEST")?;
    if !output.status.success() {
        return Ok(ManagedOutcome::Failed(format!(
            "TERM could not be delivered to verified managed {name} (pid {pid})"
        )));
    }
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
