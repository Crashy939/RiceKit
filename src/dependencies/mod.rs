// SPDX-License-Identifier: GPL-3.0-or-later
//! Dependency management layer (v0.4.0).
//!
//! RiceKit coordinates the system package manager; it never replaces it.

pub mod backends;
pub mod inventory;
pub mod planner;
pub mod policy;
pub mod resolver;
pub mod transaction;
pub mod verifier;

use crate::error::Result;
use crate::system::filesystem::RicekitPaths;

#[cfg(debug_assertions)]
use backends::mock::MockBackend;
use backends::{pacman::PacmanBackend, BackendKind, PackageManager};
use policy::DependencyConfig;

/// Manual command shown when privileged installation is unavailable.
pub fn manual_hint(plan: &backends::InstallationPlan) -> String {
    let names: Vec<_> = plan.packages.iter().map(|p| p.name.as_str()).collect();
    format!("sudo /usr/bin/pacman -S --needed -- {}", names.join(" "))
}

#[derive(Debug, Clone)]
pub struct Dependencies {
    paths: RicekitPaths,
    config: DependencyConfig,
}

impl Dependencies {
    pub fn open(paths: &RicekitPaths) -> Result<Self> {
        let config = DependencyConfig::load(paths)?;
        config.validate()?;
        Ok(Self {
            paths: paths.clone(),
            config,
        })
    }

    pub fn config(&self) -> &DependencyConfig {
        &self.config
    }

    pub fn paths(&self) -> &RicekitPaths {
        &self.paths
    }

    /// Selects the backend. The mock backend exists only in debug builds and
    /// only when explicitly requested by the test harness.
    pub fn backend(&self) -> Result<Box<dyn PackageManager>> {
        match backends::backend_kind() {
            BackendKind::Pacman => Ok(Box::new(PacmanBackend::new(self.config.clone()))),
            #[cfg(debug_assertions)]
            BackendKind::Mock => Ok(Box::new(MockBackend::load()?)),
        }
    }
}
