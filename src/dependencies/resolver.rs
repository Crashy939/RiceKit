// SPDX-License-Identifier: GPL-3.0-or-later
//! Dependency resolution (DEP-007).

use serde::Serialize;

use crate::error::Result;
use crate::manifest::Manifest;

use super::backends::{DependencyStatus, PackageManager, Resolution};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolutionReport {
    pub rice_id: String,
    pub version: String,
    pub required: Vec<Resolution>,
    pub optional: Vec<Resolution>,
    pub required_satisfied: usize,
    pub optional_satisfied: usize,
    pub status: String,
}

fn dedupe(names: &[String]) -> Vec<String> {
    let mut seen = Vec::new();
    for name in names {
        if !seen.contains(name) {
            seen.push(name.clone());
        }
    }
    seen.sort();
    seen
}

pub fn resolve(manager: &dyn PackageManager, manifest: &Manifest) -> Result<ResolutionReport> {
    let required_names = dedupe(&manifest.dependencies.required);
    let optional_names = dedupe(&manifest.dependencies.optional);
    let mut required = manager.resolve(&required_names)?;
    let mut optional = manager.resolve(&optional_names)?;
    required.sort_by(|left, right| left.name.cmp(&right.name));
    optional.sort_by(|left, right| left.name.cmp(&right.name));

    let is_satisfied = |item: &Resolution| {
        matches!(
            item.status,
            DependencyStatus::Installed | DependencyStatus::Provided
        )
    };
    let required_satisfied = required.iter().filter(|item| is_satisfied(item)).count();
    let optional_satisfied = optional.iter().filter(|item| is_satisfied(item)).count();
    let missing = required.len() - required_satisfied;
    let status = if missing == 0 {
        "Satisfied".to_string()
    } else {
        format!("Missing required dependencies: {missing}")
    };
    Ok(ResolutionReport {
        rice_id: manifest.rice.id.clone(),
        version: manifest.rice.version.clone(),
        required,
        optional,
        required_satisfied,
        optional_satisfied,
        status,
    })
}
