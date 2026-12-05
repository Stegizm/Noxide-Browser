use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{
    Box as GtkBox, Button, Entry, Image, Label, ListBox, Orientation, PolicyType, Popover,
    ProgressBar, ScrolledWindow, Separator, Stack, WindowControls, WindowHandle,
};
use webkit6::prelude::*;
use webkit6::{Download, NetworkSession};

use crate::address_bar;
use crate::config;
use crate::newtab;
use crate::storage::{self, Db};
use crate::tab::Tab;

pub fn build(app: &adw::Application) -> adw::ApplicationWindow {
    newtab::register_scheme();
    Browser::new(app, false).window
}

pub fn build_private(app: &adw::Application) -> adw::ApplicationWindow {
    newtab::register_scheme();
    Browser::new(app, true).window
}

struct TabEntry {
    webview: webkit6::WebView,
    container: GtkBox,
}

#[derive(Clone)]
struct Browser {
    window: adw::ApplicationWindow,
    stack: Stack,
    tab_strip: GtkBox,
    back: Button,
    forward: Button,
    reload: Button,
    address: Entry,
    star: Button,
    menu: gtk::MenuButton,
    downloads_box: GtkBox,
    downloads_hooked: Rc<Cell<bool>>,
    bookmarks_bar: GtkBox,
    private: bool,
    session: Option<NetworkSession>,
    db: Db,
    tabs: Rc<RefCell<Vec<TabEntry>>>,
}

impl Browser {
    fn new(app: &adw::Application, private: bool) -> Self {
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(config::APP_NAME)
            .default_width(1280)
            .default_height(800)
            .build();

        let session = if private {
            Some(NetworkSession::new_ephemeral())
        } else {
            None
        };

        // ── Sekme şeridi + pencere kontrolleri (özel başlık çubuğu) ────
        let tab_strip = GtkBox::new(Orientation::Horizontal, 4);
        tab_strip.add_css_class("tab-strip");

        let scroller = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::External)
            .vscrollbar_policy(PolicyType::Never)
            .propagate_natural_height(true)
            .hexpand(true)
            .build();
        scroller.set_child(Some(&tab_strip));

        let new_tab_btn = Button::from_icon_name("tab-new-symbolic");
        new_tab_btn.add_css_class("flat");
        new_tab_btn.set_tooltip_text(Some("Yeni sekme"));

        let tab_inner = GtkBox::new(Orientation::Horizontal, 4);
        tab_inner.append(&scroller);
        tab_inner.append(&new_tab_btn);

        let handle = WindowHandle::new();
        handle.set_child(Some(&tab_inner));
        handle.set_hexpand(true);

        let window_controls = WindowControls::new(gtk::PackType::End);

        let tab_bar = GtkBox::new(Orientation::Horizontal, 0);
        tab_bar.add_css_class("tab-bar");
        tab_bar.append(&handle);
        tab_bar.append(&window_controls);

        // ── Araç çubuğu ───────────────────────────────────────────────
        let toolbar = GtkBox::new(Orientation::Horizontal, 6);
        toolbar.add_css_class("nox-toolbar");

        let back = toolbar_button("go-previous-symbolic", "Geri");
        let forward = toolbar_button("go-next-symbolic", "İleri");
        let reload = toolbar_button("view-refresh-symbolic", "Yenile");

        let address = Entry::builder()
            .hexpand(true)
            .placeholder_text("Arama yap veya adres gir")
            .build();
        address.add_css_class("nox-address");
        address.set_activates_default(false);

        let star = toolbar_button("non-starred-symbolic", "Yer imlerine ekle");

        let downloads_button = gtk::MenuButton::new();
        downloads_button.set_icon_name("folder-download-symbolic");
        downloads_button.set_tooltip_text(Some("İndirmeler"));
        downloads_button.add_css_class("flat");
        downloads_button.add_css_class("circular");
        let downloads_box = GtkBox::new(Orientation::Vertical, 0);
        let downloads_scroller = ScrolledWindow::builder()
            .min_content_width(340)
            .min_content_height(120)
            .max_content_height(420)
            .child(&downloads_box)
            .build();
        let downloads_popover = Popover::new();
        downloads_popover.set_child(Some(&downloads_scroller));
        downloads_button.set_popover(Some(&downloads_popover));

        let menu = gtk::MenuButton::new();
        menu.set_icon_name("open-menu-symbolic");
        menu.set_tooltip_text(Some("Menü"));
        menu.add_css_class("flat");
        menu.add_css_class("circular");

        toolbar.append(&back);
        toolbar.append(&forward);
        toolbar.append(&reload);
        toolbar.append(&address);
        toolbar.append(&downloads_button);
        toolbar.append(&star);
        toolbar.append(&menu);

        if private {
            let badge = Label::new(Some("Gizli"));
            badge.add_css_class("private-badge");
            badge.set_tooltip_text(Some("Gizli pencere: geçmiş ve çerezler kaydedilmez"));
            toolbar.prepend(&badge);
        }

        // ── Yer imi çubuğu ────────────────────────────────────────────
        let bookmarks = GtkBox::new(Orientation::Horizontal, 8);
        bookmarks.add_css_class("bookmarks-bar");

        // ── İçerik yığını ─────────────────────────────────────────────
        let stack = Stack::builder()
            .vexpand(true)
            .hexpand(true)
            .transition_type(gtk::StackTransitionType::None)
            .build();

        let root = GtkBox::new(Orientation::Vertical, 0);
        root.append(&tab_bar);
        root.append(&toolbar);
        root.append(&bookmarks);
        root.append(&stack);
        window.set_content(Some(&root));

        let db = storage::open();
        storage::seed_defaults(&db);

        let ui = Browser {
            window,
            stack,
            tab_strip,
            back,
            forward,
            reload,
            address,
            star,
            menu,
            downloads_box,
            downloads_hooked: Rc::new(Cell::new(false)),
            bookmarks_bar: bookmarks.clone(),
            private,
            session,
            db,
            tabs: Rc::new(RefCell::new(Vec::new())),
        };

        ui.wire_toolbar(&new_tab_btn);
        ui.wire_star();
        ui.wire_menu();
        ui.install_actions();
        ui.refresh_bookmarks_bar();
        let start_uri = std::env::var("NOXIDE_START_URL")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| config::NEWTAB_URI.to_string());
        ui.add_tab(&start_uri);
        ui.address.grab_focus();
        ui
    }

    fn wire_toolbar(&self, new_tab_btn: &Button) {
        {
            let ui = self.clone();
            self.back.connect_clicked(move |_| {
                if let Some(wv) = ui.current_webview() {
                    if wv.can_go_back() {
                        wv.go_back();
                    }
                }
            });
        }
        {
            let ui = self.clone();
            self.forward.connect_clicked(move |_| {
                if let Some(wv) = ui.current_webview() {
                    if wv.can_go_forward() {
                        wv.go_forward();
                    }
                }
            });
        }
        {
            let ui = self.clone();
            self.reload.connect_clicked(move |_| {
                if let Some(wv) = ui.current_webview() {
                    if wv.is_loading() {
                        wv.stop_loading();
                    } else {
                        wv.reload();
                    }
                }
            });
        }
        {
            let ui = self.clone();
            self.address.connect_activate(move |entry| {
                if let Some(url) = address_bar::normalize(entry.text().as_str()) {
                    entry.set_text("");
                    if let Some(wv) = ui.current_webview() {
                        wv.load_uri(&url);
                        wv.grab_focus();
                    }
                }
            });
        }
        {
            let ui = self.clone();
            new_tab_btn.connect_clicked(move |_| {
                ui.add_tab(config::NEWTAB_URI);
            });
        }

        self.back.set_sensitive(false);
        self.forward.set_sensitive(false);
    }

    fn wire_star(&self) {
        let ui = self.clone();
        self.star.connect_clicked(move |_| ui.toggle_bookmark());
    }

    fn wire_menu(&self) {
        let popover = Popover::new();
        popover.add_css_class("menu");
        let list = GtkBox::new(Orientation::Vertical, 2);
        list.set_margin_top(6);
        list.set_margin_bottom(6);
        list.set_margin_start(6);
        list.set_margin_end(6);

        let new_tab = menu_button("Yeni Sekme", "tab-new-symbolic");
        {
            let ui = self.clone();
            let pop = popover.clone();
            new_tab.connect_clicked(move |_| {
                pop.popdown();
                ui.add_tab(config::NEWTAB_URI);
            });
        }
        list.append(&new_tab);

        let focus = menu_button("Adres çubuğuna git", "edit-find-symbolic");
        {
            let ui = self.clone();
            let pop = popover.clone();
            focus.connect_clicked(move |_| {
                pop.popdown();
                ui.address.grab_focus();
                ui.address.select_region(0, -1);
            });
        }
        list.append(&focus);

        let private = menu_button("Yeni Gizli Pencere", "window-new-symbolic");
        {
            let pop = popover.clone();
            let window = self.window.clone();
            private.connect_clicked(move |_| {
                pop.popdown();
                if let Some(app) = window
                    .application()
                    .and_then(|a| a.downcast::<adw::Application>().ok())
                {
                    crate::window::build_private(&app).present();
                }
            });
        }
        list.append(&private);

        let history = menu_button("Geçmiş", "document-open-recent-symbolic");
        {
            let ui = self.clone();
            let pop = popover.clone();
            history.connect_clicked(move |_| {
                pop.popdown();
                ui.show_history();
            });
        }
        list.append(&history);

        let clear = menu_button("Geçmişi temizle", "edit-clear-all-symbolic");
        {
            let ui = self.clone();
            let pop = popover.clone();
            clear.connect_clicked(move |_| {
                pop.popdown();
                storage::clear_history(&ui.db);
            });
        }
        list.append(&clear);

        list.append(&Separator::new(Orientation::Horizontal));

        let quit = menu_button("Çıkış", "application-exit-symbolic");
        {
            let window = self.window.clone();
            let pop = popover.clone();
            quit.connect_clicked(move |_| {
                pop.popdown();
                window.close();
            });
        }
        list.append(&quit);

        popover.set_child(Some(&list));
        self.menu.set_popover(Some(&popover));
    }

    fn hook_downloads(&self, session: &NetworkSession) {
        if self.downloads_hooked.replace(true) {
            return;
        }
        let ui = self.clone();
        session.connect_download_started(move |_session, download| {
            ui.add_download_row(download);
        });
    }

    fn add_download_row(&self, download: &Download) {
        let name = download
            .response()
            .and_then(|r| r.suggested_filename())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "indirme".to_string());
        let destination = unique_download_path(&name);

        let row = GtkBox::new(Orientation::Vertical, 4);
        row.set_margin_top(8);
        row.set_margin_bottom(8);
        row.set_margin_start(12);
        row.set_margin_end(12);

        let name_label = Label::new(Some(&name));
        name_label.set_halign(gtk::Align::Start);
        name_label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);

        let status = Label::new(Some("Başlıyor…"));
        status.add_css_class("dim-label");
        status.set_halign(gtk::Align::Start);

        let bar = ProgressBar::new();
        bar.set_fraction(0.0);

        row.append(&name_label);
        row.append(&status);
        row.append(&bar);
        self.downloads_box.append(&row);

        download.set_allow_overwrite(false);
        {
            let destination = destination.clone();
            download.connect_decide_destination(move |d, _suggested| {
                d.set_destination(&destination.to_string_lossy());
                true
            });
        }
        {
            let bar = bar.clone();
            let status = status.clone();
            download.connect_estimated_progress_notify(move |d| {
                let progress = d.estimated_progress();
                bar.set_fraction(progress.clamp(0.0, 1.0));
                status.set_text(&format!("{:.0}%", progress * 100.0));
            });
        }
        {
            let status = status.clone();
            download.connect_finished(move |d| {
                if let Some(dest) = d.destination() {
                    status.set_text(&format!("Tamamlandı: {dest}"));
                } else {
                    status.set_text("Tamamlandı");
                }
            });
        }
        {
            let status = status.clone();
            download.connect_failed(move |_d, error| {
                status.set_text(&format!("Hata: {}", error.message()));
            });
        }
    }

    fn refresh_bookmarks_bar(&self) {
        while let Some(child) = self.bookmarks_bar.first_child() {
            self.bookmarks_bar.remove(&child);
        }
        for bookmark in storage::list_bookmarks(&self.db) {
            let label = if bookmark.title.is_empty() {
                bookmark.url.clone()
            } else {
                bookmark.title.clone()
            };
            let b = Button::with_label(&label);
            b.add_css_class("flat");
            b.set_tooltip_text(Some(&bookmark.url));
            let ui = self.clone();
            let url = bookmark.url.clone();
            b.connect_clicked(move |_| {
                if let Some(wv) = ui.current_webview() {
                    wv.load_uri(&url);
                } else {
                    ui.add_tab(&url);
                }
            });
            self.bookmarks_bar.append(&b);
        }
    }

    fn sync_star(&self) {
        let url = self.current_webview().and_then(|wv| wv.uri());
        let bookmarked = url
            .as_ref()
            .map(|u| storage::is_bookmarked(&self.db, u.as_str()))
            .unwrap_or(false);
        if bookmarked {
            self.star.set_icon_name("starred-symbolic");
            self.star.set_tooltip_text(Some("Yer iminden çıkar"));
        } else {
            self.star.set_icon_name("non-starred-symbolic");
            self.star.set_tooltip_text(Some("Yer imlerine ekle"));
        }
    }

    fn toggle_bookmark(&self) {
        let Some(wv) = self.current_webview() else {
            return;
        };
        let Some(url) = wv.uri() else {
            return;
        };
        if storage::is_bookmarked(&self.db, url.as_str()) {
            storage::remove_bookmark(&self.db, url.as_str());
        } else {
            storage::add_bookmark(&self.db, url.as_str(), wv.title().as_deref());
        }
        self.sync_star();
        self.refresh_bookmarks_bar();
    }

    fn show_history(&self) {
        let mut builder = adw::Window::builder()
            .title("Geçmiş")
            .default_width(560)
            .default_height(600);
        if let Some(app) = self.window.application() {
            builder = builder.application(&app);
        }
        let window = builder.build();
        window.set_transient_for(Some(&self.window));

        let list = ListBox::new();
        list.add_css_class("boxed-list");
        let mut urls: Vec<String> = Vec::new();

        for entry in storage::recent_history(&self.db, 200) {
            let row = gtk::ListBoxRow::new();
            let label = if entry.title.is_empty() {
                entry.url.clone()
            } else {
                entry.title.clone()
            };
            let content = GtkBox::new(Orientation::Vertical, 2);
            content.set_margin_top(8);
            content.set_margin_bottom(8);
            content.set_margin_start(12);
            content.set_margin_end(12);
            let title = Label::new(Some(&label));
            title.set_halign(gtk::Align::Start);
            let url = Label::new(Some(&entry.url));
            url.add_css_class("dim-label");
            url.set_halign(gtk::Align::Start);
            url.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            content.append(&title);
            content.append(&url);
            row.set_child(Some(&content));
            list.append(&row);
            urls.push(entry.url);
        }

        {
            let ui = self.clone();
            let win = window.clone();
            let urls = Rc::new(urls);
            list.connect_row_activated(move |_, row| {
                if let Some(url) = urls.get(row.index().max(0) as usize) {
                    if let Some(wv) = ui.current_webview() {
                        wv.load_uri(url);
                    }
                }
                win.close();
            });
        }

        let scroller = ScrolledWindow::builder().vexpand(true).child(&list).build();
        let root = GtkBox::new(Orientation::Vertical, 0);
        root.append(&adw::HeaderBar::new());
        root.append(&scroller);
        window.set_content(Some(&root));
        window.present();
    }

    fn current_webview(&self) -> Option<webkit6::WebView> {
        self.stack
            .visible_child()
            .and_then(|w| w.downcast::<webkit6::WebView>().ok())
    }

    fn index_of(&self, wv: &webkit6::WebView) -> Option<usize> {
        self.tabs.borrow().iter().position(|t| &t.webview == wv)
    }

    fn is_current(&self, wv: &webkit6::WebView) -> bool {
        self.current_webview()
            .map(|c| &c == wv)
            .unwrap_or(false)
    }

    fn add_tab(&self, uri: &str) -> webkit6::WebView {
        let tab = Tab::new(self.session.as_ref());
        let webview = tab.webview.clone();

        if let Some(session) = webview.network_session() {
            self.hook_downloads(&session);
        }

        let page_name = format!("tab-{}", self.tabs.borrow().len());
        self.stack.add_named(&webview, Some(&page_name));

        let container = GtkBox::new(Orientation::Horizontal, 6);
        container.add_css_class("tab");

        let favicon = Image::from_icon_name("web-browser-symbolic");
        favicon.set_pixel_size(16);

        let title_label = Label::new(Some("Yeni Sekme"));
        title_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title_label.set_width_chars(14);

        let inner = GtkBox::new(Orientation::Horizontal, 6);
        inner.append(&favicon);
        inner.append(&title_label);

        let select_btn = Button::new();
        select_btn.add_css_class("flat");
        select_btn.set_child(Some(&inner));

        let close_btn = Button::from_icon_name("window-close-symbolic");
        close_btn.add_css_class("flat");
        close_btn.add_css_class("circular");
        close_btn.set_tooltip_text(Some("Sekmeyi kapat"));

        container.append(&select_btn);
        container.append(&close_btn);
        self.tab_strip.append(&container);

        let entry = TabEntry {
            webview: webview.clone(),
            container: container.clone(),
        };
        self.tabs.borrow_mut().push(entry);
        let index = self.tabs.borrow().len() - 1;

        // ── Sinyaller ─────────────────────────────────────────────────
        {
            let ui = self.clone();
            let wv = webview.clone();
            select_btn.connect_clicked(move |_| {
                if let Some(i) = ui.index_of(&wv) {
                    ui.select(i);
                }
            });
        }
        {
            let ui = self.clone();
            let wv = webview.clone();
            close_btn.connect_clicked(move |_| ui.close_by_webview(&wv));
        }
        {
            let ui = self.clone();
            let label = title_label.clone();
            let wv = webview.clone();
            webview.connect_title_notify(move |w| {
                if let Some(title) = w.title() {
                    label.set_text(title.as_str());
                    if ui.is_current(&wv) {
                        ui.window.set_title(Some(&ui.format_title(title.as_str())));
                    }
                }
            });
        }
        {
            let ui = self.clone();
            let wv = webview.clone();
            webview.connect_uri_notify(move |w| {
                if ui.is_current(&wv) {
                    ui.set_address_from(w);
                    ui.sync_star();
                }
            });
        }
        {
            let favicon = favicon.clone();
            webview.connect_favicon_notify(move |w| {
                if let Some(texture) = w.favicon() {
                    favicon.set_paintable(Some(&texture));
                }
            });
        }
        {
            let ui = self.clone();
            let wv = webview.clone();
            let autoscrolled = Rc::new(Cell::new(false));
            webview.connect_load_changed(move |w, event| {
                match event {
                    webkit6::LoadEvent::Started => {
                        if ui.is_current(&wv) {
                            ui.reload.set_icon_name("process-stop-symbolic");
                            ui.reload.set_tooltip_text(Some("Dur"));
                        }
                    }
                    webkit6::LoadEvent::Finished => {
                        if ui.is_current(&wv) {
                            ui.reload.set_icon_name("view-refresh-symbolic");
                            ui.reload.set_tooltip_text(Some("Yenile"));
                        }
                        if !ui.private {
                            if let Some(uri) = w.uri() {
                                storage::record_visit(&ui.db, uri.as_str(), w.title().as_deref());
                            }
                        }
                        if ui.is_current(&wv) {
                            ui.sync_star();
                        }
                        if std::env::var_os("NOXIDE_AUTOSCROLL").is_some()
                            && !autoscrolled.replace(true)
                        {
                            w.evaluate_javascript(
                                "window.scrollBy(0,1500); setInterval(()=>window.scrollBy(0,1200),300);",
                                None,
                                None,
                                None::<&gtk::gio::Cancellable>,
                                |_| {},
                            );
                        }
                        if std::env::var("NOXIDE_DEBUG").is_ok() {
                            eprintln!(
                                "[noxide] private={} loaded uri={:?} title={:?}",
                                ui.private,
                                w.uri().map(|u| u.to_string()),
                                w.title().map(|t| t.to_string())
                            );
                        }
                    }
                    _ => {}
                }
                if ui.is_current(&wv) {
                    ui.sync_toolbar();
                }
            });
        }

        {
            let ui = self.clone();
            webview.connect_create(move |_w, action| {
                let target = action
                    .request()
                    .and_then(|r| r.uri())
                    .map(|u| u.to_string())
                    .unwrap_or_else(|| config::NEWTAB_URI.to_string());
                let new_view = ui.add_tab(&target);
                Some(new_view.upcast())
            });
        }
        {
            let wv = webview.clone();
            webview.connect_load_failed(move |_w, event, uri, error| {
                if event != webkit6::LoadEvent::Committed {
                    return false;
                }
                let message = error.message().to_lowercase();
                if message.contains("cancel") || wv.is_loading() {
                    return false;
                }
                let html = error_page(uri, error.message());
                wv.load_html(&html, None);
                true
            });
        }
        {
            let wv = webview.clone();
            webview.connect_web_process_terminated(move |_w, reason| {
                eprintln!("[noxide] web süreci sonlandı ({reason:?}); sayfa yeniden yükleniyor");
                wv.reload();
            });
        }

        self.select(index);
        webview.load_uri(uri);
        webview
    }

    fn select(&self, index: usize) {
        {
            let tabs = self.tabs.borrow();
            let Some(entry) = tabs.get(index) else {
                return;
            };
            self.stack.set_visible_child(&entry.webview);

            for (i, t) in tabs.iter().enumerate() {
                if i == index {
                    t.container.add_css_class("active");
                } else {
                    t.container.remove_css_class("active");
                }
            }
        }
        self.sync_toolbar();
    }

    fn close_by_webview(&self, wv: &webkit6::WebView) {
        let Some(index) = self.index_of(wv) else {
            return;
        };
        let entry = self.tabs.borrow_mut().remove(index);
        self.stack.remove(&entry.webview);
        self.tab_strip.remove(&entry.container);

        if self.tabs.borrow().is_empty() {
            self.add_tab(config::NEWTAB_URI);
            return;
        }
        let new_index = index.min(self.tabs.borrow().len() - 1);
        self.select(new_index);
    }

    fn set_address_from(&self, wv: &webkit6::WebView) {
        match wv.uri() {
            Some(uri) if !uri.starts_with("sx://newtab") => self.address.set_text(uri.as_str()),
            _ => self.address.set_text(""),
        }
    }

    fn sync_toolbar(&self) {
        let Some(wv) = self.current_webview() else {
            return;
        };
        self.back.set_sensitive(wv.can_go_back());
        self.forward.set_sensitive(wv.can_go_forward());
        if wv.is_loading() {
            self.reload.set_icon_name("process-stop-symbolic");
            self.reload.set_tooltip_text(Some("Dur"));
        } else {
            self.reload.set_icon_name("view-refresh-symbolic");
            self.reload.set_tooltip_text(Some("Yenile"));
        }
        self.set_address_from(&wv);
        self.sync_star();
        if let Some(title) = wv.title() {
            self.window.set_title(Some(&self.format_title(title.as_str())));
        }
    }

    fn format_title(&self, page_title: &str) -> String {
        if self.private {
            format!("{} — {} (Gizli)", page_title, config::APP_NAME)
        } else {
            format!("{} — {}", page_title, config::APP_NAME)
        }
    }

    fn install_actions(&self) {
        let ui = self.clone();

        let new_tab = gio::SimpleAction::new("new-tab", None);
        {
            let ui = ui.clone();
            new_tab.connect_activate(move |_, _| {
                ui.add_tab(config::NEWTAB_URI);
            });
        }
        self.window.add_action(&new_tab);

        let close_tab = gio::SimpleAction::new("close-tab", None);
        {
            let ui = ui.clone();
            close_tab.connect_activate(move |_, _| {
                if let Some(wv) = ui.current_webview() {
                    ui.close_by_webview(&wv);
                }
            });
        }
        self.window.add_action(&close_tab);

        let focus_address = gio::SimpleAction::new("focus-address", None);
        {
            let ui = ui.clone();
            focus_address.connect_activate(move |_, _| {
                ui.address.grab_focus();
                ui.address.select_region(0, -1);
            });
        }
        self.window.add_action(&focus_address);

        let reload = gio::SimpleAction::new("reload", None);
        {
            let ui = ui.clone();
            reload.connect_activate(move |_, _| {
                if let Some(wv) = ui.current_webview() {
                    if wv.is_loading() {
                        wv.stop_loading();
                    } else {
                        wv.reload();
                    }
                }
            });
        }
        self.window.add_action(&reload);

        let back = gio::SimpleAction::new("back", None);
        {
            let ui = ui.clone();
            back.connect_activate(move |_, _| {
                if let Some(wv) = ui.current_webview() {
                    if wv.can_go_back() {
                        wv.go_back();
                    }
                }
            });
        }
        self.window.add_action(&back);

        let forward = gio::SimpleAction::new("forward", None);
        {
            let ui = ui.clone();
            forward.connect_activate(move |_, _| {
                if let Some(wv) = ui.current_webview() {
                    if wv.can_go_forward() {
                        wv.go_forward();
                    }
                }
            });
        }
        self.window.add_action(&forward);

        let next_tab = gio::SimpleAction::new("next-tab", None);
        {
            let ui = ui.clone();
            next_tab.connect_activate(move |_, _| ui.cycle_tab(1));
        }
        self.window.add_action(&next_tab);

        let prev_tab = gio::SimpleAction::new("prev-tab", None);
        {
            let ui = ui.clone();
            prev_tab.connect_activate(move |_, _| ui.cycle_tab(-1));
        }
        self.window.add_action(&prev_tab);

        if let Some(app) = self.window.application() {
            app.set_accels_for_action("win.new-tab", &["<Ctrl>t"]);
            app.set_accels_for_action("win.close-tab", &["<Ctrl>w"]);
            app.set_accels_for_action("win.focus-address", &["<Ctrl>l"]);
            app.set_accels_for_action("win.reload", &["<Ctrl>r", "F5"]);
            app.set_accels_for_action("win.back", &["<Alt>Left"]);
            app.set_accels_for_action("win.forward", &["<Alt>Right"]);
            app.set_accels_for_action("win.next-tab", &["<Ctrl>Tab"]);
            app.set_accels_for_action("win.prev-tab", &["<Ctrl><Shift>Tab"]);
        }
    }

    fn cycle_tab(&self, delta: isize) {
        let count = self.tabs.borrow().len();
        if count == 0 {
            return;
        }
        let Some(current) = self.current_webview().and_then(|wv| self.index_of(&wv)) else {
            return;
        };
        let next = (current as isize + delta).rem_euclid(count as isize) as usize;
        self.select(next);
    }
}

fn downloads_dir() -> PathBuf {
    glib::user_special_dir(glib::UserDirectory::Downloads).unwrap_or_else(glib::home_dir)
}

fn unique_download_path(name: &str) -> PathBuf {
    let base = sanitize_filename(name);
    let dir = downloads_dir();
    let candidate = dir.join(&base);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(&base);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("indirme");
    let ext = path.extension().and_then(|s| s.to_str());
    for i in 1..10000 {
        let file = match ext {
            Some(ext) => format!("{stem} ({i}).{ext}"),
            None => format!("{stem} ({i})"),
        };
        let candidate = dir.join(file);
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(base)
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | '\0' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "indirme".to_string()
    } else {
        trimmed.to_string()
    }
}

fn error_page(uri: &str, message: &str) -> String {
    let uri = html_escape(uri);
    let message = html_escape(message);
    format!(
        r#"<!DOCTYPE html><html lang="tr"><head><meta charset="utf-8">
<title>Sayfa açılamadı</title>
<style>
  body {{ font-family: sans-serif; background: #1c1b1f; color: #e6e1e5;
         display: flex; align-items: center; justify-content: center; height: 100vh; margin: 0; }}
  .box {{ max-width: 480px; text-align: center; padding: 24px; }}
  h1 {{ font-weight: 400; font-size: 22px; }}
  p {{ color: #a5a0a6; }}
  code {{ background: rgba(255,255,255,0.08); padding: 2px 6px; border-radius: 6px; }}
</style></head>
<body><div class="box">
  <h1>Sayfa açılamadı</h1>
  <p><code>{uri}</code></p>
  <p>{message}</p>
</div></body></html>"#
    )
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn toolbar_button(icon: &str, tooltip: &str) -> Button {
    let btn = Button::from_icon_name(icon);
    btn.add_css_class("flat");
    btn.add_css_class("circular");
    btn.set_tooltip_text(Some(tooltip));
    btn
}

fn menu_button(label: &str, icon: &str) -> Button {
    let content = GtkBox::new(Orientation::Horizontal, 10);
    content.append(&Image::from_icon_name(icon));
    let text = Label::new(Some(label));
    text.set_halign(gtk::Align::Start);
    text.set_hexpand(true);
    content.append(&text);
    let btn = Button::new();
    btn.add_css_class("flat");
    btn.set_child(Some(&content));
    btn
}
