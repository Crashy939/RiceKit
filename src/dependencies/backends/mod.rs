// SPDX-License-Identifier: GPL-3.0-or-later
//! Package manager abstraction (DEP-002).

#[cfg(debug_assertions)]
pub mod mock;
pub mod pacman;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DependencyStatus {
    Installed,
    Missing,
    Available,
    Unavailable,
    VersionMismatch,
    Provided,
    AmbiguousProvider,
    UnsupportedSource,
    Unknown,
}

impl DependencyStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Installed => "installed",
            Self::Missing => "missing",
            Self::Available => "available",
            Self::Unavailable => "unavailable",
            Self::VersionMismatch => "version_mismatch",
            Self::Provided => "provided",
            Self::AmbiguousProvider => "ambiguous_provider",
            Self::UnsupportedSource => "unsupported_source",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub repository: Option<String>,
    #[serde(default)]
    pub download_size: u64,
    #[serde(default)]
    pub installed_size: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageInventory {
    pub packages: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    pub name: String,
    pub status: DependencyStatus,
    #[serde(default)]
    pub installed_version: Option<String>,
    #[serde(default)]
    pub candidates: Vec<Package>,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallationPlan {
    pub packages: Vec<Package>,
    pub download_size: u64,
    pub installed_size: u64,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub requires_authorization: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallationResult {
    pub success: bool,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub installed: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationReport {
    pub satisfied: Vec<String>,
    pub missing: Vec<String>,
}

/// Operations a package backend can perform.
pub trait PackageManager {
    fn name(&self) -> &'static str;
    fn is_available(&self) -> Result<bool>;
    fn installed_packages(&self) -> Result<PackageInventory>;
    fn resolve(&self, names: &[String]) -> Result<Vec<Resolution>>;
    fn plan_install(&self, packages: &[Package]) -> Result<InstallationPlan>;
    fn verify(&self, names: &[String]) -> Result<VerificationReport>;
    /// May only be called after policy checks and explicit authorization.
    fn install(&self, plan: &InstallationPlan) -> Result<InstallationResult>;
}

/// Backend selected for this process. Test backend is compiled only in debug.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    Pacman,
    #[cfg(debug_assertions)]
    Mock,
}

pub fn backend_kind() -> BackendKind {
    #[cfg(debug_assertions)]
    {
        if std::env::var("RICEKIT_TEST_DEPS_BACKEND").as_deref() == Ok("mock") {
            return BackendKind::Mock;
        }
    }
    BackendKind::Pacman
}

pub fn fixture_path() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        std::env::var_os("RICEKIT_TEST_DEPS_FIXTURE").map(PathBuf::from)
    }
    #[cfg(not(debug_assertions))]
    None
}

pub fn package_error(message: impl Into<String>) -> RiceKitError {
    RiceKitError::System(message.into())
}
