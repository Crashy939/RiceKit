// SPDX-License-Identifier: GPL-3.0-or-later
//! Waybar adapter: persistent service with managed lifecycle (FIX-007).

use crate::system::filesystem::RicekitPaths;
use crate::system::process;

use super::{Adapter, AdapterCapabilities, AdapterError, ComponentKind, RuntimeStatus};

pub struct WaybarAdapter;

impl Adapter for WaybarAdapter {
    fn name(&self) -> &'static str {
        "waybar"
    }

    fn display_name(&self) -> &'static str {
        "Waybar"
    }

    fn dotfile_target(&self) -> Option<&'static str> {
        Some("waybar")
    }

    fn kind(&self) -> ComponentKind {
        ComponentKind::PersistentService
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            start: true,
            stop: true,
            reload: true,
            restart: true,
            requires_session: true,
            status_check: true,
            ..Default::default()
        }
    }

    fn runtime_status(&self) -> Result<RuntimeStatus, AdapterError> {
        if !self.is_installed() {
            return Ok(RuntimeStatus::NotInstalled);
        }
        let paths = RicekitPaths::from_env();
        if process::managed_pid_running(&paths, self.name()) {
            Ok(RuntimeStatus::RunningManaged)
        } else if process::is_running(self.name()) {
            Ok(RuntimeStatus::RunningUnmanaged)
        } else {
            Ok(RuntimeStatus::InstalledNotRunning)
        }
    }

    fn start(&self) -> Result<(), AdapterError> {
        let paths = RicekitPaths::from_env();
        process::spawn_managed(&paths, self.name(), "waybar", &[])
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        process::verify_startup(&paths, self.name())
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        Ok(())
    }

    fn stop(&self) -> Result<(), AdapterError> {
        let paths = RicekitPaths::from_env();
        match process::stop_managed(&paths, self.name())
            .map_err(|error| AdapterError::Command(error.to_string()))?
        {
            process::ManagedOutcome::Stopped
            | process::ManagedOutcome::AlreadyExited
            | process::ManagedOutcome::StaleRecordReconciled => Ok(()),
            process::ManagedOutcome::IdentityMismatch => Err(AdapterError::Command(
                "managed Waybar identity mismatch; no signal was sent".into(),
            )),
            process::ManagedOutcome::Failed(reason) => Err(AdapterError::Command(reason)),
        }
    }

    fn reload(&self) -> Result<(), AdapterError> {
        let paths = RicekitPaths::from_env();
        if !process::managed_pid_running(&paths, self.name()) {
            return Err(AdapterError::Unsupported(
                self.name().into(),
                "running Waybar instance is not managed by RiceKit".into(),
            ));
        }
        let signalled = process::signal_managed(&paths, self.name(), "USR2")
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        if !signalled {
            Err(AdapterError::Command(
                "managed Waybar process disappeared before reload".into(),
            ))
        } else {
            Ok(())
        }
    }
}
