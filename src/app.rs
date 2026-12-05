use adw::prelude::*;

use crate::config;
use crate::window;

pub fn run() -> glib::ExitCode {
    let mut flags = gio::ApplicationFlags::empty();
    if std::env::var("NOXIDE_NON_UNIQUE").is_ok() {
        flags |= gio::ApplicationFlags::NON_UNIQUE;
    }
    let app = adw::Application::builder()
        .application_id(config::APP_ID)
        .flags(flags)
        .build();

    app.connect_startup(|_app| {
        install_css();
        gtk::Window::set_default_icon_name(config::APP_ID);
    });

    app.connect_activate(|app| {
        window::build(app).present();
        if std::env::var("NOXIDE_OPEN_PRIVATE").is_ok() {
            window::build_private(app).present();
        }
    });

    let private_action = gio::SimpleAction::new("private-window", None);
    {
        let app = app.clone();
        private_action.connect_activate(move |_, _| {
            window::build_private(&app).present();
        });
    }
    app.add_action(&private_action);
    app.set_accels_for_action("app.private-window", &["<Ctrl><Shift>p"]);

    app.run()
}

fn install_css() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_data(config::CSS);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}