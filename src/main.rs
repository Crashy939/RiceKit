// SPDX-License-Identifier: GPL-3.0-or-later
//! `ricectl` binary: a thin presentation layer over the RiceKit engine.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use clap::Parser;
use ricekit::cli::{
    CacheCommand, Cli, CollectionCommand, Command, DepsCommand, LibraryCommand, RepoCommand,
    RotationCommand, TrustCommand,
};
use ricekit::core::{apply, backup, recovery, rollback, state, transaction, LibraryLock};
use ricekit::dependencies::{
    backends, inventory, planner, resolver, transaction as dep_tx, verifier, Dependencies,
};
use ricekit::error::{Result, RiceKitError};
use ricekit::library::{self, query::Filters, JsonOutput, JsonRice, Library};
use ricekit::manifest;
use ricekit::remote::{self, resolver as remote_resolver, Remote};
use ricekit::rotation::{
    self, approval::Approval, history, scheduler, session, transaction as rot_tx,
};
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
    let remote = Remote::open(paths);
    match &cli.command {
        Command::Doctor => command_doctor(paths),
        Command::Validate { path } => command_validate(path),
        Command::Info { rice, json } => {
            if rice.contains('/') {
                command_remote_info(paths, &remote, &library, rice, *json)
            } else {
                command_info(&library, rice, *json)
            }
        }
        Command::Apply {
            rice,
            dry_run,
            yes,
            install_deps,
        } => command_apply(&library, paths, rice, *dry_run, *yes, *install_deps),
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
            remote: use_remote,
            repo,
            all,
            json,
        } => command_search(
            paths,
            &library,
            &remote,
            SearchOptions {
                query,
                component: component.as_deref(),
                favorite: *favorite,
                compatible: *compatible,
                use_remote: *use_remote || *all,
                repo: repo.as_deref(),
                json: *json,
            },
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
        Command::Collection { action } => match action {
            CollectionCommand::Create { name } => command_collection_create(paths, name),
            CollectionCommand::Add { name, rice } => {
                command_collection_add(paths, &library, name, rice)
            }
            CollectionCommand::Remove { name, rice } => {
                command_collection_remove(paths, name, rice)
            }
            CollectionCommand::Reorder {
                name,
                rice,
                position,
            } => command_collection_reorder(paths, name, rice, *position),
            CollectionCommand::List { json } => command_collection_list(paths, *json),
            CollectionCommand::Info { name, json } => command_collection_info(paths, name, *json),
            CollectionCommand::Delete { name } => command_collection_delete(paths, name),
        },
        Command::Rotation { action } => match action {
            RotationCommand::Configure => command_rotation_configure(paths),
            RotationCommand::Schedule { dry_run } => command_rotation_schedule(paths, *dry_run),
            RotationCommand::Enable => command_rotation_enable(paths, true),
            RotationCommand::Disable => command_rotation_enable(paths, false),
            RotationCommand::Pause => command_rotation_pause(paths, true),
            RotationCommand::Resume => command_rotation_pause(paths, false),
            RotationCommand::Status { verbose, json } => {
                command_rotation_status(paths, *verbose, *json)
            }
            RotationCommand::Next { dry_run } => command_rotation_next(paths, &library, *dry_run),
            RotationCommand::Previous { dry_run } => command_rotation_previous(paths, *dry_run),
            RotationCommand::Run { scheduled, dry_run } => {
                command_rotation_run(paths, *scheduled, *dry_run)
            }
            RotationCommand::History { verbose, json } => {
                command_rotation_history(paths, *verbose, *json)
            }
            RotationCommand::Doctor { json } => command_rotation_doctor(paths, *json),
            RotationCommand::Recover { dry_run } => command_rotation_recover(paths, *dry_run),
            RotationCommand::Approve { rice } => command_rotation_approve(paths, &library, rice),
            RotationCommand::Revoke { rice } => command_rotation_revoke(paths, rice),
            RotationCommand::Approvals { json } => command_rotation_approvals(paths, *json),
        },
        Command::Deps { action } => match action {
            DepsCommand::Check { rice, json } => command_deps_check(paths, &library, rice, *json),
            DepsCommand::Info { rice } => command_deps_info(paths, &library, rice),
            DepsCommand::List { rice } => command_deps_list(paths, &library, rice),
            DepsCommand::Plan {
                rice,
                include_optional,
                json,
            } => command_deps_plan(paths, &library, rice, *include_optional, *json),
            DepsCommand::Install {
                rice,
                dry_run,
                include_optional,
            } => command_deps_install(paths, &library, rice, *dry_run, *include_optional),
            DepsCommand::Unused { json } => command_deps_unused(paths, *json),
            DepsCommand::History { verbose, id } => {
                command_deps_history(paths, *verbose, id.as_deref())
            }
            DepsCommand::Recover { dry_run } => command_deps_recover(paths, *dry_run),
        },
        Command::Repo { action } => match action {
            RepoCommand::Add { id, url } => command_repo_add(paths, &remote, id, url),
            RepoCommand::Remove { id } => command_repo_remove(paths, &remote, id),
            RepoCommand::List { json } => command_repo_list(&remote, *json),
            RepoCommand::Info { id, json } => command_repo_info(&remote, id, *json),
            RepoCommand::Enable { id } => command_repo_toggle(paths, &remote, id, true),
            RepoCommand::Disable { id } => command_repo_toggle(paths, &remote, id, false),
            RepoCommand::Sync { id } => command_repo_sync(&remote, id.as_deref()),
            RepoCommand::Build { source, output } => command_repo_build(&remote, source, output),
        },
        Command::Trust { action } => match action {
            TrustCommand::Add {
                repository,
                public_key,
            } => command_trust_add(paths, &remote, repository, public_key),
            TrustCommand::List { json } => command_trust_list(&remote, *json),
            TrustCommand::Info { key, json } => command_trust_info(&remote, key, *json),
            TrustCommand::Remove { key } => command_trust_remove(paths, &remote, key),
        },
        Command::Download { package, dry_run } => {
            command_download(paths, &remote, package, *dry_run)
        }
        Command::Updates { json } => command_updates(&remote, *json),
        Command::Update { package } => command_update(paths, &remote, package),
        Command::Cache { action } => match action {
            CacheCommand::Info => command_cache_info(&remote),
            CacheCommand::Clean { dry_run } => command_cache_clean(paths, &remote, *dry_run),
        },
        Command::Pack {
            source,
            destination,
        } => command_pack(&remote, source, destination),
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
    if let Some(version) = backends::pacman::packages_version() {
        println!("[OK] Pacman version: {version}");
    } else {
        println!("[WARN] Pacman version: unavailable");
    }
    if Path::new(backends::pacman::SUDO).is_file() {
        println!("[OK] Privilege elevation available");
    } else {
        println!("[WARN] Privilege elevation unavailable");
    }
    match dep_tx::pending(paths) {
        Ok(pending) if pending.is_empty() => {
            println!("[OK] No pending RiceKit dependency operations")
        }
        Ok(pending) => println!("[WARN] Pending dependency operations: {}", pending.len()),
        Err(error) => println!("[WARN] Cannot read dependency operations: {error}"),
    }
    println!("Dependency management: Restricted (privileged installation disabled by default)");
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
    install_deps: bool,
) -> Result<()> {
    if install_deps {
        let (resolved, manifest) = library.info(spec)?;
        let deps = Dependencies::open(paths)?;
        let backend = deps.backend()?;
        let report = resolver::resolve(backend.as_ref(), &manifest)?;
        let plan = planner::build_plan(backend.as_ref(), &report, false)?;
        if dry_run {
            print_combined_plan(&report, &plan, &resolved);
            println!("\nNo packages were installed. No files were modified. No processes were restarted.");
            return Ok(());
        }
        if !plan.packages.is_empty() {
            install_with_consent(paths, &deps, backend.as_ref(), spec, &manifest, &plan)?;
            let verified = verifier::verify_after_install(backend.as_ref(), &manifest)?;
            if verified.required_satisfied != verified.required.len() {
                return Err(RiceKitError::Validation(
                    "required dependencies are still missing after installation".into(),
                ));
            }
        }
    }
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

struct SearchOptions<'a> {
    query: &'a str,
    component: Option<&'a str>,
    favorite: bool,
    compatible: bool,
    use_remote: bool,
    repo: Option<&'a str>,
    json: bool,
}

fn command_search(
    paths: &RicekitPaths,
    library: &Library,
    remote: &Remote,
    options: SearchOptions<'_>,
) -> Result<()> {
    let SearchOptions {
        query,
        component,
        favorite,
        compatible,
        use_remote,
        repo,
        json,
    } = options;
    if use_remote {
        let mut hits = remote.search(query, repo, false)?;
        if let Some(component) = component {
            hits.retain(|hit| remote_component_has(paths, repo, hit, component));
        }
        if json {
            println!("{}", remote::RemoteJson::new(hits).render()?);
            return Ok(());
        }
        println!(
            "{:<20} {:<10} {:<14} STATUS",
            "RICE", "VERSION", "REPOSITORY"
        );
        for hit in hits {
            let status = if hit.expired {
                "EXPIRED"
            } else {
                hit.status.as_str()
            };
            println!(
                "{:<20} {:<10} {:<14} {status}",
                hit.id, hit.version, hit.repository
            );
        }
        return Ok(());
    }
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

fn remote_component_has(
    paths: &RicekitPaths,
    repo: Option<&str>,
    hit: &remote_resolver::RemoteHit,
    component: &str,
) -> bool {
    let repo = repo.unwrap_or(&hit.repository);
    let Ok(catalog) = remote_resolver::load_catalog(paths, repo) else {
        return false;
    };
    catalog
        .packages
        .iter()
        .find(|package| package.id == hit.id && package.version == hit.version)
        .map(|package| package.components.iter().any(|value| value == component))
        .unwrap_or(false)
}

fn command_repo_add(paths: &RicekitPaths, remote: &Remote, id: &str, url: &str) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut repositories = remote.repositories()?;
    repositories.add(remote::repository::RepositoryRecord {
        id: id.to_string(),
        name: id.to_string(),
        url: url.to_string(),
        enabled: true,
        priority: 100,
        signature_required: true,
        trusted_key: None,
        last_sync: None,
        last_error: None,
    })?;
    repositories.save(paths)?;
    println!("Repository added: {id} (untrusted until a key is authorized)");
    Ok(())
}

fn command_repo_remove(paths: &RicekitPaths, remote: &Remote, id: &str) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut repositories = remote.repositories()?;
    if repositories.remove(id).is_none() {
        return Err(RiceKitError::Validation(format!(
            "repository not found: {id}"
        )));
    }
    repositories.save(paths)?;
    println!("Repository removed: {id}. Local packages were not deleted.");
    Ok(())
}

fn command_repo_list(remote: &Remote, json: bool) -> Result<()> {
    let repositories = remote.repositories()?;
    if json {
        println!(
            "{}",
            remote::RemoteJson::new(repositories.repositories).render()?
        );
        return Ok(());
    }
    for repo in &repositories.repositories {
        println!(
            "{}  {}  {}  enabled={}  priority={}",
            repo.id, repo.name, repo.url, repo.enabled, repo.priority
        );
    }
    if repositories.repositories.is_empty() {
        println!("No remote repositories configured.");
    }
    Ok(())
}

fn command_repo_info(remote: &Remote, id: &str, json: bool) -> Result<()> {
    let repositories = remote.repositories()?;
    let repo = repositories
        .find(id)
        .ok_or_else(|| RiceKitError::Validation(format!("repository not found: {id}")))?;
    if json {
        println!("{}", remote::RemoteJson::new(vec![repo.clone()]).render()?);
        return Ok(());
    }
    println!("Repository: {}", repo.id);
    println!("Name: {}", repo.name);
    println!("URL: {}", repo.url);
    println!("Enabled: {}", repo.enabled);
    println!("Priority: {}", repo.priority);
    println!("Signature required: {}", repo.signature_required);
    println!("Trusted key: {:?}", repo.trusted_key);
    println!("Last sync: {:?}", repo.last_sync);
    println!("Last error: {:?}", repo.last_error);
    Ok(())
}

fn command_repo_toggle(
    paths: &RicekitPaths,
    remote: &Remote,
    id: &str,
    enabled: bool,
) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut repositories = remote.repositories()?;
    let repo = repositories
        .find_mut(id)
        .ok_or_else(|| RiceKitError::Validation(format!("repository not found: {id}")))?;
    repo.enabled = enabled;
    repositories.save(paths)?;
    println!(
        "Repository {id} {}",
        if enabled { "enabled" } else { "disabled" }
    );
    Ok(())
}

fn command_repo_sync(remote: &Remote, id: Option<&str>) -> Result<()> {
    for outcome in remote.sync(id)? {
        println!(
            "{}  {}  {}",
            outcome.repository, outcome.status, outcome.message
        );
    }
    Ok(())
}

fn command_repo_build(
    remote: &Remote,
    source: &std::path::Path,
    output: &std::path::Path,
) -> Result<()> {
    let index = remote.repo_build(source, output)?;
    println!("Catalog generated: {}", index.display());
    println!("Signing is delegated to external tools.");
    Ok(())
}

fn command_trust_add(
    paths: &RicekitPaths,
    remote: &Remote,
    repository: &str,
    public_key: &str,
) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut trust = remote.trust()?;
    let material = if Path::new(public_key).is_file() {
        std::fs::read_to_string(public_key)?.trim().to_string()
    } else {
        public_key.to_string()
    };
    let fingerprint = remote::signature::fingerprint(&material)?;
    println!("Key fingerprint: {fingerprint}");
    if !confirm("Authorize this key for the repository?")? {
        return Err(RiceKitError::Cancelled);
    }
    let key = trust.add(&material, repository)?;
    trust.save(paths)?;
    println!("Trusted key added: {} for {}", key.id, repository);
    Ok(())
}

fn command_trust_list(remote: &Remote, json: bool) -> Result<()> {
    let trust = remote.trust()?;
    if json {
        println!("{}", remote::RemoteJson::new(trust.keys).render()?);
        return Ok(());
    }
    for key in &trust.keys {
        println!("{}  {}  {:?}", key.id, key.fingerprint, key.repositories);
    }
    if trust.keys.is_empty() {
        println!("No trusted keys.");
    }
    Ok(())
}

fn command_trust_info(remote: &Remote, key: &str, json: bool) -> Result<()> {
    let trust = remote.trust()?;
    let record = trust
        .find(key)
        .ok_or_else(|| RiceKitError::Validation(format!("key not found: {key}")))?;
    if json {
        println!(
            "{}",
            remote::RemoteJson::new(vec![record.clone()]).render()?
        );
        return Ok(());
    }
    println!("Key: {}", record.id);
    println!("Algorithm: {}", record.algorithm);
    println!("Fingerprint: {}", record.fingerprint);
    println!("Repositories: {:?}", record.repositories);
    println!("Status: {}", record.status);
    Ok(())
}

fn command_trust_remove(paths: &RicekitPaths, remote: &Remote, key: &str) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut trust = remote.trust()?;
    if trust.remove(key).is_none() {
        return Err(RiceKitError::Validation(format!("key not found: {key}")));
    }
    trust.save(paths)?;
    println!("Key removed: {key}");
    Ok(())
}

fn command_download(
    paths: &RicekitPaths,
    remote: &Remote,
    spec: &str,
    dry_run: bool,
) -> Result<()> {
    let package = remote_resolver::parse_ref(spec)?;
    let outcome = remote.download(&package, dry_run)?;
    println!("Repository: {}", outcome.repository);
    println!("Package: {}@{}", outcome.id, outcome.version);
    println!("Trust: {}", outcome.trust);
    println!("Expected hash: {}", outcome.expected_hash);
    println!("Expected size: {}", outcome.expected_size);
    if dry_run {
        println!("Dry-run completed. No files were modified.");
        return Ok(());
    }
    if outcome.imported {
        println!("Imported to: {}", outcome.destination);
        println!("The rice was NOT applied.");
    } else {
        println!("Already imported; nothing to do.");
    }
    let _ = paths;
    Ok(())
}

fn command_updates(remote: &Remote, json: bool) -> Result<()> {
    let updates = remote.updates()?;
    if json {
        println!("{}", remote::RemoteJson::new(updates).render()?);
        return Ok(());
    }
    println!(
        "{:<20} {:<10} {:<10} REPOSITORY",
        "RICE", "INSTALLED", "AVAILABLE"
    );
    for update in &updates {
        println!(
            "{:<20} {:<10} {:<10} {}",
            update.id, update.installed, update.available, update.repository
        );
    }
    if updates.is_empty() {
        println!("No updates available.");
    }
    Ok(())
}

fn command_update(paths: &RicekitPaths, remote: &Remote, spec: &str) -> Result<()> {
    let reference = remote_resolver::parse_ref(spec)?;
    let outcome = remote.download(&reference, false)?;
    println!(
        "Downloaded and imported {}@{} into the local library.",
        outcome.id, outcome.version
    );
    println!("The active rice was not changed.");
    let _ = paths;
    Ok(())
}

fn command_cache_info(remote: &Remote) -> Result<()> {
    let info = remote.cache_info()?;
    println!("Catalogs: {} bytes", info.catalog_bytes);
    println!(
        "Downloads: {} bytes ({} incomplete)",
        info.download_bytes, info.incomplete_downloads
    );
    println!("Staging: {} bytes", info.staging_bytes);
    println!("Stale catalogs: {}", info.stale_catalogs);
    println!("Recoverable: {} bytes", info.recoverable_bytes);
    Ok(())
}

fn command_cache_clean(paths: &RicekitPaths, remote: &Remote, dry_run: bool) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    if !dry_run && !confirm("Clean the remote cache?")? {
        return Err(RiceKitError::Cancelled);
    }
    for line in remote.cache_clean(dry_run)? {
        println!("{line}");
    }
    Ok(())
}

fn command_pack(
    remote: &Remote,
    source: &std::path::Path,
    destination: &std::path::Path,
) -> Result<()> {
    let info = remote.pack(source, destination)?;
    println!("Packed {}@{}", info.id, info.version);
    println!("  File: {}", info.path);
    println!("  SHA-256: {}", info.sha256);
    println!("  Size: {} bytes ({} files)", info.size, info.files);
    Ok(())
}

fn command_remote_info(
    paths: &RicekitPaths,
    _remote: &Remote,
    library: &Library,
    spec: &str,
    json: bool,
) -> Result<()> {
    let reference = remote_resolver::parse_ref(spec)?;
    let (repo, catalog, package) = remote_resolver::find_package(paths, &reference)?;
    let _ = catalog;
    if json {
        let item = JsonRice {
            id: package.id.clone(),
            name: package.name.clone(),
            version: package.version.clone(),
            active: false,
            favorite: false,
            integrity: package.archive_sha256.clone(),
            tags: package.tags.clone(),
            components: package.components.len(),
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
    println!("Identity: {repo}/{}@{}", package.id, package.version);
    println!("Name: {}", package.name);
    println!("Author: {}", package.author);
    println!("Description: {}", package.description);
    println!("Repository: {repo}");
    println!("License: {}", package.license);
    println!("Download size: {}", package.archive_size);
    println!("Components: {}", package.components.join(", "));
    println!(
        "Compatibility: {:?} / {:?}",
        package.distributions, package.compositors
    );
    println!("Tags: {}", package.tags.join(", "));
    println!("Expected integrity: {}", package.archive_sha256);
    let _ = library;
    Ok(())
}

fn deps_target(
    library: &Library,
    spec: &str,
) -> Result<(
    ricekit::library::selection::ResolvedRice,
    manifest::Manifest,
)> {
    library.info(spec)
}

fn status_label(status: &backends::DependencyStatus) -> &'static str {
    match status {
        backends::DependencyStatus::Installed => "OK",
        backends::DependencyStatus::Missing => "MISSING",
        backends::DependencyStatus::Available => "AVAILABLE",
        backends::DependencyStatus::Unavailable => "UNAVAILABLE",
        backends::DependencyStatus::VersionMismatch => "VERSION_MISMATCH",
        backends::DependencyStatus::Provided => "PROVIDED",
        backends::DependencyStatus::AmbiguousProvider => "AMBIGUOUS_PROVIDER",
        backends::DependencyStatus::UnsupportedSource => "UNSUPPORTED_SOURCE",
        backends::DependencyStatus::Unknown => "UNKNOWN",
    }
}

fn print_resolution(report: &resolver::ResolutionReport) {
    println!("\nREQUIRED DEPENDENCIES");
    for item in &report.required {
        println!("[{:<10}] {}", status_label(&item.status), item.name);
    }
    println!("\nOPTIONAL DEPENDENCIES");
    for item in &report.optional {
        println!("[{:<10}] {}", status_label(&item.status), item.name);
    }
    println!(
        "\nRequired satisfied: {}/{}",
        report.required_satisfied,
        report.required.len()
    );
    println!(
        "Optional satisfied: {}/{}",
        report.optional_satisfied,
        report.optional.len()
    );
    println!("\nStatus: {}", report.status);
}

fn command_deps_check(
    paths: &RicekitPaths,
    library: &Library,
    spec: &str,
    json: bool,
) -> Result<()> {
    let (_, rice) = deps_target(library, spec)?;
    let deps = Dependencies::open(paths)?;
    let backend = deps.backend()?;
    let report = resolver::resolve(backend.as_ref(), &rice)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    println!("Rice: {} {}", report.rice_id, report.version);
    print_resolution(&report);
    Ok(())
}

fn command_deps_info(paths: &RicekitPaths, library: &Library, spec: &str) -> Result<()> {
    let (resolved, rice) = deps_target(library, spec)?;
    let deps = Dependencies::open(paths)?;
    let backend = deps.backend()?;
    let report = resolver::resolve(backend.as_ref(), &rice)?;
    println!("Rice: {} {}", report.rice_id, report.version);
    println!(
        "Source: {}",
        if resolved.from_library {
            "local library"
        } else {
            "external directory"
        }
    );
    println!("Backend: {}", backend.name());
    for item in report.required.iter().chain(report.optional.iter()) {
        println!("\n{}", item.name);
        println!("  status: {}", item.status.as_str());
        println!("  reason: {}", item.reason);
        if let Some(version) = &item.installed_version {
            println!("  installed version: {version}");
        }
        for candidate in &item.candidates {
            println!(
                "  candidate: {} {} ({})",
                candidate.name,
                candidate.version.clone().unwrap_or_default(),
                candidate.repository.clone().unwrap_or_default()
            );
        }
    }
    Ok(())
}

fn command_deps_list(paths: &RicekitPaths, library: &Library, spec: &str) -> Result<()> {
    let (_, rice) = deps_target(library, spec)?;
    let deps = Dependencies::open(paths)?;
    let backend = deps.backend()?;
    let report = resolver::resolve(backend.as_ref(), &rice)?;
    println!("Required ({}):", report.required.len());
    for item in &report.required {
        println!("  {}", item.name);
    }
    println!("Optional ({}):", report.optional.len());
    for item in &report.optional {
        println!("  {}", item.name);
    }
    Ok(())
}

fn print_install_plan(report: &resolver::ResolutionReport, plan: &backends::InstallationPlan) {
    println!("DEPENDENCY INSTALLATION PLAN\n");
    println!("Rice: {} {}", report.rice_id, report.version);
    println!("\nAlready installed:");
    for item in report.required.iter().chain(report.optional.iter()) {
        if item.status == backends::DependencyStatus::Installed {
            println!("  {}", item.name);
        }
    }
    println!("\nPackages to install:");
    for package in &plan.packages {
        println!("  {}", package.name);
    }
    println!("\nEstimated download: {} bytes", plan.download_size);
    println!("Estimated installed size: {} bytes", plan.installed_size);
    for warning in &plan.warnings {
        println!("  [WARN] {warning}");
    }
    println!("\nSystem changes require authorization.");
    println!("No changes have been made.");
}

fn command_deps_plan(
    paths: &RicekitPaths,
    library: &Library,
    spec: &str,
    include_optional: bool,
    json: bool,
) -> Result<()> {
    let (_, rice) = deps_target(library, spec)?;
    let deps = Dependencies::open(paths)?;
    let backend = deps.backend()?;
    let report = resolver::resolve(backend.as_ref(), &rice)?;
    let plan = planner::build_plan(backend.as_ref(), &report, include_optional)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&plan)?);
        return Ok(());
    }
    print_install_plan(&report, &plan);
    Ok(())
}

fn manual_install_hint(plan: &backends::InstallationPlan) -> String {
    let names: Vec<_> = plan.packages.iter().map(|p| p.name.as_str()).collect();
    format!("sudo /usr/bin/pacman -S --needed -- {}", names.join(" "))
}

fn install_with_consent(
    paths: &RicekitPaths,
    deps: &Dependencies,
    backend: &dyn backends::PackageManager,
    spec: &str,
    rice: &manifest::Manifest,
    plan: &backends::InstallationPlan,
) -> Result<()> {
    if backend.name() == "pacman" && !deps.config().privileged_installation {
        return Err(RiceKitError::Validation(format!(
            "privileged installation is disabled by local policy. Install manually: {}",
            manual_install_hint(plan)
        )));
    }
    if deps.config().require_confirmation {
        println!(
            "Packages to install: {}",
            plan.packages
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        if !confirm("Authorize dependency installation?")? {
            return Err(RiceKitError::Cancelled);
        }
    }
    let initial = backend
        .installed_packages()?
        .packages
        .keys()
        .cloned()
        .collect();
    let rice_hash = resolver_hash(rice);
    let mut tx = dep_tx::DependencyTransaction::begin(
        paths,
        spec,
        rice_hash,
        plan.packages.iter().map(|p| p.name.clone()).collect(),
        initial,
    )?;
    tx.authorized = true;
    tx.update(paths, dep_tx::DependencyPhase::Installing)?;
    let result = backend.install(plan)?;
    tx.pacman_result = Some(result.message.clone());
    tx.update(paths, dep_tx::DependencyPhase::Verifying)?;
    let verified = verifier::verify_after_install(backend, rice)?;
    let final_packages: Vec<String> = backend
        .installed_packages()?
        .packages
        .keys()
        .cloned()
        .collect();
    tx.new_packages = final_packages
        .iter()
        .filter(|name| !tx.initial_state.contains(name))
        .cloned()
        .collect();
    tx.final_state = final_packages;
    let phase = if result.success && verified.required_satisfied == verified.required.len() {
        dep_tx::DependencyPhase::Completed
    } else {
        dep_tx::DependencyPhase::Failed
    };
    tx.finish(paths, phase)?;
    if !result.success {
        return Err(RiceKitError::System(format!(
            "dependency installation failed: {}",
            result.message
        )));
    }
    {
        let _lock = LibraryLock::acquire(paths)?;
        let mut inventory = inventory::DependencyInventory::load(paths)?;
        let names: Vec<String> = plan.packages.iter().map(|p| p.name.clone()).collect();
        inventory.record(
            &rice.rice.id,
            &names,
            backend.name() == "pacman",
            &tx.initial_state,
        );
        inventory.save(paths)?;
    }
    Ok(())
}

fn resolver_hash(rice: &manifest::Manifest) -> Option<String> {
    Some(format!("{}@{}", rice.rice.id, rice.rice.version))
}

fn command_deps_install(
    paths: &RicekitPaths,
    library: &Library,
    spec: &str,
    dry_run: bool,
    include_optional: bool,
) -> Result<()> {
    let (_, rice) = deps_target(library, spec)?;
    let deps = Dependencies::open(paths)?;
    let backend = deps.backend()?;
    let report = resolver::resolve(backend.as_ref(), &rice)?;
    let plan = planner::build_plan(backend.as_ref(), &report, include_optional)?;
    if dry_run {
        print_install_plan(&report, &plan);
        return Ok(());
    }
    if plan.packages.is_empty() {
        println!("All required dependencies are already satisfied.");
        return Ok(());
    }
    install_with_consent(paths, &deps, backend.as_ref(), spec, &rice, &plan)?;
    println!("Dependencies installed and verified.");
    Ok(())
}

fn print_combined_plan(
    report: &resolver::ResolutionReport,
    plan: &backends::InstallationPlan,
    resolved: &ricekit::library::selection::ResolvedRice,
) {
    println!("RICEKIT INSTALLATION PLAN\n");
    println!("Rice: {}@{}", resolved.id, resolved.version);
    println!("\nPHASE 1: DEPENDENCIES");
    for item in &report.required {
        let action = match item.status {
            backends::DependencyStatus::Installed => "KEEP",
            _ => "INSTALL",
        };
        println!("[{action}] {}", item.name);
    }
    for item in &report.optional {
        println!("[OPTIONAL] {}", item.name);
    }
    println!("\nPHASE 2: CONFIGURATION");
    println!("  [BACKUP] Managed configuration");
    println!("  [APPLY] {}", resolved.id);
    println!("\nPHASE 3: ACTIVATION");
    println!("  [RECONCILE] managed components");
    println!(
        "\nAdministrative authorization required: {}",
        !plan.packages.is_empty()
    );
}

fn command_deps_unused(paths: &RicekitPaths, json: bool) -> Result<()> {
    let inventory = inventory::DependencyInventory::load(paths)?;
    let unused = inventory.unused();
    if json {
        println!("{}", serde_json::to_string_pretty(&unused)?);
        return Ok(());
    }
    println!("PACKAGES WITHOUT RICE REFERENCES\n");
    for name in &unused {
        println!("{name}");
    }
    println!("\nThese packages may still be used by your system.");
    println!("No packages were removed.");
    Ok(())
}

fn command_deps_history(paths: &RicekitPaths, verbose: bool, id: Option<&str>) -> Result<()> {
    let mut transactions = dep_tx::list(paths)?;
    if let Some(id) = id {
        transactions.retain(|tx| tx.id == id);
    }
    for tx in &transactions {
        println!(
            "{}  {}  {}  {:?}",
            tx.id,
            tx.rice,
            tx.packages.len(),
            tx.phase
        );
        if verbose {
            println!("    result: {:?}", tx.pacman_result);
            println!("    errors: {:?}", tx.errors);
        }
    }
    if transactions.is_empty() {
        println!("No dependency operations recorded.");
    }
    Ok(())
}

fn command_deps_recover(paths: &RicekitPaths, dry_run: bool) -> Result<()> {
    let pending = dep_tx::pending(paths)?;
    if pending.is_empty() {
        println!("No dependency operations require recovery.");
        return Ok(());
    }
    let deps = Dependencies::open(paths)?;
    let backend = deps.backend()?;
    let installed = backend.installed_packages()?.packages;
    for mut tx in pending {
        if dry_run {
            println!("[PLAN] reconcile {}", tx.id);
            continue;
        }
        tx.final_state = installed.keys().cloned().collect();
        tx.new_packages = tx
            .final_state
            .iter()
            .filter(|name| !tx.initial_state.contains(name))
            .cloned()
            .collect();
        let phase = if tx.packages.iter().all(|name| installed.contains_key(name)) {
            dep_tx::DependencyPhase::Completed
        } else {
            dep_tx::DependencyPhase::Failed
        };
        tx.finish(paths, phase)?;
        println!("[RECONCILED] {} -> {:?}", tx.id, phase);
    }
    Ok(())
}

fn command_collection_create(paths: &RicekitPaths, name: &str) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut collections = rotation::collection::Collections::load(paths)?;
    collections.create(name)?;
    collections.save(paths)?;
    let mut config = rotation::config::RotationConfig::load(paths)?;
    if config.rotation.collection.is_empty() {
        config.rotation.collection = name.to_string();
        config.save(paths)?;
    }
    println!("Collection created: {name}");
    Ok(())
}

fn split_pin(rice: &str) -> Result<(String, Option<String>)> {
    match rice.split_once('@') {
        Some((id, version)) if !id.is_empty() && !version.is_empty() => {
            Ok((id.to_string(), Some(version.to_string())))
        }
        Some((id, _)) => Ok((id.to_string(), None)),
        None => Ok((rice.to_string(), None)),
    }
}

fn command_collection_add(
    paths: &RicekitPaths,
    library: &Library,
    name: &str,
    rice: &str,
) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let (id, version) = split_pin(rice)?;
    let entry = rotation::collection::Collections::pinned_entry(library, &id, version.as_deref())?;
    let mut collections = rotation::collection::Collections::load(paths)?;
    collections.add(name, entry)?;
    collections.save(paths)?;
    println!("Added {rice} to {name}");
    Ok(())
}

fn command_collection_remove(paths: &RicekitPaths, name: &str, rice: &str) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let (id, version) = split_pin(rice)?;
    let version = version
        .ok_or_else(|| RiceKitError::Validation("version is required for removal".into()))?;
    let mut collections = rotation::collection::Collections::load(paths)?;
    collections.remove(name, &id, &version)?;
    collections.save(paths)?;
    println!("Removed {id}@{version} from {name}");
    Ok(())
}

fn command_collection_reorder(
    paths: &RicekitPaths,
    name: &str,
    rice: &str,
    position: usize,
) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let (id, version) = split_pin(rice)?;
    let version = version
        .ok_or_else(|| RiceKitError::Validation("version is required for reorder".into()))?;
    let mut collections = rotation::collection::Collections::load(paths)?;
    collections.reorder(name, &id, &version, position)?;
    collections.save(paths)?;
    println!("Moved {id}@{version} to position {position} in {name}");
    Ok(())
}

fn command_collection_list(paths: &RicekitPaths, json: bool) -> Result<()> {
    let collections = rotation::collection::Collections::load(paths)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&collections)?);
        return Ok(());
    }
    for (name, entries) in &collections.collections {
        println!("{name}: {} pinned package(s)", entries.len());
    }
    if collections.collections.is_empty() {
        println!("No collections configured.");
    }
    Ok(())
}

fn command_collection_info(paths: &RicekitPaths, name: &str, json: bool) -> Result<()> {
    let collections = rotation::collection::Collections::load(paths)?;
    let entries = collections
        .collections
        .get(name)
        .ok_or_else(|| RiceKitError::Validation(format!("collection not found: {name}")))?;
    if json {
        println!("{}", serde_json::to_string_pretty(entries)?);
        return Ok(());
    }
    println!("Collection: {name}");
    for (index, entry) in entries.iter().enumerate() {
        println!(
            "  {index}. {}@{}  approved={}",
            entry.id, entry.version, entry.approved
        );
    }
    Ok(())
}

fn command_collection_delete(paths: &RicekitPaths, name: &str) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut collections = rotation::collection::Collections::load(paths)?;
    collections.delete(name)?;
    collections.save(paths)?;
    println!("Collection deleted: {name}. Packages were not removed.");
    Ok(())
}

fn command_rotation_approve(paths: &RicekitPaths, library: &Library, rice: &str) -> Result<()> {
    let resolved = library.resolve(rice)?;
    let record = resolved
        .record
        .ok_or_else(|| RiceKitError::Validation("package must be in the local library".into()))?;
    println!("Package: {}@{}", record.id, record.version);
    println!("Content hash: {}", record.content_hash);
    println!(
        "Source: {}",
        if resolved.from_library {
            "local library"
        } else {
            "external"
        }
    );
    println!(
        "Provenance: {:?}",
        ricekit::remote::provenance::ProvenanceStore::load(paths)?.get(&record.id, &record.version)
    );
    println!("Declared dependencies: {:?}", record.tags);
    println!("Limitations: desktop configurations may execute code; approval is not a security guarantee.");
    if !confirm("Approve this exact package for unattended rotation?")? {
        return Err(RiceKitError::Cancelled);
    }
    let _lock = LibraryLock::acquire(paths)?;
    let mut approvals = rotation::approval::Approvals::load(paths)?;
    approvals.approve(Approval::new_approval(
        &record.id,
        &record.version,
        &record.content_hash,
        "local",
    ))?;
    approvals.save(paths)?;
    println!("Approved {}@{}", record.id, record.version);
    Ok(())
}

fn command_rotation_revoke(paths: &RicekitPaths, rice: &str) -> Result<()> {
    let (id, version) = split_pin(rice)?;
    let _lock = LibraryLock::acquire(paths)?;
    let mut approvals = rotation::approval::Approvals::load(paths)?;
    let version = version.ok_or_else(|| RiceKitError::Validation("version is required".into()))?;
    approvals.revoke(&id, &version)?;
    approvals.save(paths)?;
    println!("Revoked {id}@{version}");
    Ok(())
}

fn command_rotation_approvals(paths: &RicekitPaths, json: bool) -> Result<()> {
    let approvals = rotation::approval::Approvals::load(paths)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&approvals)?);
        return Ok(());
    }
    for (key, value) in &approvals.entries {
        println!("{}  {}  {}", key, value.content_hash, value.approved_at);
    }
    if approvals.entries.is_empty() {
        println!("No approvals recorded.");
    }
    Ok(())
}

fn command_rotation_configure(paths: &RicekitPaths) -> Result<()> {
    let config = rotation::config::RotationConfig::load(paths)?;
    println!(
        "Rotation configuration: {}",
        paths.config_dir().join("rotation.toml").display()
    );
    println!("  enabled: {}", config.rotation.enabled);
    println!("  collection: {}", config.rotation.collection);
    println!("  strategy: {:?}", config.rotation.selection);
    println!(
        "  schedule: {:?} at {}",
        config.schedule.kind, config.schedule.time
    );
    Ok(())
}

fn command_rotation_schedule(paths: &RicekitPaths, dry_run: bool) -> Result<()> {
    let config = rotation::config::RotationConfig::load(paths)?;
    let expression = scheduler::calendar_expression(&config)?;
    let executable = std::env::current_exe()?.display().to_string();
    let (service, timer) = rotation::backends::systemd::generate_units(&executable, &expression)?;
    rotation::backends::systemd::validate_units(&service, &timer)?;
    println!("Service unit:\n{service}");
    println!("Timer unit:\n{timer}");
    if dry_run {
        println!("No units were installed.");
        return Ok(());
    }
    if !confirm("Install and enable user systemd rotation units?")? {
        return Err(RiceKitError::Cancelled);
    }
    rotation::backends::systemd::install(paths, &service, &timer)?;
    println!(
        "Timer status: {}",
        rotation::backends::systemd::timer_status()
    );
    Ok(())
}

fn command_rotation_enable(paths: &RicekitPaths, enable: bool) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut config = rotation::config::RotationConfig::load(paths)?;
    config.rotation.enabled = enable;
    config.save(paths)?;
    println!(
        "Rotation {}",
        if enable {
            "enabled in configuration"
        } else {
            "disabled in configuration"
        }
    );
    if !enable {
        let _ = rotation::backends::systemd::disable(paths);
    }
    Ok(())
}

fn command_rotation_pause(paths: &RicekitPaths, pause: bool) -> Result<()> {
    let _lock = LibraryLock::acquire(paths)?;
    let mut state = rotation::selection::RotationState::load(paths)?;
    state.paused = pause;
    state.pause_reason = if pause {
        "paused by user".into()
    } else {
        String::new()
    };
    if !pause {
        rotation::recovery::clear_recovery(&mut state);
    }
    state.save(paths)?;
    println!("Rotation {}", if pause { "paused" } else { "resumed" });
    Ok(())
}

fn command_rotation_status(paths: &RicekitPaths, verbose: bool, json: bool) -> Result<()> {
    let config = rotation::config::RotationConfig::load(paths)?;
    let state = rotation::selection::RotationState::load(paths)?;
    let collections = rotation::collection::Collections::load(paths)?;
    let approvals = rotation::approval::Approvals::load(paths)?;
    let entries = collections
        .collections
        .get(&config.rotation.collection)
        .cloned()
        .unwrap_or_default();
    let (_, candidates, _) = rotation::executor::eligible_candidates(paths)?;
    let eligible = candidates
        .iter()
        .filter(|c| c.eligibility == rotation::eligibility::Eligibility::Eligible)
        .count();
    if json {
        let value = serde_json::json!({
            "schema_version": 1,
            "enabled": config.rotation.enabled,
            "paused": state.paused,
            "collection": config.rotation.collection,
            "strategy": format!("{:?}", config.rotation.selection),
            "current": state.current,
            "eligible": eligible,
            "timer": rotation::backends::systemd::timer_status(),
            "recovery_required": state.recovery_required
        });
        println!("{value}");
        return Ok(());
    }
    println!("RICEKIT ROTATION STATUS\n");
    println!(
        "Status: {}",
        if state.recovery_required {
            "Recovery required"
        } else if state.paused {
            "Paused"
        } else if config.rotation.enabled {
            "Enabled"
        } else {
            "Disabled"
        }
    );
    println!("Collection: {}", config.rotation.collection);
    println!("Selection: {:?}", config.rotation.selection);
    println!(
        "Schedule: {:?} at {}",
        config.schedule.kind, config.schedule.time
    );
    println!("Current rice: {:?}", state.current);
    println!("Eligible packages: {eligible}");
    println!(
        "Approved entries: {}",
        entries
            .iter()
            .filter(|e| approvals.is_approved(&e.id, &e.version, &e.content_hash))
            .count()
    );
    println!(
        "Timer status: {}",
        rotation::backends::systemd::timer_status()
    );
    if verbose {
        println!("Pause reason: {}", state.pause_reason);
    }
    Ok(())
}

fn rotation_selected(paths: &RicekitPaths) -> Result<String> {
    let (config, candidates, state) = rotation::executor::eligible_candidates(paths)?;
    let chosen = rotation::executor::choose(&config, &candidates, &state).ok_or_else(|| {
        RiceKitError::Validation("no eligible approved package is available".into())
    })?;
    Ok(format!("{}@{}", chosen.id, chosen.version))
}

fn command_rotation_next(paths: &RicekitPaths, _library: &Library, dry_run: bool) -> Result<()> {
    let spec = rotation_selected(paths)?;
    if !dry_run && !confirm(&format!("Apply next rotation rice {spec}?"))? {
        return Err(RiceKitError::Cancelled);
    }
    let result = rotation::Rotation::open(paths).run(&spec, false, dry_run)?;
    println!("Rotation next: {} -> {}", result.selected, result.result);
    Ok(())
}

fn command_rotation_previous(paths: &RicekitPaths, dry_run: bool) -> Result<()> {
    let history = history::RotationHistory::load(paths)?;
    let previous = history
        .records
        .iter()
        .rev()
        .find(|record| record.result == "SUCCESS")
        .and_then(|record| record.selected.clone())
        .ok_or_else(|| RiceKitError::Validation("no previous successful rotation found".into()))?;
    let result = rotation::Rotation::open(paths).run(&previous, false, dry_run)?;
    println!(
        "Rotation previous: {} -> {}",
        result.selected, result.result
    );
    Ok(())
}

fn command_rotation_run(paths: &RicekitPaths, scheduled: bool, dry_run: bool) -> Result<()> {
    let spec = if scheduled {
        rotation::scheduler::should_run(
            &rotation::config::RotationConfig::load(paths)?,
            &rotation::selection::RotationState::load(paths)?,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        )?;
        rotation_selected(paths)?
    } else {
        rotation_selected(paths)?
    };
    let result = rotation::Rotation::open(paths).run(&spec, scheduled, dry_run)?;
    println!("Rotation run: {} -> {}", result.selected, result.result);
    Ok(())
}

fn command_rotation_history(paths: &RicekitPaths, verbose: bool, json: bool) -> Result<()> {
    let history = history::RotationHistory::load(paths)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&history)?);
        return Ok(());
    }
    println!("ROTATION HISTORY\n");
    for record in &history.records {
        println!(
            "{}  {}  {}",
            record.executed_at,
            record.selected.clone().unwrap_or_default(),
            record.result
        );
        if verbose {
            println!(
                "    core: {:?} reason: {}",
                record.core_transaction, record.failure_reason
            );
        }
    }
    if history.records.is_empty() {
        println!("No rotation history.");
    }
    Ok(())
}

fn command_rotation_doctor(paths: &RicekitPaths, json: bool) -> Result<()> {
    let config = rotation::config::RotationConfig::load(paths)?;
    let state = rotation::selection::RotationState::load(paths)?;
    let session = session::assess();
    let unattended = cfg!(feature = "unattended-rotation");
    if json {
        let value = serde_json::json!({
            "schema_version": 1,
            "enabled": config.rotation.enabled,
            "session": session.as_str(),
            "unattended_capability": unattended,
            "timer": rotation::backends::systemd::timer_status(),
            "paused": state.paused,
            "recovery_required": state.recovery_required
        });
        println!("{value}");
        return Ok(());
    }
    println!("RICEKIT ROTATION DOCTOR\n");
    println!("Status: {}", if state.paused { "Paused" } else { "Active" });
    println!("Collection: {}", config.rotation.collection);
    println!("Strategy: {:?}", config.rotation.selection);
    println!("Session: {}", session.as_str());
    println!(
        "Unattended capability: {}",
        if unattended {
            "available"
        } else {
            "unavailable in this build"
        }
    );
    println!("Timer: {}", rotation::backends::systemd::timer_status());
    println!(
        "Reason: {}",
        if unattended {
            "none"
        } else {
            "Desktop verification required."
        }
    );
    Ok(())
}

fn command_rotation_recover(paths: &RicekitPaths, dry_run: bool) -> Result<()> {
    let messages = rotation::Rotation::open(paths).recover(dry_run)?;
    if messages.is_empty() {
        println!("No unfinished rotation operations.");
    }
    for message in messages {
        println!("{message}");
    }
    let pending = rot_tx::pending(paths)?;
    if !pending.is_empty() {
        println!("Pending core rotation transactions: {}", pending.len());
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
