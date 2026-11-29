// SPDX-License-Identifier: GPL-3.0-or-later
//! Accelerated rotation simulation without real calendar waits.

use ricekit::rotation::collection::CollectionEntry;
use ricekit::rotation::config::{MissedExecution, RotationConfig, ScheduleType, SelectionStrategy};
use ricekit::rotation::history::{RotationHistory, RotationRecord};
use ricekit::rotation::scheduler::should_run;
use ricekit::rotation::selection::{self, RotationState};

fn entry(id: &str) -> CollectionEntry {
    CollectionEntry {
        id: id.into(),
        version: "1.0.0".into(),
        content_hash: "sha256:abc".into(),
        provenance: "local".into(),
        approved: true,
        approved_at: Some("2026-11-29T00:00:00Z".into()),
    }
}

#[test]
fn simulates_365_daily_occurrences_without_duplicates() {
    let mut config = RotationConfig::default();
    config.rotation.enabled = true;
    config.schedule.kind = ScheduleType::Daily;
    config.schedule.time = "08:00".into();
    config.schedule.missed_execution = MissedExecution::Skip;
    let mut state = RotationState::default();
    let start = (1_764_000_000u64 / 86_400) * 86_400;
    let mut executions = 0;
    for day in 0..365 {
        let now = start + day * 86_400 + 9 * 3600;
        if should_run(&config, &state, now).unwrap() {
            state.last_occurrence = Some(now.to_string());
            executions += 1;
        }
    }
    assert_eq!(executions, 365);
    let mut state2 = RotationState {
        last_occurrence: Some(start.to_string()),
        ..Default::default()
    };
    assert!(!should_run(&config, &state2, start + 10 * 86_400).unwrap());
    state2.last_occurrence = None;
    config.schedule.missed_execution = MissedExecution::CatchUp;
    assert!(should_run(&config, &state2, start + 10 * 86_400 + 9 * 3600).unwrap());
}

#[test]
fn simulates_52_weekly_occurrences() {
    let mut config = RotationConfig::default();
    config.rotation.enabled = true;
    config.schedule.kind = ScheduleType::Weekly;
    config.schedule.weekdays = vec!["mon".into()];
    config.schedule.time = "08:00".into();
    let mut state = RotationState::default();
    let start = (1_764_000_000u64 / 86_400) * 86_400;
    let mut executions = 0;
    for day in 0..365 {
        let now = start + day * 86_400 + 9 * 3600;
        if should_run(&config, &state, now).unwrap() {
            state.last_occurrence = Some(now.to_string());
            executions += 1;
        }
    }
    assert!((51..=53).contains(&executions), "weekly runs: {executions}");
}

#[test]
fn shuffle_cycles_have_no_repeats_within_a_stable_cycle() {
    let entries = vec![entry("a"), entry("b"), entry("c"), entry("d")];
    let mut state = RotationState::default();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..4 {
        let chosen = selection::select(&entries, SelectionStrategy::Shuffle, &state).unwrap();
        assert!(seen.insert(chosen.id.clone()));
        selection::commit_success(&mut state, &entries, &chosen);
    }
    assert_eq!(state.shuffle_cycle, 1);
    let mut second = std::collections::BTreeSet::new();
    for _ in 0..4 {
        let chosen = selection::select(&entries, SelectionStrategy::Shuffle, &state).unwrap();
        assert!(second.insert(chosen.id.clone()));
        selection::commit_success(&mut state, &entries, &chosen);
    }
    assert_eq!(state.shuffle_cycle, 2);
}

#[test]
fn history_stays_bounded_and_keeps_recovery_records() {
    let mut history = RotationHistory::default();
    for day in 0..400 {
        let result = if day % 50 == 0 {
            "RECOVERY_REQUIRED"
        } else {
            "SUCCESS"
        };
        history.append(
            RotationRecord {
                id: format!("rot-{day}"),
                scheduled_at: day.to_string(),
                executed_at: format!("2026-{day:03}"),
                trigger: "scheduled".into(),
                collection: "daily".into(),
                strategy: "shuffle".into(),
                previous: None,
                selected: Some("rice-a@1.0.0".into()),
                content_hash: Some("sha256:abc".into()),
                core_transaction: Some(format!("apply-{day}")),
                result: result.into(),
                duration_ms: 1,
                failure_reason: String::new(),
                recovery_result: String::new(),
            },
            100,
        );
    }
    assert!(history.records.len() <= 108);
    assert!(history
        .records
        .iter()
        .any(|record| record.result == "RECOVERY_REQUIRED"));
}
