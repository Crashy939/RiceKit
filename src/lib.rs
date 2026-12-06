// SPDX-License-Identifier: GPL-3.0-or-later
//! RiceKit core library.
//!
//! `ricectl` is only a thin presentation layer: every rule (manifest parsing,
//! validation, planning, backups, application and rollback) lives in this
//! library so a future GUI can reuse it without rewriting the engine.

pub mod adapters;
pub mod cli;
pub mod content;
pub mod core;
pub mod dependencies;
pub mod error;
pub mod library;
pub mod manifest;
pub mod remote;
pub mod rotation;
pub mod system;

pub use error::{Result, RiceKitError};

/// Version shared by the library and the `ricectl` binary.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
