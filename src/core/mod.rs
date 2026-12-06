// SPDX-License-Identifier: GPL-3.0-or-later
//! RiceKit engine: planning, backups, application, rollback and state.
//!
//! This module contains all business logic. The CLI only collects user input
//! and renders the data returned here.

pub mod apply;
pub mod backup;
pub mod confirmation;
pub mod inventory;
pub mod planner;
pub mod reconciliation;
pub mod recovery;
pub mod rollback;
pub mod state;
pub mod transaction;

pub use crate::system::locking::LibraryLock;
pub use transaction::{
    OperationKind, Phase, StateSnapshot, Transaction, TRANSACTION_SCHEMA_VERSION,
};

/// Schema version of the confirmed state file.
pub const STATE_SCHEMA_VERSION: u32 = 2;
