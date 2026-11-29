// SPDX-License-Identifier: GPL-3.0-or-later
//! Rotation configuration (ROT-003).

use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};

pub const ROTATION_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SelectionStrategy {
    Sequential,
    Random,
    #[default]
    Shuffle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ScheduleType {
    #[default]
    Daily,
    Weekly,
    OnLogin,
    LightDark,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MissedExecution {
    #[default]
    Skip,
    CatchUp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub collection: String,
    #[serde(default)]
    pub selection: SelectionStrategy,
    #[serde(default = "default_true")]
    pub exclude_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleSettings {
    #[serde(rename = "type", default)]
    pub kind: ScheduleType,
    #[serde(default = "default_time")]
    pub time: String,
    #[serde(default = "default_local")]
    pub timezone: String,
    #[serde(default)]
    pub missed_execution: MissedExecution,
    #[serde(default)]
    pub weekdays: Vec<String>,
    #[serde(default)]
    pub custom_expression: String,
    #[serde(default)]
    pub light_time: String,
    #[serde(default)]
    pub dark_time: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetySettings {
    #[serde(default = "default_true")]
    pub require_active_session: bool,
    #[serde(default = "default_true")]
    pub skip_locked_session: bool,
    #[serde(default = "default_true")]
    pub require_integrity: bool,
    #[serde(default = "default_true")]
    pub require_approval: bool,
    #[serde(default = "default_true")]
    pub require_dependencies: bool,
    #[serde(default = "default_true")]
    pub rollback_on_failure: bool,
    #[serde(default = "default_true")]
    pub pause_on_failure: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitSettings {
    #[serde(default = "default_history")]
    pub maximum_history_entries: usize,
    #[serde(default = "default_one")]
    pub maximum_consecutive_failures: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationConfig {
    pub schema_version: u32,
    #[serde(default = "default_rotation_settings")]
    pub rotation: RotationSettings,
    #[serde(default = "default_schedule_settings")]
    pub schedule: ScheduleSettings,
    #[serde(default = "default_safety_settings")]
    pub safety: SafetySettings,
    #[serde(default = "default_limit_settings")]
    pub limits: LimitSettings,
}

fn default_true() -> bool {
    true
}
fn default_time() -> String {
    "08:00".to_string()
}
fn default_local() -> String {
    "local".to_string()
}
fn default_history() -> usize {
    1000
}
fn default_one() -> usize {
    1
}

fn default_rotation_settings() -> RotationSettings {
    RotationSettings {
        enabled: false,
        collection: String::new(),
        selection: SelectionStrategy::Shuffle,
        exclude_current: true,
    }
}

fn default_schedule_settings() -> ScheduleSettings {
    ScheduleSettings {
        kind: ScheduleType::Daily,
        time: default_time(),
        timezone: default_local(),
        missed_execution: MissedExecution::Skip,
        weekdays: Vec::new(),
        custom_expression: String::new(),
        light_time: "08:00".into(),
        dark_time: "19:00".into(),
    }
}

fn default_safety_settings() -> SafetySettings {
    SafetySettings {
        require_active_session: true,
        skip_locked_session: true,
        require_integrity: true,
        require_approval: true,
        require_dependencies: true,
        rollback_on_failure: true,
        pause_on_failure: true,
    }
}

fn default_limit_settings() -> LimitSettings {
    LimitSettings {
        maximum_history_entries: default_history(),
        maximum_consecutive_failures: default_one(),
    }
}

impl Default for RotationConfig {
    fn default() -> Self {
        Self {
            schema_version: ROTATION_SCHEMA_VERSION,
            rotation: RotationSettings {
                enabled: false,
                collection: String::new(),
                selection: SelectionStrategy::Shuffle,
                exclude_current: true,
            },
            schedule: ScheduleSettings {
                kind: ScheduleType::Daily,
                time: default_time(),
                timezone: default_local(),
                missed_execution: MissedExecution::Skip,
                weekdays: Vec::new(),
                custom_expression: String::new(),
                light_time: "08:00".into(),
                dark_time: "19:00".into(),
            },
            safety: SafetySettings {
                require_active_session: true,
                skip_locked_session: true,
                require_integrity: true,
                require_approval: true,
                require_dependencies: true,
                rollback_on_failure: true,
                pause_on_failure: true,
            },
            limits: LimitSettings {
                maximum_history_entries: default_history(),
                maximum_consecutive_failures: default_one(),
            },
        }
    }
}

impl RotationConfig {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.config_dir().join("rotation.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(&path)?;
        let config: Self = toml::from_str(&text).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        config.validate()?;
        Ok(config)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        self.validate()?;
        let path = paths.config_dir().join("rotation.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != ROTATION_SCHEMA_VERSION {
            return Err(RiceKitError::Validation(format!(
                "unsupported rotation schema_version {}",
                self.schema_version
            )));
        }
        validate_time(&self.schedule.time)?;
        validate_time(&self.schedule.light_time)?;
        validate_time(&self.schedule.dark_time)?;
        if self.schedule.kind == ScheduleType::Weekly && self.schedule.weekdays.is_empty() {
            return Err(RiceKitError::Validation(
                "weekly schedule requires weekdays".into(),
            ));
        }
        for day in &self.schedule.weekdays {
            if !["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
                .contains(&day.to_ascii_lowercase().as_str())
            {
                return Err(RiceKitError::Validation(format!("invalid weekday: {day}")));
            }
        }
        if self.schedule.kind == ScheduleType::Custom {
            let expression = &self.schedule.custom_expression;
            if expression.is_empty()
                || expression
                    .chars()
                    .any(|c| c.is_control() || ";|&$`".contains(c))
            {
                return Err(RiceKitError::Validation(
                    "invalid or unsafe custom schedule expression".into(),
                ));
            }
        }
        // Safety-critical restrictions are constants of the engine; these
        // fields are informational and can never be relaxed by configuration.
        Ok(())
    }
}

fn validate_time(value: &str) -> Result<()> {
    let parts: Vec<_> = value.split(':').collect();
    if parts.len() != 2 {
        return Err(RiceKitError::Validation(format!("invalid time: {value}")));
    }
    let hour: u32 = parts[0]
        .parse()
        .map_err(|_| RiceKitError::Validation("invalid hour".into()))?;
    let minute: u32 = parts[1]
        .parse()
        .map_err(|_| RiceKitError::Validation("invalid minute".into()))?;
    if hour > 23 || minute > 59 {
        return Err(RiceKitError::Validation(format!("invalid time: {value}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_disabled() {
        let config = RotationConfig::default();
        assert!(!config.rotation.enabled);
        assert_eq!(config.rotation.selection, SelectionStrategy::Shuffle);
    }

    #[test]
    fn rejects_invalid_schedules() {
        let mut config = RotationConfig::default();
        config.schedule.time = "25:00".into();
        assert!(config.validate().is_err());
        config.schedule.time = "08:00".into();
        config.schedule.kind = ScheduleType::Weekly;
        assert!(config.validate().is_err());
        config.schedule.weekdays = vec!["mon".into()];
        assert!(config.validate().is_ok());
        config.schedule.kind = ScheduleType::Custom;
        config.schedule.custom_expression = "*-*-* 08:00; rm -rf /".into();
        assert!(config.validate().is_err());
    }
}
