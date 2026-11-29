// SPDX-License-Identifier: GPL-3.0-or-later
//! Post-installation verification (DEP-009/015).

use crate::error::Result;
use crate::manifest::Manifest;

use super::backends::PackageManager;
use super::resolver::{resolve, ResolutionReport};

pub fn verify_after_install(
    manager: &dyn PackageManager,
    manifest: &Manifest,
) -> Result<ResolutionReport> {
    resolve(manager, manifest)
}
