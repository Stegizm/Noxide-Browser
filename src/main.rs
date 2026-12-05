mod address_bar;
mod app;
mod config;
mod newtab;
mod storage;
mod tab;
mod window;

fn main() -> glib::ExitCode {
    configure_environment();
    app::run()
}

/// WebKitGTK, NVIDIA sürücüleriyle DMA-BUF renderer kullanırken sık sık
/// boş/bozuk sayfa çizer. Bu bilinen sorunu önlemek için, NVIDIA varken
/// DMA-BUF renderer'ı kapatıyoruz (daha uyumlu, yazılım tabanlı yol).
fn configure_environment() {
    let nvidia = nvidia_present();
    // GPU modu: "on" = hızlandırma açık, "dma" = yalnızca DMA-BUF kapalı,
    // "off" = compositing + DMA-BUF kapalı (en uyumlu ama en yavaş).
    let mode = std::env::var("NOXIDE_GPU_MODE").ok();
    let mode = mode.as_deref().unwrap_or(if nvidia { "dma" } else { "on" });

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