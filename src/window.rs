use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use adw::prelude::*;
use gtk::{
    Box as GtkBox, Button, DragSource, DropTarget, Entry, EventSequenceState, GestureClick, Image,
    Label, ListBox, Orientation, PolicyType, Popover, ProgressBar, Revealer,
    RevealerTransitionType, ScrolledWindow, SearchEntry, Separator, Stack, WindowControls,
    WindowHandle,
};
use webkit6::prelude::*;
use webkit6::{Download, NetworkSession, UserContentManager};

use crate::address_bar;
use crate::config;
use crate::filter;
use crate::newtab;
use crate::storage::{self, Db};
use crate::tab::Tab;
use crate::userscripts;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn build(app: &adw::Application) -> Browser {
    newtab::register_scheme();
    Browser::new(app, false)
}

pub fn build_private(app: &adw::Application) -> Browser {
    newtab::register_scheme();
    Browser::new(app, true)
}

struct TabEntry {
    id: u64,
    webview: webkit6::WebView,
    container: GtkBox,
}

#[derive(Clone)]
pub struct Browser {
    id: u64,
    window: adw::ApplicationWindow,
    stack: Stack,
    tab_strip: GtkBox,
    back: Button,
    forward: Button,
    reload: Button,
    address: Entry,
    security: Image,
    progress: ProgressBar,
    star: Button,
    menu: gtk::MenuButton,
    downloads_box: GtkBox,
    downloads_hooked: Rc<Cell<bool>>,
    bookmarks_bar: GtkBox,
    private: bool,
    session: Option<NetworkSession>,
    ucm: UserContentManager,
    db: Db,
    tabs: Rc<RefCell<Vec<TabEntry>>>,
    closed_tabs: Rc<RefCell<Vec<String>>>,
    find_revealer: Revealer,
    find_entry: SearchEntry,
    find_label: Label,
    ctx_open_new_tab: gio::SimpleAction,
    ctx_copy_link: gio::SimpleAction,
    ctx_save_image: gio::SimpleAction,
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

        // İçerik filtreleri (reklam/tracker) + kullanıcı betikleri.
        let ucm = UserContentManager::new();
        if std::env::var_os("NOXIDE_NO_ADBLOCK").is_none() {
            filter::install(&ucm);
        }
        if std::env::var_os("NOXIDE_NO_USERSCRIPTS").is_none() {
            userscripts::install(&ucm);
        }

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

        let security = Image::new();
        security.set_pixel_size(16);
        security.set_visible(false);

        let progress = ProgressBar::new();
        progress.set_show_text(false);
        progress.add_css_class("load-progress");
        progress.set_visible(false);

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
        toolbar.append(&security);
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

        // ── Sayfada bul çubuğu ────────────────────────────────────────
        let find_entry = SearchEntry::new();
        find_entry.set_placeholder_text(Some("Sayfada bul"));
        find_entry.set_width_chars(24);
        let find_label = Label::new(None);
        find_label.add_css_class("dim-label");
        let find_prev_btn = toolbar_button("go-up-symbolic", "Önceki eşleşme");
        let find_next_btn = toolbar_button("go-down-symbolic", "Sonraki eşleşme");
        let find_close_btn = toolbar_button("window-close-symbolic", "Kapat");
        let find_box = GtkBox::new(Orientation::Horizontal, 6);
        find_box.add_css_class("find-bar");
        find_box.append(&find_entry);
        find_box.append(&find_label);
        find_box.append(&find_prev_btn);
        find_box.append(&find_next_btn);
        find_box.append(&find_close_btn);
        find_box.set_halign(gtk::Align::End);
        let find_revealer = Revealer::builder()
            .transition_type(RevealerTransitionType::SlideDown)
            .reveal_child(false)
            .child(&find_box)
            .build();

        // ── İçerik yığını ─────────────────────────────────────────────
        let stack = Stack::builder()
            .vexpand(true)
            .hexpand(true)
            .transition_type(gtk::StackTransitionType::None)
            .build();

        let root = GtkBox::new(Orientation::Vertical, 0);
        root.append(&tab_bar);
        root.append(&toolbar);
        root.append(&progress);
        root.append(&bookmarks);
        root.append(&find_revealer);
        root.append(&stack);
        window.set_content(Some(&root));

        let db = storage::open();
        storage::seed_defaults(&db);

        let ctx_open_new_tab =
            gio::SimpleAction::new("ctx-open-new-tab", Some(glib::VariantTy::STRING));
        let ctx_copy_link = gio::SimpleAction::new("ctx-copy-link", Some(glib::VariantTy::STRING));
        let ctx_save_image =
            gio::SimpleAction::new("ctx-save-image", Some(glib::VariantTy::STRING));

        // ── Adres çubuğu otomatik tamamlama ───────────────────────────
        install_completion(&address, &db);

        let ui = Browser {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            window,
            stack,
            tab_strip,
            back,
            forward,
            reload,
            address,
            security,
            progress,
            star,
            menu,
            downloads_box,
            downloads_hooked: Rc::new(Cell::new(false)),
            bookmarks_bar: bookmarks.clone(),
            private,
            session,
            ucm,
            db,
            tabs: Rc::new(RefCell::new(Vec::new())),
            closed_tabs: Rc::new(RefCell::new(Vec::new())),
            find_revealer,
            find_entry,
            find_label,
            ctx_open_new_tab,
            ctx_copy_link,
            ctx_save_image,
        };

        ui.wire_toolbar(&new_tab_btn);
        ui.wire_star();
        ui.wire_menu();
        ui.wire_find(&find_prev_btn, &find_next_btn, &find_close_btn);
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

    /// Sürüm güncellendiyse (yeni kullanıcı değilse) "Yenilikler" sekmesini açar.
    /// Oturum geri yüklemesinden sonra çağrılmalı ki sekme öne gelsin.
    pub fn show_whatsnew_if_updated(&self) {
        if self.private || !crate::whatsnew::first_time() {
            return;
        }
        let current = crate::whatsnew::current_version();
        match storage::get_setting(&self.db, "last_seen_version") {
            None => storage::set_setting(&self.db, "last_seen_version", current),
            Some(prev) if prev != current => {
                storage::set_setting(&self.db, "last_seen_version", current);
                self.add_tab("sx://whatsnew");
            }
            _ => {}
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn window(&self) -> adw::ApplicationWindow {
        self.window.clone()
    }

    pub fn present(&self) {
        self.window.present();
    }

    /// Komut satırı / harici bağlantı ile gelen URL'yi açar. Tek sekme boş
    /// yeni sekme ise onu kullanır; aksi halde yeni sekme açar.
    pub fn open_uri(&self, uri: &str) {
        let reuse_newtab = {
            let single = self.tabs.borrow().len() == 1;
            single
                && match self.current_webview().and_then(|wv| wv.uri()) {
                    Some(uri) => uri.starts_with("sx://newtab"),
                    None => true,
                }
        };
        if reuse_newtab {
            if let Some(wv) = self.current_webview() {
                wv.load_uri(uri);
            }
        } else {
            self.add_tab(uri);
        }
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
                let _ = gtk::prelude::WidgetExt::activate_action(
                    &window,
                    "app.private-window",
                    None,
                );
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

        let cancel_btn = Button::from_icon_name("process-stop-symbolic");
        cancel_btn.add_css_class("flat");
        cancel_btn.set_tooltip_text(Some("İptal"));
        let open_btn = Button::from_icon_name("document-open-symbolic");
        open_btn.add_css_class("flat");
        open_btn.set_tooltip_text(Some("Dosyayı aç"));
        open_btn.set_visible(false);
        let buttons = GtkBox::new(Orientation::Horizontal, 6);
        buttons.append(&cancel_btn);
        buttons.append(&open_btn);

        name_label.set_hexpand(true);
        let header = GtkBox::new(Orientation::Horizontal, 6);
        header.append(&name_label);
        header.append(&buttons);

        row.append(&header);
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
            let download = download.clone();
            cancel_btn.connect_clicked(move |_| download.cancel());
        }
        {
            let destination = destination.clone();
            open_btn.connect_clicked(move |_| {
                let uri = format!("file://{}", destination.to_string_lossy());
                if let Err(err) =
                    gtk::gio::AppInfo::launch_default_for_uri(&uri, None::<&gtk::gio::AppLaunchContext>)
                {
                    eprintln!("[noxide] dosya açılamadı: {err}");
                }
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
            let cancel_btn = cancel_btn.clone();
            let open_btn = open_btn.clone();
            download.connect_finished(move |d| {
                cancel_btn.set_visible(false);
                open_btn.set_visible(true);
                if let Some(dest) = d.destination() {
                    status.set_text(&format!("Tamamlandı: {dest}"));
                } else {
                    status.set_text("Tamamlandı");
                }
            });
        }
        {
            let status = status.clone();
            let cancel_btn = cancel_btn.clone();
            download.connect_failed(move |_d, error| {
                cancel_btn.set_visible(false);
                status.set_text(&format!("Hata: {}", error.message()));
            });
        }
    }

    fn wire_find(&self, prev: &Button, next: &Button, close: &Button) {
        {
            let ui = self.clone();
            self.find_entry.connect_search_changed(move |_| ui.do_find());
        }
        {
            let ui = self.clone();
            self.find_entry.connect_activate(move |_| ui.find_next());
        }
        {
            let ui = self.clone();
            self.find_entry.connect_next_match(move |_| ui.find_next());
        }
        {
            let ui = self.clone();
            self.find_entry.connect_previous_match(move |_| ui.find_prev());
        }
        {
            let ui = self.clone();
            self.find_entry.connect_stop_search(move |_| ui.close_find());
        }
        {
            let ui = self.clone();
            prev.connect_clicked(move |_| ui.find_prev());
        }
        {
            let ui = self.clone();
            next.connect_clicked(move |_| ui.find_next());
        }
        {
            let ui = self.clone();
            close.connect_clicked(move |_| ui.close_find());
        }
    }

    fn show_find(&self) {
        self.find_revealer.set_reveal_child(true);
        self.find_entry.grab_focus();
        self.find_entry.select_region(0, -1);
        self.do_find();
    }

    fn do_find(&self) {
        let Some(wv) = self.current_webview() else {
            return;
        };
        let Some(controller) = wv.find_controller() else {
            return;
        };
        let text = self.find_entry.text().to_string();
        if text.is_empty() {
            controller.search_finish();
            self.find_label.set_text("");
            return;
        }
        let options = webkit6::FindOptions::CASE_INSENSITIVE.bits();
        controller.search(&text, options, 1000);
    }

    fn find_next(&self) {
        if let Some(controller) = self.current_webview().and_then(|wv| wv.find_controller()) {
            controller.search_next();
        }
    }

    fn find_prev(&self) {
        if let Some(controller) = self.current_webview().and_then(|wv| wv.find_controller()) {
            controller.search_previous();
        }
    }

    fn close_find(&self) {
        if let Some(controller) = self.current_webview().and_then(|wv| wv.find_controller()) {
            controller.search_finish();
        }
        self.find_revealer.set_reveal_child(false);
        if let Some(wv) = self.current_webview() {
            wv.grab_focus();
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
        let tab = Tab::new(self.session.as_ref(), Some(&self.ucm));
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

        let tab_id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let entry = TabEntry {
            id: tab_id,
            webview: webview.clone(),
            container: container.clone(),
        };
        self.tabs.borrow_mut().push(entry);
        let index = self.tabs.borrow().len() - 1;

        // ── Sürükle-bırak ile sıralama ────────────────────────────────
        {
            let source = DragSource::new();
            source.set_actions(gtk::gdk::DragAction::MOVE);
            source.connect_prepare(move |_s, _x, _y| {
                Some(gtk::gdk::ContentProvider::for_value(&tab_id.to_value()))
            });
            container.add_controller(source);
        }
        {
            let ui = self.clone();
            let target = DropTarget::new(glib::Type::U64, gtk::gdk::DragAction::MOVE);
            target.connect_drop(move |_t, value, _x, _y| {
                if let Ok(src_id) = value.get::<u64>() {
                    ui.drop_tab(src_id, tab_id);
                }
                true
            });
            container.add_controller(target);
        }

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
                    ui.update_security(w);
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
        let crash_count = Rc::new(Cell::new(0u32));
        {
            let ui = self.clone();
            let wv = webview.clone();
            let autoscrolled = Rc::new(Cell::new(false));
            let crash_reset = crash_count.clone();
            webview.connect_load_changed(move |w, event| {
                match event {
                    webkit6::LoadEvent::Started => {
                        if ui.is_current(&wv) {
                            ui.reload.set_icon_name("process-stop-symbolic");
                            ui.reload.set_tooltip_text(Some("Dur"));
                            ui.progress.set_visible(true);
                            ui.progress.set_fraction(0.0);
                        }
                    }
                    webkit6::LoadEvent::Finished => {
                        if ui.is_current(&wv) {
                            ui.reload.set_icon_name("view-refresh-symbolic");
                            ui.reload.set_tooltip_text(Some("Yenile"));
                            ui.progress.set_visible(false);
                            ui.progress.set_fraction(0.0);
                        }
                        if !ui.private {
                            if let Some(uri) = w.uri() {
                                storage::record_visit(&ui.db, uri.as_str(), w.title().as_deref());
                            }
                        }
                        ui.save_session();
                        if ui.is_current(&wv) {
                            ui.sync_star();
                        }
                        ui.apply_zoom_for(w);
                        crash_reset.set(0);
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
            let crash_count = crash_count.clone();
            webview.connect_web_process_terminated(move |_w, reason| {
                let count = crash_count.get() + 1;
                crash_count.set(count);
                if count <= 3 {
                    eprintln!(
                        "[noxide] web süreci sonlandı ({reason:?}); yeniden yükleniyor ({count})"
                    );
                    wv.reload();
                } else {
                    eprintln!("[noxide] web süreci tekrar çöküyor; hata sayfası gösteriliyor");
                    let url = wv.uri().map(|u| u.to_string()).unwrap_or_default();
                    let html = error_page(
                        &url,
                        "Bu sayfa tekrar tekrar çöküyor. GPU modunu deneyin \
                         (NOXIDE_GPU_MODE=on noxide).",
                    );
                    wv.load_html(&html, None);
                }
            });
        }
        {
            let window = self.window.clone();
            webview.connect_enter_fullscreen(move |_wv| {
                window.fullscreen();
                true
            });
        }
        {
            let window = self.window.clone();
            webview.connect_leave_fullscreen(move |_wv| {
                window.unfullscreen();
                true
            });
        }
        {
            if let Some(controller) = webview.find_controller() {
                let ui = self.clone();
                let wv = webview.clone();
                controller.connect_found_text(move |_c, count| {
                    if ui.is_current(&wv) {
                        if count == 0 {
                            ui.find_label.set_text("Bulunamadı");
                        } else {
                            ui.find_label.set_text(&format!("{count} eşleşme"));
                        }
                    }
                });
                let ui = self.clone();
                let wv = webview.clone();
                controller.connect_failed_to_find_text(move |_c| {
                    if ui.is_current(&wv) {
                        ui.find_label.set_text("Bulunamadı");
                    }
                });
            }
        }

        {
            let ui = self.clone();
            let wv = webview.clone();
            let container_for = container.clone();
            let gesture = GestureClick::new();
            gesture.set_button(3);
            container.add_controller(gesture.clone());
            gesture.connect_pressed(move |g, _n, x, y| {
                g.set_state(EventSequenceState::Claimed);
                ui.show_tab_menu(&wv, &container_for, x, y);
            });
        }
        {
            let ui = self.clone();
            let wv = webview.clone();
            let gesture = GestureClick::new();
            gesture.set_button(2);
            container.add_controller(gesture.clone());
            gesture.connect_pressed(move |g, _n, _x, _y| {
                g.set_state(EventSequenceState::Claimed);
                ui.close_by_webview(&wv);
            });
        }
        {
            let ui = self.clone();
            let wv = webview.clone();
            webview.connect_permission_request(move |_w, request| {
                ui.handle_permission(&wv, request);
                true
            });
        }
        {
            let ui = self.clone();
            let wv = webview.clone();
            webview.connect_estimated_load_progress_notify(move |w| {
                if ui.is_current(&wv) {
                    ui.progress.set_fraction(w.estimated_load_progress());
                }
            });
        }
        {
            let ui = self.clone();
            webview.connect_context_menu(move |_w, menu, hit| {
                if hit.context_is_link() {
                    if let Some(uri) = hit.link_uri() {
                        let uri_str = uri.to_string();
                        let target = glib::variant::ToVariant::to_variant(&uri_str);
                        let open = webkit6::ContextMenuItem::from_gaction(
                            &ui.ctx_open_new_tab,
                            "Bağlantıyı yeni sekmede aç",
                            Some(&target),
                        );
                        menu.append(&open);
                        let copy = webkit6::ContextMenuItem::from_gaction(
                            &ui.ctx_copy_link,
                            "Bağlantı adresini kopyala",
                            Some(&target),
                        );
                        menu.append(&copy);
                    }
                } else if hit.context_is_image() {
                    if let Some(uri) = hit.image_uri() {
                        let uri_str = uri.to_string();
                        let target = glib::variant::ToVariant::to_variant(&uri_str);
                        let save = webkit6::ContextMenuItem::from_gaction(
                            &ui.ctx_save_image,
                            "Resmi kaydet",
                            Some(&target),
                        );
                        menu.append(&save);
                    }
                }
                false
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
        self.find_revealer.set_reveal_child(false);
        self.sync_toolbar();
    }

    fn close_by_webview(&self, wv: &webkit6::WebView) {
        let Some(index) = self.index_of(wv) else {
            return;
        };
        if let Some(uri) = wv.uri() {
            if uri.starts_with("http://") || uri.starts_with("https://") {
                let mut closed = self.closed_tabs.borrow_mut();
                closed.push(uri.to_string());
                if closed.len() > 25 {
                    closed.remove(0);
                }
            }
        }
        let entry = self.tabs.borrow_mut().remove(index);
        self.stack.remove(&entry.webview);
        self.tab_strip.remove(&entry.container);

        if self.tabs.borrow().is_empty() {
            self.add_tab(config::NEWTAB_URI);
            return;
        }
        self.save_session();
        let new_index = index.min(self.tabs.borrow().len() - 1);
        self.select(new_index);
    }

    fn reopen_closed_tab(&self) {
        let uri = self.closed_tabs.borrow_mut().pop();
        if let Some(uri) = uri {
            self.add_tab(&uri);
        }
    }

    fn drop_tab(&self, src_id: u64, dst_id: u64) {
        let positions = {
            let tabs = self.tabs.borrow();
            let Some(from) = tabs.iter().position(|t| t.id == src_id) else {
                return;
            };
            let Some(to) = tabs.iter().position(|t| t.id == dst_id) else {
                return;
            };
            (from, to)
        };
        self.reorder_tabs(positions.0, positions.1);
    }

    fn reorder_tabs(&self, from: usize, to: usize) {
        if from == to {
            return;
        }
        let mut tabs = self.tabs.borrow_mut();
        let entry = tabs.remove(from);
        let to = to.min(tabs.len());
        tabs.insert(to, entry);
        for t in tabs.iter() {
            self.tab_strip.remove(&t.container);
        }
        for t in tabs.iter() {
            self.tab_strip.append(&t.container);
        }
    }

    fn duplicate_tab(&self, wv: &webkit6::WebView) {
        if let Some(uri) = wv.uri() {
            let url = uri.to_string();
            self.add_tab(&url);
        }
    }

    fn close_others(&self, keep: &webkit6::WebView) {
        let to_close: Vec<webkit6::WebView> = self
            .tabs
            .borrow()
            .iter()
            .filter(|t| &t.webview != keep)
            .map(|t| t.webview.clone())
            .collect();
        for wv in to_close {
            self.close_by_webview(&wv);
        }
        if let Some(index) = self.index_of(keep) {
            self.select(index);
        }
    }

    fn show_tab_menu(&self, wv: &webkit6::WebView, parent: &GtkBox, x: f64, y: f64) {
        let popover = Popover::new();
        popover.set_parent(parent);
        let list = GtkBox::new(Orientation::Vertical, 2);
        list.set_margin_top(6);
        list.set_margin_bottom(6);
        list.set_margin_start(6);
        list.set_margin_end(6);

        let dup = menu_button("Çoğalt", "edit-copy-symbolic");
        {
            let ui = self.clone();
            let wv = wv.clone();
            let pop = popover.clone();
            dup.connect_clicked(move |_| {
                pop.popdown();
                ui.duplicate_tab(&wv);
            });
        }
        list.append(&dup);

        let muted = wv.is_muted();
        let mute = menu_button(
            if muted { "Sesi aç" } else { "Sessize al" },
            if muted {
                "audio-volume-high-symbolic"
            } else {
                "audio-volume-muted-symbolic"
            },
        );
        {
            let wv = wv.clone();
            let pop = popover.clone();
            mute.connect_clicked(move |_| {
                pop.popdown();
                wv.set_is_muted(!wv.is_muted());
            });
        }
        list.append(&mute);

        list.append(&Separator::new(Orientation::Horizontal));

        let close = menu_button("Sekmeyi kapat", "window-close-symbolic");
        {
            let ui = self.clone();
            let wv = wv.clone();
            let pop = popover.clone();
            close.connect_clicked(move |_| {
                pop.popdown();
                ui.close_by_webview(&wv);
            });
        }
        list.append(&close);

        let close_others = menu_button("Diğer sekmeleri kapat", "window-close-symbolic");
        {
            let ui = self.clone();
            let wv = wv.clone();
            let pop = popover.clone();
            close_others.connect_clicked(move |_| {
                pop.popdown();
                ui.close_others(&wv);
            });
        }
        list.append(&close_others);

        popover.set_child(Some(&list));
        popover.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        popover.connect_closed(|p| p.unparent());
        popover.popup();
    }

    #[allow(deprecated)]
    fn handle_permission(&self, wv: &webkit6::WebView, request: &webkit6::PermissionRequest) {
        use webkit6::prelude::PermissionRequestExt;

        let host = wv
            .uri()
            .and_then(|u| url::Url::parse(u.as_str()).ok())
            .and_then(|u| u.host_str().map(|h| h.to_string()))
            .unwrap_or_default();
        let kind = request.type_().name().to_string();
        let label = permission_label(&kind);

        if host.is_empty() {
            request.deny();
            return;
        }

        if let Some(decision) = storage::get_permission(&self.db, &host, &kind) {
            if decision == "allow" {
                request.allow();
            } else {
                request.deny();
            }
            return;
        }

        let dialog = gtk::MessageDialog::new(
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Question,
            gtk::ButtonsType::None,
            "İzin isteği",
        );
        dialog.set_secondary_text(Some(&format!(
            "«{host}» sitesi şu izni istiyor: {label}.\n\nİzin verilsin mi?"
        )));
        dialog.add_button("Engelle", gtk::ResponseType::No);
        dialog.add_button("İzin ver", gtk::ResponseType::Yes);
        dialog.set_default_response(gtk::ResponseType::No);
        {
            let db = self.db.clone();
            let request = request.clone();
            let host = host.clone();
            let kind = kind.clone();
            dialog.connect_response(move |d, response| {
                let allow = response == gtk::ResponseType::Yes;
                if allow {
                    request.allow();
                } else {
                    request.deny();
                }
                storage::set_permission(&db, &host, &kind, if allow { "allow" } else { "deny" });
                d.close();
            });
        }
        dialog.present();
    }

    fn set_address_from(&self, wv: &webkit6::WebView) {
        match wv.uri() {
            Some(uri) if !uri.starts_with("sx://newtab") => self.address.set_text(uri.as_str()),
            _ => self.address.set_text(""),
        }
    }

    fn update_security(&self, wv: &webkit6::WebView) {
        let uri = wv.uri().map(|u| u.to_string()).unwrap_or_default();
        if uri.starts_with("https://") {
            self.security.set_icon_name(Some("channel-secure-symbolic"));
            self.security.set_tooltip_text(Some("Güvenli bağlantı (HTTPS)"));
            self.security.set_visible(true);
        } else if uri.starts_with("http://") {
            self.security.set_icon_name(Some("channel-insecure-symbolic"));
            self.security.set_tooltip_text(Some("Güvenli değil (HTTP)"));
            self.security.set_visible(true);
        } else {
            self.security.set_visible(false);
        }
    }

    fn save_session(&self) {
        let urls: Vec<String> = self
            .tabs
            .borrow()
            .iter()
            .filter_map(|t| t.webview.uri())
            .map(|u| u.to_string())
            .filter(|u| !u.starts_with("sx://"))
            .collect();
        storage::save_session(&self.db, &urls);
    }

    /// Kaydedilmiş oturumu (sekmeleri) geri yükler. Varsa `true` döner.
    pub fn restore_session(&self) -> bool {
        let urls = storage::load_session(&self.db);
        if urls.is_empty() {
            return false;
        }
        self.open_uri(&urls[0]);
        for url in urls.iter().skip(1) {
            self.add_tab(url);
        }
        true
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
        self.update_security(&wv);
        if let Some(title) = wv.title() {
            self.window.set_title(Some(&self.format_title(title.as_str())));
        }
    }

    fn format_title(&self, page_title: &str) -> String {
        let base = page_title.trim();
        let mut title = if base.contains(config::APP_NAME) || base.is_empty() {
            base.to_string()
        } else {
            format!("{} — {}", base, config::APP_NAME)
        };
        if title.is_empty() {
            title = config::APP_NAME.to_string();
        }
        if self.private {
            title.push_str(" (Gizli)");
        }
        title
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

        let zoom_in = gio::SimpleAction::new("zoom-in", None);
        {
            let ui = ui.clone();
            zoom_in.connect_activate(move |_, _| ui.zoom_by(1.1));
        }
        self.window.add_action(&zoom_in);

        let zoom_out = gio::SimpleAction::new("zoom-out", None);
        {
            let ui = ui.clone();
            zoom_out.connect_activate(move |_, _| ui.zoom_by(1.0 / 1.1));
        }
        self.window.add_action(&zoom_out);

        let zoom_reset = gio::SimpleAction::new("zoom-reset", None);
        {
            let ui = ui.clone();
            zoom_reset.connect_activate(move |_, _| ui.zoom_reset());
        }
        self.window.add_action(&zoom_reset);

        let reopen = gio::SimpleAction::new("reopen-tab", None);
        {
            let ui = ui.clone();
            reopen.connect_activate(move |_, _| ui.reopen_closed_tab());
        }
        self.window.add_action(&reopen);

        let fullscreen = gio::SimpleAction::new("toggle-fullscreen", None);
        {
            let ui = ui.clone();
            fullscreen.connect_activate(move |_, _| ui.toggle_fullscreen());
        }
        self.window.add_action(&fullscreen);

        let find = gio::SimpleAction::new("find", None);
        {
            let ui = ui.clone();
            find.connect_activate(move |_, _| ui.show_find());
        }
        self.window.add_action(&find);

        {
            let ui = ui.clone();
            self.ctx_open_new_tab.connect_activate(move |_, param| {
                if let Some(uri) = param.and_then(|v| v.str()) {
                    ui.add_tab(uri);
                }
            });
        }
        self.window.add_action(&self.ctx_open_new_tab);
        {
            let ui = ui.clone();
            self.ctx_copy_link.connect_activate(move |_, param| {
                if let Some(text) = param.and_then(|v| v.str()).map(|s| s.to_string()) {
                    ui.window.clipboard().set_text(&text);
                }
            });
        }
        self.window.add_action(&self.ctx_copy_link);
        {
            let ui = ui.clone();
            self.ctx_save_image.connect_activate(move |_, param| {
                if let Some(uri) = param.and_then(|v| v.str()).map(|s| s.to_string()) {
                    if let Some(session) = ui.current_webview().and_then(|wv| wv.network_session())
                    {
                        let _ = session.download_uri(&uri);
                    }
                }
            });
        }
        self.window.add_action(&self.ctx_save_image);

        if let Some(app) = self.window.application() {
            app.set_accels_for_action("win.new-tab", &["<Ctrl>t"]);
            app.set_accels_for_action("win.close-tab", &["<Ctrl>w"]);
            app.set_accels_for_action("win.focus-address", &["<Ctrl>l"]);
            app.set_accels_for_action("win.reload", &["<Ctrl>r", "F5"]);
            app.set_accels_for_action("win.back", &["<Alt>Left"]);
            app.set_accels_for_action("win.forward", &["<Alt>Right"]);
            app.set_accels_for_action("win.next-tab", &["<Ctrl>Tab"]);
            app.set_accels_for_action("win.prev-tab", &["<Ctrl><Shift>Tab"]);
            app.set_accels_for_action("win.zoom-in", &["<Ctrl>plus", "<Ctrl>equal", "<Ctrl>KP_Add"]);
            app.set_accels_for_action("win.zoom-out", &["<Ctrl>minus", "<Ctrl>KP_Subtract"]);
            app.set_accels_for_action("win.zoom-reset", &["<Ctrl>0", "<Ctrl>KP_0"]);
            app.set_accels_for_action("win.reopen-tab", &["<Ctrl><Shift>t"]);
            app.set_accels_for_action("win.toggle-fullscreen", &["F11"]);
            app.set_accels_for_action("win.find", &["<Ctrl>f"]);
        }
    }

    fn current_host(&self) -> Option<String> {
        let uri = self.current_webview()?.uri()?;
        url::Url::parse(uri.as_str())
            .ok()?
            .host_str()
            .map(|h| h.to_string())
    }

    fn apply_zoom_for(&self, wv: &webkit6::WebView) {
        let Some(uri) = wv.uri() else {
            return;
        };
        let Ok(url) = url::Url::parse(uri.as_str()) else {
            return;
        };
        let Some(host) = url.host_str() else {
            return;
        };
        let level = storage::get_zoom(&self.db, host).unwrap_or(1.0);
        wv.set_zoom_level(level);
    }

    fn zoom_by(&self, factor: f64) {
        let Some(wv) = self.current_webview() else {
            return;
        };
        let new_level = (wv.zoom_level() * factor).clamp(0.25, 5.0);
        wv.set_zoom_level(new_level);
        if let Some(host) = self.current_host() {
            storage::set_zoom(&self.db, &host, new_level);
        }
    }

    fn zoom_reset(&self) {
        let Some(wv) = self.current_webview() else {
            return;
        };
        wv.set_zoom_level(1.0);
        if let Some(host) = self.current_host() {
            storage::set_zoom(&self.db, &host, 1.0);
        }
    }

    fn toggle_fullscreen(&self) {
        if self.window.is_fullscreen() {
            self.window.unfullscreen();
        } else {
            self.window.fullscreen();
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

#[allow(deprecated)]
fn install_completion(address: &Entry, db: &Db) {
    let model = gtk::ListStore::new(&[glib::Type::STRING]);
    for url in storage::completion_urls(db, 200) {
        model.set(&model.append(), &[(0, &url)]);
    }
    let completion = gtk::EntryCompletion::builder()
        .model(&model)
        .text_column(0)
        .minimum_key_length(1)
        .popup_completion(true)
        .inline_completion(false)
        .build();
    address.set_completion(Some(&completion));
}

fn permission_label(type_name: &str) -> &str {
    let base = type_name.strip_prefix("WebKit").unwrap_or(type_name);
    let base = base.strip_suffix("PermissionRequest").unwrap_or(base);
    match base {
        "Geolocation" => "Konum",
        "UserMedia" => "Kamera / mikrofon",
        "Notification" => "Bildirim",
        "Clipboard" => "Pano",
        "PointerLock" => "İşaretçi kilidi",
        "DeviceInfo" => "Cihaz bilgisi",
        "WebsiteDataAccess" => "Site verisi erişimi",
        "MediaKeySystem" => "DRM (medya anahtarı)",
        "Xr" => "XR / VR",
        other => other,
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
