// SPDX-License-Identifier: GPL-3.0-or-later
//! User-level systemd timer backend (ROT-011).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Result, RiceKitError};

pub const SERVICE_UNIT: &str = "ricekit-rotation.service";
pub const TIMER_UNIT: &str = "ricekit-rotation.timer";

pub fn user_unit_dir(paths: &crate::system::filesystem::RicekitPaths) -> Result<PathBuf> {
    if let Ok(value) = std::env::var("XDG_CONFIG_HOME") {
        if !value.is_empty() {
            return Ok(Path::new(&value).join("systemd/user"));
        }
    }
    Ok(paths.config_home.join("systemd/user"))
}

fn escape_unit_path(path: &str) -> String {
    // Systemd unit specifiers begin with '%'; escape them and quotes.
    path.replace('%', "%%").replace('"', "\\\"")
}

pub fn generate_units(executable: &str, on_calendar: &str) -> Result<(String, String)> {
    if executable.is_empty()
        || executable
            .chars()
            .any(|c| c.is_control() || c == '\n' || c == '"')
        || !Path::new(executable).is_absolute()
    {
        return Err(RiceKitError::Validation(
            "invalid rotation executable path".into(),
        ));
    }
    if on_calendar.is_empty()
        || on_calendar
            .chars()
            .any(|c| c.is_control() || ";|&$`".contains(c))
    {
        return Err(RiceKitError::Validation(
            "invalid calendar expression".into(),
        ));
    }
    let service = format!(
        "[Unit]\nDescription=RiceKit scheduled desktop rotation\n\n[Service]\nType=oneshot\nExecStart=\"{}\" rotation run --scheduled\nRestart=no\n",
        escape_unit_path(executable)
    );
    let timer = format!(
        "[Unit]\nDescription=RiceKit scheduled desktop rotation\n\n[Timer]\nOnCalendar={}\nPersistent=false\nAccuracySec=1min\nUnit={}\n\n[Install]\nWantedBy=timers.target\n",
        on_calendar, SERVICE_UNIT
    );
    Ok((service, timer))
}

pub fn validate_units(service: &str, timer: &str) -> Result<()> {
    for (name, unit) in [("service", service), ("timer", timer)] {
        if !unit.contains("[Unit]") || unit.lines().any(|line| line.contains('\0')) {
            return Err(RiceKitError::Validation(format!("invalid {name} unit")));
        }
    }
    Ok(())
}

pub fn install(
    paths: &crate::system::filesystem::RicekitPaths,
    service: &str,
    timer: &str,
) -> Result<()> {
    if !cfg!(feature = "unattended-rotation") {
        return Err(RiceKitError::Validation(
            "unattended rotation is unavailable in this build; real desktop verification is required".into(),
        ));
    }
    validate_units(service, timer)?;
    let dir = user_unit_dir(paths)?;
    fs::create_dir_all(&dir)?;
    for (name, contents) in [(SERVICE_UNIT, service), (TIMER_UNIT, timer)] {
        let path = dir.join(name);
        if path.exists() {
            let existing = fs::read_to_string(&path)?;
            if !existing.contains("RiceKit") {
                return Err(RiceKitError::Validation(format!(
                    "refusing to overwrite unrelated user unit: {}",
                    path.display()
                )));
            }
        }
        crate::system::filesystem::atomic_write_durable(&path, contents.as_bytes())?;
    }
    let status = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status()
        .map_err(|error| RiceKitError::System(format!("systemctl failed: {error}")))?;
    if !status.success() {
        return Err(RiceKitError::System(
            "systemctl --user daemon-reload failed".into(),
        ));
    }
    let enabled = Command::new("systemctl")
        .args(["--user", "enable", "--now", TIMER_UNIT])
        .status()
        .map_err(|error| RiceKitError::System(format!("systemctl failed: {error}")))?;
    if !enabled.success() {
        return Err(RiceKitError::System(
            "systemctl --user enable failed".into(),
        ));
    }
    Ok(())
}

pub fn disable(paths: &crate::system::filesystem::RicekitPaths) -> Result<()> {
    if !cfg!(feature = "unattended-rotation") {
        return Err(RiceKitError::Validation(
            "unattended rotation is unavailable in this build".into(),
        ));
    }
    let _ = Command::new("systemctl")
        .args(["--user", "disable", "--now", TIMER_UNIT])
        .status();
    let dir = user_unit_dir(paths)?;
    for name in [SERVICE_UNIT, TIMER_UNIT] {
        let path = dir.join(name);
        if path.exists() {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

pub fn timer_status() -> String {
    if !cfg!(feature = "unattended-rotation") {
        return "unavailable-in-this-build".to_string();
    }
    match Command::new("systemctl")
        .args(["--user", "is-active", TIMER_UNIT])
        .output()
    {
        Ok(output) => String::from_utf8_lossy(&output.stdout).trim().to_string(),
        Err(_) => "unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_units_are_valid_and_escaped() {
        let (service, timer) = generate_units("/usr/bin/ricectl", "*-*-* 08:00:00").unwrap();
        validate_units(&service, &timer).unwrap();
        assert!(service.contains("rotation run --scheduled"));
        assert!(generate_units("relative/path", "*-*-* 08:00:00").is_err());
        assert!(generate_units("/usr/bin/ricectl", "08:00; rm -rf /").is_err());
    }
}
