// SPDX-License-Identifier: GPL-3.0-or-later
//! Rotation selection strategies and persisted cursors (ROT-007/008/009).

use std::collections::BTreeSet;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::rotation::collection::CollectionEntry;
use crate::rotation::config::SelectionStrategy;
use crate::system::filesystem::{atomic_write_durable, now_rfc3339, RicekitPaths};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationState {
    pub schema_version: u32,
    #[serde(default)]
    pub cursor: usize,
    #[serde(default)]
    pub shuffle_remaining: Vec<String>,
    #[serde(default)]
    pub shuffle_cycle: u64,
    #[serde(default)]
    pub current: Option<String>,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub pause_reason: String,
    #[serde(default)]
    pub consecutive_failures: usize,
    #[serde(default)]
    pub last_failure: Option<String>,
    #[serde(default)]
    pub last_success: Option<String>,
    #[serde(default)]
    pub recovery_required: bool,
    #[serde(default)]
    pub last_occurrence: Option<String>,
}

impl Default for RotationState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            cursor: 0,
            shuffle_remaining: Vec::new(),
            shuffle_cycle: 0,
            current: None,
            paused: false,
            pause_reason: String::new(),
            consecutive_failures: 0,
            last_failure: None,
            last_success: None,
            recovery_required: false,
            last_occurrence: None,
        }
    }
}

impl RotationState {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.state_dir().join("rotation-state.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(&path)?;
        Ok(toml::from_str(&text)?)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let path = paths.state_dir().join("rotation-state.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    pub fn key(entry: &CollectionEntry) -> String {
        format!("{}@{}", entry.id, entry.version)
    }
}

fn random_index(len: usize, seed: u64) -> usize {
    let value = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (value >> 33) as usize % len
}

fn seed() -> u64 {
    #[cfg(debug_assertions)]
    {
        if let Ok(value) = std::env::var("RICEKIT_TEST_ROTATION_SEED") {
            if let Ok(value) = value.parse::<u64>() {
                return value;
            }
        }
    }
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

/// Selects a candidate without mutating persisted progress.
pub fn select(
    eligible: &[CollectionEntry],
    strategy: SelectionStrategy,
    state: &RotationState,
) -> Option<CollectionEntry> {
    if eligible.is_empty() {
        return None;
    }
    match strategy {
        SelectionStrategy::Sequential => Some(eligible[state.cursor % eligible.len()].clone()),
        SelectionStrategy::Random => Some(eligible[random_index(eligible.len(), seed())].clone()),
        SelectionStrategy::Shuffle => {
            let available: BTreeSet<String> = eligible.iter().map(RotationState::key).collect();
            let remaining: Vec<String> = state
                .shuffle_remaining
                .iter()
                .filter(|key| available.contains(*key))
                .cloned()
                .collect();
            let pool = if remaining.is_empty() {
                available.iter().cloned().collect::<Vec<_>>()
            } else {
                remaining
            };
            if pool.is_empty() {
                return None;
            }
            let chosen = pool[random_index(pool.len(), seed())].clone();
            eligible
                .iter()
                .find(|entry| RotationState::key(entry) == chosen)
                .cloned()
        }
    }
}

/// Commits selection progress after a successful application.
pub fn commit_success(
    state: &mut RotationState,
    entries: &[CollectionEntry],
    selected: &CollectionEntry,
) {
    let key = RotationState::key(selected);
    state.current = Some(key.clone());
    state.last_success = Some(now_rfc3339());
    state.consecutive_failures = 0;
    match entries
        .iter()
        .position(|entry| RotationState::key(entry) == key)
    {
        Some(position) => state.cursor = (position + 1) % entries.len().max(1),
        None => state.cursor = 0,
    }
    let available: BTreeSet<String> = entries.iter().map(RotationState::key).collect();
    if state.shuffle_remaining.is_empty() {
        // First draw of a cycle: remember every other eligible entry so the
        // next draws cannot repeat one before the bag is exhausted.
        state.shuffle_remaining = available
            .iter()
            .filter(|value| **value != key)
            .cloned()
            .collect();
    } else {
        state
            .shuffle_remaining
            .retain(|value| available.contains(value) && value != &key);
    }
    if state.shuffle_remaining.is_empty() {
        state.shuffle_cycle = state.shuffle_cycle.wrapping_add(1);
    }
}

pub fn record_failure(state: &mut RotationState, reason: &str) {
    state.consecutive_failures += 1;
    state.last_failure = Some(now_rfc3339());
    state.paused = true;
    state.pause_reason = format!("rotation failed: {reason}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str) -> CollectionEntry {
        CollectionEntry {
            id: id.into(),
            version: "1.0.0".into(),
            content_hash: "sha256:x".into(),
            provenance: "local".into(),
            approved: true,
            approved_at: None,
        }
    }

    #[test]
    fn sequential_wraps_and_commits() {
        let entries = vec![entry("a"), entry("b"), entry("c")];
        let mut state = RotationState::default();
        assert_eq!(
            select(&entries, SelectionStrategy::Sequential, &state)
                .unwrap()
                .id,
            "a"
        );
        commit_success(&mut state, &entries, &entries[0]);
        assert_eq!(
            select(&entries, SelectionStrategy::Sequential, &state)
                .unwrap()
                .id,
            "b"
        );
        commit_success(&mut state, &entries, &entries[1]);
        commit_success(&mut state, &entries, &entries[2]);
        assert_eq!(state.cursor, 0);
    }

    #[test]
    fn shuffle_avoids_repetition_within_cycle() {
        let entries = vec![entry("a"), entry("b"), entry("c"), entry("d")];
        let mut state = RotationState::default();
        let mut seen = BTreeSet::new();
        for _ in 0..4 {
            let chosen = select(&entries, SelectionStrategy::Shuffle, &state).unwrap();
            assert!(seen.insert(chosen.id.clone()), "repeated entry");
            commit_success(&mut state, &entries, &chosen);
        }
        assert_eq!(state.shuffle_cycle, 1);
    }
}
