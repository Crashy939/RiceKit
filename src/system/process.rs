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
    Ok(true)
}

/// Returns true when the recorded PID still belongs to a RiceKit-managed
/// process with the expected executable name.
pub fn managed_pid_running(paths: &super::filesystem::RicekitPaths, name: &str) -> bool {
    let Ok(contents) = fs::read_to_string(managed_pid_file(paths, name)) else {
        return false;
    };
    let Ok(pid) = contents.trim().parse::<u32>() else {
        return false;
    };
    verify_managed_pid(pid, name)
}

fn verify_managed_pid(pid: u32, name: &str) -> bool {
    let proc = Path::new("/proc").join(pid.to_string());
    let Ok(environ) = fs::read(format!("{}/environ", proc.display())) else {
        return false;
    };
    if !environ
        .split(|byte| *byte == 0)
        .any(|entry| entry == b"RICEKIT_MANAGED=1")
    {
        return false;
    }
    fs::read_to_string(proc.join("cmdline"))
        .map(|cmdline| {
            cmdline
                .to_ascii_lowercase()
                .contains(&name.to_ascii_lowercase())
        })
        .unwrap_or(false)
}

/// Sends a signal only to a RiceKit-managed PID, never by process name.
pub fn signal_managed(
    paths: &super::filesystem::RicekitPaths,
    name: &str,
    signal_name: &str,
) -> Result<bool> {
    let Ok(contents) = fs::read_to_string(managed_pid_file(paths, name)) else {
        return Ok(false);
    };
    let Ok(pid) = contents.trim().parse::<u32>() else {
        return Ok(false);
    };
    if !verify_managed_pid(pid, name) {
        return Ok(false);
    }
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
pub fn stop_managed(paths: &super::filesystem::RicekitPaths, name: &str) -> Result<bool> {
    let signalled = signal_managed(paths, name, "TERM")?;
    let _ = fs::remove_file(managed_pid_file(paths, name));
    Ok(signalled)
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
