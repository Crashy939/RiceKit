// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-only package backend (DEBUG BUILDS ONLY).
//!
//! It can never be selected by a release binary and is controlled exclusively
//! by explicit test environment variables.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

use super::{
    BackendKind, DependencyStatus, InstallationPlan, InstallationResult, Package, PackageInventory,
    PackageManager, Resolution, VerificationReport,
};
use crate::error::{Result, RiceKitError};
use crate::system::test_hooks;

#[derive(Debug, Clone, Deserialize)]
struct Fixture {
    #[serde(default)]
    installed: BTreeMap<String, String>,
    #[serde(default)]
    available: BTreeMap<String, PackageSpec>,
}

#[derive(Debug, Clone, Deserialize)]
struct PackageSpec {
    #[serde(default)]
    version: String,
    #[serde(default)]
    repository: String,
    #[serde(default)]
    download_size: u64,
    #[serde(default)]
    installed_size: u64,
}

#[derive(Debug, Clone)]
pub struct MockBackend {
    fixture: Fixture,
}

impl MockBackend {
    pub fn load() -> Result<Self> {
        if super::backend_kind() != BackendKind::Mock {
            return Err(RiceKitError::System("mock backend not selected".into()));
        }
        let path: PathBuf = super::fixture_path()
            .ok_or_else(|| RiceKitError::System("mock fixture not configured".into()))?;
        let text = fs::read_to_string(path)?;
        Ok(Self {
            fixture: toml::from_str(&text)?,
        })
    }
}

impl PackageManager for MockBackend {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn is_available(&self) -> Result<bool> {
        Ok(true)
    }

    fn installed_packages(&self) -> Result<PackageInventory> {
        Ok(PackageInventory {
            packages: self.fixture.installed.clone(),
        })
    }

    fn resolve(&self, names: &[String]) -> Result<Vec<Resolution>> {
        let installed = self.fixture.installed.clone();
        let simulate = std::env::var("RICEKIT_TEST_DEPS_SIMULATE_INSTALLED").as_deref() == Ok("1");
        Ok(names
            .iter()
            .map(|name| {
                if simulate {
                    Resolution {
                        name: name.clone(),
                        status: DependencyStatus::Installed,
                        installed_version: Some("simulated".into()),
                        candidates: Vec::new(),
                        reason: "simulated installed state".into(),
                    }
                } else if let Some(version) = installed.get(name) {
                    Resolution {
                        name: name.clone(),
                        status: DependencyStatus::Installed,
                        installed_version: Some(version.clone()),
                        candidates: Vec::new(),
                        reason: "fixture".into(),
                    }
                } else if let Some(spec) = self.fixture.available.get(name) {
                    Resolution {
                        name: name.clone(),
                        status: DependencyStatus::Available,
                        installed_version: None,
                        candidates: vec![Package {
                            name: name.clone(),
                            version: Some(spec.version.clone()),
                            repository: Some(spec.repository.clone()),
                            download_size: spec.download_size,
                            installed_size: spec.installed_size,
                        }],
                        reason: "fixture".into(),
                    }
                } else {
                    Resolution {
                        name: name.clone(),
                        status: DependencyStatus::Unavailable,
                        installed_version: None,
                        candidates: Vec::new(),
                        reason: "fixture".into(),
                    }
                }
            })
            .collect())
    }

    fn plan_install(&self, packages: &[Package]) -> Result<InstallationPlan> {
        Ok(InstallationPlan {
            packages: packages.to_vec(),
            download_size: packages.iter().map(|p| p.download_size).sum(),
            installed_size: packages.iter().map(|p| p.installed_size).sum(),
            warnings: vec!["simulated backend; no real packages will be installed".into()],
            requires_authorization: !packages.is_empty(),
        })
    }

    fn verify(&self, names: &[String]) -> Result<VerificationReport> {
        let mut report = VerificationReport::default();
        for name in names {
            if self.fixture.installed.contains_key(name)
                || std::env::var("RICEKIT_TEST_DEPS_VERIFY_INSTALLED").as_deref() == Ok("1")
            {
                report.satisfied.push(name.clone());
            } else {
                report.missing.push(name.clone());
            }
        }
        Ok(report)
    }

    fn install(&self, plan: &InstallationPlan) -> Result<InstallationResult> {
        test_hooks::wait_at("pacman_starting");
        let behavior =
            std::env::var("RICEKIT_TEST_DEPS_INSTALL").unwrap_or_else(|_| "success".to_string());
        match behavior.as_str() {
            "fail" => Ok(InstallationResult {
                success: false,
                message: "simulated pacman failure".into(),
                installed: Vec::new(),
            }),
            "cancel" => Err(RiceKitError::Cancelled),
            _ => {
                test_hooks::wait_at("pacman_finished");
                Ok(InstallationResult {
                    success: true,
                    message: "simulated installation".into(),
                    installed: plan.packages.iter().map(|p| p.name.clone()).collect(),
                })
            }
        }
    }
}
