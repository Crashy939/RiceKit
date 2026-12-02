// SPDX-License-Identifier: GPL-3.0-or-later
//! Component lifecycle reconciliation (FIX-007).
//!
//! Planning is content-aware: an unchanged managed component is preserved
//! (same process instance, no signal), while a component whose effective
//! configuration changed is reloaded or restarted. Configuration equivalence
//! covers every file RiceKit manages for the component, including includes and
//! stylesheets, because the planner expands directories into individual files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::adapters::{self, AdapterError, ComponentKind};
use crate::manifest::Manifest;
use crate::system::filesystem::RicekitPaths;
use crate::system::metadata::{hash_bytes, hash_file};
use crate::system::process;

/// Classification of a component transition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ComponentPlan {
    pub start: Vec<String>,
    pub stop: Vec<String>,
    pub reload: Vec<String>,
    pub restart: Vec<String>,
    pub keep: Vec<String>,
    /// Components whose ownership cannot be established. These block an
    /// apply, because acting on them would adopt or duplicate a process
    /// RiceKit does not own.
    pub conflicts: Vec<String>,
    pub warnings: Vec<String>,
}

/// Result of executing a component plan.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppliedActions {
    pub warnings: Vec<String>,
    /// Components whose action failed. The caller decides whether the failure
    /// is fatal for the operation (a compositor reload always is).
    pub failed: Vec<String>,
}

/// Compares the previous and target component sets without configuration
/// information. Shared components are conservatively reloaded; use
/// [`reconcile_configured`] to preserve unchanged components.
pub fn reconcile(
    previous: &BTreeMap<String, String>,
    target: &[(String, String)],
) -> ComponentPlan {
    reconcile_configured(previous, target, &BTreeMap::new(), &BTreeMap::new())
}

/// Content-aware comparison of the previous and target component sets.
///
/// `previous_configuration` and `target_configuration` map a component name to
/// a fingerprint of every effective configuration file, or `None` when
/// equivalence cannot be established. A component is only preserved when both
/// fingerprints exist and are equal.
pub fn reconcile_configured(
    previous: &BTreeMap<String, String>,
    target: &[(String, String)],
    previous_configuration: &BTreeMap<String, Option<String>>,
    target_configuration: &BTreeMap<String, Option<String>>,
) -> ComponentPlan {
    let mut plan = ComponentPlan::default();
    let previous_names: BTreeSet<String> = previous.keys().cloned().collect();
    let target_names: BTreeSet<String> = target.iter().map(|(_, name)| name.clone()).collect();

    for name in target_names.intersection(&previous_names) {
        let Some(adapter) = adapters::get(name) else {
            plan.warnings.push(format!("no adapter for '{name}'"));
            continue;
        };
        let unchanged = matches!(
            (
                previous_configuration.get(name),
                target_configuration.get(name)
            ),
            (Some(Some(previous)), Some(Some(target))) if previous == target
        );
        if unchanged {
            plan.keep.push(name.clone());
            continue;
        }
        let capabilities = adapter.capabilities();
        if capabilities.reload {
            plan.reload.push(name.clone());
        } else if capabilities.restart {
            plan.restart.push(name.clone());
        } else {
            plan.keep.push(name.clone());
            plan.warnings.push(format!(
                "{} configuration changed but the adapter supports neither reload nor restart",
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
    plan.restart.sort();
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

type ConfigurationFingerprints = BTreeMap<String, Option<String>>;
type ConfigurationFiles = BTreeMap<String, BTreeMap<String, String>>;

fn component_for_path(relative: &str, directories: &BTreeMap<String, String>) -> Option<String> {
    directories
        .iter()
        .find(|(_, directory)| {
            relative == directory.as_str()
                || relative
                    .strip_prefix(directory.as_str())
                    .map(|rest| rest.starts_with('/'))
                    .unwrap_or(false)
        })
        .map(|(name, _)| name.clone())
}

fn fingerprint(files: &BTreeMap<String, String>) -> Option<String> {
    if files.is_empty() {
        return None;
    }
    let mut bytes = Vec::new();
    for (relative, hash) in files {
        bytes.extend_from_slice(relative.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(hash.as_bytes());
        bytes.push(b'\n');
    }
    Some(hash_bytes(&bytes))
}

/// Computes previous and target configuration fingerprints for every target
/// component. `previous_managed` contains the relative paths recorded by the
/// last confirmed apply; unmanaged user files never participate.
fn configuration_fingerprints(
    paths: &RicekitPaths,
    manifest: &Manifest,
    rice_root: &Path,
    previous_managed: &[String],
    target: &[(String, String)],
) -> crate::error::Result<(ConfigurationFingerprints, ConfigurationFingerprints)> {
    let files = super::planner::expand_files(manifest, rice_root)?;
    let directories: BTreeMap<String, String> = target
        .iter()
        .filter_map(|(_, name)| {
            adapters::get(name)
                .and_then(|adapter| adapter.dotfile_target())
                .map(|directory| (name.clone(), directory.to_string()))
        })
        .collect();

    let mut target_files: ConfigurationFiles = BTreeMap::new();
    for (source, relative) in &files {
        let relative = relative.to_string_lossy().into_owned();
        let Some(name) = component_for_path(&relative, &directories) else {
            continue;
        };
        let hash = hash_file(source)?;
        target_files.entry(name).or_default().insert(relative, hash);
    }

    let mut previous_files: ConfigurationFiles = BTreeMap::new();
    for (name, directory) in &directories {
        let mut relatives: BTreeSet<String> = target_files
            .get(name)
            .map(|files| files.keys().cloned().collect())
            .unwrap_or_default();
        for managed in previous_managed {
            if component_for_path(
                managed,
                &BTreeMap::from([(name.clone(), directory.clone())]),
            )
            .is_some()
            {
                relatives.insert(managed.clone());
            }
        }
        let mut recorded = BTreeMap::new();
        for relative in relatives {
            let destination = paths.config_home.join(&relative);
            let hash = if destination.is_file() {
                hash_file(&destination)?
            } else {
                // Absent is a distinct state from any file content.
                "-".to_string()
            };
            recorded.insert(relative, hash);
        }
        previous_files.insert(name.clone(), recorded);
    }

    let mut previous_fingerprints = BTreeMap::new();
    let mut target_fingerprints = BTreeMap::new();
    for name in directories.keys() {
        previous_fingerprints.insert(name.clone(), previous_files.get(name).and_then(fingerprint));
        target_fingerprints.insert(name.clone(), target_files.get(name).and_then(fingerprint));
    }
    Ok((previous_fingerprints, target_fingerprints))
}

/// Builds the lifecycle plan from the confirmed state and the rice contents
/// before any file is modified.
pub fn reconcile_effective(
    paths: &RicekitPaths,
    manifest: &Manifest,
    rice_root: &Path,
    previous_components: &BTreeMap<String, String>,
    previous_managed: &[String],
    target: &[(String, String)],
) -> crate::error::Result<ComponentPlan> {
    reconcile_effective_with(
        paths,
        manifest,
        rice_root,
        previous_components,
        previous_managed,
        target,
        process::is_running,
        |name| process::managed_pid_running(paths, name),
    )
}

/// Content-aware reconciliation with injectable process observation, so the
/// absent/running/unmanaged transitions can be tested without depending on
/// the host's process table.
#[allow(clippy::too_many_arguments)]
fn reconcile_effective_with<Running, Managed>(
    paths: &RicekitPaths,
    manifest: &Manifest,
    rice_root: &Path,
    previous_components: &BTreeMap<String, String>,
    previous_managed: &[String],
    target: &[(String, String)],
    running: Running,
    managed: Managed,
) -> crate::error::Result<ComponentPlan>
where
    Running: Fn(&str) -> bool,
    Managed: Fn(&str) -> bool,
{
    let (previous_configuration, target_configuration) =
        configuration_fingerprints(paths, manifest, rice_root, previous_managed, target)?;
    let mut plan = reconcile_configured(
        previous_components,
        target,
        &previous_configuration,
        &target_configuration,
    );

    // A component whose configuration is unchanged is only preserved when a
    // verified managed instance is actually running. An absent persistent
    // service is started; a running unmanaged process is never adopted.
    let mut keep = Vec::new();
    for name in plan.keep {
        let Some(adapter) = adapters::get(&name) else {
            continue;
        };
        let is_service = adapter.kind() == ComponentKind::PersistentService;
        if is_service && adapter.capabilities().start && !running(&name) {
            plan.start.push(name);
        } else if is_service && running(&name) && !managed(&name) {
            plan.warnings.push(format!(
                "{name} is running but is not managed by RiceKit; it is left untouched"
            ));
            plan.conflicts.push(name.clone());
            keep.push(name);
        } else {
            keep.push(name);
        }
    }
    plan.keep = keep;

    // A changed persistent service that is absent is started rather than
    // reloaded; a changed unmanaged instance is a conflict, never a signal.
    let mut reload = Vec::new();
    for name in plan.reload {
        let Some(adapter) = adapters::get(&name) else {
            continue;
        };
        if adapter.kind() != ComponentKind::PersistentService {
            reload.push(name);
            continue;
        }
        if !running(&name) {
            plan.start.push(name);
        } else if !managed(&name) {
            plan.warnings.push(format!(
                "{name} changed but is running unmanaged; it is left untouched"
            ));
            plan.conflicts.push(name.clone());
        } else {
            reload.push(name);
        }
    }
    plan.reload = reload;

    plan.start.sort();
    plan.start.dedup();
    plan.conflicts.sort();
    plan.conflicts.dedup();
    Ok(plan)
}

/// Applies the lifecycle actions that are safe to execute. Unsupported or
/// unverified actions are reported instead of being simulated.
pub fn apply_actions(plan: &ComponentPlan) -> AppliedActions {
    let mut result = AppliedActions::default();
    eprintln!(
        "[RICEKIT_COMPONENT] plan stop={:?} start={:?} reload={:?} restart={:?} keep={:?} conflicts={:?} warnings={:?}",
        plan.stop,
        plan.start,
        plan.reload,
        plan.restart,
        plan.keep,
        plan.conflicts,
        plan.warnings
    );
    if let Err(error) = crate::system::faults::fault("BEFORE_COMPONENT_STOP") {
        result.warnings.push(error.to_string());
        return result;
    }
    for name in &plan.stop {
        if let Some(adapter) = adapters::get(name) {
            if let Err(error) = crate::system::faults::fault("BEFORE_COMPONENT_STOP") {
                result.warnings.push(error.to_string());
                return result;
            }
            match adapter.stop() {
                Ok(()) => {
                    eprintln!("[RICEKIT_COMPONENT] STOPPED {name}");
                    tracing::info!(component = name, "component stopped")
                }
                Err(AdapterError::Unsupported(_, _)) => result
                    .warnings
                    .push(format!("{name} cannot be stopped automatically")),
                Err(error) => {
                    eprintln!("[RICEKIT_COMPONENT] STOP_FAILED {name}: {error}");
                    result.failed.push(name.clone());
                    result
                        .warnings
                        .push(format!("could not stop {name}: {error}"));
                }
            }
        }
    }
    for name in &plan.restart {
        if let Some(adapter) = adapters::get(name) {
            let stopped = adapter.stop();
            if stopped.is_err() {
                result.failed.push(name.clone());
                result.warnings.push(format!(
                    "could not stop {name} for restart: {}",
                    stopped.err().unwrap()
                ));
                continue;
            }
            match adapter.start() {
                Ok(()) => tracing::info!(component = name, "component restarted"),
                Err(error) => {
                    result.failed.push(name.clone());
                    result
                        .warnings
                        .push(format!("could not restart {name}: {error}"));
                }
            }
        }
    }
    if let Err(error) = crate::system::faults::fault("BEFORE_COMPONENT_START") {
        result.warnings.push(error.to_string());
        return result;
    }
    for name in &plan.start {
        if let Some(adapter) = adapters::get(name) {
            match adapter.start() {
                Ok(()) => {
                    eprintln!("[RICEKIT_COMPONENT] STARTED {name}");
                    tracing::info!(component = name, "component started")
                }
                Err(AdapterError::Unsupported(_, _)) => result
                    .warnings
                    .push(format!("{name} cannot be started automatically")),
                Err(error) => {
                    eprintln!("[RICEKIT_COMPONENT] START_FAILED {name}: {error}");
                    result.failed.push(name.clone());
                    result
                        .warnings
                        .push(format!("could not start {name}: {error}"));
                }
            }
        }
    }
    for name in &plan.reload {
        if let Some(adapter) = adapters::get(name) {
            if let Err(error) = crate::system::faults::fault("BEFORE_COMPONENT_RELOAD") {
                result.warnings.push(error.to_string());
                result.failed.push(name.clone());
                return result;
            }
            match adapter.reload() {
                Ok(()) => tracing::info!(component = name, "component reloaded"),
                Err(AdapterError::Unsupported(_, reason)) => result
                    .warnings
                    .push(format!("{name} reload skipped: {reason}")),
                Err(error) => {
                    result.failed.push(name.clone());
                    result
                        .warnings
                        .push(format!("could not reload {name}: {error}"));
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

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

    #[test]
    fn unchanged_configuration_is_preserved_without_signal() {
        let mut previous = BTreeMap::new();
        previous.insert("waybar".to_string(), "bar".to_string());
        previous.insert("hyprland".to_string(), "compositor".to_string());
        let target = vec![
            ("compositor".to_string(), "hyprland".to_string()),
            ("bar".to_string(), "waybar".to_string()),
        ];
        let previous_configuration = BTreeMap::from([
            ("waybar".to_string(), Some("same-bar".to_string())),
            ("hyprland".to_string(), Some("same-compositor".to_string())),
        ]);
        let target_configuration = previous_configuration.clone();
        let plan = reconcile_configured(
            &previous,
            &target,
            &previous_configuration,
            &target_configuration,
        );
        assert!(plan.keep.contains(&"waybar".to_string()));
        assert!(plan.keep.contains(&"hyprland".to_string()));
        assert!(!plan.reload.contains(&"waybar".to_string()));
        assert!(!plan.reload.contains(&"hyprland".to_string()));
    }

    #[test]
    fn changed_component_configuration_is_reloaded() {
        let mut previous = BTreeMap::new();
        previous.insert("waybar".to_string(), "bar".to_string());
        let target = vec![("bar".to_string(), "waybar".to_string())];
        let previous_configuration =
            BTreeMap::from([("waybar".to_string(), Some("old".to_string()))]);
        let target_configuration =
            BTreeMap::from([("waybar".to_string(), Some("new".to_string()))]);
        let plan = reconcile_configured(
            &previous,
            &target,
            &previous_configuration,
            &target_configuration,
        );
        assert_eq!(plan.reload, vec!["waybar".to_string()]);
        assert!(!plan.keep.contains(&"waybar".to_string()));
    }

    #[test]
    fn unknown_equivalence_never_preserves() {
        let mut previous = BTreeMap::new();
        previous.insert("waybar".to_string(), "bar".to_string());
        let target = vec![("bar".to_string(), "waybar".to_string())];
        let plan = reconcile_configured(
            &previous,
            &target,
            &BTreeMap::from([("waybar".to_string(), None)]),
            &BTreeMap::from([("waybar".to_string(), None)]),
        );
        assert!(!plan.keep.contains(&"waybar".to_string()));
        assert!(plan.reload.contains(&"waybar".to_string()));
    }

    fn preserve_manifest() -> &'static str {
        r#"
schema_version = 1
[rice]
id = "preserve-test"
name = "Preserve Test"
version = "1.0.0"
author = "Test"
description = "test"
license = "GPL-3.0-or-later"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[compatibility.hyprland]
config_format = "lua"
minimum_version = "0.57.0"
[components]
compositor = "hyprland"
bar = "waybar"
terminal = "kitty"
[[dotfiles]]
source = "waybar"
target = "waybar"
[[dotfiles]]
source = "hyprland.lua"
target = "hypr/hyprland.lua"
[[dotfiles]]
source = "kitty.conf"
target = "kitty/kitty.conf"
"#
    }

    fn installed_preservation_state(root: &Path) -> (RicekitPaths, Vec<String>) {
        let paths = RicekitPaths::new(
            root.join("config"),
            root.join("data"),
            root.join("state"),
            root.join("cache"),
        );
        paths.ensure_all().unwrap();
        fs::create_dir_all(paths.config_home.join("waybar")).unwrap();
        fs::create_dir_all(paths.config_home.join("hypr")).unwrap();
        fs::create_dir_all(paths.config_home.join("kitty")).unwrap();
        fs::write(paths.config_home.join("waybar/config"), WAYBAR_B).unwrap();
        fs::write(paths.config_home.join("waybar/style.css"), STYLE_B).unwrap();
        fs::write(paths.config_home.join("hypr/hyprland.lua"), HYPR_B).unwrap();
        fs::write(paths.config_home.join("kitty/kitty.conf"), "font_size 12\n").unwrap();
        let managed = vec![
            "waybar/config".to_string(),
            "waybar/style.css".to_string(),
            "hypr/hyprland.lua".to_string(),
            "kitty/kitty.conf".to_string(),
        ];
        (paths, managed)
    }

    const WAYBAR_B: &str = "{ \"position\": \"bottom\", \"height\": 34 }\n";
    const STYLE_B: &str = "window#waybar { background: #202020; }\n";
    const HYPR_A: &str = "hl.config({ general = { gaps_in = 8 } })\n";
    const HYPR_B: &str = "hl.config({ general = { gaps_in = 12 } })\n";

    fn write_target_rice(root: &Path, waybar: &str, style: &str, hypr: &str) {
        fs::create_dir_all(root.join("waybar")).unwrap();
        fs::write(root.join("waybar/config"), waybar).unwrap();
        fs::write(root.join("waybar/style.css"), style).unwrap();
        fs::write(root.join("hyprland.lua"), hypr).unwrap();
        fs::write(root.join("kitty.conf"), "font_size 12\n").unwrap();
    }

    fn preserve_plan_with<Running, Managed>(
        root: &Path,
        waybar: &str,
        style: &str,
        hypr: &str,
        running: Running,
        managed: Managed,
    ) -> ComponentPlan
    where
        Running: Fn(&str) -> bool,
        Managed: Fn(&str) -> bool,
    {
        let (paths, managed_files) = installed_preservation_state(root);
        let rice_root = root.join("rice");
        write_target_rice(&rice_root, waybar, style, hypr);
        let manifest = crate::manifest::parse_str(preserve_manifest()).unwrap();
        let previous = BTreeMap::from([
            ("waybar".to_string(), "bar".to_string()),
            ("hyprland".to_string(), "compositor".to_string()),
            ("kitty".to_string(), "terminal".to_string()),
        ]);
        let target = manifest.components.entries();
        reconcile_effective_with(
            &paths,
            &manifest,
            &rice_root,
            &previous,
            &managed_files,
            &target,
            running,
            managed,
        )
        .unwrap()
    }

    fn preserve_plan(root: &Path, waybar: &str, style: &str, hypr: &str) -> ComponentPlan {
        preserve_plan_with(root, waybar, style, hypr, |_| true, |_| true)
    }

    #[test]
    fn identical_waybar_content_is_preserved_when_compositor_changes() {
        let root = tempfile::tempdir().unwrap();
        let plan = preserve_plan(root.path(), WAYBAR_B, STYLE_B, HYPR_A);
        assert!(plan.keep.contains(&"waybar".to_string()));
        assert!(!plan.reload.contains(&"waybar".to_string()));
        assert!(!plan.restart.contains(&"waybar".to_string()));
        assert!(plan.reload.contains(&"hyprland".to_string()));
    }

    #[test]
    fn changed_waybar_content_is_reloaded() {
        let root = tempfile::tempdir().unwrap();
        let changed = "{ \"position\": \"top\", \"height\": 30 }\n";
        let plan = preserve_plan(root.path(), changed, STYLE_B, HYPR_B);
        assert!(plan.reload.contains(&"waybar".to_string()));
        assert!(!plan.keep.contains(&"waybar".to_string()));
    }

    #[test]
    fn changed_stylesheet_is_reloaded() {
        let root = tempfile::tempdir().unwrap();
        let plan = preserve_plan(
            root.path(),
            WAYBAR_B,
            "window#waybar { background: #000000; }\n",
            HYPR_B,
        );
        assert!(plan.reload.contains(&"waybar".to_string()));
    }

    #[test]
    fn unchanged_absent_service_is_started_not_preserved() {
        let root = tempfile::tempdir().unwrap();
        let plan = preserve_plan_with(
            root.path(),
            WAYBAR_B,
            STYLE_B,
            HYPR_A,
            |name| name == "hyprland",
            |_| false,
        );
        assert!(!plan.keep.contains(&"waybar".to_string()));
        assert!(plan.start.contains(&"waybar".to_string()));
        assert!(plan.conflicts.is_empty());
    }

    #[test]
    fn unchanged_unmanaged_service_is_a_conflict_and_untouched() {
        let root = tempfile::tempdir().unwrap();
        let plan = preserve_plan_with(root.path(), WAYBAR_B, STYLE_B, HYPR_A, |_| true, |_| false);
        assert!(plan.conflicts.contains(&"waybar".to_string()));
        assert!(plan.keep.contains(&"waybar".to_string()));
        assert!(!plan.reload.contains(&"waybar".to_string()));
    }

    #[test]
    fn changed_absent_service_is_started() {
        let root = tempfile::tempdir().unwrap();
        let changed = "{ \"position\": \"top\", \"height\": 30 }\n";
        let plan = preserve_plan_with(
            root.path(),
            changed,
            STYLE_B,
            HYPR_B,
            |name| name == "hyprland",
            |_| false,
        );
        assert!(plan.start.contains(&"waybar".to_string()));
        assert!(!plan.reload.contains(&"waybar".to_string()));
    }

    #[test]
    fn changed_unmanaged_service_blocks_instead_of_signalling() {
        let root = tempfile::tempdir().unwrap();
        let changed = "{ \"position\": \"top\", \"height\": 30 }\n";
        let plan = preserve_plan_with(root.path(), changed, STYLE_B, HYPR_B, |_| true, |_| false);
        assert!(plan.conflicts.contains(&"waybar".to_string()));
        assert!(!plan.reload.contains(&"waybar".to_string()));
        assert!(!plan.restart.contains(&"waybar".to_string()));
    }

    #[test]
    fn changed_managed_service_is_reloaded() {
        let root = tempfile::tempdir().unwrap();
        let changed = "{ \"position\": \"top\", \"height\": 30 }\n";
        let plan = preserve_plan_with(root.path(), changed, STYLE_B, HYPR_B, |_| true, |_| true);
        assert!(plan.reload.contains(&"waybar".to_string()));
        assert!(plan.conflicts.is_empty());
    }

    #[test]
    fn path_ownership_matches_component_directory_only() {
        let directories = BTreeMap::from([
            ("waybar".to_string(), "waybar".to_string()),
            ("hyprland".to_string(), "hypr".to_string()),
        ]);
        assert_eq!(
            component_for_path("waybar/config", &directories),
            Some("waybar".to_string())
        );
        assert_eq!(
            component_for_path("waybar/styles/theme.css", &directories),
            Some("waybar".to_string())
        );
        assert_eq!(
            component_for_path("hypr/hyprland.lua", &directories),
            Some("hyprland".to_string())
        );
        assert_eq!(component_for_path("kitty/kitty.conf", &directories), None);
        assert_eq!(
            component_for_path("waybar-other/config", &directories),
            None
        );
    }
}
