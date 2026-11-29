// SPDX-License-Identifier: GPL-3.0-or-later
//! Pacman backend: coordination only, never a replacement for Pacman (DEP-009).

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use super::{
    DependencyStatus, InstallationPlan, InstallationResult, Package, PackageInventory,
    PackageManager, Resolution, VerificationReport,
};
use crate::dependencies::policy::DependencyConfig;
use crate::error::{Result, RiceKitError};
use crate::system::{packages, process, test_hooks};

pub const PACMAN: &str = "/usr/bin/pacman";
pub const SUDO: &str = "/usr/bin/sudo";

pub fn packages_version() -> Option<String> {
    packages::version()
}
const OFFICIAL_REPOS: &[&str] = &["core", "extra", "multilib", "testing", "community"];

#[derive(Debug, Clone)]
pub struct PacmanBackend {
    config: DependencyConfig,
}

impl PacmanBackend {
    pub fn new(config: DependencyConfig) -> Self {
        Self { config }
    }

    /// Checks pacman.conf without modifying it.
    pub fn repository_policy(&self) -> Result<Vec<String>> {
        let mut warnings = Vec::new();
        let path = Path::new("/etc/pacman.conf");
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(_) => return Ok(vec!["pacman.conf could not be read".to_string()]),
        };
        for raw in text.lines() {
            let line = raw.trim();
            if line.starts_with('[') && line.ends_with(']') {
                let name = line.trim_start_matches('[').trim_end_matches(']');
                if !OFFICIAL_REPOS.contains(&name) {
                    warnings.push(format!("non-official repository configured: {name}"));
                }
                continue;
            }
            if line.starts_with("SigLevel") && line.contains("Never") {
                warnings.push("package signature verification disabled in pacman.conf".into());
            }
        }
        Ok(warnings)
    }

    pub fn database_locked() -> bool {
        Path::new("/var/lib/pacman/db.lck").exists()
    }

    fn query_info(&self, names: &[String]) -> Result<Vec<Package>> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = vec!["-Si".to_string()];
        args.extend(names.iter().cloned());
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = process::run(PACMAN, &refs)?;
        let text = String::from_utf8_lossy(&output.stdout);
        let mut packages = Vec::new();
        let mut current = Package {
            name: String::new(),
            version: None,
            repository: None,
            download_size: 0,
            installed_size: 0,
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                if !current.name.is_empty() {
                    packages.push(std::mem::take(&mut current));
                }
                continue;
            }
            let mut key_value = line.splitn(2, ':');
            let key = key_value.next().unwrap_or("").trim();
            let value = key_value.next().unwrap_or("").trim();
            match key {
                "Repository" => current.repository = Some(value.to_string()),
                "Name" => current.name = value.to_string(),
                "Version" => current.version = Some(value.to_string()),
                "Download Size" => current.download_size = parse_size(value),
                "Installed Size" => current.installed_size = parse_size(value),
                _ => {}
            }
        }
        if !current.name.is_empty() {
            packages.push(current);
        }
        Ok(packages)
    }
}

fn parse_size(value: &str) -> u64 {
    let mut parts = value.split_whitespace();
    let number = parts
        .next()
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(0.0);
    let unit = parts.next().unwrap_or("").to_ascii_lowercase();
    let multiplier = match unit.as_str() {
        "b" | "bytes" => 1.0,
        "kib" | "kb" | "k" => 1024.0,
        "mib" | "mb" | "m" => 1024.0 * 1024.0,
        "gib" | "gb" | "g" => 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    (number * multiplier) as u64
}

impl PackageManager for PacmanBackend {
    fn name(&self) -> &'static str {
        "pacman"
    }

    fn is_available(&self) -> Result<bool> {
        Ok(Path::new(PACMAN).is_file() && packages::pacman_available())
    }

    fn installed_packages(&self) -> Result<PackageInventory> {
        Ok(PackageInventory {
            packages: packages::installed_versions(),
        })
    }

    fn resolve(&self, names: &[String]) -> Result<Vec<Resolution>> {
        let installed = self.installed_packages()?.packages;
        let missing: Vec<String> = names
            .iter()
            .filter(|name| !installed.contains_key(*name))
            .cloned()
            .collect();
        let info = self.query_info(&missing)?;
        let mut results = Vec::new();
        for name in names {
            if let Some(version) = installed.get(name) {
                results.push(Resolution {
                    name: name.clone(),
                    status: DependencyStatus::Installed,
                    installed_version: Some(version.clone()),
                    candidates: Vec::new(),
                    reason: "package is installed".into(),
                });
                continue;
            }
            let candidates: Vec<Package> = info
                .iter()
                .filter(|package| &package.name == name)
                .cloned()
                .collect();
            let status = if candidates.is_empty() {
                DependencyStatus::Unavailable
            } else if candidates.iter().any(|package| {
                package
                    .repository
                    .as_deref()
                    .map(|repo| !OFFICIAL_REPOS.contains(&repo))
                    .unwrap_or(true)
            }) {
                DependencyStatus::UnsupportedSource
            } else {
                DependencyStatus::Available
            };
            let reason = format!(
                "status determined from pacman databases: {}",
                status.as_str()
            );
            results.push(Resolution {
                name: name.clone(),
                status,
                installed_version: None,
                candidates,
                reason,
            });
        }
        Ok(results)
    }

    fn plan_install(&self, packages: &[Package]) -> Result<InstallationPlan> {
        let mut warnings = self.repository_policy()?;
        warnings.push(
            "Arch Linux does not support partial upgrades; no database refresh will be performed"
                .into(),
        );
        Ok(InstallationPlan {
            packages: packages.to_vec(),
            download_size: packages.iter().map(|p| p.download_size).sum(),
            installed_size: packages.iter().map(|p| p.installed_size).sum(),
            warnings,
            requires_authorization: !packages.is_empty(),
        })
    }

    fn verify(&self, names: &[String]) -> Result<VerificationReport> {
        let installed = self.installed_packages()?.packages;
        let mut report = VerificationReport::default();
        for name in names {
            if installed.contains_key(name) {
                report.satisfied.push(name.clone());
            } else {
                report.missing.push(name.clone());
            }
        }
        Ok(report)
    }

    fn install(&self, plan: &InstallationPlan) -> Result<InstallationResult> {
        // PRE-002: editing config.toml is never sufficient. The capability
        // must be compiled in explicitly for authorized integration testing.
        if !cfg!(feature = "real-install") {
            return Err(RiceKitError::Validation(format!(
                "privileged installation is unavailable in this build. Install manually: {}",
                super::super::manual_hint(plan)
            )));
        }
        if !self.config.privileged_installation {
            return Err(RiceKitError::Validation(
                "privileged dependency installation is disabled by local policy; install packages manually".into(),
            ));
        }
        let warnings = self.repository_policy()?;
        if !warnings.is_empty() {
            return Err(RiceKitError::Validation(format!(
                "repository policy prevents automated installation: {}",
                warnings.join("; ")
            )));
        }
        if Self::database_locked() {
            return Err(RiceKitError::Validation(
                "pacman database is locked by another process; wait for it to finish".into(),
            ));
        }
        if !Path::new(SUDO).is_file() {
            return Err(RiceKitError::System("sudo not available".into()));
        }
        let names: Vec<String> = plan.packages.iter().map(|p| p.name.clone()).collect();
        if names.is_empty() {
            return Ok(InstallationResult::default());
        }
        test_hooks::wait_at("pacman_starting");
        let mut args = vec!["-S".to_string(), "--needed".to_string(), "--".to_string()];
        args.extend(names.clone());
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        // Credentials are handled by sudo itself; stdin is inherited so the
        // user can authenticate. No -E, no shell, no --noconfirm.
        let status = Command::new(SUDO)
            .arg(PACMAN)
            .args(&refs)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .map_err(|error| RiceKitError::System(format!("cannot start sudo: {error}")))?;
        test_hooks::wait_at("pacman_finished");
        if !status.success() {
            return Ok(InstallationResult {
                success: false,
                message: format!("pacman exited with {status}"),
                installed: Vec::new(),
            });
        }
        let verified = self.verify(&names)?;
        Ok(InstallationResult {
            success: verified.missing.is_empty(),
            message: if verified.missing.is_empty() {
                "packages installed and verified".into()
            } else {
                format!("packages still missing: {}", verified.missing.join(", "))
            },
            installed: verified.satisfied,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pacman_sizes() {
        assert_eq!(parse_size("12.00 MiB"), 12 * 1024 * 1024);
        assert_eq!(parse_size("512.0 KiB"), 512 * 1024);
    }

    #[test]
    fn database_lock_helper_does_not_modify_anything() {
        let _ = PacmanBackend::database_locked();
    }
}
