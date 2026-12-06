use webkit6::{NetworkSession, Settings, UserContentManager, WebView};

/// Tek bir sekmenin durumu. Ağ oturumu normal (kalıcı) ya da gizli
/// (ephemeral) olabilir; `None` varsayılan kalıcı oturumu kullanır.
pub struct Tab {
    pub webview: WebView,
    #[allow(dead_code)]
    pub title: String,
}

impl Tab {
    pub fn new(session: Option<&NetworkSession>, ucm: Option<&UserContentManager>) -> Self {
        let mut builder = WebView::builder()
            .vexpand(true)
            .hexpand(true)
            .settings(&compat_settings());
        if let Some(session) = session {
            builder = builder.network_session(session);
        }
        if let Some(ucm) = ucm {
            builder = builder.user_content_manager(ucm);
        }
        let webview = builder.build();
        Self {
            webview,
            title: String::from("Yeni Sekme"),
        }
    }
}

/// Site uyumluluğu ve performans için WebKit ayarları.
fn compat_settings() -> Settings {
    let settings = Settings::new();
    settings.set_enable_javascript(true);
    settings.set_enable_webgl(true);
    settings.set_enable_webaudio(true);
    // Medya varsayılan olarak açıktır. GStreamer kodekleri eksikse
    // NOXIDE_NO_MEDIA=1 ile kapatılabilir.
    let media = std::env::var_os("NOXIDE_NO_MEDIA").is_none();
    settings.set_enable_media(media);
    settings.set_enable_mediasource(media);
    settings.set_enable_media_stream(media);
    settings.set_enable_smooth_scrolling(true);
    settings.set_enable_page_cache(true);
    // Popup engelleme: kullanıcı etkileşimi olmadan açılan pencereler engellenir.
    settings.set_javascript_can_open_windows_automatically(false);
    settings.set_enable_write_console_messages_to_stdout(
        std::env::var("NOXIDE_DEBUG").is_ok(),
    );
    settings
}