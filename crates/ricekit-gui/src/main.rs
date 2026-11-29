// SPDX-License-Identifier: GPL-3.0-or-later
//! RiceKit native GTK4 application entry point.

mod app;
mod prefs;
mod worker;

use gtk::prelude::*;
use gtk4 as gtk;
use ricekit::system::filesystem::RicekitPaths;

fn main() {
    let application = gtk::Application::builder()
        .application_id("org.ricekit.RiceKit")
        .build();

    application.connect_activate(|app| {
        let paths = RicekitPaths::from_env();
        let _ = paths.ensure_all();
        let prefs = prefs::GuiPrefs::load(&paths);
        app::build_ui(app, paths, prefs);
    });

    application.run();
}
