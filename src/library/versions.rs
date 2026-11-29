// SPDX-License-Identifier: GPL-3.0-or-later
//! Lightweight semantic version handling (LIB-007).
//!
//! Implements the subset needed by RiceKit: MAJOR.MINOR.PATCH with an optional
//! pre-release suffix. Build metadata is ignored. No new crate is needed.

use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub prerelease: Option<String>,
}

impl Version {
    pub fn parse(input: &str) -> Self {
        let (core, prerelease) = match input.split_once('-') {
            Some((core, pre)) => (core, Some(pre.split('+').next().unwrap_or(pre).to_string())),
            None => (input.split('+').next().unwrap_or(input), None),
        };
        let mut parts = core.split('.');
        let number = |value: Option<&str>| value.and_then(|v| v.parse().ok()).unwrap_or(0);
        Self {
            major: number(parts.next()),
            minor: number(parts.next()),
            patch: number(parts.next()),
            prerelease,
        }
    }

    pub fn is_stable(&self) -> bool {
        self.prerelease.is_none()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.prerelease {
            Some(pre) => write!(
                formatter,
                "{}.{}.{}-{pre}",
                self.major, self.minor, self.patch
            ),
            None => write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (&self.prerelease, &other.prerelease) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(left), Some(right)) => compare_prerelease(left, right),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_prerelease(left: &str, right: &str) -> Ordering {
    let mut left_parts = left.split('.');
    let mut right_parts = right.split('.');
    loop {
        match (left_parts.next(), right_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) => {
                let order = match (a.parse::<u64>(), b.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    _ => a.cmp(b),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// Selects the newest stable version, or the newest pre-release if no stable
/// version exists.
pub fn select_latest<'a>(versions: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut all: Vec<Version> = versions.map(Version::parse).collect();
    all.sort();
    let stable: Vec<_> = all.iter().filter(|version| version.is_stable()).collect();
    let chosen = stable.last().copied().or_else(|| all.last())?;
    Some(chosen.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_version_ordering() {
        assert!(Version::parse("1.9.0") < Version::parse("1.10.0"));
        assert!(Version::parse("1.10.0") < Version::parse("2.0.0-beta.1"));
        assert!(Version::parse("2.0.0-beta.1") < Version::parse("2.0.0"));
    }

    #[test]
    fn stable_is_preferred() {
        let versions = ["1.0.0", "2.0.0-beta.1", "1.5.0"];
        assert_eq!(
            select_latest(versions.iter().copied()).as_deref(),
            Some("1.5.0")
        );
        let only_pre = ["2.0.0-beta.1", "2.0.0-alpha.1"];
        assert_eq!(
            select_latest(only_pre.iter().copied()).as_deref(),
            Some("2.0.0-beta.1")
        );
    }
}
