// SPDX-License-Identifier: GPL-3.0-or-later
//! Component lifecycle reconciliation (FIX-007).

use std::collections::{BTreeMap, BTreeSet};

use crate::adapters::{self, AdapterError, ComponentKind};

/// Classification of a component transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentPlan {
    pub start: Vec<String>,
    pub stop: Vec<String>,
    pub reload: Vec<String>,
    pub keep: Vec<String>,
    pub warnings: Vec<String>,
}

/// Compares the previous and target component sets.
///
/// Only components explicitly managed by RiceKit (persistent services with a
/// recorded PID) are started or stopped. On-demand and interactive
/// applications are never killed automatically.
pub fn reconcile(
    previous: &BTreeMap<String, String>,
    target: &[(String, String)],
) -> ComponentPlan {
    let mut plan = ComponentPlan {
        start: Vec::new(),
        stop: Vec::new(),
        reload: Vec::new(),
        keep: Vec::new(),
        warnings: Vec::new(),
    };
    let previous_names: BTreeSet<String> = previous.keys().cloned().collect();
    let target_names: BTreeSet<String> = target.iter().map(|(_, name)| name.clone()).collect();

    for name in target_names.intersection(&previous_names) {
        let Some(adapter) = adapters::get(name) else {
            plan.warnings.push(format!("no adapter for '{name}'"));
            continue;
        };
        if adapter.capabilities().reload {
            plan.reload.push(name.clone());
        } else {
            plan.keep.push(name.clone());
            plan.warnings.push(format!(
                "{} does not support automatic reload",
                adapter.display_name()
            ));
        }
    }

    for name in target_names.difference(&previous_names) {
        let Some(adapter) = adapters::get(name) else {
            plan.warnings.push(format!("no adapter for '{name}'"));
            continue;
        };
        let capabilities = adapter.capabilities();
        if adapter.kind() == ComponentKind::Compositor {
            // The compositor is never started or stopped by RiceKit.
            plan.reload.push(name.clone());
        } else if capabilities.start && adapter.kind() == ComponentKind::PersistentService {
            plan.start.push(name.clone());
        } else {
            plan.keep.push(name.clone());
            plan.warnings.push(format!(
                "{} is {} and is not started automatically",
                adapter.display_name(),
                kind_label(adapter.kind())
            ));
        }
    }

    for name in previous_names.difference(&target_names) {
        let Some(adapter) = adapters::get(name) else {
            plan.warnings.push(format!("no adapter for '{name}'"));
            continue;
        };
        let capabilities = adapter.capabilities();
        if capabilities.stop && adapter.kind() == ComponentKind::PersistentService {
            plan.stop.push(name.clone());
        } else {
            plan.warnings.push(format!(
                "{} ({}) is no longer declared; no process was stopped",
                adapter.display_name(),
                kind_label(adapter.kind())
            ));
        }
    }

    plan.start.sort();
    plan.stop.sort();
    plan.reload.sort();
    plan.keep.sort();
    plan
}

fn kind_label(kind: ComponentKind) -> &'static str {
    match kind {
        ComponentKind::Compositor => "a compositor",
        ComponentKind::PersistentService => "a persistent service",
        ComponentKind::OnDemand => "an on-demand application",
        ComponentKind::Interactive => "an interactive application",
        ComponentKind::VisualResource => "a visual resource",
    }
}

/// Applies the lifecycle actions that are safe to execute. Unsupported or
/// unverified actions are reported instead of being simulated.
pub fn apply_actions(plan: &ComponentPlan) -> Vec<String> {
    let mut warnings = Vec::new();
    eprintln!(
        "[RICEKIT_COMPONENT] plan stop={:?} start={:?} reload={:?} keep={:?} warnings={:?}",
        plan.stop, plan.start, plan.reload, plan.keep, plan.warnings
    );
    if let Err(error) = crate::system::faults::fault("BEFORE_COMPONENT_STOP") {
        warnings.push(error.to_string());
        return warnings;
    }
    for name in &plan.stop {
        if let Some(adapter) = adapters::get(name) {
            if let Err(error) = crate::system::faults::fault("BEFORE_COMPONENT_STOP") {
                warnings.push(error.to_string());
                return warnings;
            }
            match adapter.stop() {
                Ok(()) => {
                    eprintln!("[RICEKIT_COMPONENT] STOPPED {name}");
                    tracing::info!(component = name, "component stopped")
                }
                Err(AdapterError::Unsupported(_, _)) => {
                    warnings.push(format!("{name} cannot be stopped automatically"))
                }
                Err(error) => {
                    eprintln!("[RICEKIT_COMPONENT] STOP_FAILED {name}: {error}");
                    warnings.push(format!("could not stop {name}: {error}"))
                }
            }
        }
    }
    if let Err(error) = crate::system::faults::fault("BEFORE_COMPONENT_START") {
        warnings.push(error.to_string());
        return warnings;
    }
    for name in &plan.start {
        if let Some(adapter) = adapters::get(name) {
            match adapter.start() {
                Ok(()) => {
                    eprintln!("[RICEKIT_COMPONENT] STARTED {name}");
                    tracing::info!(component = name, "component started")
                }
                Err(AdapterError::Unsupported(_, _)) => {
                    warnings.push(format!("{name} cannot be started automatically"))
                }
                Err(error) => {
                    eprintln!("[RICEKIT_COMPONENT] START_FAILED {name}: {error}");
                    warnings.push(format!("could not start {name}: {error}"))
                }
            }
        }
    }
    for name in &plan.reload {
        if let Some(adapter) = adapters::get(name) {
            match adapter.reload() {
                Ok(()) => tracing::info!(component = name, "component reloaded"),
                Err(AdapterError::Unsupported(_, reason)) => {
                    warnings.push(format!("{name} reload skipped: {reason}"))
                }
                Err(error) => warnings.push(format!("could not reload {name}: {error}")),
            }
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interactive_components_are_not_stopped() {
        let mut previous = BTreeMap::new();
        previous.insert("kitty".to_string(), "terminal".to_string());
        previous.insert("waybar".to_string(), "bar".to_string());
        let target = vec![("compositor".to_string(), "hyprland".to_string())];
        let plan = reconcile(&previous, &target);
        assert!(!plan.stop.contains(&"kitty".to_string()));
        assert!(plan.stop.contains(&"waybar".to_string()));
        assert!(plan.reload.contains(&"hyprland".to_string()));
    }
}
