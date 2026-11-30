// SPDX-License-Identifier: GPL-3.0-or-later
//! Manifest subsystem: schema, parser and validator.

pub mod parser;
pub mod schema;
pub mod validator;

pub use parser::{load_rice, parse_file, parse_str, MANIFEST_FILE};
pub use schema::{
    Assets, Compatibility, Components, Dependencies, Dotfile, HyprlandCompatibility,
    HyprlandRuntimeExpectation, Manifest, RiceMetadata, SUPPORTED_SCHEMA_VERSION,
};
pub use validator::{
    validate_manifest, ValidationReport, SUPPORTED_COMPONENTS, SUPPORTED_COMPOSITORS,
    SUPPORTED_DISTRIBUTIONS,
};
