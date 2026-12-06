// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK4 application shell and functional pages.

use async_channel::Sender;
use gdk4 as gdk;
use gio::prelude::*;
use gtk::prelude::*;
use gtk4 as gtk;
use ricekit::core::confirmation::{self, ReviewedPlan};
use ricekit::core::{backup, state, transaction, LibraryLock};
use ricekit::library::registry::LibraryRecord;
use ricekit::library::{query::Filters, Library};
use ricekit::remote::Remote;
use ricekit::rotation;
use ricekit::system::filesystem::RicekitPaths;

use crate::prefs::{GuiPrefs, ThemePref};
use crate::worker::{self, Msg, OperationToken, PlanAction, ResultCategory, SessionContext};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc,
};

const CSS: &str = "
window { background: #111318; color: #F4F4F5; }
.stacksidebar { background: #171920; border-right: 1px solid #353843; }
.card { background: #1C1F27; border: 1px solid #353843; border-radius: 10px; padding: 14px; margin: 6px; }
.title { font-weight: 700; font-size: 18px; }
.muted { color: #A1A1AA; }
.danger { color: #F87171; }
.status { border-top: 1px solid #353843; padding: 8px; }
";

#[derive(Debug, Clone, PartialEq, Eq)]
struct PreviewRequestKey {
    package: String,
    generation: u64,
}

static NEXT_PREVIEW_GENERATION: AtomicU64 = AtomicU64::new(1);

fn preview_request_is_current(
    current: Option<&PreviewRequestKey>,
    expected: &PreviewRequestKey,
) -> bool {
    current == Some(expected)
}

fn send(sender: &Sender<Msg>, message: Msg) {
    let _ = sender.send_blocking(message);
}

fn cancel_preview_tasks(preview_cancels: &Rc<RefCell<Vec<Arc<AtomicBool>>>>) {
    for cancelled in preview_cancels.borrow_mut().drain(..) {
        cancelled.store(true, std::sync::atomic::Ordering::SeqCst);
    }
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

fn explicit_path_row(
    label: &str,
    placeholder: &str,
    button_label: &str,
    id: &str,
) -> (gtk::Box, gtk::Entry, gtk::Button) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_placeholder_text(Some(placeholder));
    accessible(&entry, label, &format!("{id}-path"));
    let button = gtk::Button::with_label(button_label);
    accessible(&button, button_label, id);
    row.append(&entry);
    row.append(&button);
    (row, entry, button)
}

fn checked_explicit_path(
    entry: &gtk::Entry,
    kind: ricekit_gui::PathEntryKind,
    window: &gtk::ApplicationWindow,
) -> Option<PathBuf> {
    match ricekit_gui::validate_path_entry(&entry.text(), kind) {
        Ok(path) => Some(path),
        Err(error) => {
            alert(window, "Invalid path", &error);
            None
        }
    }
}

fn authorize_public_key(
    paths: RicekitPaths,
    window: gtk::ApplicationWindow,
    sender: Sender<Msg>,
    repository: String,
    material: String,
) {
    let fingerprint = match ricekit::remote::signature::fingerprint(&material) {
        Ok(value) => value,
        Err(error) => return send(&sender, Msg::Error(error.to_string())),
    };
    let expected_authorized = Remote::open(&paths)
        .trust()
        .ok()
        .map(|store| {
            store
                .authorized_key(&repository, Some(&fingerprint))
                .is_some()
        })
        .unwrap_or(false);
    confirm(
        &window,
        "Authorize this key?",
        &format!(
            "Repository: {repository}\nPublic-key fingerprint: {fingerprint}\n\nVerify this fingerprint before authorizing."
        ),
        move |answer| {
            if answer == 1 {
                match worker::trust_add_checked(
                    &paths,
                    &repository,
                    &material,
                    expected_authorized,
                ) {
                    Ok(authorized) => send(
                        &sender,
                        Msg::Done(format!("Authorized key {authorized}")),
                    ),
                    Err(error) => send(&sender, Msg::Error(error.to_string())),
                }
            }
        },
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
    accessible(&recover, "Recover", "recover");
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
    rollback_token: &Rc<RefCell<Option<OperationToken>>>,
    preparing: &Rc<RefCell<bool>>,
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
    let r_token = rollback_token.clone();
    let r_preparing = preparing.clone();
    rollback.connect_clicked(move |_| {
        if *r_preparing.borrow() {
            return;
        }
        let token = OperationToken::new();
        *r_token.borrow_mut() = Some(token.clone());
        *r_preparing.borrow_mut() = true;
        worker::spawn_prepare_rollback(
            rollback_paths.clone(),
            rollback_context.clone(),
            token,
            rollback_sender.clone(),
        );
    });
    actions.append(&doctor);
    actions.append(&rollback);
    box_.append(&actions);
    box_.upcast()
}

fn details_dialog(window: &gtk::ApplicationWindow, paths: &RicekitPaths, spec: &str) {
    let library = Library::open(paths);
    let text = match library.info(spec) {
        Ok((resolved, manifest)) => {
            let versions = library
                .registry()
                .map(|registry| {
                    registry
                        .versions_of(&manifest.rice.id)
                        .iter()
                        .map(|record| record.version.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            format!(
                "{} {} by {}\nLicense: {}\nTags: {}\nDescription: {}\nComponents: {}\nIntegrity: {}\nVersions: {}\n\nUse the buttons on the Library card to verify, favorite, export or apply this package. A valid manifest or signature does not guarantee safe configuration code.",
                ricekit_gui::plain_text(&manifest.rice.name, true),
                manifest.rice.version,
                ricekit_gui::plain_text(&manifest.rice.author, true),
                ricekit_gui::plain_text(&manifest.rice.license, true),
                ricekit_gui::plain_text(&manifest.rice.tags.join(", "), true),
                ricekit_gui::plain_text(&manifest.rice.description, false),
                manifest.components.applications().len(),
                resolved.root.join("ricekit-integrity.toml").is_file(),
                versions
            )
        }
        Err(error) => format!("Package details are unavailable: {error}"),
    };
    let dialog = gtk::AlertDialog::builder()
        .message("Rice details")
        .detail(&text)
        .build();
    dialog.show(Some(window));
}

fn library_record_matches(record: &LibraryRecord, query: &str) -> bool {
    let query = query.trim().to_ascii_lowercase();
    record.id.to_ascii_lowercase().contains(&query)
        || record.name.to_ascii_lowercase().contains(&query)
        || record.description.to_ascii_lowercase().contains(&query)
        || record.author.to_ascii_lowercase().contains(&query)
        || record
            .tags
            .iter()
            .any(|tag| tag.to_ascii_lowercase().contains(&query))
}

fn refresh_library_model(
    store: &gio::ListStore,
    paths: &RicekitPaths,
    query: &str,
    favorites: bool,
    compatible: bool,
    sort_by_date: bool,
) {
    let filters = Filters {
        favorites,
        compatible,
        ..Filters::default()
    };
    ricekit::system::test_hooks::record_timing("library_list_start", 0);
    let mut records = Library::open(paths).list(&filters).unwrap_or_default();
    ricekit::system::test_hooks::record_timing("library_list_end", records.len());
    ricekit::system::test_hooks::record_timing("library_apply_filters_start", records.len());
    records.retain(|record| library_record_matches(record, query));
    ricekit::system::test_hooks::record_timing("library_apply_filters_end", records.len());
    if sort_by_date {
        records.sort_by(|left, right| right.imported_at.cmp(&left.imported_at));
    } else {
        records.sort_by(|left, right| {
            left.id
                .cmp(&right.id)
                .then_with(|| left.version.cmp(&right.version))
        });
    }
    store.remove_all();
    for record in records {
        store.append(&glib::BoxedAnyObject::new(record));
    }
    ricekit::system::test_hooks::record_timing("library_model_update", store.n_items() as usize);
}

fn library_page(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
    context: &SessionContext,
    apply_token: &Rc<RefCell<Option<OperationToken>>>,
    preparing: &Rc<RefCell<bool>>,
    preview_cancels: &Rc<RefCell<Vec<Arc<AtomicBool>>>>,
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

    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let active_id = state::load(paths)
        .ok()
        .and_then(|s| s.active)
        .map(|a| a.rice_id);

    // GtkGridView keeps the model in memory but only creates card widgets for
    // the visible viewport.  The model stores immutable package records, not
    // GTK subtrees, so filtering and sorting do not eagerly rebuild hundreds
    // of buttons and preview tasks.
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, object| {
        let list_item = object
            .downcast_ref::<gtk::ListItem>()
            .expect("GtkGridView factory supplied a non-list item");
        let placeholder = gtk::Box::new(gtk::Orientation::Vertical, 0);
        list_item.set_child(Some(&placeholder));
    });
    factory.connect_bind({
        let paths = paths.clone();
        let window = window.clone();
        let sender = sender.clone();
        let active_id = active_id.clone();
        let context = context.clone();
        let apply_token = apply_token.clone();
        let preparing = preparing.clone();
        let preview_cancels = preview_cancels.clone();
        move |_, object| {
            let list_item = object
                .downcast_ref::<gtk::ListItem>()
                .expect("GtkGridView factory supplied a non-list item");
            if let Some(previous) =
                unsafe { list_item.steal_data::<Arc<AtomicBool>>("ricekit-preview-cancel") }
            {
                previous.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            unsafe {
                let _ = list_item.steal_data::<PreviewRequestKey>("ricekit-preview-key");
            }
            let Some(item) = list_item.item() else {
                return;
            };
            let Ok(item) = item.downcast::<glib::BoxedAnyObject>() else {
                return;
            };
            let record = item.borrow::<LibraryRecord>().clone();
            let preview_cancel = Arc::new(AtomicBool::new(false));
            preview_cancels.borrow_mut().push(preview_cancel.clone());
            let request_key = PreviewRequestKey {
                package: format!("{}@{}:{}", record.id, record.version, record.content_hash),
                generation: NEXT_PREVIEW_GENERATION.fetch_add(1, Ordering::Relaxed),
            };
            unsafe {
                list_item.set_data("ricekit-preview-cancel", preview_cancel.clone());
                list_item.set_data("ricekit-preview-key", request_key.clone());
            }
            let card = library_card(
                &paths,
                &window,
                &sender,
                &record,
                active_id.as_deref(),
                &context,
                &apply_token,
                &preparing,
                &preview_cancel,
                list_item.downgrade(),
                request_key,
            );
            ricekit::system::test_hooks::record_timing("library_card_bind", 1);
            list_item.set_child(Some(&card));
        }
    });
    factory.connect_unbind(|_, object| {
        let list_item = object
            .downcast_ref::<gtk::ListItem>()
            .expect("GtkGridView factory supplied a non-list item");
        if let Some(cancelled) =
            unsafe { list_item.steal_data::<Arc<AtomicBool>>("ricekit-preview-cancel") }
        {
            cancelled.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        unsafe {
            let _ = list_item.steal_data::<PreviewRequestKey>("ricekit-preview-key");
        }
        list_item.set_child(None::<&gtk::Widget>);
    });
    let selection = gtk::NoSelection::new(Some(store.clone()));
    let grid = gtk::GridView::new(Some(selection.clone()), Some(factory.clone()));
    grid.set_min_columns(1);
    grid.set_max_columns(4);
    grid.set_hexpand(true);
    grid.set_vexpand(true);
    grid.connect_map(|_| {
        ricekit::system::test_hooks::record_timing("library_first_visible", 1);
    });

    let refresh_model: Rc<dyn Fn()> = Rc::new({
        let paths = paths.clone();
        let store = store.clone();
        let search = search.clone();
        let favorites = favorites.clone();
        let compatible = compatible.clone();
        let sort_by_date = sort_by_date.clone();
        move || {
            refresh_library_model(
                &store,
                &paths,
                &search.text(),
                favorites.is_active(),
                compatible.is_active(),
                sort_by_date.is_active(),
            )
        }
    });
    search.connect_changed({
        let refresh = refresh_model.clone();
        move |_| refresh()
    });
    favorites.connect_toggled({
        let refresh = refresh_model.clone();
        move |_| refresh()
    });
    compatible.connect_toggled({
        let refresh = refresh_model.clone();
        move |_| refresh()
    });
    sort_by_date.connect_toggled({
        let refresh = refresh_model.clone();
        move |_| refresh()
    });
    refresh_model();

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

    let (import_path_row, import_path, import_from_path) = explicit_path_row(
        "Rice directory path",
        "/absolute/path/to/rice",
        "Import from path",
        "import-from-path",
    );
    let import_path_window = window.clone();
    let import_path_paths = paths.clone();
    let import_path_sender = sender.clone();
    let import_path_entry = import_path.clone();
    import_from_path.connect_clicked(move |_| {
        if let Some(path) = checked_explicit_path(
            &import_path_entry,
            ricekit_gui::PathEntryKind::Directory,
            &import_path_window,
        ) {
            worker::spawn_import(import_path_paths.clone(), path, import_path_sender.clone());
        }
    });

    outer.append(&search);
    let filters = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    filters.append(&favorites);
    filters.append(&compatible);
    filters.append(&sort_by_date);
    outer.append(&filters);
    outer.append(&grid);
    outer.append(&import);
    outer.append(&import_path_row);
    outer.upcast()
}

#[allow(clippy::too_many_arguments)]
fn library_card(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
    record: &ricekit::library::registry::LibraryRecord,
    active_id: Option<&str>,
    context: &SessionContext,
    apply_token: &Rc<RefCell<Option<OperationToken>>>,
    preparing: &Rc<RefCell<bool>>,
    preview_cancel: &Arc<AtomicBool>,
    list_item_weak: glib::WeakRef<gtk::ListItem>,
    request_key: PreviewRequestKey,
) -> gtk::Widget {
    let title = format!("{} {}", record.name, record.version);
    let detail = format!(
        "{} · {} components · favorite={} · integrity={}",
        record.author, record.components, record.favorite, record.integrity
    );
    let box_ = card(&title, &detail);
    box_.set_widget_name(&format!(
        "{} {} {} {} favorite={} integrity={}",
        record.id,
        record.name,
        record.author,
        record.tags.join(" "),
        record.favorite,
        record.integrity
    ));
    let preview_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let no_preview = gtk::Label::new(Some("No preview"));
    no_preview.set_xalign(0.0);
    preview_box.append(&no_preview);
    if let Some(path) = preview_path(paths, &record.relative_path) {
        let picture = gtk::Picture::new();
        picture.set_height_request(96);
        picture.set_can_shrink(true);
        picture.set_visible(false);
        preview_box.append(&picture);
        let picture_weak = picture.downgrade();
        let preview_box_weak = preview_box.downgrade();
        let no_preview_weak = no_preview.downgrade();
        let cancelled = preview_cancel.clone();
        let expected_key = request_key.clone();
        let (result_sender, result_receiver) = std::sync::mpsc::sync_channel(1);
        let worker_cancelled = cancelled.clone();
        std::thread::spawn(move || {
            let decoded = ricekit_gui::preview::decode(&path, worker_cancelled);
            let _ = result_sender.send(decoded);
        });
        glib::timeout_add_local(
            std::time::Duration::from_millis(20),
            move || match result_receiver.try_recv() {
                Ok(Ok(decoded)) => {
                    if cancelled.load(std::sync::atomic::Ordering::SeqCst) {
                        return glib::ControlFlow::Break;
                    }
                    let Some(list_item) = list_item_weak.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    let current_key = unsafe {
                        list_item
                            .data::<PreviewRequestKey>("ricekit-preview-key")
                            .map(|pointer| pointer.as_ref().clone())
                    };
                    if !preview_request_is_current(current_key.as_ref(), &expected_key) {
                        return glib::ControlFlow::Break;
                    }
                    let Some(picture) = picture_weak.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    let Some(preview_box) = preview_box_weak.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    let bytes = glib::Bytes::from_owned(decoded.bytes);
                    let texture = gdk::MemoryTexture::new(
                        decoded.width,
                        decoded.height,
                        gdk::MemoryFormat::R8g8b8a8Premultiplied,
                        &bytes,
                        decoded.stride,
                    );
                    if let Some(no_preview) = no_preview_weak.upgrade() {
                        preview_box.remove(&no_preview);
                    }
                    picture.set_paintable(Some(&texture));
                    picture.set_visible(true);
                    glib::ControlFlow::Break
                }
                Ok(Err(_error)) => glib::ControlFlow::Break,
                Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
            },
        );
    }
    box_.prepend(&preview_box);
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
    let d_spec = spec.clone();
    details.connect_clicked(move |_| details_dialog(&d_window, &d_paths, &d_spec));
    let apply = gtk::Button::with_label("Apply");
    let a_sender = sender.clone();
    let a_paths = paths.clone();
    let a_spec = spec.clone();
    let a_context = context.clone();
    let a_token = apply_token.clone();
    let a_preparing = preparing.clone();
    apply.connect_clicked(move |_| {
        if *a_preparing.borrow() {
            return;
        }
        let token = OperationToken::new();
        *a_token.borrow_mut() = Some(token.clone());
        *a_preparing.borrow_mut() = true;
        worker::spawn_prepare_apply(
            a_paths.clone(),
            a_spec.clone(),
            a_context.clone(),
            token,
            a_sender.clone(),
        );
    });
    actions.append(&verify);
    actions.append(&details);
    let favorite_label = if record.favorite {
        "Unfavorite"
    } else {
        "Favorite"
    };
    let favorite = gtk::Button::with_label(favorite_label);
    accessible(&favorite, favorite_label, "favorite");
    let f_paths = paths.clone();
    let f_id = record.id.clone();
    let f_version = record.version.clone();
    let f_sender = sender.clone();
    let f_value = !record.favorite;
    favorite.connect_clicked(move |_| {
        let _lock = match LibraryLock::acquire(&f_paths) {
            Ok(lock) => lock,
            Err(error) => return send(&f_sender, Msg::Error(error.to_string())),
        };
        match Library::open(&f_paths).favorite(&f_id, Some(&f_version), f_value) {
            Ok(_) => {
                send(
                    &f_sender,
                    Msg::Done(format!("Updated favorite for {f_id}.")),
                );
                send(&f_sender, Msg::Refresh);
            }
            Err(error) => send(&f_sender, Msg::Error(error.to_string())),
        }
    });
    let export = gtk::Button::with_label("Export");
    accessible(&export, "Export", "export");
    let e_paths = paths.clone();
    let e_spec = spec.clone();
    let e_sender = sender.clone();
    let e_window = window.clone();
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
    let (export_path_row, export_path, export_to_path) = explicit_path_row(
        "Export destination directory",
        "/absolute/path/to/export-directory",
        "Export to path",
        "export-to-path",
    );
    let export_path_window = window.clone();
    let export_path_paths = paths.clone();
    let export_path_spec = spec.clone();
    let export_path_sender = sender.clone();
    let export_path_entry = export_path.clone();
    export_to_path.connect_clicked(move |_| {
        if let Some(path) = checked_explicit_path(
            &export_path_entry,
            ricekit_gui::PathEntryKind::Directory,
            &export_path_window,
        ) {
            worker::spawn_export(
                export_path_paths.clone(),
                export_path_spec.clone(),
                path,
                export_path_sender.clone(),
            );
        }
    });
    actions.append(&favorite);
    actions.append(&export);
    actions.append(&export_path_row);
    if active_id != Some(record.id.as_str()) {
        let remove = gtk::Button::with_label("Remove");
        accessible(&remove, "Remove", "remove");
        let remove_window = window.clone();
        let remove_paths = paths.clone();
        let remove_id = record.id.clone();
        let remove_version = record.version.clone();
        let remove_sender = sender.clone();
        remove.connect_clicked(move |_| {
            let id = remove_id.clone();
            let version = remove_version.clone();
            let paths = remove_paths.clone();
            let sender = remove_sender.clone();
            confirm(
                &remove_window,
                "Remove package?",
                &format!("Remove inactive package {id}@{version} from the local library?"),
                move |answer| {
                    if answer == 1 {
                        worker::spawn_remove(
                            paths.clone(),
                            id.clone(),
                            version.clone(),
                            sender.clone(),
                        );
                    }
                },
            );
        });
        actions.append(&remove);
    }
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
                            authorize_public_key(
                                paths.clone(),
                                window.clone(),
                                sender.clone(),
                                repo,
                                material.trim().to_string(),
                            );
                        }
                    }
                }
            }
        });
    });
    let (key_path_row, key_path, authorize_from_path) = explicit_path_row(
        "Public-key file path",
        "/absolute/path/to/public-key.pub",
        "Review key from path",
        "review-key-from-path",
    );
    let key_path_window = window.clone();
    let key_path_paths = paths.clone();
    let key_path_sender = sender.clone();
    let key_path_repo = repo_entry.clone();
    let key_path_entry = key_path.clone();
    authorize_from_path.connect_clicked(move |_| {
        let repository = key_path_repo.text().trim().to_string();
        if repository.is_empty() {
            alert(
                &key_path_window,
                "Repository required",
                "Enter a repository id before reviewing a key.",
            );
            return;
        }
        let Some(path) = checked_explicit_path(
            &key_path_entry,
            ricekit_gui::PathEntryKind::File,
            &key_path_window,
        ) else {
            return;
        };
        match fs::read_to_string(path) {
            Ok(material) => authorize_public_key(
                key_path_paths.clone(),
                key_path_window.clone(),
                key_path_sender.clone(),
                repository,
                material.trim().to_string(),
            ),
            Err(error) => alert(
                &key_path_window,
                "Cannot read public key",
                &error.to_string(),
            ),
        }
    });
    outer.append(&repo_entry);
    outer.append(&import);
    outer.append(&key_path_row);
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

    let strategy_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    strategy_row.append(&gtk::Label::new(Some("Manual strategy")));
    let strategies = gtk::StringList::new(&["Sequential", "Random", "Shuffle"]);
    let strategy = gtk::DropDown::new(Some(strategies.clone()), None::<&gtk::Expression>);
    strategy.set_selected(match config.rotation.selection {
        rotation::config::SelectionStrategy::Sequential => 0,
        rotation::config::SelectionStrategy::Random => 1,
        rotation::config::SelectionStrategy::Shuffle => 2,
    });
    let save_strategy = gtk::Button::with_label("Save strategy");
    let strategy_paths = paths.clone();
    let strategy_sender = sender.clone();
    let strategy_for_save = strategy.clone();
    save_strategy.connect_clicked(move |_| {
        let mut config = match rotation::config::RotationConfig::load(&strategy_paths) {
            Ok(value) => value,
            Err(error) => return send(&strategy_sender, Msg::Error(error.to_string())),
        };
        config.rotation.selection = match strategy_for_save.selected() {
            0 => rotation::config::SelectionStrategy::Sequential,
            1 => rotation::config::SelectionStrategy::Random,
            _ => rotation::config::SelectionStrategy::Shuffle,
        };
        match config.save(&strategy_paths) {
            Ok(()) => send(
                &strategy_sender,
                Msg::Done("Manual rotation strategy saved".into()),
            ),
            Err(error) => send(&strategy_sender, Msg::Error(error.to_string())),
        }
    });
    strategy_row.append(&strategy);
    strategy_row.append(&save_strategy);
    outer.append(&strategy_row);

    let create_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let create_name = gtk::Entry::new();
    create_name.set_placeholder_text(Some("new collection name"));
    let create = gtk::Button::with_label("Create collection");
    let create_paths = paths.clone();
    let create_sender = sender.clone();
    let create_name_for_button = create_name.clone();
    create.connect_clicked(move |_| {
        let name = create_name_for_button.text().trim().to_string();
        let result = (|| {
            let _lock = LibraryLock::acquire(&create_paths)?;
            let mut collections = rotation::collection::Collections::load(&create_paths)?;
            collections.create(&name)?;
            collections.save(&create_paths)?;
            let mut config = rotation::config::RotationConfig::load(&create_paths)?;
            if config.rotation.collection.is_empty() {
                config.rotation.collection = name.clone();
                config.save(&create_paths)?;
            }
            Ok::<_, ricekit::error::RiceKitError>(())
        })();
        match result {
            Ok(()) => send(&create_sender, Msg::Refresh),
            Err(error) => send(&create_sender, Msg::Error(error.to_string())),
        }
    });
    create_row.append(&create_name);
    create_row.append(&create);
    outer.append(&create_row);

    let collections = rotation::collection::Collections::load(paths).unwrap_or_default();
    for (name, entries) in collections.collections {
        let collection_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        collection_box.add_css_class("card");
        collection_box.append(&gtk::Label::new(Some(&format!(
            "{name} — {} pinned package(s)",
            entries.len()
        ))));

        let rename_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let rename_entry = gtk::Entry::new();
        rename_entry.set_placeholder_text(Some("new name"));
        let rename = gtk::Button::with_label("Rename");
        let rename_paths = paths.clone();
        let rename_sender = sender.clone();
        let old_name = name.clone();
        let rename_entry_for_button = rename_entry.clone();
        rename.connect_clicked(move |_| {
            let new_name = rename_entry_for_button.text().trim().to_string();
            let result = (|| {
                let _lock = LibraryLock::acquire(&rename_paths)?;
                let mut collections = rotation::collection::Collections::load(&rename_paths)?;
                collections.rename(&old_name, &new_name)?;
                collections.save(&rename_paths)?;
                let mut config = rotation::config::RotationConfig::load(&rename_paths)?;
                if config.rotation.collection == old_name {
                    config.rotation.collection = new_name;
                    config.save(&rename_paths)?;
                }
                Ok::<_, ricekit::error::RiceKitError>(())
            })();
            match result {
                Ok(()) => send(&rename_sender, Msg::Refresh),
                Err(error) => send(&rename_sender, Msg::Error(error.to_string())),
            }
        });
        rename_row.append(&rename_entry);
        rename_row.append(&rename);
        collection_box.append(&rename_row);

        let entry_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let rice_entry = gtk::Entry::new();
        rice_entry.set_placeholder_text(Some("rice@exact.version"));
        let add = gtk::Button::with_label("Add exact rice");
        let add_paths = paths.clone();
        let add_sender = sender.clone();
        let add_name = name.clone();
        let add_entry = rice_entry.clone();
        add.connect_clicked(move |_| {
            let spec = add_entry.text().trim().to_string();
            let result = (|| {
                let (id, version) = spec.split_once('@').ok_or_else(|| {
                    ricekit::error::RiceKitError::Validation(
                        "exact rice@version is required".into(),
                    )
                })?;
                let _lock = LibraryLock::acquire(&add_paths)?;
                let library = Library::open(&add_paths);
                let pinned =
                    rotation::collection::Collections::pinned_entry(&library, id, Some(version))?;
                let mut collections = rotation::collection::Collections::load(&add_paths)?;
                collections.add(&add_name, pinned)?;
                collections.save(&add_paths)?;
                Ok::<_, ricekit::error::RiceKitError>(())
            })();
            match result {
                Ok(()) => send(&add_sender, Msg::Refresh),
                Err(error) => send(&add_sender, Msg::Error(error.to_string())),
            }
        });
        entry_row.append(&rice_entry);
        entry_row.append(&add);
        collection_box.append(&entry_row);

        for entry in entries {
            let item_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            item_row.append(&gtk::Label::new(Some(&format!(
                "{}@{} · approved={} · {}",
                entry.id, entry.version, entry.approved, entry.provenance
            ))));
            let remove = gtk::Button::with_label("Remove rice");
            let remove_paths = paths.clone();
            let remove_sender = sender.clone();
            let remove_name = name.clone();
            let remove_id = entry.id.clone();
            let remove_version = entry.version.clone();
            remove.connect_clicked(move |_| {
                let result = (|| {
                    let _lock = LibraryLock::acquire(&remove_paths)?;
                    let mut collections = rotation::collection::Collections::load(&remove_paths)?;
                    collections.remove(&remove_name, &remove_id, &remove_version)?;
                    collections.save(&remove_paths)?;
                    Ok::<_, ricekit::error::RiceKitError>(())
                })();
                match result {
                    Ok(()) => send(&remove_sender, Msg::Refresh),
                    Err(error) => send(&remove_sender, Msg::Error(error.to_string())),
                }
            });
            let position = gtk::Entry::new();
            position.set_placeholder_text(Some("position"));
            let reorder = gtk::Button::with_label("Reorder");
            let reorder_paths = paths.clone();
            let reorder_sender = sender.clone();
            let reorder_name = name.clone();
            let reorder_id = entry.id.clone();
            let reorder_version = entry.version.clone();
            let position_for_button = position.clone();
            reorder.connect_clicked(move |_| {
                let parsed = position_for_button.text().trim().parse::<usize>();
                let result = (|| {
                    let position = parsed.map_err(|_| {
                        ricekit::error::RiceKitError::Validation("position must be a number".into())
                    })?;
                    let _lock = LibraryLock::acquire(&reorder_paths)?;
                    let mut collections = rotation::collection::Collections::load(&reorder_paths)?;
                    collections.reorder(&reorder_name, &reorder_id, &reorder_version, position)?;
                    collections.save(&reorder_paths)?;
                    Ok::<_, ricekit::error::RiceKitError>(())
                })();
                match result {
                    Ok(()) => send(&reorder_sender, Msg::Refresh),
                    Err(error) => send(&reorder_sender, Msg::Error(error.to_string())),
                }
            });
            item_row.append(&remove);
            item_row.append(&position);
            item_row.append(&reorder);
            collection_box.append(&item_row);
        }

        let controls = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let use_collection = gtk::Button::with_label("Use for manual rotation");
        let use_paths = paths.clone();
        let use_sender = sender.clone();
        let use_name = name.clone();
        use_collection.connect_clicked(move |_| {
            let result = (|| {
                let mut config = rotation::config::RotationConfig::load(&use_paths)?;
                config.rotation.collection = use_name.clone();
                config.save(&use_paths)
            })();
            match result {
                Ok(()) => send(&use_sender, Msg::Refresh),
                Err(error) => send(&use_sender, Msg::Error(error.to_string())),
            }
        });
        let delete = gtk::Button::with_label("Delete collection");
        let delete_paths = paths.clone();
        let delete_sender = sender.clone();
        let delete_name = name.clone();
        delete.connect_clicked(move |_| {
            let result = (|| {
                let _lock = LibraryLock::acquire(&delete_paths)?;
                let mut collections = rotation::collection::Collections::load(&delete_paths)?;
                collections.delete(&delete_name)?;
                collections.save(&delete_paths)
            })();
            match result {
                Ok(()) => send(&delete_sender, Msg::Refresh),
                Err(error) => send(&delete_sender, Msg::Error(error.to_string())),
            }
        });
        controls.append(&use_collection);
        controls.append(&delete);
        collection_box.append(&controls);
        outer.append(&collection_box);
    }

    let inspect_approvals = gtk::Button::with_label("Inspect approvals");
    let approval_paths = paths.clone();
    let approval_window = window.clone();
    inspect_approvals.connect_clicked(move |_| {
        let detail = rotation::approval::Approvals::load(&approval_paths)
            .map(|approvals| {
                if approvals.entries.is_empty() {
                    "No manual rotation approvals recorded.".to_string()
                } else {
                    approvals
                        .entries
                        .values()
                        .map(|approval| {
                            format!(
                                "{}@{} · {} · {}",
                                approval.id,
                                approval.version,
                                approval.source,
                                approval.content_hash
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                }
            })
            .unwrap_or_else(|error| error.to_string());
        alert(&approval_window, "Rotation approvals", &detail);
    });
    outer.append(&inspect_approvals);

    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some("rice@version"));
    let manual = gtk::Button::with_label("Review manual rotation");
    let manual_paths = paths.clone();
    let manual_window = window.clone();
    let manual_sender = sender.clone();
    let manual_entry = entry.clone();
    manual.connect_clicked(move |_| {
        let spec = manual_entry.text().trim().to_string();
        let selected = rotation::executor::eligible_candidates_for_manual(&manual_paths)
            .ok()
            .and_then(|(config, candidates, state)| {
                rotation::executor::choose(&config, &candidates, &state)
            });
        let Some(candidate) = selected else {
            return alert(
                &manual_window,
                "Manual rotation unavailable",
                "Select a configured collection containing an eligible approved package.",
            );
        };
        let selected_spec = if spec.is_empty() {
            format!("{}@{}", candidate.id, candidate.version)
        } else {
            spec
        };
        let reviewed_fingerprint = match confirmation::manual_rotation_fingerprint(
            &manual_paths,
            &selected_spec,
        ) {
            Ok(fingerprint) => fingerprint,
            Err(error) => return alert(&manual_window, "Manual rotation unavailable", &error.to_string()),
        };
        confirm(
            &manual_window,
            "Confirm manual rotation",
            &format!("Apply exact package {selected_spec}? This is a manual transactional operation; scheduling remains disabled."),
            {
                let paths = manual_paths.clone();
                let sender = manual_sender.clone();
                move |answer| {
                    if answer == 1 {
                        worker::spawn_manual_rotation(
                            paths.clone(),
                            selected_spec.clone(),
                            reviewed_fingerprint.clone(),
                            sender.clone(),
                        );
                    }
                }
            },
        );
    });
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
    outer.append(&manual);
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
    rollback_token: &Rc<RefCell<Option<OperationToken>>>,
    preparing: &Rc<RefCell<bool>>,
) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 8);
    outer.set_margin_top(18);
    outer.set_margin_start(18);
    let create = gtk::Button::with_label("Create Backup");
    let c_sender = sender.clone();
    let c_paths = paths.clone();
    create.connect_clicked(move |_| {
        let _lock = match LibraryLock::acquire(&c_paths) {
            Ok(lock) => lock,
            Err(error) => {
                send(&c_sender, Msg::Error(error.to_string()));
                return;
            }
        };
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
    let r_token = rollback_token.clone();
    let r_preparing = preparing.clone();
    rollback.connect_clicked(move |_| {
        if *r_preparing.borrow() {
            return;
        }
        let token = OperationToken::new();
        *r_token.borrow_mut() = Some(token.clone());
        *r_preparing.borrow_mut() = true;
        worker::spawn_prepare_rollback(r_paths.clone(), r_context.clone(), token, r_sender.clone());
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

fn settings_page(
    prefs: &Rc<RefCell<GuiPrefs>>,
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);
    box_.set_margin_top(18);
    box_.set_margin_start(18);
    let label = gtk::Label::new(Some("Appearance"));
    label.add_css_class("title");
    let dark = gtk::CheckButton::with_label("Dark appearance");
    dark.set_active(prefs.borrow().theme == ThemePref::Dark);
    let settings_window = window.clone();
    let settings_prefs = prefs.clone();
    let settings_paths = paths.clone();
    dark.connect_toggled(move |button| {
        let theme = if button.is_active() {
            ThemePref::Dark
        } else {
            ThemePref::Light
        };
        settings_prefs.borrow_mut().theme = theme;
        settings_prefs.borrow().save(&settings_paths);
        if let Some(display) = gdk::Display::default() {
            gtk::Settings::for_display(&display).set_gtk_theme_name(Some(if button.is_active() {
                "Adwaita-dark"
            } else {
                "Adwaita"
            }));
        }
        settings_window.queue_draw();
    });
    box_.append(&label);
    box_.append(&dark);
    box_.append(&gtk::Label::new(Some(
        "Shortcuts: Ctrl+F Library, Ctrl+O Library import, Ctrl+R refresh, Ctrl+, Settings, Ctrl+Q quit, Escape cancels review.",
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
    let prefs = Rc::new(RefCell::new(prefs));
    apply_theme(&prefs.borrow());
    prefs.borrow().save(&paths);
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("RiceKit")
        .default_width(prefs.borrow().width)
        .default_height(prefs.borrow().height)
        .build();

    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    let (sender, receiver) = async_channel::unbounded::<Msg>();
    let context = worker::capture_session_context();

    // In-window review pages: modal dialogs proved unreliable when the
    // application carries an active compositor session. All consent flows
    // use ordinary, accessible GTK buttons inside the application window.
    // Reviews hold an immutable engine plan fingerprint. They are cleared on
    // cancel, confirm and result, so a stale card cannot authorize execution.
    let apply_state: Rc<RefCell<Option<ReviewedPlan>>> = Rc::new(RefCell::new(None));
    let rollback_state: Rc<RefCell<Option<ReviewedPlan>>> = Rc::new(RefCell::new(None));
    let apply_token: Rc<RefCell<Option<OperationToken>>> = Rc::new(RefCell::new(None));
    let rollback_token: Rc<RefCell<Option<OperationToken>>> = Rc::new(RefCell::new(None));
    let preparing: Rc<RefCell<bool>> = Rc::new(RefCell::new(false));
    let executing: Rc<RefCell<bool>> = Rc::new(RefCell::new(false));
    let preview_cancels: Rc<RefCell<Vec<Arc<AtomicBool>>>> = Rc::new(RefCell::new(Vec::new()));
    let suppress_page_change_cancel = Rc::new(Cell::new(false));
    let last_visible_page: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let cancel_previews: Rc<dyn Fn()> = Rc::new({
        let preview_cancels = preview_cancels.clone();
        move || {
            cancel_preview_tasks(&preview_cancels);
        }
    });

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
        let r_token = rollback_token.clone();
        let r_preparing = preparing.clone();
        rollback_from_result.connect_clicked(move |_| {
            if *r_preparing.borrow() {
                return;
            }
            let token = OperationToken::new();
            *r_token.borrow_mut() = Some(token.clone());
            *r_preparing.borrow_mut() = true;
            worker::spawn_prepare_rollback(paths.clone(), context.clone(), token, sender.clone());
        });
    }
    {
        let stack = stack.clone();
        let state = apply_state.clone();
        let token = apply_token.clone();
        let preparing = preparing.clone();
        apply_cancel.connect_clicked(move |_| {
            let reviewed = state.borrow_mut().take();
            if let Some(value) = &reviewed {
                if let Some(token) = token.borrow_mut().take() {
                    token.cancel();
                }
                worker::trace("USER_CANCELLED", &value.id, "cancelled", "apply review");
            }
            *preparing.borrow_mut() = false;
            stack.set_visible_child_name("library");
        });
    }
    {
        let stack = stack.clone();
        let paths = paths.clone();
        let sender = sender.clone();
        let state = apply_state.clone();
        let token = apply_token.clone();
        let executing = executing.clone();
        apply_confirm.connect_clicked(move |_| {
            if *executing.borrow() {
                return;
            }
            let reviewed = match state.borrow_mut().take() {
                Some(value) => value,
                None => return,
            };
            let _ = token.borrow_mut().take();
            let token = OperationToken::new();
            *executing.borrow_mut() = true;
            worker::trace("USER_CONFIRMED", &reviewed.id, "confirmed", &reviewed.spec);
            stack.set_visible_child_name("operation-result");
            worker::spawn_execute_apply(paths.clone(), reviewed, token, sender.clone());
        });
    }
    {
        let stack = stack.clone();
        let state = rollback_state.clone();
        let token = rollback_token.clone();
        let preparing = preparing.clone();
        rollback_cancel.connect_clicked(move |_| {
            let reviewed = state.borrow_mut().take();
            if let Some(value) = &reviewed {
                if let Some(token) = token.borrow_mut().take() {
                    token.cancel();
                }
                worker::trace("USER_CANCELLED", &value.id, "cancelled", "rollback review");
            }
            *preparing.borrow_mut() = false;
            stack.set_visible_child_name("overview");
        });
    }
    {
        let stack = stack.clone();
        let paths = paths.clone();
        let sender = sender.clone();
        let state = rollback_state.clone();
        let token = rollback_token.clone();
        let executing = executing.clone();
        rollback_confirm.connect_clicked(move |_| {
            if *executing.borrow() {
                return;
            }
            let reviewed = match state.borrow_mut().take() {
                Some(value) => value,
                None => return,
            };
            let _ = token.borrow_mut().take();
            let token = OperationToken::new();
            *executing.borrow_mut() = true;
            worker::trace("USER_CONFIRMED", &reviewed.id, "confirmed", "rollback");
            stack.set_visible_child_name("operation-result");
            worker::spawn_execute_rollback(paths.clone(), reviewed, token, sender.clone());
        });
    }
    {
        let window = window.clone();
        let detail = result_detail.clone();
        inspect.connect_clicked(move |_| {
            let dialog = gtk::AlertDialog::builder()
                .message("Operation Result")
                .detail(detail.label().as_str())
                .build();
            dialog.show(Some(&window));
        });
    }

    const DYNAMIC_PAGES: [&str; 11] = [
        "overview",
        "library",
        "discover",
        "rotation",
        "dependencies",
        "repositories",
        "trust",
        "history",
        "backups",
        "diagnostics",
        "settings",
    ];
    let refresh_pages: Rc<dyn Fn()> = Rc::new({
        let stack = stack.clone();
        let paths = paths.clone();
        let window = window.clone();
        let sender = sender.clone();
        let context = context.clone();
        let prefs = prefs.clone();
        let rollback_token = rollback_token.clone();
        let apply_token = apply_token.clone();
        let preparing = preparing.clone();
        let preview_cancels = preview_cancels.clone();
        let suppress_page_change_cancel = suppress_page_change_cancel.clone();
        let last_visible_page = last_visible_page.clone();
        let cancel_previews = cancel_previews.clone();
        move || {
            let visible = stack.visible_child_name().unwrap_or_default();
            suppress_page_change_cancel.set(true);
            cancel_previews();
            for id in DYNAMIC_PAGES {
                if let Some(child) = stack.child_by_name(id) {
                    stack.remove(&child);
                }
            }
            add_page(
                &stack,
                "overview",
                "Overview",
                overview_page(
                    &paths,
                    &window,
                    &sender,
                    &context,
                    &rollback_token,
                    &preparing,
                ),
            );
            add_page(
                &stack,
                "library",
                "Library",
                library_page(
                    &paths,
                    &window,
                    &sender,
                    &context,
                    &apply_token,
                    &preparing,
                    &preview_cancels,
                ),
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
                backups_page(
                    &paths,
                    &window,
                    &sender,
                    &context,
                    &rollback_token,
                    &preparing,
                ),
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
                settings_page(&prefs, &paths, &window),
            );
            if DYNAMIC_PAGES.contains(&visible.as_str()) {
                if let Some(page) = stack.child_by_name(&visible) {
                    stack.set_visible_child(&page);
                }
            }
            *last_visible_page.borrow_mut() = Some(visible.to_string());
            suppress_page_change_cancel.set(false);
        }
    });
    refresh_pages();

    let refresh_action = gtk::Button::with_label("Refresh");
    refresh_action.set_tooltip_text(Some("Refresh authoritative RiceKit state"));
    {
        let refresh_pages = refresh_pages.clone();
        refresh_action.connect_clicked(move |_| refresh_pages());
    }
    let navigation_bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    for (label, page_name) in [
        ("Open Overview", "overview"),
        ("Open Library", "library"),
        ("Open Trust", "trust"),
        ("Open Rotation", "rotation"),
        ("Open History", "history"),
        ("Open Backups", "backups"),
    ] {
        let button = gtk::Button::with_label(label);
        let stack = stack.clone();
        let page_name = page_name.to_string();
        button.connect_clicked(move |_| stack.set_visible_child_name(&page_name));
        navigation_bar.append(&button);
    }

    add_page(&stack, "apply-review", "Application Review", apply_review);
    add_page(
        &stack,
        "rollback-review",
        "Rollback Review",
        rollback_review,
    );
    add_page(&stack, "operation-result", "Operation Result", result_page);

    {
        let suppress_page_change_cancel = suppress_page_change_cancel.clone();
        let last_visible_page = last_visible_page.clone();
        let cancel_previews = cancel_previews.clone();
        stack.connect_visible_child_name_notify(move |stack| {
            if suppress_page_change_cancel.get() {
                return;
            }
            let current = stack.visible_child_name().map(|name| name.to_string());
            let previous = {
                let mut last_visible_page = last_visible_page.borrow_mut();
                std::mem::replace(&mut *last_visible_page, current.clone())
            };
            if previous.as_deref() == Some("library") && current.as_deref() != Some("library") {
                cancel_previews();
            }
        });
    }

    if let Some(page) = stack.child_by_name(&prefs.borrow().startup_page) {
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
    let refresh_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    refresh_bar.set_margin_start(8);
    refresh_bar.set_margin_top(6);
    refresh_bar.set_margin_bottom(6);
    refresh_bar.append(&refresh_action);
    refresh_bar.append(&navigation_bar);
    root.append(&refresh_bar);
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
    let refresh_pages_receiver = refresh_pages.clone();
    let preparing_receiver = preparing.clone();
    let executing_receiver = executing.clone();
    glib::spawn_future_local(async move {
        while let Ok(message) = receiver.recv().await {
            match message {
                Msg::Stage(text) => {
                    status_receiver.set_label(&format!("Working: {text}"));
                }
                Msg::Done(text) => status_receiver.set_label(&text),
                Msg::Error(text) => {
                    *preparing_receiver.borrow_mut() = false;
                    *executing_receiver.borrow_mut() = false;
                    status_receiver.set_label(&format!("Error: {text}"));
                    result_title_receiver.set_label("Operation failed");
                    result_detail_receiver.set_label(&text);
                    stack_receiver.set_visible_child_name("operation-result");
                }
                Msg::Refresh => {
                    refresh_pages_receiver();
                }
                Msg::PlanReady {
                    id,
                    title,
                    detail,
                    action,
                } => {
                    *preparing_receiver.borrow_mut() = false;
                    worker::trace("REVIEW_CREATED", &id, "created", &title);
                    match action {
                        PlanAction::Apply(review) => {
                            apply_title_receiver.set_label(&title);
                            apply_detail_receiver.set_label(&detail);
                            *apply_state_receiver.borrow_mut() = Some(review);
                            stack_receiver.set_visible_child_name("apply-review");
                        }
                        PlanAction::Rollback(review) => {
                            rollback_title_receiver.set_label(&title);
                            rollback_detail_receiver.set_label(&detail);
                            *rollback_state_receiver.borrow_mut() = Some(review);
                            stack_receiver.set_visible_child_name("rollback-review");
                        }
                    }
                    worker::trace("REVIEW_PRESENTED", &id, "presented", "in-window review");
                    status_receiver.set_label("Awaiting confirmation.");
                }
                Msg::OperationResult {
                    id,
                    title,
                    detail,
                    category,
                } => {
                    *preparing_receiver.borrow_mut() = false;
                    *executing_receiver.borrow_mut() = false;
                    *apply_state_receiver.borrow_mut() = None;
                    *rollback_state_receiver.borrow_mut() = None;
                    worker::trace("OPERATION_RESULT_PRESENTED", &id, "presented", &title);
                    let recommendation = match category {
                        ResultCategory::Success => "No further action is required.",
                        ResultCategory::Cancelled => {
                            "No files were modified; no further action is required."
                        }
                        ResultCategory::Failed => {
                            "Inspect Diagnostics, resolve the reported error and review a new plan."
                        }
                        ResultCategory::RolledBack => {
                            "The previous desktop was restored; review a new plan before retrying."
                        }
                        ResultCategory::Partial => {
                            "Inspect the transaction and continue with recovery."
                        }
                        ResultCategory::RecoveryRequired => {
                            "Open Overview and confirm recovery before making other changes."
                        }
                        ResultCategory::StalePlan => "Review the updated plan before continuing.",
                    };
                    let status_text = match category {
                        ResultCategory::Success => "SUCCESS",
                        ResultCategory::Cancelled => "CANCELLED",
                        ResultCategory::Failed => "FAILED",
                        ResultCategory::RolledBack => "ROLLED_BACK",
                        ResultCategory::Partial => "PARTIAL",
                        ResultCategory::RecoveryRequired => "RECOVERY_REQUIRED",
                        ResultCategory::StalePlan => "STALE_PLAN",
                    };
                    result_title_receiver.set_label(&title);
                    result_detail_receiver.set_label(&format!(
                        "{detail}\n\nStatus: {status_text}\nCorrelation ID: {id}\nRecommended next action: {recommendation}"
                    ));
                    stack_receiver.set_visible_child_name("operation-result");
                    status_receiver.set_label(&title);
                }
            }
        }
    });

    let key_controller = gtk::EventControllerKey::new();
    let app_weak = app.downgrade();
    let keys_stack = stack.clone();
    let keys_status = status.clone();
    let keys_refresh = refresh_pages.clone();
    let keys_apply_cancel = apply_cancel.clone();
    let keys_rollback_cancel = rollback_cancel.clone();
    key_controller.connect_key_pressed(move |_, key, _, modifier| {
        let control = modifier.contains(gdk::ModifierType::CONTROL_MASK);
        if control && key == gdk::Key::q {
            if let Some(app) = app_weak.upgrade() {
                app.quit();
            }
            return glib::Propagation::Stop;
        }
        if key == gdk::Key::Escape {
            match keys_stack.visible_child_name().as_deref() {
                Some("apply-review") => {
                    keys_apply_cancel.emit_clicked();
                    return glib::Propagation::Stop;
                }
                Some("rollback-review") => {
                    keys_rollback_cancel.emit_clicked();
                    return glib::Propagation::Stop;
                }
                _ => return glib::Propagation::Proceed,
            }
        }
        if !control {
            return glib::Propagation::Proceed;
        }
        match key {
            gdk::Key::f => {
                keys_stack.set_visible_child_name("library");
                keys_status.set_label("Library search is ready.");
                glib::Propagation::Stop
            }
            gdk::Key::o => {
                keys_stack.set_visible_child_name("library");
                keys_status.set_label("Use Import Rice on the Library page.");
                glib::Propagation::Stop
            }
            gdk::Key::r => {
                keys_refresh();
                keys_status.set_label("State refreshed.");
                glib::Propagation::Stop
            }
            gdk::Key::comma => {
                keys_stack.set_visible_child_name("settings");
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    window.add_controller(key_controller);

    let close_paths = paths.clone();
    let close_window = window.clone();
    let close_cancel_previews = cancel_previews.clone();
    window.connect_close_request(move |_| {
        let pending = transaction::pending(&close_paths).map(|items| items.len()).unwrap_or(0);
        if pending == 0 {
            close_cancel_previews();
            return glib::Propagation::Proceed;
        }
        let dialog = gtk::AlertDialog::builder()
            .message("Unfinished desktop operation")
            .detail(format!(
                "RiceKit has {pending} unfinished transaction(s). Finish graphical recovery before closing the window. No background daemon was started."
            ))
            .build();
        dialog.show(Some(&close_window));
        glib::Propagation::Stop
    });

    window.set_visible(true);
}

#[cfg(test)]
mod tests {
    use super::{cancel_preview_tasks, preview_request_is_current, PreviewRequestKey};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{atomic::AtomicBool, Arc};

    #[test]
    fn leaving_a_page_cancels_all_preview_workers() {
        let first = Arc::new(AtomicBool::new(false));
        let second = Arc::new(AtomicBool::new(false));
        let preview_cancels = Rc::new(RefCell::new(vec![first.clone(), second.clone()]));

        cancel_preview_tasks(&preview_cancels);

        assert!(first.load(std::sync::atomic::Ordering::SeqCst));
        assert!(second.load(std::sync::atomic::Ordering::SeqCst));
        assert!(preview_cancels.borrow().is_empty());
    }

    #[test]
    fn stale_recycled_preview_generation_is_rejected() {
        let first = PreviewRequestKey {
            package: "demo@1.0.0:sha256:first".into(),
            generation: 1,
        };
        let second = PreviewRequestKey {
            package: "demo@2.0.0:sha256:second".into(),
            generation: 2,
        };

        assert!(preview_request_is_current(Some(&first), &first));
        assert!(!preview_request_is_current(Some(&second), &first));
        assert!(!preview_request_is_current(None, &first));
    }
}
