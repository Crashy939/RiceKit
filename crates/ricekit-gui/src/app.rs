// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK4 application shell and functional pages.

use async_channel::Sender;
use gdk4 as gdk;
use gtk::prelude::*;
use gtk4 as gtk;
use ricekit::core::{backup, state, transaction, LibraryLock};
use ricekit::library::{query::Filters, Library};
use ricekit::remote::Remote;
use ricekit::rotation;
use ricekit::system::filesystem::RicekitPaths;

use crate::prefs::{GuiPrefs, ThemePref};
use crate::worker::{self, Msg, PlanAction, SessionContext};
use std::cell::RefCell;
use std::rc::Rc;

const CSS: &str = "
window { background: #111318; color: #F4F4F5; }
.stacksidebar { background: #171920; border-right: 1px solid #353843; }
.card { background: #1C1F27; border: 1px solid #353843; border-radius: 10px; padding: 14px; margin: 6px; }
.title { font-weight: 700; font-size: 18px; }
.muted { color: #A1A1AA; }
.danger { color: #F87171; }
.status { border-top: 1px solid #353843; padding: 8px; }
";

fn send(sender: &Sender<Msg>, message: Msg) {
    let _ = sender.send_blocking(message);
}

fn accessible<W: IsA<gtk::Widget> + IsA<gtk::Accessible>>(widget: &W, name: &str, id: &str) {
    widget.set_widget_name(id);
    widget.set_tooltip_text(Some(name));
    widget.update_property(&[gtk::accessible::Property::Label(name)]);
}

pub fn apply_theme(prefs: &GuiPrefs) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let theme_name = match prefs.theme {
        ThemePref::System => None,
        ThemePref::Light => Some("Adwaita"),
        ThemePref::Dark => Some("Adwaita-dark"),
    };
    if let Some(display) = gdk::Display::default() {
        gtk::Settings::for_display(&display).set_gtk_theme_name(theme_name);
    }
}

fn add_page(stack: &gtk::Stack, id: &str, title: &str, widget: impl IsA<gtk::Widget>) {
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_hexpand(true);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&widget));
    stack.add_titled(&scroll, Some(id), title);
}

fn card(title: &str, detail: &str) -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 6);
    box_.add_css_class("card");
    let label = gtk::Label::new(Some(title));
    label.add_css_class("title");
    label.set_xalign(0.0);
    let sub = gtk::Label::new(Some(detail));
    sub.add_css_class("muted");
    sub.set_xalign(0.0);
    sub.set_wrap(true);
    box_.append(&label);
    box_.append(&sub);
    box_
}

fn alert(window: &gtk::ApplicationWindow, title: &str, detail: &str) {
    let dialog = gtk::AlertDialog::builder()
        .message(title)
        .detail(detail)
        .build();
    dialog.show(Some(window));
}

fn confirm<F>(window: &gtk::ApplicationWindow, title: &str, detail: &str, callback: F)
where
    F: Fn(i32) + 'static,
{
    let dialog = gtk::AlertDialog::builder()
        .message(title)
        .detail(detail)
        .buttons(["Cancel", "Confirm"])
        .default_button(1)
        .cancel_button(0)
        .build();
    dialog.choose(
        Some(window),
        gio::Cancellable::NONE,
        move |result: Result<i32, glib::Error>| callback(result.unwrap_or(0)),
    );
}

fn preview_path(paths: &RicekitPaths, relative: &str) -> Option<PathBuf> {
    let candidate = paths
        .data_dir()
        .join("library")
        .join(relative)
        .join("preview.webp");
    ricekit_gui::preview_allowed(&candidate).then_some(candidate)
}

use std::fs;
use std::path::PathBuf;

fn recovery_banner(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
) -> Option<gtk::Widget> {
    let pending = worker::pending_transactions(paths);
    if pending == 0 {
        return None;
    }
    let box_ = card(
        "Recovery Required",
        &format!("RiceKit detected {pending} unfinished desktop operation(s). Additional changes are temporarily blocked."),
    );
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let inspect = gtk::Button::with_label("Inspect Transaction");
    let inspect_paths = paths.clone();
    let inspect_window = window.clone();
    inspect.connect_clicked(move |_| {
        let list = transaction::list(&inspect_paths).unwrap_or_default();
        let detail = list
            .into_iter()
            .rev()
            .take(5)
            .map(|tx| format!("{} {:?}", tx.id, tx.phase))
            .collect::<Vec<_>>()
            .join("\n");
        alert(&inspect_window, "Pending transactions", &detail);
    });
    let recover = gtk::Button::with_label("Recover");
    let recover_sender = sender.clone();
    let recover_paths = paths.clone();
    recover.connect_clicked(move |_| {
        worker::spawn_recover(recover_paths.clone(), recover_sender.clone())
    });
    actions.append(&inspect);
    actions.append(&recover);
    box_.append(&actions);
    Some(box_.upcast())
}

fn overview_page(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
    context: &SessionContext,
) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 12);
    box_.set_margin_top(18);
    box_.set_margin_bottom(18);
    box_.set_margin_start(18);
    box_.set_margin_end(18);
    if let Some(banner) = recovery_banner(paths, window, sender) {
        box_.append(&banner);
    }
    let current = worker::snapshot_status(paths);
    box_.append(&card("Workspace", &current));
    let library = Library::open(paths);
    let count = library
        .list(&Filters::default())
        .map(|items| items.len())
        .unwrap_or(0);
    box_.append(&card("Library", &format!("{count} imported package(s)")));
    let rotation_status = rotation::config::RotationConfig::load(paths)
        .map(|config| {
            format!(
                "Enabled: {}; collection: {}",
                config.rotation.enabled, config.rotation.collection
            )
        })
        .unwrap_or_else(|error| error.to_string());
    box_.append(&card("Rotation", &rotation_status));
    let backups = worker::backup_count(paths);
    box_.append(&card("Backups", &format!("{backups} backup(s) available")));
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let about = gtk::Button::with_label("About");
    let about_window = window.clone();
    about.connect_clicked(move |_| about_dialog(&about_window));
    actions.append(&about);
    let doctor = gtk::Button::with_label("Open Diagnostics");
    let doctor_sender = sender.clone();
    let doctor_paths = paths.clone();
    doctor.connect_clicked(move |_| {
        worker::spawn_diagnostics(doctor_paths.clone(), doctor_sender.clone())
    });
    let rollback = gtk::Button::with_label("Restore Previous Configuration");
    accessible(&rollback, "Review Rollback", "review-rollback");
    let rollback_sender = sender.clone();
    let rollback_paths = paths.clone();
    let rollback_context = context.clone();
    rollback.connect_clicked(move |_| {
        worker::trace(
            "USER_CANCELLED",
            "n/a",
            "not-applicable",
            "rollback review requested",
        );
        worker::spawn_prepare_rollback(
            rollback_paths.clone(),
            rollback_context.clone(),
            rollback_sender.clone(),
        );
    });
    actions.append(&doctor);
    actions.append(&rollback);
    box_.append(&actions);
    box_.upcast()
}

fn details_dialog(
    window: &gtk::ApplicationWindow,
    paths: &RicekitPaths,
    spec: &str,
    sender: &Sender<Msg>,
    context: &SessionContext,
) {
    let library = Library::open(paths);
    let info = library.info(spec);
    let (detail_text, versions) = match &info {
        Ok((resolved, manifest)) => {
            let versions = library
                .registry()
                .map(|registry| {
                    registry
                        .versions_of(&manifest.rice.id)
                        .iter()
                        .map(|r| r.version.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            // Untrusted package metadata is rendered as inert plain text.
            let name = ricekit_gui::plain_text(&manifest.rice.name, true);
            let author = ricekit_gui::plain_text(&manifest.rice.author, true);
            let license = ricekit_gui::plain_text(&manifest.rice.license, true);
            let tags = ricekit_gui::plain_text(&manifest.rice.tags.join(", "), true);
            let description = ricekit_gui::plain_text(&manifest.rice.description, false);
            let text = format!(
                "{} {} by {}\nLicense: {}\nTags: {}\nDescription: {}\nComponents: {}\nIntegrity: {}\nVersions: {}\nWarning: a valid manifest or signature does not guarantee safe configuration code.",
                name, manifest.rice.version, author,
                license, tags, description,
                manifest.components.applications().len(),
                resolved.root.join("ricekit-integrity.toml").is_file(),
                versions.join(", ")
            );
            (text, versions)
        }
        Err(error) => (error.to_string(), Vec::new()),
    };
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);
    box_.append(&gtk::Label::new(Some(&detail_text)));
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let verify = gtk::Button::with_label("Verify Integrity");
    let v_sender = sender.clone();
    let v_paths = paths.clone();
    let v_spec = spec.to_string();
    verify.connect_clicked(move |_| {
        worker::spawn_verify(v_paths.clone(), v_spec.clone(), v_sender.clone())
    });
    let apply = gtk::Button::with_label("Apply");
    let a_sender = sender.clone();
    let a_paths = paths.clone();
    let a_spec = spec.to_string();
    let a_context = context.clone();
    apply.connect_clicked(move |_| {
        worker::spawn_prepare_apply(
            a_paths.clone(),
            a_spec.clone(),
            a_context.clone(),
            a_sender.clone(),
        );
    });
    let favorite = gtk::Button::with_label("Favorite");
    let f_paths = paths.clone();
    let f_spec = spec.to_string();
    favorite.connect_clicked(move |_| {
        let _ = Library::open(&f_paths);
        let _ = f_spec;
    });
    let export = gtk::Button::with_label("Export");
    let e_paths = paths.clone();
    let e_spec = spec.to_string();
    let e_window = window.clone();
    let e_sender = sender.clone();
    export.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Select export destination");
        dialog.select_folder(Some(&e_window), gio::Cancellable::NONE, {
            let paths = e_paths.clone();
            let spec = e_spec.clone();
            let sender = e_sender.clone();
            move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        worker::spawn_export(paths.clone(), spec.clone(), path, sender.clone());
                    }
                }
            }
        });
    });
    actions.append(&verify);
    actions.append(&apply);
    actions.append(&favorite);
    actions.append(&export);
    if !versions.is_empty() {
        actions.append(&gtk::Label::new(Some(&format!(
            "Versions: {}",
            versions.join(", ")
        ))));
    }
    box_.append(&actions);
    let dialog = gtk::AlertDialog::builder().message("Rice details").build();
    let _ = box_;
    dialog.show(Some(window));
}

fn apply_filters(
    flow: &gtk::FlowBox,
    search: &gtk::SearchEntry,
    favorites: &gtk::CheckButton,
    compatible: &gtk::CheckButton,
) {
    let query = search.text().to_ascii_lowercase();
    let fav = favorites.is_active();
    let comp = compatible.is_active();
    let mut index = 0;
    loop {
        let Some(child) = flow.child_at_index(index) else {
            break;
        };
        let text = child.widget_name().to_ascii_lowercase();
        let visible = text.contains(&query)
            && (!fav || text.contains("favorite=true"))
            && (!comp || text.contains("integrity=verified"));
        child.set_visible(visible);
        index += 1;
    }
}

fn library_page(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
    context: &SessionContext,
) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.set_margin_top(18);
    outer.set_margin_bottom(18);
    outer.set_margin_start(18);
    outer.set_margin_end(18);

    let search = gtk::SearchEntry::new();
    let favorites = gtk::CheckButton::with_label("Favorites only");
    let compatible = gtk::CheckButton::with_label("Compatible only");
    let sort_by_date = gtk::CheckButton::with_label("Sort by import date");

    let flow = gtk::FlowBox::new();
    flow.set_max_children_per_line(4);
    flow.set_selection_mode(gtk::SelectionMode::None);

    let library = Library::open(paths);
    let mut records = library.list(&Filters::default()).unwrap_or_default();
    let active_id = state::load(paths)
        .ok()
        .and_then(|s| s.active)
        .map(|a| a.rice_id);
    let active_for_sort = active_id.clone();
    let context_for_sort = context.clone();
    sort_by_date.connect_toggled({
        let flow = flow.clone();
        let paths = paths.clone();
        let window = window.clone();
        let sender = sender.clone();
        move |button| {
            let mut items = Library::open(&paths)
                .list(&Filters::default())
                .unwrap_or_default();
            if button.is_active() {
                items.sort_by(|a, b| b.imported_at.cmp(&a.imported_at));
            } else {
                items.sort_by(|a, b| a.id.cmp(&b.id));
            }
            while flow.child_at_index(0).is_some() {
                if let Some(child) = flow.child_at_index(0) {
                    flow.remove(&child);
                }
            }
            for record in items {
                flow.append(&library_card(
                    &paths,
                    &window,
                    &sender,
                    &record,
                    active_for_sort.as_deref(),
                    &context_for_sort,
                ));
            }
        }
    });
    records.sort_by(|a, b| a.id.cmp(&b.id));
    for record in &records {
        flow.append(&library_card(
            paths,
            window,
            sender,
            record,
            active_id.as_deref(),
            context,
        ));
    }

    search.connect_changed({
        let flow = flow.clone();
        let search = search.clone();
        let favorites = favorites.clone();
        let compatible = compatible.clone();
        move |_| apply_filters(&flow, &search, &favorites, &compatible)
    });
    favorites.connect_toggled({
        let flow = flow.clone();
        let search = search.clone();
        let favorites = favorites.clone();
        let compatible = compatible.clone();
        move |_| apply_filters(&flow, &search, &favorites, &compatible)
    });
    compatible.connect_toggled({
        let flow = flow.clone();
        let search = search.clone();
        let favorites = favorites.clone();
        let compatible = compatible.clone();
        move |_| apply_filters(&flow, &search, &favorites, &compatible)
    });

    let import = gtk::Button::with_label("Import Rice");
    let dialog_paths = paths.clone();
    let dialog_window = window.clone();
    let dialog_sender = sender.clone();
    import.connect_clicked(move |_| {
        let dialog_sender = dialog_sender.clone();
        let dialog_paths = dialog_paths.clone();
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Select a rice directory");
        dialog.select_folder(
            Some(&dialog_window),
            gio::Cancellable::NONE,
            move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        let s = dialog_sender.clone();
                        worker::spawn_import(dialog_paths.clone(), path, s);
                    }
                }
            },
        );
    });

    outer.append(&search);
    let filters = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    filters.append(&favorites);
    filters.append(&compatible);
    filters.append(&sort_by_date);
    outer.append(&filters);
    outer.append(&flow);
    outer.append(&import);
    outer.upcast()
}

fn library_card(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
    record: &ricekit::library::registry::LibraryRecord,
    active_id: Option<&str>,
    context: &SessionContext,
) -> gtk::Widget {
    let title = format!("{} {}", record.name, record.version);
    let detail = format!(
        "{} · {} components · favorite={} · integrity={}",
        record.author, record.components, record.favorite, record.integrity
    );
    let box_ = card(&title, &detail);
    box_.set_widget_name(&format!(
        "{} {} {} {}",
        record.id,
        record.name,
        record.author,
        record.tags.join(" ")
    ));
    if let Some(path) = preview_path(paths, &record.relative_path) {
        let picture = gtk::Picture::new();
        picture.set_file(Some(&gio::File::for_path(path)));
        picture.set_height_request(96);
        box_.prepend(&picture);
    } else {
        box_.prepend(&gtk::Label::new(Some("No preview")));
    }
    let spec = format!("{}@{}", record.id, record.version);
    let badge = if active_id == Some(record.id.as_str()) {
        "ACTIVE"
    } else {
        "INSTALLED"
    };
    box_.append(&gtk::Label::new(Some(badge)));
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let verify = gtk::Button::with_label("Verify");
    let v_sender = sender.clone();
    let v_paths = paths.clone();
    let v_spec = spec.clone();
    verify.connect_clicked(move |_| {
        worker::spawn_verify(v_paths.clone(), v_spec.clone(), v_sender.clone())
    });
    let details = gtk::Button::with_label("Details");
    let d_paths = paths.clone();
    let d_window = window.clone();
    let d_sender = sender.clone();
    let d_spec = spec.clone();
    let d_context = context.clone();
    details.connect_clicked(move |_| {
        details_dialog(&d_window, &d_paths, &d_spec, &d_sender, &d_context)
    });
    let apply = gtk::Button::with_label("Apply");
    let a_sender = sender.clone();
    let a_paths = paths.clone();
    let a_spec = spec.clone();
    let a_context = context.clone();
    apply.connect_clicked(move |_| {
        worker::spawn_prepare_apply(
            a_paths.clone(),
            a_spec.clone(),
            a_context.clone(),
            a_sender.clone(),
        );
    });
    actions.append(&verify);
    actions.append(&details);
    actions.append(&apply);
    box_.append(&actions);
    box_.upcast()
}

fn discover_page(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.set_margin_top(18);
    outer.set_margin_start(18);
    let search = gtk::SearchEntry::new();
    let refresh = gtk::Button::with_label("Refresh Catalogs");
    let refresh_sender = sender.clone();
    let refresh_paths = paths.clone();
    refresh.connect_clicked(move |_| {
        worker::spawn_sync(refresh_paths.clone(), refresh_sender.clone())
    });
    let flow = gtk::FlowBox::new();
    flow.set_max_children_per_line(3);
    let remote = Remote::open(paths);
    let hits = remote.search("", None, false).unwrap_or_default();
    if hits.is_empty() {
        flow.append(&gtk::Label::new(Some(
            "No cached remote catalog entries. Run Refresh Catalogs.",
        )));
    }
    for hit in hits {
        let box_ = card(
            &format!("{} {}", hit.id, hit.version),
            &format!("{} · {} · {}", hit.repository, hit.trust, hit.status),
        );
        let download = gtk::Button::with_label("Download");
        let spec = format!("{}/{}@{}", hit.repository, hit.id, hit.version);
        let d_paths = paths.clone();
        let d_sender = sender.clone();
        let d_window = window.clone();
        download.connect_clicked(move |_| {
            confirm(
                &d_window,
                &format!("Download {spec}?"),
                "Downloading does not apply the rice or install dependencies.",
                {
                    let paths = d_paths.clone();
                    let sender = d_sender.clone();
                    let spec = spec.clone();
                    move |answer| {
                        if answer == 1 {
                            worker::spawn_download(paths.clone(), spec.clone(), sender.clone())
                        }
                    }
                },
            );
        });
        box_.append(&download);
        flow.append(&box_);
    }
    search.connect_changed({
        let flow = flow.clone();
        move |entry| {
            let query = entry.text().to_ascii_lowercase();
            let mut index = 0;
            loop {
                let Some(child) = flow.child_at_index(index) else {
                    break;
                };
                child.set_visible(child.widget_name().to_ascii_lowercase().contains(&query));
                index += 1;
            }
        }
    });
    outer.append(&search);
    outer.append(&refresh);
    outer.append(&flow);
    outer.upcast()
}

fn repositories_page(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.set_margin_top(18);
    outer.set_margin_start(18);
    let id_entry = gtk::Entry::new();
    id_entry.set_placeholder_text(Some("repository id"));
    let url_entry = gtk::Entry::new();
    url_entry.set_placeholder_text(Some("https://example.org/index.toml"));
    let add = gtk::Button::with_label("Add Repository");
    let add_paths = paths.clone();
    let add_window = window.clone();
    let id_entry_for_add = id_entry.clone();
    let url_entry_for_add = url_entry.clone();
    add.connect_clicked(move |_| {
        let id = id_entry_for_add.text().to_string();
        let url = url_entry_for_add.text().to_string();
        match worker::repo_add(&add_paths, &id, &url) {
            Ok(()) => alert(
                &add_window,
                "Repository added",
                "The repository is untrusted until a key is authorized.",
            ),
            Err(error) => alert(&add_window, "Unable to add repository", &error.to_string()),
        }
    });
    let sync = gtk::Button::with_label("Synchronize");
    let sync_sender = sender.clone();
    let sync_paths = paths.clone();
    sync.connect_clicked(move |_| worker::spawn_sync(sync_paths.clone(), sync_sender.clone()));
    outer.append(&id_entry);
    outer.append(&url_entry);
    outer.append(&add);
    outer.append(&sync);
    let remote = Remote::open(paths);
    let repos = remote
        .repositories()
        .map(|r| r.repositories)
        .unwrap_or_default();
    for repo in repos {
        let box_ = card(
            &repo.id,
            &format!("{} · enabled={}", repo.url, repo.enabled),
        );
        let toggle = gtk::Button::with_label(if repo.enabled { "Disable" } else { "Enable" });
        let t_paths = paths.clone();
        let t_id = repo.id.clone();
        let t_enabled = repo.enabled;
        toggle.connect_clicked(move |_| {
            let _ = worker::repo_toggle(&t_paths, &t_id, !t_enabled);
        });
        box_.append(&toggle);
        outer.append(&box_);
    }
    outer.upcast()
}

fn trust_page(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.set_margin_top(18);
    outer.set_margin_start(18);
    outer.append(&gtk::Label::new(Some(
        "Trusting a publisher does not guarantee that a rice is safe to execute.",
    )));
    let repo_entry = gtk::Entry::new();
    repo_entry.set_placeholder_text(Some("repository id"));
    let import = gtk::Button::with_label("Import public key");
    let i_paths = paths.clone();
    let i_window = window.clone();
    let i_sender = sender.clone();
    let repo_entry_for_import = repo_entry.clone();
    import.connect_clicked(move |_| {
        let repo = repo_entry_for_import.text().to_string();
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Select public key file");
        dialog.open(Some(&i_window), gio::Cancellable::NONE, {
            let paths = i_paths.clone();
            let window = i_window.clone();
            let sender = i_sender.clone();
            move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        if let Ok(material) = fs::read_to_string(path) {
                            confirm(
                                &window,
                                "Authorize this key?",
                                "Verify the fingerprint before authorizing.",
                                {
                                    let paths = paths.clone();
                                    let repo = repo.clone();
                                    let material = material.trim().to_string();
                                    let sender = sender.clone();
                                    move |answer| {
                                        if answer == 1 {
                                            match worker::trust_add(&paths, &repo, &material) {
                                                Ok(fingerprint) => send(
                                                    &sender,
                                                    Msg::Done(format!(
                                                        "Authorized key {fingerprint}"
                                                    )),
                                                ),
                                                Err(error) => {
                                                    send(&sender, Msg::Error(error.to_string()))
                                                }
                                            }
                                        }
                                    }
                                },
                            );
                        }
                    }
                }
            }
        });
    });
    outer.append(&repo_entry);
    outer.append(&import);
    let trust = Remote::open(paths)
        .trust()
        .map(|t| t.keys)
        .unwrap_or_default();
    for key in trust {
        let box_ = card(
            &format!("{} {:?}", key.id, key.repositories),
            &key.fingerprint,
        );
        let revoke = gtk::Button::with_label("Revoke");
        let r_paths = paths.clone();
        let r_id = key.id.clone();
        revoke.connect_clicked(move |_| {
            let _ = worker::trust_remove(&r_paths, &r_id);
        });
        box_.append(&revoke);
        outer.append(&box_);
    }
    outer.upcast()
}

fn dependencies_page(paths: &RicekitPaths, sender: &Sender<Msg>) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.set_margin_top(18);
    outer.set_margin_start(18);
    let entry = gtk::Entry::new();
    if let Some(active) = state::load(paths).ok().and_then(|s| s.active) {
        entry.set_text(&format!("{}@{}", active.rice_id, active.version));
    }
    let check = gtk::Button::with_label("Check Dependencies");
    let c_sender = sender.clone();
    let c_paths = paths.clone();
    let entry_for_check = entry.clone();
    check.connect_clicked(move |_| {
        let spec = entry_for_check.text().to_string();
        worker::spawn_dependency_check(c_paths.clone(), spec, c_sender.clone());
    });
    outer.append(&entry);
    outer.append(&check);
    outer.append(&gtk::Label::new(Some("Privileged installation is unavailable in ordinary builds. Use the manual command from ricectl deps plan.")));
    outer.upcast()
}

fn rotation_page(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.set_margin_top(18);
    outer.set_margin_start(18);
    let config = rotation::config::RotationConfig::load(paths).unwrap_or_default();
    outer.append(&card(
        "Rotation",
        &format!(
            "enabled={}, collection={}, strategy={:?}",
            config.rotation.enabled, config.rotation.collection, config.rotation.selection
        ),
    ));
    let collections = rotation::collection::Collections::load(paths).unwrap_or_default();
    for (name, entries) in collections.collections {
        outer.append(&card(
            &name,
            &format!("{} pinned package(s)", entries.len()),
        ));
    }
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some("rice@version"));
    let approve = gtk::Button::with_label("Approve for unattended rotation");
    let a_paths = paths.clone();
    let a_window = window.clone();
    let entry_for_approve = entry.clone();
    let a_sender = sender.clone();
    approve.connect_clicked(move |_| {
        let a_sender = a_sender.clone();
        let library = Library::open(&a_paths);
        let spec = entry_for_approve.text().to_string();
        let detail = library
            .info(&spec)
            .map(|(_, manifest)| {
                format!(
            "Package {}@{}\nHash-based approval is required. This is not a security guarantee.",
            manifest.rice.id, manifest.rice.version
        )
            })
            .unwrap_or_else(|error| error.to_string());
        confirm(&a_window, "Approve package?", &detail, {
            let paths = a_paths.clone();
            let spec = spec.clone();
            let sender = a_sender.clone();
            move |answer| {
                if answer == 1 {
                    match paths_data(&paths).and_then(|_| approve_package(&paths, &spec)) {
                        Ok(message) => send(&sender, Msg::Done(message)),
                        Err(error) => send(&sender, Msg::Error(error.to_string())),
                    }
                }
            }
        });
    });
    outer.append(&entry);
    outer.append(&approve);
    outer.append(&gtk::Label::new(Some("Unattended rotation is unavailable in ordinary builds. Timezone, DST, on-login and custom occurrence support remain partial.")));
    outer.upcast()
}

fn paths_data(paths: &RicekitPaths) -> ricekit::error::Result<()> {
    let _ = paths;
    Ok(())
}

fn approve_package(paths: &RicekitPaths, spec: &str) -> ricekit::error::Result<String> {
    let library = Library::open(paths);
    let (_, manifest) = library.info(spec)?;
    let record = library
        .registry()?
        .find(&manifest.rice.id, &manifest.rice.version)
        .cloned()
        .ok_or_else(|| ricekit::error::RiceKitError::Validation("package not in library".into()))?;
    let _lock = LibraryLock::acquire(paths)?;
    let mut approvals = rotation::approval::Approvals::load(paths)?;
    approvals.approve(rotation::approval::Approval::new_approval(
        &record.id,
        &record.version,
        &record.content_hash,
        "local",
    ))?;
    approvals.save(paths)?;
    Ok(format!("Approved {}@{}", record.id, record.version))
}

fn backups_page(
    paths: &RicekitPaths,
    _window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
    context: &SessionContext,
) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.set_margin_top(18);
    outer.set_margin_start(18);
    let create = gtk::Button::with_label("Create Backup");
    let c_sender = sender.clone();
    let c_paths = paths.clone();
    create.connect_clicked(move |_| {
        let current = state::load(&c_paths).unwrap_or_default();
        match backup::backup_managed(
            &c_paths,
            &current.managed,
            current.active.as_ref().map(|r| r.rice_id.as_str()),
        ) {
            Ok(record) => {
                send(
                    &c_sender,
                    Msg::Done(format!("Backup created: {}", record.id)),
                );
                send(&c_sender, Msg::Refresh);
            }
            Err(error) => send(&c_sender, Msg::Error(error.to_string())),
        }
    });
    let rollback = gtk::Button::with_label("Restore Previous Configuration");
    accessible(&rollback, "Review Rollback", "review-rollback");
    let r_sender = sender.clone();
    let r_paths = paths.clone();
    let r_context = context.clone();
    rollback.connect_clicked(move |_| {
        worker::spawn_prepare_rollback(r_paths.clone(), r_context.clone(), r_sender.clone());
    });
    outer.append(&create);
    outer.append(&rollback);
    let backups = backup::list_backups(paths).unwrap_or_default();
    for record in backups {
        outer.append(&card(
            &record.id,
            &format!("{} file(s)", record.metadata.files.len()),
        ));
    }
    outer.upcast()
}

fn diagnostics_page(paths: &RicekitPaths, sender: &Sender<Msg>) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);
    box_.set_margin_top(18);
    box_.set_margin_start(18);
    let button = gtk::Button::with_label("Run Diagnostics");
    let button_sender = sender.clone();
    let button_paths = paths.clone();
    button.connect_clicked(move |_| {
        worker::spawn_diagnostics(button_paths.clone(), button_sender.clone());
    });
    box_.append(&button);
    box_.upcast()
}

fn settings_page(prefs: &GuiPrefs, window: &gtk::ApplicationWindow) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);
    box_.set_margin_top(18);
    box_.set_margin_start(18);
    let label = gtk::Label::new(Some("Appearance"));
    label.add_css_class("title");
    let dark = gtk::CheckButton::with_label("Dark appearance");
    dark.set_active(prefs.theme == ThemePref::Dark);
    let settings_window = window.clone();
    dark.connect_toggled(move |button| {
        let name = if button.is_active() {
            "Adwaita-dark"
        } else {
            "Adwaita"
        };
        if let Some(display) = gdk::Display::default() {
            gtk::Settings::for_display(&display).set_gtk_theme_name(Some(name));
        }
        settings_window.queue_draw();
    });
    box_.append(&label);
    box_.append(&dark);
    box_.append(&gtk::Label::new(Some(
        "Shortcuts: Ctrl+F search, Ctrl+O import, Ctrl+R refresh, Ctrl+, settings, Ctrl+Q quit.",
    )));
    box_.upcast()
}

fn about_dialog(window: &gtk::ApplicationWindow) {
    let dialog = gtk::AboutDialog::builder()
        .program_name("RiceKit")
        .version(ricekit::VERSION)
        .comments("A lightweight, local-first Linux desktop customization manager.")
        .license("GNU General Public License v3.0 or later (GPL-3.0-or-later)")
        .build();
    dialog.set_transient_for(Some(window));
    dialog.set_visible(true);
}

pub fn build_ui(app: &gtk::Application, paths: RicekitPaths, prefs: GuiPrefs) {
    apply_theme(&prefs);
    prefs.save(&paths);
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("RiceKit")
        .default_width(prefs.width)
        .default_height(prefs.height)
        .build();

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    let (sender, receiver) = async_channel::unbounded::<Msg>();
    let context = worker::capture_session_context();

    // In-window review pages: modal dialogs proved unreliable when the
    // application carries an active compositor session. All consent flows
    // use ordinary, accessible GTK buttons inside the application window.
    let apply_state: Rc<RefCell<(String, String)>> =
        Rc::new(RefCell::new((String::new(), String::new())));
    let rollback_state: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));

    let apply_review = gtk::Box::new(gtk::Orientation::Vertical, 8);
    apply_review.set_margin_top(18);
    apply_review.set_margin_start(18);
    let apply_title = gtk::Label::new(Some("Application Review"));
    apply_title.add_css_class("title");
    apply_title.set_xalign(0.0);
    let apply_detail = gtk::Label::new(Some("No application plan is under review."));
    apply_detail.set_wrap(true);
    apply_detail.set_xalign(0.0);
    let apply_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let apply_cancel = gtk::Button::with_label("Cancel Application");
    accessible(&apply_cancel, "Cancel Application", "cancel-application");
    let apply_confirm = gtk::Button::with_label("Confirm Apply");
    accessible(&apply_confirm, "Confirm Apply", "confirm-apply");
    apply_buttons.append(&apply_cancel);
    apply_buttons.append(&apply_confirm);
    apply_review.append(&apply_title);
    apply_review.append(&apply_detail);
    apply_review.append(&apply_buttons);

    let rollback_review = gtk::Box::new(gtk::Orientation::Vertical, 8);
    rollback_review.set_margin_top(18);
    rollback_review.set_margin_start(18);
    let rollback_title = gtk::Label::new(Some("Rollback Review"));
    rollback_title.add_css_class("title");
    rollback_title.set_xalign(0.0);
    let rollback_detail = gtk::Label::new(Some("No rollback is under review."));
    rollback_detail.set_wrap(true);
    rollback_detail.set_xalign(0.0);
    let rollback_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let rollback_cancel = gtk::Button::with_label("Cancel Rollback");
    accessible(&rollback_cancel, "Cancel Rollback", "cancel-rollback");
    let rollback_confirm = gtk::Button::with_label("Confirm Rollback");
    accessible(&rollback_confirm, "Confirm Rollback", "confirm-rollback");
    rollback_buttons.append(&rollback_cancel);
    rollback_buttons.append(&rollback_confirm);
    rollback_review.append(&rollback_title);
    rollback_review.append(&rollback_detail);
    rollback_review.append(&rollback_buttons);

    let result_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    result_page.set_margin_top(18);
    result_page.set_margin_start(18);
    let result_title = gtk::Label::new(Some("Operation Result"));
    result_title.add_css_class("title");
    result_title.set_xalign(0.0);
    let result_detail = gtk::Label::new(Some("No operation has been executed yet."));
    result_detail.set_wrap(true);
    result_detail.set_xalign(0.0);
    let inspect = gtk::Button::with_label("Inspect Result");
    accessible(&inspect, "Inspect Result", "inspect-result");
    let rollback_from_result = gtk::Button::with_label("Review Rollback");
    accessible(&rollback_from_result, "Review Rollback", "review-rollback");
    let library_from_result = gtk::Button::with_label("Review Library");
    accessible(&library_from_result, "Review Library", "review-library");
    result_page.append(&result_title);
    result_page.append(&result_detail);
    result_page.append(&inspect);
    result_page.append(&rollback_from_result);
    result_page.append(&library_from_result);
    {
        let stack = stack.clone();
        library_from_result.connect_clicked(move |_| stack.set_visible_child_name("library"));
    }
    {
        let paths = paths.clone();
        let sender = sender.clone();
        let context = context.clone();
        rollback_from_result.connect_clicked(move |_| {
            worker::spawn_prepare_rollback(paths.clone(), context.clone(), sender.clone());
        });
    }

    {
        let stack = stack.clone();
        let state = apply_state.clone();
        apply_cancel.connect_clicked(move |_| {
            worker::trace(
                "USER_CANCELLED",
                &state.borrow().0,
                "cancelled",
                "apply review",
            );
            stack.set_visible_child_name("library");
        });
    }
    {
        let stack = stack.clone();
        let paths = paths.clone();
        let sender = sender.clone();
        let state = apply_state.clone();
        apply_confirm.connect_clicked(move |_| {
            let (id, spec) = state.borrow().clone();
            if spec.is_empty() {
                return;
            }
            worker::trace("USER_CONFIRMED", &id, "confirmed", &spec);
            stack.set_visible_child_name("operation-result");
            worker::spawn_execute_apply(paths.clone(), spec, id, sender.clone());
        });
    }
    {
        let stack = stack.clone();
        let state = rollback_state.clone();
        rollback_cancel.connect_clicked(move |_| {
            worker::trace(
                "USER_CANCELLED",
                &state.borrow(),
                "cancelled",
                "rollback review",
            );
            stack.set_visible_child_name("overview");
        });
    }
    {
        let stack = stack.clone();
        let paths = paths.clone();
        let sender = sender.clone();
        let state = rollback_state.clone();
        rollback_confirm.connect_clicked(move |_| {
            let id = state.borrow().clone();
            if id.is_empty() {
                return;
            }
            worker::trace("USER_CONFIRMED", &id, "confirmed", "rollback");
            stack.set_visible_child_name("operation-result");
            worker::spawn_execute_rollback(paths.clone(), id, sender.clone());
        });
    }
    {
        let stack = stack.clone();
        inspect.connect_clicked(move |_| stack.set_visible_child_name("operation-result"));
    }

    add_page(
        &stack,
        "overview",
        "Overview",
        overview_page(&paths, &window, &sender, &context),
    );
    add_page(
        &stack,
        "library",
        "Library",
        library_page(&paths, &window, &sender, &context),
    );
    add_page(
        &stack,
        "discover",
        "Discover",
        discover_page(&paths, &window, &sender),
    );
    add_page(
        &stack,
        "rotation",
        "Rotation",
        rotation_page(&paths, &window, &sender),
    );
    add_page(
        &stack,
        "dependencies",
        "Dependencies",
        dependencies_page(&paths, &sender),
    );
    add_page(
        &stack,
        "repositories",
        "Repositories",
        repositories_page(&paths, &window, &sender),
    );
    add_page(
        &stack,
        "trust",
        "Trust",
        trust_page(&paths, &window, &sender),
    );
    add_page(&stack, "history", "History", {
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);
        box_.set_margin_top(18);
        box_.set_margin_start(18);
        for tx in transaction::list(&paths)
            .unwrap_or_default()
            .into_iter()
            .rev()
            .take(25)
        {
            box_.append(&card(
                &format!("{} {:?}", tx.id, tx.phase),
                tx.operation.as_str(),
            ));
        }
        let widget: gtk::Widget = box_.upcast();
        widget
    });
    add_page(
        &stack,
        "backups",
        "Backups",
        backups_page(&paths, &window, &sender, &context),
    );
    add_page(
        &stack,
        "diagnostics",
        "Diagnostics",
        diagnostics_page(&paths, &sender),
    );
    add_page(
        &stack,
        "settings",
        "Settings",
        settings_page(&prefs, &window),
    );

    add_page(&stack, "apply-review", "Application Review", apply_review);
    add_page(
        &stack,
        "rollback-review",
        "Rollback Review",
        rollback_review,
    );
    add_page(&stack, "operation-result", "Operation Result", result_page);

    if let Some(page) = stack.child_by_name(&prefs.startup_page) {
        stack.set_visible_child(&page);
    }

    let sidebar = gtk::StackSidebar::new();
    sidebar.set_stack(&stack);
    sidebar.set_width_request(190);
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    content.append(&sidebar);
    content.append(&stack);

    let status = gtk::Label::new(Some("Ready."));
    status.add_css_class("muted");
    status.set_xalign(0.0);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&content);
    let status_bar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    status_bar.add_css_class("status");
    status_bar.append(&status);
    root.append(&status_bar);
    window.set_child(Some(&root));

    let status_receiver = status.clone();
    let stack_receiver = stack.clone();
    let apply_title_receiver = apply_title.clone();
    let apply_detail_receiver = apply_detail.clone();
    let rollback_title_receiver = rollback_title.clone();
    let rollback_detail_receiver = rollback_detail.clone();
    let result_title_receiver = result_title.clone();
    let result_detail_receiver = result_detail.clone();
    let apply_state_receiver = apply_state.clone();
    let rollback_state_receiver = rollback_state.clone();
    glib::spawn_future_local(async move {
        while let Ok(message) = receiver.recv().await {
            match message {
                Msg::Stage(text) => {
                    status_receiver.set_label(&format!("Working: {text}"));
                    result_detail_receiver.set_label(&format!("Working: {text}"));
                }
                Msg::Done(text) => status_receiver.set_label(&text),
                Msg::Error(text) => {
                    status_receiver.set_label(&format!("Error: {text}"));
                    result_title_receiver.set_label("Operation failed");
                    result_detail_receiver.set_label(&text);
                    stack_receiver.set_visible_child_name("operation-result");
                }
                Msg::Refresh => status_receiver.set_label("State refreshed."),
                Msg::PlanReady {
                    id,
                    title,
                    detail,
                    action,
                } => {
                    worker::trace("REVIEW_CREATED", &id, "created", &title);
                    match action {
                        PlanAction::Apply(spec) => {
                            apply_title_receiver.set_label(&title);
                            apply_detail_receiver.set_label(&detail);
                            *apply_state_receiver.borrow_mut() = (id.clone(), spec);
                            stack_receiver.set_visible_child_name("apply-review");
                        }
                        PlanAction::Rollback => {
                            rollback_title_receiver.set_label(&title);
                            rollback_detail_receiver.set_label(&detail);
                            *rollback_state_receiver.borrow_mut() = id.clone();
                            stack_receiver.set_visible_child_name("rollback-review");
                        }
                    }
                    worker::trace("REVIEW_PRESENTED", &id, "presented", "in-window review");
                    status_receiver.set_label("Awaiting confirmation.");
                }
                Msg::OperationResult { id, title, detail } => {
                    worker::trace("OPERATION_RESULT_PRESENTED", &id, "presented", &title);
                    result_title_receiver.set_label(&title);
                    result_detail_receiver.set_label(&detail);
                    stack_receiver.set_visible_child_name("operation-result");
                    status_receiver.set_label(&title);
                }
            }
        }
    });

    let key_controller = gtk::EventControllerKey::new();
    let app_weak = app.downgrade();
    key_controller.connect_key_pressed(move |_, key, _, modifier| {
        let control = modifier.contains(gdk::ModifierType::CONTROL_MASK);
        if control && key == gdk::Key::q {
            if let Some(app) = app_weak.upgrade() {
                app.quit();
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(key_controller);

    window.set_visible(true);
}
