//! `ricectl` binary: a thin presentation layer over the RiceKit engine.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use clap::Parser;
use ricekit::cli::{Cli, Command, LibraryCommand};
use ricekit::core::{apply, backup, recovery, rollback, state, transaction, LibraryLock};
use ricekit::error::{Result, RiceKitError};
use ricekit::library::{self, query::Filters, JsonOutput, JsonRice, Library};
use ricekit::manifest;
use ricekit::system::filesystem::{open_append, RicekitPaths};
use ricekit::system::{self, process};
use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;

fn main() {
    let cli = Cli::parse();

    if process::is_root() {
        eprintln!("error: ricectl must not be run as root");
        std::process::exit(1);
    }

    let paths = RicekitPaths::from_env();
    if let Err(error) = paths.ensure_all() {
        eprintln!("error: cannot initialize RiceKit directories: {error}");
        std::process::exit(1);
    }
    init_logging(&paths, cli.verbose);
    tracing::info!(version = ricekit::VERSION, "ricectl started");

    if let Err(error) = dispatch(&cli, &paths) {
        tracing::error!(error = %error, "command failed");
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn dispatch(cli: &Cli, paths: &RicekitPaths) -> Result<()> {
    let library = Library::open(paths);
    match &cli.command {
        Command::Doctor => command_doctor(paths),
        Command::Validate { path } => command_validate(path),
        Command::Info { rice, json } => command_info(&library, rice, *json),
        Command::Apply { rice, dry_run, yes } => {
            command_apply(&library, paths, rice, *dry_run, *yes)
        }
        Command::Import { path, dry_run } => command_import(&library, paths, path, *dry_run),
        Command::List {
            verbose,
            favorites,
            compatible,
            all_versions,
            tag,
            json,
        } => {
            let filters = Filters {
                favorites: *favorites,
                compatible: *compatible,
                all_versions: *all_versions,
                tag: tag.clone(),
                ..Default::default()
            };
            command_list(paths, &library, filters, *verbose, *json)
        }
        Command::Search {
            query,
            component,
            favorite,
            compatible,
            json,
        } => command_search(
            &library,
            query,
            component.as_deref(),
            *favorite,
            *compatible,
            *json,
        ),
        Command::Verify { rice, all, json } => {
            command_verify(&library, rice.as_deref(), *all, *json)
        }
        Command::Remove { rice, all_versions } => {
            command_remove(&library, paths, rice, *all_versions)
        }
        Command::Favorite { rice } => command_favorite(&library, paths, rice, true),
        Command::Unfavorite { rice } => command_favorite(&library, paths, rice, false),
        Command::Export { rice, destination } => command_export(&library, paths, rice, destination),
        Command::Random {
            favorites,
            tag,
            dry_run,
            include_current,
        } => command_random(
            &library,
            paths,
            *favorites,
            tag.as_deref(),
            *dry_run,
            *include_current,
        ),
        Command::Library { action } => match action {
            LibraryCommand::Check => command_library_check(&library),
            LibraryCommand::Repair { dry_run } => command_library_repair(&library, paths, *dry_run),
        },
        Command::Backup => command_backup(paths),
        Command::Rollback { backup_id, dry_run } => {
            command_rollback(paths, backup_id.as_deref(), *dry_run)
        }
        Command::Backups => command_backups(paths),
        Command::Status { verbose, json } => command_status(paths, &library, *verbose, *json),
        Command::Recover { dry_run } => command_recover(paths, *dry_run),
        Command::Transactions { id } => command_transactions(paths, id.as_deref()),
    }
}

fn confirm(prompt: &str) -> Result<bool> {
    print!("{prompt} [y/N] ");
    io::stdout().flush()?;
    let mut answer = String::new();
    let bytes = io::stdin().read_line(&mut answer)?;
    Ok(bytes > 0 && matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes"))
}

fn command_doctor(paths: &RicekitPaths) -> Result<()> {
    let report = system::doctor(paths)?;
    println!("RiceKit System Diagnostics\n");
    for diagnostic in &report.diagnostics {
        println!(
            "[{}] {}: {}",
            diagnostic.status.label(),
            diagnostic.label,
            diagnostic.detail
        );
    }
    println!();
    if report.ready {
        println!("System ready.");
        Ok(())
    } else {
        println!("System check failed.");
        Err(RiceKitError::System(
            "system is not ready; review the failed checks above".into(),
        ))
    }
}

fn command_validate(path: &Path) -> Result<()> {
    let (root, manifest) = manifest::load_rice(path)?;
    let report = manifest::validate_manifest(&manifest, &root)?;
    println!("Validating {}\n", root.display());
    println!("[OK] Manifest structure and schema version");
    println!("[OK] Metadata, compatibility and dependencies");
    println!("[OK] Dotfile paths and referenced files");
    println!("[OK] Application adapters");
    if report.warnings.is_empty() {
        println!("\nValidation OK.");
    } else {
        println!("\nValidation OK with {} warning(s):", report.warnings.len());
        for warning in &report.warnings {
            println!("  - {warning}");
        }
    }
    Ok(())
}

fn command_info(library: &Library, spec: &str, json: bool) -> Result<()> {
    let (resolved, manifest) = library.info(spec)?;
    if json {
        let item = JsonRice {
            id: manifest.rice.id.clone(),
            name: manifest.rice.name.clone(),
            version: manifest.rice.version.clone(),
            active: false,
            favorite: resolved
                .record
                .as_ref()
                .map(|r| r.favorite)
                .unwrap_or(false),
            integrity: resolved
                .record
                .as_ref()
                .map(|r| r.integrity.clone())
                .unwrap_or_else(|| "not imported".into()),
            tags: manifest.rice.tags.clone(),
            components: manifest.components.applications().len(),
        };
        println!(
            "{}",
            JsonOutput {
                schema_version: 1,
                rices: vec![item]
            }
            .render()?
        );
        return Ok(());
    }
    let rice = &manifest.rice;
    println!("Name: {}", rice.name);
    println!("ID: {}", rice.id);
    println!("Version: {}", rice.version);
    println!("Author: {}", rice.author);
    println!("Description: {}", rice.description);
    println!("License: {}", rice.license);
    if let Some(record) = &resolved.record {
        println!("Imported at: {}", record.imported_at);
        println!("Source: {}", record.source_type);
        let tags = record.tags.join(", ");
        println!("Tags: {}", if tags.is_empty() { "-" } else { &tags });
        println!("Favorite: {}", record.favorite);
        println!("Integrity: {}", record.integrity);
        println!("Package: {}", record.relative_path);
    } else {
        println!("Source: external directory");
        println!("Library status: Not imported");
    }
    println!("\nCompatibility:");
    for distro in &manifest.compatibility.distributions {
        println!("  {}", distro_label(distro));
    }
    for compositor in &manifest.compatibility.compositors {
        println!("  {}", compositor_label(compositor));
    }
    println!("\nRequired dependencies:");
    print_dependencies(&manifest.dependencies.required);
    println!("\nOptional dependencies:");
    print_dependencies(&manifest.dependencies.optional);
    println!("\nComponents:");
    for (slot, name) in manifest.components.entries() {
        println!("  {slot}: {name}");
    }
    Ok(())
}

fn apply_resolved(
    library: &Library,
    paths: &RicekitPaths,
    spec: &str,
    dry_run: bool,
    yes: bool,
) -> Result<()> {
    let resolved = library.resolve(spec)?;
    let _lock = if dry_run {
        None
    } else {
        Some(LibraryLock::acquire(paths)?)
    };
    if !dry_run {
        transaction::ensure_no_pending(paths)?;
    }
    let prepared = apply::prepare_apply(&resolved.root, paths)?;
    if dry_run {
        let plan = apply::detailed_plan(&prepared, paths)?;
        print!("{}", plan.describe());
        println!("Dry-run completed.\nNo files were modified.");
        return Ok(());
    }
    let plan = apply::detailed_plan(&prepared, paths)?;
    print!("{}", plan.describe());
    if plan.summary.conflicts > 0 {
        let mut inventory = ricekit::core::inventory::Inventory::load(paths)?;
        inventory.detect_manual_changes(paths);
        inventory.save(paths)?;
        return Err(RiceKitError::Validation(
            "conflicts detected; resolve them before applying".into(),
        ));
    }
    if !yes && !confirm("Proceed?")? {
        return Err(RiceKitError::Cancelled);
    }
    let outcome = apply::execute_apply(&prepared, paths)?;
    if resolved.from_library {
        if let Some(record) = &resolved.record {
            tracing::info!(rice_id = %record.id, version = %record.version, content_hash = %record.content_hash, "applied library package");
        }
    }
    println!(
        "\nApplied {} {} successfully.",
        outcome.rice_id, outcome.backup_id
    );
    println!("  Files written: {}", outcome.files_applied);
    for warning in &outcome.reload_warnings {
        println!("  [WARN] {warning}");
    }
    Ok(())
}

fn command_apply(
    library: &Library,
    paths: &RicekitPaths,
    spec: &str,
    dry_run: bool,
    yes: bool,
) -> Result<()> {
    apply_resolved(library, paths, spec, dry_run, yes)
}

fn command_import(
    library: &Library,
    paths: &RicekitPaths,
    source: &Path,
    dry_run: bool,
) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    transaction::ensure_no_pending(paths)?;
    let mut tx =
        transaction::Transaction::begin(paths, transaction::OperationKind::Import, None, None)?;
    tx.advance(paths, transaction::Phase::BackingUp)?;
    let outcome = match library.import(source, dry_run) {
        Ok(outcome) => outcome,
        Err(error) => {
            let _ = tx.add_error(paths, error.to_string());
            let _ = tx.finish(paths, transaction::Phase::Aborted, "failed");
            return Err(error);
        }
    };
    if dry_run {
        print_import_plan(&outcome);
        tx.finish(paths, transaction::Phase::Aborted, "dry_run")?;
        return Ok(());
    }
    tx.advance(paths, transaction::Phase::Committing)?;
    tx.finish(paths, transaction::Phase::Committed, "success")?;
    print_import_plan(&outcome);
    if !outcome.duplicate {
        println!("\nApply with:\n  ricectl apply {}", outcome.id);
    }
    Ok(())
}

fn print_import_plan(outcome: &library::import::ImportOutcome) {
    println!("Importing {}\n", outcome.name);
    println!("[OK] Manifest validated");
    println!("[OK] Package files validated");
    println!("[OK] Package integrity verified");
    println!("[OK] Local library updated\n");
    println!("Rice: {}", outcome.name);
    println!("ID: {}", outcome.id);
    println!("Version: {}", outcome.version);
    println!("Files: {}", outcome.files);
    println!("Size: {} bytes", outcome.size_bytes);
    println!("Destination: {}", outcome.destination.display());
    for warning in &outcome.warnings {
        println!("  [WARN] {warning}");
    }
    if outcome.duplicate {
        println!("\nRice already imported (idempotent).");
    } else if outcome.dry_run {
        println!("\nDry-run completed. No files were modified.");
    } else {
        println!("\nRice imported successfully.");
    }
}

fn active_tuple(paths: &RicekitPaths) -> Result<Option<(String, String)>> {
    Ok(state::load(paths)?
        .active
        .map(|rice| (rice.rice_id, rice.version)))
}

fn command_list(
    paths: &RicekitPaths,
    library: &Library,
    filters: Filters,
    verbose: bool,
    json: bool,
) -> Result<()> {
    let records = library.list(&filters)?;
    if json {
        let active = active_tuple(paths)?;
        let active = active
            .as_ref()
            .map(|(id, version)| (id.as_str(), version.as_str()));
        println!("{}", JsonOutput::from_records(&records, active).render()?);
        return Ok(());
    }
    println!(
        "{:<20} {:<10} {:<11} STATUS",
        "RICE", "VERSION", "COMPONENTS"
    );
    let active = active_tuple(paths)?;
    for record in &records {
        let status = if active
            .as_ref()
            .map(|(id, version)| id == &record.id && version == &record.version)
            .unwrap_or(false)
        {
            "ACTIVE"
        } else if record.integrity == "verified" {
            "INSTALLED"
        } else {
            "DAMAGED"
        };
        println!(
            "{:<20} {:<10} {:<11} {status}",
            record.id, record.version, record.components
        );
        if verbose {
            let tags = record.tags.join(", ");
            println!(
                "    {} · {} · tags: {}",
                record.name,
                record.author,
                if tags.is_empty() { "-" } else { &tags }
            );
        }
    }
    println!("\n{} rices installed.", records.len());
    Ok(())
}

fn command_search(
    library: &Library,
    query: &str,
    component: Option<&str>,
    favorite: bool,
    compatible: bool,
    json: bool,
) -> Result<()> {
    let filters = Filters {
        favorites: favorite,
        compatible,
        component: component.map(str::to_string),
        ..Default::default()
    };
    let records = library.search(query, &filters)?;
    if json {
        println!("{}", JsonOutput::from_records(&records, None).render()?);
        return Ok(());
    }
    for record in &records {
        println!(
            "{}@{}  {}  [{}]",
            record.id,
            record.version,
            record.name,
            record.tags.join(", ")
        );
    }
    if records.is_empty() {
        println!("No rices match '{query}'.");
    }
    Ok(())
}

fn command_verify(library: &Library, spec: Option<&str>, all: bool, json: bool) -> Result<()> {
    let outcomes = if all {
        library.verify_all()?
    } else {
        vec![library.verify(
            spec.ok_or_else(|| RiceKitError::Validation("specify a rice or --all".into()))?,
        )?]
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&outcomes)?);
        return Ok(());
    }
    for outcome in &outcomes {
        println!("Verifying {} {}", outcome.id, outcome.version);
        if outcome.issues.is_empty() {
            println!("[OK] {} files verified", outcome.files);
            println!("Package integrity verified.");
        } else {
            for issue in &outcome.issues {
                println!("[FAIL] {issue}");
            }
        }
    }
    Ok(())
}

fn command_remove(
    library: &Library,
    paths: &RicekitPaths,
    spec: &str,
    all_versions: bool,
) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    transaction::ensure_no_pending(paths)?;
    let (id, version) = match spec.split_once('@') {
        Some((id, version)) => (id.to_string(), Some(version.to_string())),
        None => (spec.to_string(), None),
    };
    if !confirm(&format!("Remove {spec} from the local library?"))? {
        return Err(RiceKitError::Cancelled);
    }
    let mut tx = transaction::Transaction::begin(
        paths,
        transaction::OperationKind::Remove,
        Some(id.clone()),
        None,
    )?;
    tx.advance(paths, transaction::Phase::RollingBack)?;
    let outcome = match library.remove(&id, version.as_deref(), all_versions, Some(&tx.id)) {
        Ok(outcome) => outcome,
        Err(error) => {
            let _ = tx.add_error(paths, error.to_string());
            let _ = tx.finish(paths, transaction::Phase::Aborted, "failed");
            return Err(error);
        }
    };
    tx.finish(paths, transaction::Phase::Committed, "success")?;
    println!(
        "Removed {} version(s): {}",
        outcome.id,
        outcome.versions.join(", ")
    );
    Ok(())
}

fn command_favorite(
    library: &Library,
    paths: &RicekitPaths,
    spec: &str,
    value: bool,
) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let (id, version) = match spec.split_once('@') {
        Some((id, version)) => (id.to_string(), Some(version.to_string())),
        None => (spec.to_string(), None),
    };
    let changed = library.favorite(&id, version.as_deref(), value)?;
    println!("Updated {changed} record(s) for {id}.");
    Ok(())
}

fn command_export(
    library: &Library,
    paths: &RicekitPaths,
    spec: &str,
    destination: &Path,
) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut tx = transaction::Transaction::begin(
        paths,
        transaction::OperationKind::Export,
        Some(spec.to_string()),
        None,
    )?;
    tx.advance(paths, transaction::Phase::BackingUp)?;
    let files = match library.export(spec, destination) {
        Ok(files) => files,
        Err(error) => {
            let _ = tx.add_error(paths, error.to_string());
            let _ = tx.finish(paths, transaction::Phase::Aborted, "failed");
            return Err(error);
        }
    };
    tx.finish(paths, transaction::Phase::Committed, "success")?;
    println!("Exported {files} file(s) to {}", destination.display());
    Ok(())
}

fn command_random(
    library: &Library,
    paths: &RicekitPaths,
    favorites: bool,
    tag: Option<&str>,
    dry_run: bool,
    include_current: bool,
) -> Result<()> {
    let filters = Filters {
        favorites,
        tag: tag.map(str::to_string),
        ..Default::default()
    };
    let chosen = library.random(&filters, include_current)?;
    let Some(resolved) = chosen else {
        println!("No eligible rices in the local library.");
        return Ok(());
    };
    println!("Selected: {}@{}", resolved.id, resolved.version);
    let spec = format!("{}@{}", resolved.id, resolved.version);
    apply_resolved(library, paths, &spec, dry_run, false)
}

fn command_library_check(library: &Library) -> Result<()> {
    let findings = library.check()?;
    if findings.is_empty() {
        println!("Library is consistent.");
    }
    for finding in &findings {
        println!(
            "[{}] {}: {} (repairable: {})",
            finding.kind, finding.detail, finding.kind, finding.repairable
        );
    }
    Ok(())
}

fn command_library_repair(library: &Library, paths: &RicekitPaths, dry_run: bool) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut tx =
        transaction::Transaction::begin(paths, transaction::OperationKind::Repair, None, None)?;
    let findings = match library.repair(dry_run) {
        Ok(findings) => findings,
        Err(error) => {
            let _ = tx.add_error(paths, error.to_string());
            let _ = tx.finish(paths, transaction::Phase::Aborted, "failed");
            return Err(error);
        }
    };
    if dry_run {
        for finding in &findings {
            println!("[PLAN] {}: {}", finding.kind, finding.detail);
        }
        tx.finish(paths, transaction::Phase::Aborted, "dry_run")?;
        return Ok(());
    }
    for finding in &findings {
        println!("[REPAIRED] {}: {}", finding.kind, finding.detail);
    }
    tx.finish(paths, transaction::Phase::Committed, "success")?;
    Ok(())
}

fn command_backup(paths: &RicekitPaths) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    transaction::ensure_no_pending(paths)?;
    state::ensure_migrated(paths)?;
    let current = state::load(paths)?;
    let mut tx = transaction::Transaction::begin(
        paths,
        transaction::OperationKind::Backup,
        current.active.as_ref().map(|r| r.rice_id.clone()),
        Some(current.snapshot()),
    )?;
    tx.advance(paths, transaction::Phase::BackingUp)?;
    let record = backup::backup_managed(
        paths,
        &current.managed,
        current.active.as_ref().map(|r| r.rice_id.as_str()),
    )?;
    tx.backup_id = Some(record.id.clone());
    let mut next = current;
    next.backup = Some(state::BackupRef {
        last_backup: record.id.clone(),
    });
    next.last_transaction = Some(tx.id.clone());
    state::save(paths, &next)?;
    tx.finish(paths, transaction::Phase::Committed, "success")?;
    println!(
        "Backup created: {}\n  Files backed up: {}",
        record.id,
        record.metadata.files.len()
    );
    Ok(())
}

fn command_rollback(paths: &RicekitPaths, backup_id: Option<&str>, dry_run: bool) -> Result<()> {
    if dry_run {
        let plan = rollback::rollback_plan(paths, backup_id)?;
        print!("{}", plan.describe());
        println!("Dry-run completed.\nNo files were modified.");
        return Ok(());
    }
    let _lock = LibraryLock::acquire(paths)?;
    let outcome = rollback::rollback(paths, backup_id)?;
    println!("Restored backup: {}", outcome.backup_id);
    println!(
        "  Files restored: {}\n  Files removed: {}",
        outcome.restored, outcome.removed
    );
    println!(
        "  Runtime components restored: {}",
        if outcome.components_restored {
            "yes"
        } else {
            "partial"
        }
    );
    for warning in &outcome.reload_warnings {
        println!("  [WARN] {warning}");
    }
    Ok(())
}

fn command_recover(paths: &RicekitPaths, dry_run: bool) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    if dry_run {
        let pending = transaction::pending(paths)?;
        if pending.is_empty() {
            println!("No transactions require recovery.");
            return Ok(());
        }
        for tx in &pending {
            print!("{}", recovery::describe(&recovery::plan_for(tx)));
        }
        return Ok(());
    }
    let outcomes = recovery::recover_all(paths, false)?;
    if outcomes.is_empty() {
        println!("No transactions require recovery.");
    }
    for outcome in &outcomes {
        println!("Recovered transaction: {}", outcome.transaction_id);
        println!("  Actions: {}", outcome.actions_executed.join(", "));
        println!(
            "  Files: {} restored, {} removed",
            outcome.files_restored, outcome.files_removed
        );
    }
    Ok(())
}

fn command_transactions(paths: &RicekitPaths, id: Option<&str>) -> Result<()> {
    if let Some(id) = id {
        let tx = transaction::load(paths, id)?;
        println!(
            "Transaction: {}\n  Operation: {}\n  Phase: {:?}\n  Backup: {:?}",
            tx.id,
            tx.operation.as_str(),
            tx.phase,
            tx.backup_id
        );
        return Ok(());
    }
    let transactions = transaction::list(paths)?;
    if transactions.is_empty() {
        println!("No transactions recorded.");
        return Ok(());
    }
    for tx in transactions {
        println!("{}  {}  {:?}", tx.id, tx.operation.as_str(), tx.phase);
    }
    Ok(())
}

fn command_status(
    paths: &RicekitPaths,
    library: &Library,
    verbose: bool,
    json: bool,
) -> Result<()> {
    let current = state::load(paths)?;
    if json {
        let records = library.registry()?.rices;
        let active = current
            .active
            .as_ref()
            .map(|rice| (rice.rice_id.as_str(), rice.version.as_str()));
        println!("{}", JsonOutput::from_records(&records, active).render()?);
        return Ok(());
    }
    match &current.active {
        Some(active) => {
            println!(
                "Active rice: {} ({} {})",
                if active.name.is_empty() {
                    &active.rice_id
                } else {
                    &active.name
                },
                active.rice_id,
                active.version
            );
            println!("Applied at: {}", active.applied_at);
        }
        None => println!("No active rice."),
    }
    if let Some(reference) = &current.backup {
        println!("Last backup: {}", reference.last_backup);
    }
    println!("\nManaged files: {}", current.managed.len());
    let pending = transaction::pending(paths)?;
    if !pending.is_empty() {
        println!("\nPending transactions: {}", pending.len());
        for tx in &pending {
            println!("  {} ({:?})", tx.id, tx.phase);
        }
    }
    if verbose {
        println!("\nLibrary records: {}", library.registry()?.rices.len());
        for (slot, name) in &current.declared_components {
            println!("  {slot}: {name}");
        }
        let inventory = ricekit::core::inventory::Inventory::load(paths)?;
        println!("\nManaged inventory:");
        for entry in &inventory.entries {
            let modified = if entry.manually_modified {
                ", modified"
            } else {
                ""
            };
            println!(
                "  {} (owner {}, mode {:o}{})",
                entry.target, entry.rice_owner, entry.metadata.mode, modified
            );
        }
    }
    Ok(())
}

fn command_backups(paths: &RicekitPaths) -> Result<()> {
    let backups = backup::list_backups(paths)?;
    if backups.is_empty() {
        println!("No backups found.");
        return Ok(());
    }
    for record in backups {
        println!(
            "{}  {}  {}  ({} file(s))",
            record.id,
            record.metadata.created_at,
            record.metadata.rice_id.as_deref().unwrap_or("-"),
            record.metadata.files.len()
        );
    }
    Ok(())
}

fn print_dependencies(packages: &[String]) {
    if packages.is_empty() {
        println!("  (none)");
    } else {
        for package in packages {
            println!("  {package}");
        }
    }
}

fn distro_label(id: &str) -> String {
    if id == "arch" {
        "Arch Linux".into()
    } else {
        id.into()
    }
}
fn compositor_label(name: &str) -> String {
    if name == "hyprland" {
        "Hyprland".into()
    } else {
        name.into()
    }
}

fn init_logging(paths: &RicekitPaths, verbose: bool) {
    let Ok(file) = open_append(&paths.logs_dir().join("ricekit.log")) else {
        return;
    };
    let writer = LogWriter(Arc::new(Mutex::new(file)));
    let level = if verbose { Level::DEBUG } else { Level::INFO };
    let _ = tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_max_level(level)
        .try_init();
}

#[derive(Clone)]
struct LogWriter(Arc<Mutex<File>>);

impl<'a> MakeWriter<'a> for LogWriter {
    type Writer = GuardedWriter<'a>;
    fn make_writer(&'a self) -> Self::Writer {
        GuardedWriter(
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }
}

struct GuardedWriter<'a>(MutexGuard<'a, File>);

impl Write for GuardedWriter<'_> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.write(buffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
