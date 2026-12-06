//! Command line definition. This module only describes user input.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Top-level `ricectl` argument parser.
#[derive(Debug, Parser)]
#[command(
    name = "ricectl",
    version = "0.2.0",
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

    /// Search the local library.
    Search {
        query: String,
        #[arg(long)]
        component: Option<String>,
        #[arg(long)]
        favorite: bool,
        #[arg(long)]
        compatible: bool,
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
