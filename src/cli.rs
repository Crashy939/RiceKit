// SPDX-License-Identifier: GPL-3.0-or-later
//! Command line definition. This module only describes user input.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Top-level `ricectl` argument parser.
#[derive(Debug, Parser)]
#[command(
    name = "ricectl",
    version = "0.6.1",
    about = "RiceKit — declarative Linux desktop rice manager",
    long_about = None
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    /// Enable debug logging in the RiceKit log file.
    #[arg(long, global = true)]
    pub verbose: bool,
}

/// Available `ricectl` commands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Check the system, directories and dependencies.
    Doctor,

    /// Validate a local rice manifest.
    Validate { path: PathBuf },

    /// Show information about a local path or library rice.
    Info {
        /// Local path, rice id or id@version.
        rice: String,
        /// Emit JSON instead of human-readable text.
        #[arg(long)]
        json: bool,
    },

    /// Apply a local path, rice id or id@version.
    Apply {
        /// Local path, rice id or id@version.
        rice: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(short = 'y', long)]
        yes: bool,
        /// Install missing required dependencies first (explicit consent).
        #[arg(long)]
        install_deps: bool,
    },

    /// Import a local rice into the library.
    Import {
        /// Path to the rice directory.
        path: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },

    /// List rices in the local library.
    List {
        #[arg(long)]
        verbose: bool,
        #[arg(long)]
        favorites: bool,
        #[arg(long)]
        compatible: bool,
        #[arg(long)]
        all_versions: bool,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        json: bool,
    },

    /// Search the local library and optionally cached remote catalogs.
    Search {
        query: String,
        #[arg(long)]
        component: Option<String>,
        #[arg(long)]
        favorite: bool,
        #[arg(long)]
        compatible: bool,
        #[arg(long)]
        remote: bool,
        #[arg(long)]
        repo: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },

    /// Verify package integrity.
    Verify {
        /// Rice id or id@version.
        rice: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },

    /// Remove a rice from the local library.
    Remove {
        /// Rice id or id@version.
        rice: String,
        #[arg(long)]
        all_versions: bool,
    },

    /// Mark a rice as favorite.
    Favorite { rice: String },
    /// Remove a rice from favorites.
    Unfavorite { rice: String },

    /// Export a package to a user-chosen directory.
    Export {
        /// Rice id or id@version.
        rice: String,
        destination: PathBuf,
    },

    /// Select and apply a random eligible rice.
    Random {
        #[arg(long)]
        favorites: bool,
        #[arg(long)]
        tag: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        include_current: bool,
    },

    /// Manage named collections of pinned rices.
    Collection {
        #[command(subcommand)]
        action: CollectionCommand,
    },

    /// Configure and run desktop rotation.
    Rotation {
        #[command(subcommand)]
        action: RotationCommand,
    },

    /// Inspect and manage rice dependencies.
    Deps {
        #[command(subcommand)]
        action: DepsCommand,
    },

    /// Administer remote repositories.
    Repo {
        #[command(subcommand)]
        action: RepoCommand,
    },

    /// Administer trusted public keys.
    Trust {
        #[command(subcommand)]
        action: TrustCommand,
    },

    /// Download and import a remote package (never applies it).
    Download {
        /// repository/package[@version] or package[@version].
        package: String,
        #[arg(long)]
        dry_run: bool,
    },

    /// List available updates for locally imported remote packages.
    Updates {
        #[arg(long)]
        json: bool,
    },

    /// Download a newer version into the local library (does not apply it).
    Update { package: String },

    /// Inspect or clean the remote cache.
    Cache {
        #[command(subcommand)]
        action: CacheCommand,
    },

    /// Pack a local rice into tar.zst.
    Pack {
        source: std::path::PathBuf,
        destination: std::path::PathBuf,
    },

    /// Inspect or repair the local library.
    Library {
        #[command(subcommand)]
        action: LibraryCommand,
    },

    /// Back up the currently managed configuration files.
    Backup,

    /// Restore a backup (the last one by default).
    Rollback {
        #[arg(value_name = "BACKUP_ID")]
        backup_id: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },

    /// List available backups.
    Backups,

    /// Show the active rice and known component state.
    Status {
        #[arg(long)]
        verbose: bool,
        #[arg(long)]
        json: bool,
    },

    /// Detect and reconcile incomplete transactions.
    Recover {
        #[arg(long)]
        dry_run: bool,
    },

    /// Show the transaction history.
    Transactions {
        #[arg(long)]
        id: Option<String>,
    },
}

/// Subcommands of `ricectl collection`.
#[derive(Debug, Subcommand)]
pub enum CollectionCommand {
    Create {
        name: String,
    },
    Add {
        name: String,
        rice: String,
    },
    Remove {
        name: String,
        rice: String,
    },
    Reorder {
        name: String,
        rice: String,
        position: usize,
    },
    List {
        #[arg(long)]
        json: bool,
    },
    Info {
        name: String,
        #[arg(long)]
        json: bool,
    },
    Delete {
        name: String,
    },
}

/// Subcommands of `ricectl rotation`.
#[derive(Debug, Subcommand)]
pub enum RotationCommand {
    Configure,
    Schedule {
        #[arg(long)]
        dry_run: bool,
    },
    Enable,
    Disable,
    Pause,
    Resume,
    Status {
        #[arg(long)]
        verbose: bool,
        #[arg(long)]
        json: bool,
    },
    Next {
        #[arg(long)]
        dry_run: bool,
    },
    Previous {
        #[arg(long)]
        dry_run: bool,
    },
    Run {
        #[arg(long)]
        scheduled: bool,
        #[arg(long)]
        dry_run: bool,
    },
    History {
        #[arg(long)]
        verbose: bool,
        #[arg(long)]
        json: bool,
    },
    Doctor {
        #[arg(long)]
        json: bool,
    },
    Recover {
        #[arg(long)]
        dry_run: bool,
    },
    Approve {
        rice: String,
    },
    Revoke {
        rice: String,
    },
    Approvals {
        #[arg(long)]
        json: bool,
    },
}

/// Subcommands of `ricectl deps`.
#[derive(Debug, Subcommand)]
pub enum DepsCommand {
    Check {
        rice: String,
        #[arg(long)]
        json: bool,
    },
    Info {
        rice: String,
    },
    List {
        rice: String,
    },
    Plan {
        rice: String,
        #[arg(long)]
        include_optional: bool,
        #[arg(long)]
        json: bool,
    },
    Install {
        rice: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        include_optional: bool,
    },
    Unused {
        #[arg(long)]
        json: bool,
    },
    History {
        #[arg(long)]
        verbose: bool,
        #[arg(long)]
        id: Option<String>,
    },
    Recover {
        #[arg(long)]
        dry_run: bool,
    },
}

/// Subcommands of `ricectl repo`.
#[derive(Debug, Subcommand)]
pub enum RepoCommand {
    Add {
        id: String,
        url: String,
    },
    Remove {
        id: String,
    },
    List {
        #[arg(long)]
        json: bool,
    },
    Info {
        id: String,
        #[arg(long)]
        json: bool,
    },
    Enable {
        id: String,
    },
    Disable {
        id: String,
    },
    Sync {
        id: Option<String>,
    },
    Build {
        source: std::path::PathBuf,
        output: std::path::PathBuf,
    },
}

/// Subcommands of `ricectl trust`.
#[derive(Debug, Subcommand)]
pub enum TrustCommand {
    Add {
        repository: String,
        public_key: String,
    },
    List {
        #[arg(long)]
        json: bool,
    },
    Info {
        key: String,
        #[arg(long)]
        json: bool,
    },
    Remove {
        key: String,
    },
}

/// Subcommands of `ricectl cache`.
#[derive(Debug, Subcommand)]
pub enum CacheCommand {
    Info,
    Clean {
        #[arg(long)]
        dry_run: bool,
    },
}

/// Subcommands of `ricectl library`.
#[derive(Debug, Subcommand)]
pub enum LibraryCommand {
    /// Report registry/storage inconsistencies.
    Check,
    /// Repair safe inconsistencies.
    Repair {
        #[arg(long)]
        dry_run: bool,
    },
}
