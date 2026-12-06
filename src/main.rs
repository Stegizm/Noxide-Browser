mod address_bar;
mod app;
mod config;
mod filter;
mod newtab;
mod storage;
mod tab;
mod userscripts;
mod whatsnew;
mod window;

fn main() -> glib::ExitCode {
    configure_environment();
    app::run()
}

/// WebKitGTK, NVIDIA sürücüleriyle DMA-BUF renderer kullanırken sık sık
/// boş/bozuk sayfa çizer. Bu bilinen sorunu önlemek için, NVIDIA varken
/// DMA-BUF renderer'ı kapatıyoruz (daha uyumlu, yazılım tabanlı yol).
fn configure_environment() {
    // Erişilebilirlik köprüsü. Bozuk/eski bir a11y bus'a bağlanmaya çalışınca
    // WebKit web süreci hata basıyor. GTK tarafında kapatıyoruz; ayrıca WebKit
    // web süreci AT_SPI_BUS_ADDRESS'i kendi okuduğu için onu canlı oturum bus'ına
    // yönlendiriyoruz (bağlantı reddi/hata mesajı çıkmaz). NOXIDE_A11Y=1 ile
    // erişilebilirlik açık bırakılabilir (ekran okuyucu vb.).
    if std::env::var_os("NOXIDE_A11Y").is_none() {
        std::env::set_var("NO_AT_BRIDGE", "1");
        std::env::set_var("GTK_A11Y", "none");
        if let Ok(bus) = std::env::var("DBUS_SESSION_BUS_ADDRESS") {
            std::env::set_var("AT_SPI_BUS_ADDRESS", bus);
        }
    }

    let nvidia = nvidia_present();
    // GPU modu: varsayılan "on" (tam hızlandırma). Bazı sistemlerde DMA-BUF
    // kapatmak web sürecini çökertiyor; "dma"/"off" yalnızca boş/bozuk sayfa
    // sorunu yaşayanlar için uyumluluk modu olarak bırakıldı.
    let mode = std::env::var("NOXIDE_GPU_MODE").ok();
    let mode = mode.as_deref().unwrap_or("on");

    let mut disable_dmabuf = false;
    let mut disable_compositing = false;
    match mode {
        "on" => {}
        "dma" => disable_dmabuf = true,
        "off" => {
            disable_dmabuf = true;
            disable_compositing = true;
        }
        _ => disable_dmabuf = true,
    }

    if disable_dmabuf && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    if disable_compositing && std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
        std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    }
    if std::env::var_os("NOXIDE_DEBUG").is_some() {
        eprintln!(
            "[noxide] nvidia={nvidia} gpu_mode={mode} dmabuf_disabled={} compositing_disabled={}",
            std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some(),
            std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_some()
        );
    }
}

fn nvidia_present() -> bool {
    std::path::Path::new("/proc/driver/nvidia/version").exists()
        || std::path::Path::new("/sys/module/nvidia").exists()
}