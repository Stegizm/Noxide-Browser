<div align="center">

<img src="resources/noxide-logo.png" width="96" alt="Noxide Browser logosu" />

# Noxide Browser

**Rust ile yazılmış hızlı, hafif ve Linux odaklı bir web tarayıcısı.**

Firefox'a benzer bir arayüz, GNOME/libadwaita altyapısı ve sistemdeki WebKitGTK motoru.

[![Rust](https://img.shields.io/badge/Rust-1.80%2B-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![GTK4](https://img.shields.io/badge/GTK-4.10%2B-4A86CF?logo=gtk&logoColor=white)](https://gtk.org/)
[![WebKitGTK](https://img.shields.io/badge/WebKitGTK-6.0-2F7DE1?logo=webkit&logoColor=white)](https://webkitgtk.org/)
[![Lisans](https://img.shields.io/badge/lisans-MIT-green)](LICENSE)

</div>

---

## İçindekiler

- [Özellikler](#özellikler)
- [Ekran görüntüsü](#ekran-görüntüsü)
- [Teknoloji](#teknoloji)
- [Gereksinimler](#gereksinimler)
- [Derleme ve çalıştırma](#derleme-ve-çalıştırma)
- [Kurulum](#kurulum)
- [Klavye kısayolları](#klavye-kısayolları)
- [Ortam değişkenleri](#ortam-değişkenleri)
- [Veri konumları](#veri-konumları)
- [Proje yapısı](#proje-yapısı)
- [Bilinen durumlar](#bilinen-durumlar)
- [Yol haritası](#yol-haritası)
- [Katkı](#katkı)
- [Lisans](#lisans)
- [Teşekkür](#teşekkür)

---

## Özellikler

- **Firefox tarzı arayüz** — üstte sekme şeridi, altında araç çubuğu ve yer imi çubuğu.
- **Sekmeler** — açma, kapatma, seçme, sekme başına başlık ve favicon.
- **Gezinme** — geri/ileri, yenile/dur, yükleme durumu, özel hata sayfası.
- **Akıllı adres çubuğu** — URL veya arama (DuckDuckGo) ayrımını otomatik yapar.
- **Yeni sekme sayfası** — gömülü `sx://newtab/`, saat, arama ve hızlı bağlantılar.
- **Geçmiş** — SQLite ile kalıcı gezinme geçmişi ve menüden geçmiş penceresi.
- **Yer imleri** — yıldız ile ekle/çıkar, yer imi çubuğu ve kalıcı depolama.
- **İndirmeler** — otomatik `~/İndirilenler`'e kayıt, ilerleme göstergeli indirme listesi.
- **Gizli mod** — geçici (ephemeral) oturum; geçmiş ve çerezler diske yazılmaz.
- **Hafif ve hızlı** — Rust + sistem WebKit motoru; ~3.8 MB optimize ikili dosya.
- **Sistem teması** — libadwaita ile açık/koyu temayı otomatik izler.

## Ekran görüntüsü

> Ekran görüntüleri, depoyu küçük tutmak için bu sürümde eklenmemiştir. Yeni sekme
> sayfası `sx://newtab/` adresinde gömülü olarak gelir.

## Teknoloji

| Katman | Kullanılan |
| --- | --- |
| Dil | Rust (2021 edition) |
| Arayüz | GTK 4 + libadwaita (`gtk4`, `libadwaita` crate'leri) |
| Web motoru | WebKitGTK 6.0 (`webkit6` crate) |
| Depolama | SQLite (`rusqlite`, bundled) |
| Yeni sekme | Gömülü HTML/CSS/JS + özel `sx://` şeması |

## Gereksinimler

- Rust 1.80 veya üzeri (rustup önerilir)
- GTK 4.10+
- libadwaita
- WebKitGTK 6.0 (`webkitgtk-6.0`)
- GStreamer medya eklentileri (`gst-plugins-good`, `gst-libav`) — video oynatma için
- `bubblewrap` ve `xdg-dbus-proxy` — WebKit sandbox'ı için

Arch / CachyOS için tek komut:

```bash
sudo pacman -S --needed base-devel rust gtk4 libadwaita webkitgtk-6.0 \
  gst-plugins-good gst-libav bubblewrap xdg-dbus-proxy
```

> Diğer dağıtımlarda paket adları değişebilir (Debian/Ubuntu: `libgtk-4-dev`,
> `libadwaita-1-dev`, `libwebkitgtk-6.0-dev`, `gstreamer1.0-plugins-good`).

## Derleme ve çalıştırma

```bash
git clone https://github.com/Stegizm/Noxide-Browser.git
cd Noxide-Browser

cargo run --release
```

Geliştirme derlemesi:

```bash
cargo build
./target/debug/noxide
```

Test ve lint:

```bash
cargo test
cargo clippy --all-targets
```

## Kurulum

Derlenen ikili dosyayı ve masaüstü girdisini kullanıcı dizinine kurmak için:

```bash
cargo build --release

install -Dm755 target/release/noxide ~/.local/bin/noxide
install -Dm644 data/org.noxide.Browser.desktop \
  ~/.local/share/applications/org.noxide.Browser.desktop
install -Dm644 data/icons/org.noxide.Browser.png \
  ~/.local/share/icons/hicolor/256x256/apps/org.noxide.Browser.png

update-desktop-database ~/.local/share/applications || true
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor || true
```

Ardından uygulama menüsünden **Noxide Browser** ile veya terminalden `noxide` ile açın.
`~/.local/bin` yolunuzda değilse `PATH`'e ekleyin.

## Klavye kısayolları

| Kısayol | İşlev |
| --- | --- |
| `Ctrl+T` | Yeni sekme |
| `Ctrl+W` | Sekmeyi kapat |
| `Ctrl+L` | Adres çubuğuna odaklan |
| `Ctrl+R` / `F5` | Yenile / durdur |
| `Alt+←` / `Alt+→` | Geri / ileri |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Sonraki / önceki sekme |
| `Ctrl+Shift+P` | Yeni gizli pencere |

## Ortam değişkenleri

| Değişken | Açıklama |
| --- | --- |
| `NOXIDE_GPU_MODE` | `on` (tam hızlandırma), `dma` (yalnızca DMA-BUF kapalı), `off` (en uyumlu). NVIDIA'da varsayılan `dma`. |
| `NOXIDE_NO_MEDIA=1` | Medyayı kapatır; GStreamer kodekleri yoksa kullanışlıdır. |
| `NOXIDE_START_URL` | Açılışta bu adresi yükler. |
| `NOXIDE_DEBUG=1` | Hata ayıklama günlüklerini açar. |

> **NVIDIA notu:** Hibrit Intel+NVIDIA sistemlerde WebKitGTK boş/çökük sayfa
> çizebiliyor. Uygulama, NVIDIA algıladığında `WEBKIT_DISABLE_DMABUF_RENDERER`
> (ve gerektiğinde compositing) ayarlarını otomatik uygular. En yüksek performans
> için `NOXIDE_GPU_MODE=on`, en yüksek uyumluluk için `NOXIDE_GPU_MODE=off` deneyin.

## Veri konumları

| Veri | Konum |
| --- | --- |
| Geçmiş + yer imleri | `~/.local/share/noxide/noxide.db` |
| Önbellek | `~/.cache/noxide/` |

## Proje yapısı

```
Noxide-Browser/
├── Cargo.toml
├── data/
│   ├── org.noxide.Browser.desktop   # masaüstü girdisi
│   └── icons/org.noxide.Browser.png # uygulama ikonu
├── resources/
│   ├── home.html                    # gömülü yeni sekme sayfası
│   ├── bg.jpg                       # yeni sekme arka planı
│   └── noxide-logo.png              # marka logosu
└── src/
    ├── main.rs          # giriş noktası + GPU ortam ayarları
    ├── app.rs           # GtkApplication, temalar, eylemler
    ├── config.rs        # sabitler, CSS, arama URL'si
    ├── window.rs        # ana pencere, sekmeler, araç çubuğu, geçmiş/indirme
    ├── tab.rs           # sekme durumu + WebKit ayarları
    ├── address_bar.rs   # URL / arama normalleştirme
    ├── newtab.rs        # sx:// şeması ve gömülü kaynaklar
    └── storage.rs       # SQLite geçmiş + yer imleri
```

## Bilinen durumlar

- Yalnızca **Linux** hedeflenir (GTK4 + WebKitGTK).
- Video oynatma için GStreamer kodekleri gerekir (`gst-plugins-good`, `gst-libav`).
- Reklam engelleme, kararlılık nedeniyle bu sürümde devre dışıdır; ileride tekrar
  eklenebilir.
- Bazı yoğun sitelerde WebKit süreci çökerse sayfa otomatik yeniden yüklenir.

## Yol haritası

- [ ] İndirmede "farklı kaydet" diyaloğu
- [ ] Yer imleri ve geçmiş için gelişmiş yönetim arayüzü
- [ ] Oturum geri yükleme (sekmeleri yeniden açma)
- [ ] Reklam/izleyici engelleme (ABP → WebKit içerik filtresi)
- [ ] Çoklu pencere ve sekme sürükle-bırak sıralama
- [ ] Türkçe/İngilizce arayüz yerelleştirmesi

## Katkı

Katkılar memnuniyetle karşılanır. Lütfen:

1. Depoyu fork'layın ve bir dal açın.
2. `cargo fmt`, `cargo clippy --all-targets` ve `cargo test` çalıştırın.
3. Açıklayıcı bir pull request gönderin.

## Lisans

Bu proje **MIT** lisansı ile yayınlanmıştır. Ayrıntılar için [LICENSE](LICENSE) dosyasına bakın.

## Teşekkür

- Yeni sekme arka plan fotoğrafı: [Jamie Fenn](https://unsplash.com/@jamie452) — Unsplash
- GTK, libadwaita ve WebKitGTK topluluklarına.

<div align="center"><sub>Noxide Browser — Rust + GTK4 + WebKitGTK ile geliştirildi.</sub></div>