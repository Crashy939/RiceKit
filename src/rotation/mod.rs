// SPDX-License-Identifier: GPL-3.0-or-later
//! Rotation module (v0.5.0): collections, approvals, scheduling and execution.

pub mod approval;
pub mod backends;
pub mod collection;
pub mod config;
pub mod eligibility;
pub mod executor;
pub mod history;
pub mod recovery;
pub mod scheduler;
pub mod selection;
pub mod session;
pub mod transaction;

use crate::error::Result;
use crate::system::filesystem::RicekitPaths;

#[derive(Debug, Clone)]
pub struct Rotation {
    paths: RicekitPaths,
}

impl Rotation {
    pub fn open(paths: &RicekitPaths) -> Self {
        Self {
            paths: paths.clone(),
        }
    }

    pub fn config(&self) -> Result<config::RotationConfig> {
        config::RotationConfig::load(&self.paths)
    }

    pub fn collections(&self) -> Result<collection::Collections> {
        collection::Collections::load(&self.paths)
    }

    pub fn approvals(&self) -> Result<approval::Approvals> {
        approval::Approvals::load(&self.paths)
    }

    pub fn state(&self) -> Result<selection::RotationState> {
        selection::RotationState::load(&self.paths)
    }

    pub fn run(
        &self,
        spec: &str,
        scheduled: bool,
        dry_run: bool,
    ) -> Result<executor::RotationExecution> {
        executor::run(&self.paths, spec, scheduled, dry_run)
    }

    pub fn run_manual_reviewed(
        &self,
        spec: &str,
        reviewed_fingerprint: &str,
    ) -> Result<executor::RotationExecution> {
        executor::run_manual_reviewed(&self.paths, spec, reviewed_fingerprint)
    }

    pub fn recover(&self, dry_run: bool) -> Result<Vec<String>> {
        recovery::recover(&self.paths, dry_run)
    }
}
