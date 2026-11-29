// SPDX-License-Identifier: GPL-3.0-or-later
//! Schedule evaluation without a permanent daemon (ROT-010/020).

use crate::error::Result;
use crate::rotation::config::{MissedExecution, RotationConfig, ScheduleType};
use crate::rotation::selection::RotationState;

pub fn calendar_expression(config: &RotationConfig) -> Result<String> {
    match config.schedule.kind {
        ScheduleType::Daily => Ok(format!("*-*-* {}:00", config.schedule.time)),
        ScheduleType::Weekly => {
            let days = config.schedule.weekdays.join(",");
            Ok(format!("{} *-*-* {}:00", days, config.schedule.time))
        }
        ScheduleType::LightDark => Ok(format!(
            "*-*-* {}:00,*-*-* {}:00",
            config.schedule.light_time, config.schedule.dark_time
        )),
        ScheduleType::Custom => Ok(config.schedule.custom_expression.clone()),
        ScheduleType::OnLogin => Err(crate::error::RiceKitError::Validation(
            "on-login scheduling is not supported by the systemd timer backend".into(),
        )),
    }
}

fn parse_hhmm(value: &str) -> u64 {
    let mut parts = value.split(':');
    let hour: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let minute: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    hour * 60 + minute
}

fn weekday(days: u64) -> usize {
    // 1970-01-01 was Thursday. Sunday = 0.
    ((days + 4) % 7) as usize
}

/// Determines whether an occurrence should be executed now.
///
/// `now_secs` is injectable for deterministic tests. The current build treats
/// configured times as UTC when `timezone = "local"`; this limitation is
/// documented in docs/scheduling.md.
pub fn should_run(config: &RotationConfig, state: &RotationState, now_secs: u64) -> Result<bool> {
    if !config.rotation.enabled {
        return Ok(false);
    }
    if config.schedule.kind == ScheduleType::OnLogin {
        return Ok(false);
    }
    if config.schedule.kind == ScheduleType::Custom {
        return Ok(false);
    }
    let day = now_secs / 86_400;
    let minute_of_day = (now_secs % 86_400) / 60;
    let target = parse_hhmm(&config.schedule.time);
    if minute_of_day < target {
        return Ok(false);
    }
    let last = state
        .last_occurrence
        .as_deref()
        .and_then(|value| value.parse::<u64>().ok());
    let last_day = last.map(|value| value / 86_400);
    if let Some(last_day) = last_day {
        if last_day >= day {
            return Ok(false);
        }
        let interval = if config.schedule.kind == ScheduleType::Weekly {
            7
        } else {
            1
        };
        if config.schedule.missed_execution == MissedExecution::Skip && last_day + interval < day {
            return Ok(false);
        }
    }
    if config.schedule.kind == ScheduleType::Weekly {
        let wanted = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
        let today = wanted[weekday(day)];
        if !config
            .schedule
            .weekdays
            .iter()
            .any(|value| value.eq_ignore_ascii_case(today))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> RotationConfig {
        let mut config = RotationConfig::default();
        config.rotation.enabled = true;
        config
    }

    #[test]
    fn daily_runs_once_per_day() {
        let config = config();
        let mut state = RotationState::default();
        // 2026-11-29 09:00 UTC
        let now = (1_764_000_000u64 / 86_400) * 86_400 + 9 * 3600;
        assert!(should_run(&config, &state, now).unwrap());
        state.last_occurrence = Some(now.to_string());
        assert!(!should_run(&config, &state, now + 3600).unwrap());
        assert!(should_run(&config, &state, now + 86_400).unwrap());
    }

    #[test]
    fn missed_execution_skip_policy() {
        let config = config();
        let state = RotationState {
            last_occurrence: Some("1000".to_string()),
            ..Default::default()
        };
        assert!(!should_run(&config, &state, 1764402000).unwrap());
    }

    #[test]
    fn calendar_expression_rejects_on_login() {
        let mut config = config();
        config.schedule.kind = ScheduleType::OnLogin;
        assert!(calendar_expression(&config).is_err());
    }
}
