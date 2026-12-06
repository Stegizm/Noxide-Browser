use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::config;
use crate::window::{self, Browser};

pub fn run() -> glib::ExitCode {
    let mut flags = gio::ApplicationFlags::HANDLES_OPEN;
    if std::env::var("NOXIDE_NON_UNIQUE").is_ok() {
        flags |= gio::ApplicationFlags::NON_UNIQUE;
    }
    let app_id = std::env::var("NOXIDE_APP_ID").unwrap_or_else(|_| config::APP_ID.to_string());
    let app = adw::Application::builder()
        .application_id(&app_id)
        .flags(flags)
        .build();

    let windows: Rc<RefCell<Vec<Browser>>> = Rc::new(RefCell::new(Vec::new()));

    app.connect_startup(|_app| {
        install_css();
        gtk::Window::set_default_icon_name(config::APP_ID);
    });

    {
        let windows = windows.clone();
        app.connect_activate(move |app| {
            let existing = windows
                .borrow()
                .iter()
                .rev()
                .find(|b| b.window().is_visible())
                .cloned();
            if let Some(browser) = existing {
                if std::env::var_os("NOXIDE_DEBUG").is_some() {
                    eprintln!("[noxide] activate -> mevcut pencere one alindi");
                }
                browser.present();
                return;
            }
            if std::env::var_os("NOXIDE_DEBUG").is_some() {
                eprintln!("[noxide] activate -> yeni pencere");
            }
            let browser = spawn_window(app, &windows, false, None);
            if std::env::var_os("NOXIDE_NO_RESTORE").is_none() {
                browser.restore_session();
            }
            browser.show_whatsnew_if_updated();
            if std::env::var_os("NOXIDE_OPEN_PRIVATE").is_some() {
                spawn_window(app, &windows, true, None);
            }
        });
    }

    {
        let windows = windows.clone();
        app.connect_open(move |app, files, _hint| {
            let uris: Vec<String> = files
                .iter()
                .map(|f| f.uri().to_string())
                .filter(|u| !u.is_empty())
                .collect();
            if uris.is_empty() {
                return;
            }
            if std::env::var_os("NOXIDE_DEBUG").is_some() {
                eprintln!("[noxide] open -> {uris:?}");
            }

            let existing = windows
                .borrow()
                .iter()
                .rev()
                .find(|b| b.window().is_visible())
                .cloned();

            match existing {
                Some(browser) => {
                    for uri in &uris {
                        browser.open_uri(uri);
                    }
                    browser.present();
                }
                None => {
                    let browser = spawn_window(app, &windows, false, Some(uris[0].clone()));
                    for uri in uris.iter().skip(1) {
                        browser.open_uri(uri);
                    }
                }
            }
        });
    }

    let private_action = gio::SimpleAction::new("private-window", None);
    {
        let app = app.clone();
        let windows = windows.clone();
        private_action.connect_activate(move |_, _| {
            spawn_window(&app, &windows, true, None);
        });
    }
    app.add_action(&private_action);
    app.set_accels_for_action("app.private-window", &["<Ctrl><Shift>p"]);

    app.run()
}

fn spawn_window(
    app: &adw::Application,
    windows: &Rc<RefCell<Vec<Browser>>>,
    private: bool,
    initial_uri: Option<String>,
) -> Browser {
    let browser = if private {
        window::build_private(app)
    } else {
        window::build(app)
    };

    let id = browser.id();
    let win = browser.window();
    {
        let windows = windows.clone();
        win.connect_close_request(move |_| {
            windows.borrow_mut().retain(|b| b.id() != id);
            glib::Propagation::Proceed
        });
    }

    if let Some(uri) = initial_uri {
        browser.open_uri(&uri);
    }

    windows.borrow_mut().push(browser.clone());
    browser.present();
    browser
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