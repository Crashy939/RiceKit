// SPDX-License-Identifier: GPL-3.0-or-later
//! Dependency installation planner (DEP-008/016).

use crate::error::{Result, RiceKitError};

use super::backends::{DependencyStatus, InstallationPlan, Package, PackageManager};
use super::resolver::ResolutionReport;

pub fn build_plan(
    manager: &dyn PackageManager,
    report: &ResolutionReport,
    include_optional: bool,
) -> Result<InstallationPlan> {
    let mut selected = Vec::new();
    let mut warnings = Vec::new();

    for item in report.required.iter().chain(report.optional.iter()) {
        let optional = report.optional.iter().any(|entry| entry.name == item.name);
        match item.status {
            DependencyStatus::Installed | DependencyStatus::Provided => continue,
            DependencyStatus::Unavailable => {
                return Err(RiceKitError::Validation(format!(
                    "package is not available in allowed repositories: {}",
                    item.name
                )));
            }
            DependencyStatus::UnsupportedSource => {
                return Err(RiceKitError::Validation(format!(
                    "package source is not allowed: {}",
                    item.name
                )));
            }
            DependencyStatus::AmbiguousProvider => {
                return Err(RiceKitError::Validation(format!(
                    "multiple providers for {}; select one explicitly",
                    item.name
                )));
            }
            DependencyStatus::VersionMismatch => {
                return Err(RiceKitError::Validation(format!(
                    "installed version does not satisfy requirement: {}",
                    item.name
                )));
            }
            DependencyStatus::Available | DependencyStatus::Missing | DependencyStatus::Unknown => {
            }
        }
        if optional && !include_optional {
            warnings.push(format!("optional package not selected: {}", item.name));
            continue;
        }
        let package = item.candidates.first().cloned().unwrap_or(Package {
            name: item.name.clone(),
            version: None,
            repository: None,
            download_size: 0,
            installed_size: 0,
        });
        selected.push(package);
    }

    let mut plan = manager.plan_install(&selected)?;
    for warning in warnings {
        plan.warnings.push(warning);
    }
    Ok(plan)
}
