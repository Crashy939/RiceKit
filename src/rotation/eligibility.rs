// SPDX-License-Identifier: GPL-3.0-or-later
//! Candidate eligibility engine (ROT-014/026/027).

use serde::Serialize;

use crate::dependencies::{resolver as dep_resolver, Dependencies};
use crate::error::Result;
use crate::library::Library;
use crate::rotation::approval::Approvals;
use crate::rotation::collection::CollectionEntry;
use crate::rotation::config::RotationConfig;
use crate::system::filesystem::RicekitPaths;

use super::session::{self, SessionStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Eligibility {
    Eligible,
    NotImported,
    NotApproved,
    IntegrityFailed,
    TrustRevoked,
    Incompatible,
    DependenciesMissing,
    UnsupportedComponent,
    ValidationUnavailable,
    SessionUnavailable,
    SessionLocked,
    ConflictDetected,
    RecoveryRequired,
    CurrentlyActive,
}

impl Eligibility {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Eligible => "ELIGIBLE",
            Self::NotImported => "NOT_IMPORTED",
            Self::NotApproved => "NOT_APPROVED",
            Self::IntegrityFailed => "INTEGRITY_FAILED",
            Self::TrustRevoked => "TRUST_REVOKED",
            Self::Incompatible => "INCOMPATIBLE",
            Self::DependenciesMissing => "DEPENDENCIES_MISSING",
            Self::UnsupportedComponent => "UNSUPPORTED_COMPONENT",
            Self::ValidationUnavailable => "VALIDATION_UNAVAILABLE",
            Self::SessionUnavailable => "SESSION_UNAVAILABLE",
            Self::SessionLocked => "SESSION_LOCKED",
            Self::ConflictDetected => "CONFLICT_DETECTED",
            Self::RecoveryRequired => "RECOVERY_REQUIRED",
            Self::CurrentlyActive => "CURRENTLY_ACTIVE",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub entry: CollectionEntry,
    pub eligibility: Eligibility,
    pub reason: String,
}

pub fn evaluate(
    paths: &RicekitPaths,
    library: &Library,
    approvals: &Approvals,
    config: &RotationConfig,
    entries: &[CollectionEntry],
    current: Option<(&str, &str)>,
) -> Result<Vec<Candidate>> {
    let session_status = if config.safety.require_active_session {
        session::assess()
    } else {
        SessionStatus::Ready
    };
    let deps = Dependencies::open(paths)?;
    let backend = deps.backend()?;
    let mut result = Vec::new();

    for entry in entries {
        let spec = format!("{}@{}", entry.id, entry.version);
        let eligibility = if matches!(
            session_status,
            SessionStatus::Unavailable | SessionStatus::Unknown
        ) {
            Eligibility::SessionUnavailable
        } else if session_status == SessionStatus::Locked {
            Eligibility::SessionLocked
        } else if current
            .map(|(id, version)| id == entry.id && version == entry.version)
            .unwrap_or(false)
        {
            Eligibility::CurrentlyActive
        } else if !approvals.is_approved(&entry.id, &entry.version, &entry.content_hash) {
            Eligibility::NotApproved
        } else {
            match library.resolve(&spec) {
                Ok(resolved) => {
                    match resolved.record {
                        Some(record) if record.content_hash == entry.content_hash => {
                            let (_root, manifest) = crate::manifest::load_rice(&resolved.root)?;
                            if crate::manifest::validator::check_compatibility(&manifest).is_err() {
                            Eligibility::Incompatible
                        } else if crate::manifest::validator::check_dependencies(&manifest).is_err()
                            || !dep_resolver::resolve(backend.as_ref(), &manifest)?
                                .required
                                .iter()
                                .all(|item| matches!(item.status, crate::dependencies::backends::DependencyStatus::Installed))
                        {
                            Eligibility::DependenciesMissing
                        } else if manifest.components.applications().iter().any(|name| {
                            !crate::adapters::is_supported(name)
                        }) {
                            Eligibility::UnsupportedComponent
                        } else {
                            Eligibility::Eligible
                        }
                        }
                        _ => Eligibility::IntegrityFailed,
                    }
                }
                Err(_) => Eligibility::NotImported,
            }
        };
        let reason = eligibility.as_str().to_string();
        result.push(Candidate {
            entry: entry.clone(),
            eligibility,
            reason,
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eligibility_names_are_stable() {
        assert_eq!(Eligibility::Eligible.as_str(), "ELIGIBLE");
        assert_eq!(Eligibility::NotApproved.as_str(), "NOT_APPROVED");
    }
}
