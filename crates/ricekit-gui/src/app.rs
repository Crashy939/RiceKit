// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK4 application shell and pages.

use async_channel::Sender;
use gdk4 as gdk;
use gtk::prelude::*;
use gtk4 as gtk;
use ricekit::core::{backup, transaction};
use ricekit::library::{query::Filters, Library};
use ricekit::remote::Remote;
use ricekit::rotation;
use ricekit::system::filesystem::RicekitPaths;

use crate::prefs::{GuiPrefs, ThemePref};
use crate::worker::{self, Msg};

const CSS: &str = "
window { background: #111318; color: #F4F4F5; }
.stacksidebar { background: #171920; border-right: 1px solid #353843; }
.card { background: #1C1F27; border: 1px solid #353843; border-radius: 10px; padding: 14px; margin: 6px; }
.title { font-weight: 700; font-size: 18px; }
.muted { color: #A1A1AA; }
.status { border-top: 1px solid #353843; padding: 8px; }
button.suggested { background: #A78BFA; color: #111318; }
";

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
        let settings = gtk::Settings::for_display(&display);
        settings.set_gtk_theme_name(theme_name);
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

fn overview_page(paths: &RicekitPaths, sender: &Sender<Msg>) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 12);
    box_.set_margin_top(18);
    box_.set_margin_bottom(18);
    box_.set_margin_start(18);
    box_.set_margin_end(18);

    let current = worker::snapshot_status(paths);
    box_.append(&card("Workspace", &current));

    let library = Library::open(paths);
    let count = library
        .list(&Filters::default())
        .map(|items| items.len())
        .unwrap_or(0);
    box_.append(&card("Library", &format!("{count} imported package(s)")));

    let rotation = rotation::config::RotationConfig::load(paths)
        .map(|config| {
            format!(
                "Enabled: {}; collection: {}",
                config.rotation.enabled, config.rotation.collection
            )
        })
        .unwrap_or_else(|error| error.to_string());
    box_.append(&card("Rotation", &rotation));

    let pending = worker::pending_transactions(paths);
    if pending > 0 {
        box_.append(&card(
            "Recovery required",
            &format!("{pending} pending core transaction(s)"),
        ));
    }
    let backups = worker::backup_count(paths);
    box_.append(&card("Backups", &format!("{backups} backup(s) available")));

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let browse = gtk::Button::with_label("Browse Library");
    let doctor = gtk::Button::with_label("Open Diagnostics");
    let doctor_sender = sender.clone();
    let doctor_paths = paths.clone();
    doctor.connect_clicked(move |_| {
        worker::spawn_diagnostics(doctor_paths.clone(), doctor_sender.clone());
    });
    actions.append(&browse);
    actions.append(&doctor);
    box_.append(&actions);
    box_.upcast()
}

fn library_page(
    paths: &RicekitPaths,
    window: &gtk::ApplicationWindow,
    sender: &Sender<Msg>,
) -> gtk::Widget {
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.set_margin_top(18);
    outer.set_margin_bottom(18);
    outer.set_margin_start(18);
    outer.set_margin_end(18);

    let search = gtk::SearchEntry::new();
    let flow = gtk::FlowBox::new();
    flow.set_max_children_per_line(4);
    flow.set_selection_mode(gtk::SelectionMode::None);

    let library = Library::open(paths);
    let records = library.list(&Filters::default()).unwrap_or_default();
    for record in records {
        let card_box = card(
            &format!("{} {}", record.name, record.version),
            &format!("{} · {} components", record.author, record.components),
        );
        let picture = gtk::Picture::new();
        let root = paths.data_dir().join("library").join(&record.relative_path);
        let preview_path = root.join("preview.webp");
        if preview_path.is_file() {
            picture.set_file(Some(&gio::File::for_path(preview_path)));
        }
        picture.set_height_request(96);
        card_box.prepend(&picture);

        let spec = format!("{}@{}", record.id, record.version);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let verify = gtk::Button::with_label("Verify");
        let verify_spec = spec.clone();
        let verify_sender = sender.clone();
        let verify_paths = paths.clone();
        verify.connect_clicked(move |_| {
            worker::spawn_verify(
                verify_paths.clone(),
                verify_spec.clone(),
                verify_sender.clone(),
            );
        });
        let details = gtk::Button::with_label("Details");
        let detail_paths = paths.clone();
        let detail_spec = spec.clone();
        let detail_window = window.clone();
        details.connect_clicked(move |_| {
            details_dialog(&detail_window, &detail_paths, &detail_spec);
        });
        let apply = gtk::Button::with_label("Apply");
        let apply_spec = spec.clone();
        let apply_sender = sender.clone();
        let apply_paths = paths.clone();
        let apply_window = window.clone();
        apply.connect_clicked(move |_| {
            let confirm = gtk::AlertDialog::builder()
                .message(format!("Apply {apply_spec}?"))
                .detail("This operation will modify your desktop configuration. A backup will be created first.")
                .buttons(["Cancel", "Apply Rice"])
                .default_button(1)
                .cancel_button(0)
                .build();
            let sender = apply_sender.clone();
            let paths = apply_paths.clone();
            let spec = apply_spec.clone();
            confirm.choose(Some(&apply_window), gio::Cancellable::NONE, move |result: Result<i32, glib::Error>| {
                if result.map(|value| value == 1).unwrap_or(false) {
                    worker::spawn_apply(paths.clone(), spec.clone(), sender.clone());
                }
            });
        });
        actions.append(&verify);
        actions.append(&details);
        actions.append(&apply);
        card_box.append(&actions);
        flow.append(&card_box);
    }

    let import = gtk::Button::with_label("Import Rice");
    let dialog_paths = paths.clone();
    let dialog_window = window.clone();
    let dialog_sender = sender.clone();
    import.connect_clicked(move |_| {
        let dialog_sender = dialog_sender.clone();
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Select a rice directory");
        let paths = dialog_paths.clone();
        dialog.select_folder(
            Some(&dialog_window),
            gio::Cancellable::NONE,
            move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        let child = gtk::Box::new(gtk::Orientation::Vertical, 8);
                        child.append(&gtk::Label::new(Some(&format!(
                            "Selected: {}",
                            path.display()
                        ))));
                        let win = gtk::Window::builder()
                            .title("Import preview")
                            .default_width(420)
                            .default_height(220)
                            .build();
                        win.set_child(Some(&child));
                        win.set_visible(true);
                        let import_sender = dialog_sender.clone();
                        worker::spawn_import(paths.clone(), path, import_sender);
                    }
                }
            },
        );
    });

    outer.append(&search);
    outer.append(&flow);
    outer.append(&import);
    outer.upcast()
}

fn simple_page(title: &str, text: &str) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);
    box_.set_margin_top(18);
    box_.set_margin_start(18);
    let label = gtk::Label::new(Some(title));
    label.add_css_class("title");
    label.set_xalign(0.0);
    let detail = gtk::Label::new(Some(text));
    detail.set_xalign(0.0);
    detail.set_wrap(true);
    box_.append(&label);
    box_.append(&detail);
    box_.upcast()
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
    box_.append(&gtk::Label::new(Some(
        "Diagnostics results appear in the status bar.",
    )));
    box_.upcast()
}

fn repositories_page(paths: &RicekitPaths) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);
    box_.set_margin_top(18);
    box_.set_margin_start(18);
    let remote = Remote::open(paths);
    let repos = remote
        .repositories()
        .map(|r| r.repositories)
        .unwrap_or_default();
    if repos.is_empty() {
        box_.append(&gtk::Label::new(Some("No repositories configured.")));
    }
    for repo in repos {
        box_.append(&card(
            &repo.id,
            &format!("{} · enabled={}", repo.url, repo.enabled),
        ));
    }
    box_.upcast()
}

fn history_page(paths: &RicekitPaths) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);
    box_.set_margin_top(18);
    box_.set_margin_start(18);
    let transactions = transaction::list(paths).unwrap_or_default();
    if transactions.is_empty() {
        box_.append(&gtk::Label::new(Some("No transactions recorded.")));
    }
    for tx in transactions.into_iter().rev().take(25) {
        box_.append(&card(
            &format!("{} {:?}", tx.id, tx.phase),
            tx.operation.as_str(),
        ));
    }
    box_.upcast()
}

fn backups_page(paths: &RicekitPaths) -> gtk::Widget {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);
    box_.set_margin_top(18);
    box_.set_margin_start(18);
    let backups = backup::list_backups(paths).unwrap_or_default();
    if backups.is_empty() {
        box_.append(&gtk::Label::new(Some("No backups found.")));
    }
    for record in backups {
        box_.append(&card(
            &record.id,
            &format!("{} file(s)", record.metadata.files.len()),
        ));
    }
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
            Some("Adwaita-dark")
        } else {
            Some("Adwaita")
        };
        if let Some(display) = gdk::Display::default() {
            gtk::Settings::for_display(&display).set_gtk_theme_name(name);
        }
        settings_window.queue_draw();
    });
    box_.append(&label);
    box_.append(&dark);
    box_.append(&gtk::Label::new(Some(
        "Build capabilities are reported by the shared engine; settings cannot enable them.",
    )));
    box_.upcast()
}

fn details_dialog(window: &gtk::ApplicationWindow, paths: &RicekitPaths, spec: &str) {
    let library = Library::open(paths);
    let text = match library.info(spec) {
        Ok((resolved, manifest)) => format!(
            "{} {} by {}\nLicense: {}\nTags: {}\nComponents: {}\nIntegrity manifest: {}\nValidation limitation: a valid manifest does not guarantee safe configuration code.",
            manifest.rice.name, manifest.rice.version, manifest.rice.author,
            manifest.rice.license, manifest.rice.tags.join(", "),
            manifest.components.applications().len(),
            resolved.root.join("ricekit-integrity.toml").is_file()
        ),
        Err(error) => error.to_string(),
    };
    let dialog = gtk::AlertDialog::builder()
        .message("Rice details")
        .detail(text)
        .build();
    dialog.show(Some(window));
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

    add_page(
        &stack,
        "overview",
        "Overview",
        overview_page(&paths, &sender),
    );
    add_page(
        &stack,
        "library",
        "Library",
        library_page(&paths, &window, &sender),
    );
    add_page(&stack, "discover", "Discover", simple_page("Discover", "Browse cached catalogs from configured repositories. No repository is trusted automatically."));
    add_page(
        &stack,
        "rotation",
        "Rotation",
        simple_page(
            "Rotation",
            "Collections, approvals and schedules are managed by the shared rotation engine.",
        ),
    );
    add_page(&stack, "dependencies", "Dependencies", simple_page("Dependencies", "Dependency inspection uses the shared resolver. Privileged installation is unavailable in ordinary builds."));
    add_page(
        &stack,
        "repositories",
        "Repositories",
        repositories_page(&paths),
    );
    add_page(&stack, "history", "History", history_page(&paths));
    add_page(&stack, "backups", "Backups", backups_page(&paths));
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
    glib::spawn_future_local(async move {
        while let Ok(message) = receiver.recv().await {
            match message {
                Msg::Stage(text) => status_receiver.set_label(&format!("Working: {text}")),
                Msg::Done(text) => status_receiver.set_label(&text),
                Msg::Error(text) => status_receiver.set_label(&format!("Error: {text}")),
            }
        }
    });

    let about = gtk::Button::with_label("About");
    let about_window = window.clone();
    about.connect_clicked(move |_| about_dialog(&about_window));

    window.set_visible(true);
}
