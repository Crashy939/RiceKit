// SPDX-License-Identifier: GPL-3.0-or-later
//! Remote catalog format and validation (REMOTE-006/012).

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{Result, RiceKitError};
use crate::manifest::validator::validate_id_pattern;
use crate::system::filesystem::{now_rfc3339, safe_relative_path};

use super::transport;

pub const CATALOG_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogRepository {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub sequence: u64,
    pub generated_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogPackage {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub distributions: Vec<String>,
    #[serde(default)]
    pub compositors: Vec<String>,
    #[serde(default)]
    pub components: Vec<String>,
    pub archive: String,
    pub archive_sha256: String,
    pub archive_size: u64,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub preview_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub schema_version: u32,
    pub repository: CatalogRepository,
    #[serde(default)]
    pub packages: Vec<CatalogPackage>,
}

impl Catalog {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes)
            .map_err(|error| RiceKitError::Validation(format!("catalog is not UTF-8: {error}")))?;
        let catalog: Self = toml::from_str(text)
            .map_err(|error| RiceKitError::Validation(format!("invalid index.toml: {error}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != CATALOG_SCHEMA_VERSION {
            return Err(RiceKitError::Validation(format!(
                "unsupported catalog schema_version {}",
                self.schema_version
            )));
        }
        if !validate_id_pattern(&self.repository.id) {
            return Err(RiceKitError::Validation(
                "invalid catalog repository id".into(),
            ));
        }
        if self.packages.len() > 10_000 {
            return Err(RiceKitError::Validation(
                "catalog has too many packages".into(),
            ));
        }
        for package in &self.packages {
            if !validate_id_pattern(&package.id) {
                return Err(RiceKitError::Validation(format!(
                    "invalid package id: {}",
                    package.id
                )));
            }
            if semver::Version::parse(&package.version).is_err() {
                return Err(RiceKitError::Validation(format!(
                    "invalid package version: {}",
                    package.version
                )));
            }
            safe_relative_path(&package.archive)?;
            if !is_sha256_hex(&package.archive_sha256) || package.archive_size == 0 {
                return Err(RiceKitError::Validation(format!(
                    "invalid integrity metadata for {}@{}",
                    package.id, package.version
                )));
            }
            if let Some(preview) = &package.preview {
                safe_relative_path(preview)?;
            }
        }
        Ok(())
    }

    pub fn is_expired(&self) -> bool {
        self.repository.expires_at.as_str() < now_rfc3339().as_str()
    }

    pub fn find(&self, id: &str, version: Option<&str>) -> Result<&CatalogPackage> {
        let matches: Vec<_> = self
            .packages
            .iter()
            .filter(|package| {
                package.id == id
                    && version
                        .map(|value| package.version == value)
                        .unwrap_or(true)
            })
            .collect();
        match version {
            Some(version) => matches
                .into_iter()
                .find(|package| package.version == version)
                .ok_or_else(|| {
                    RiceKitError::Validation(format!("package not found: {id}@{version}"))
                }),
            None => {
                let mut versions: Vec<(semver::Version, &CatalogPackage)> = matches
                    .into_iter()
                    .filter_map(|package| {
                        semver::Version::parse(&package.version)
                            .ok()
                            .map(|version| (version, package))
                    })
                    .collect();
                versions.sort_by(|left, right| left.0.cmp(&right.0));
                let stable: Vec<_> = versions.iter().filter(|(v, _)| v.pre.is_empty()).collect();
                let chosen: &(semver::Version, &CatalogPackage) = if let Some(last) = stable.last()
                {
                    last
                } else {
                    versions.last().ok_or_else(|| {
                        RiceKitError::Validation(format!("package not found: {id}"))
                    })?
                };
                Ok(chosen.1)
            }
        }
    }

    pub fn archive_url(&self, catalog_url: &str, package: &CatalogPackage) -> Result<String> {
        let base = Url::parse(catalog_url)
            .map_err(|error| RiceKitError::Validation(format!("invalid catalog URL: {error}")))?;
        let resolved = base
            .join(&package.archive)
            .map_err(|error| RiceKitError::Validation(format!("invalid archive path: {error}")))?;
        if resolved.host_str() != base.host_str() || resolved.port() != base.port() {
            return Err(RiceKitError::security(
                "archive URL points to a different origin than the catalog",
            ));
        }
        transport::validate_catalog_url(resolved.as_str())?;
        Ok(resolved.to_string())
    }
}

fn is_sha256_hex(value: &str) -> bool {
    let value = value.strip_prefix("sha256:").unwrap_or(value);
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog_text() -> String {
        r#"schema_version = 1
[repository]
id = "community"
name = "Community"
description = "test"
sequence = 1
generated_at = "2026-11-29T00:00:00Z"
expires_at = "2099-01-01T00:00:00Z"
[[packages]]
id = "tokyo-night"
name = "Tokyo Night"
version = "1.0.0"
archive = "packages/tokyo-1.0.0.tar.zst"
archive_sha256 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
archive_size = 100
"#
        .to_string()
    }

    #[test]
    fn parses_and_finds_latest_stable() {
        let mut text = catalog_text();
        text.push_str(
            r#"[[packages]]
id = "tokyo-night"
name = "Tokyo Night"
version = "2.0.0-beta.1"
archive = "packages/tokyo-2.tar.zst"
archive_sha256 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
archive_size = 100
"#,
        );
        let catalog = Catalog::parse(text.as_bytes()).unwrap();
        assert_eq!(catalog.find("tokyo-night", None).unwrap().version, "1.0.0");
        assert!(catalog.find("tokyo-night", Some("2.0.0-beta.1")).is_ok());
    }

    #[test]
    fn rejects_cross_origin_archives() {
        let catalog = Catalog::parse(catalog_text().as_bytes()).unwrap();
        let package = &catalog.packages[0];
        assert!(catalog
            .archive_url("https://example.org/index.toml", package)
            .is_ok());
        let absolute = CatalogPackage {
            archive: "https://other.org/x.tar.zst".into(),
            ..package.clone()
        };
        assert!(catalog
            .archive_url("https://example.org/index.toml", &absolute)
            .is_err());
    }
}
