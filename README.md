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
- **Reklam/izleyici engelleme** — gömülü filtre listesi + WebKit içerik filtreleri (ağ ve kozmetik).
- **Userscript desteği** — Greasemonkey tarzı `@match`/`@include` betikleri.
- **Oturum geri yükleme** — kapatınca açık sekmeler geri gelir; `Ctrl+Shift+T` ile son kapatılan sekme.
- **Yenilikler ekranı** — her güncellemeden sonra ilk açılışta sürüm notları gösterilir.
- **Gizli mod** — geçici (ephemeral) oturum; geçmiş ve çerezler diske yazılmaz.
- **Hafif ve hızlı** — Rust + sistem WebKit motoru; ~4.0 MB optimize ikili dosya.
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

### Flatpak (önerilen)

Resmî depodan kurun; güncellemeler otomatik gelir:

```bash
flatpak remote-add --if-not-exists --user noxide \
  https://stegizm.github.io/Noxide-Browser/org.noxide.Browser.flatpakrepo
flatpak install --user noxide org.noxide.Browser
```

Güncelleme:

```bash
flatpak update org.noxide.Browser
```

### Tek dosya bundle

Derlenmiş `.flatpak` paketini indirip kurabilirsiniz:

```bash
flatpak install --user ./noxide-0.1.0.flatpak
```

### Kaynaktan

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
| `Ctrl+F` | Sayfada bul |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Yakınlaştır / uzaklaştır / sıfırla |
| `F11` | Tam ekran |
| `Ctrl+Shift+T` | Kapatılan sekmeyi geri aç |
| `Alt+←` / `Alt+→` | Geri / ileri |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Sonraki / önceki sekme |
| `Ctrl+Shift+P` | Yeni gizli pencere |

## Ortam değişkenleri

| Değişken | Açıklama |
| --- | --- |
| `NOXIDE_GPU_MODE` | `on` (tam hızlandırma, varsayılan), `dma` (yalnızca DMA-BUF kapalı), `off` (en uyumlu). |
| `NOXIDE_NO_MEDIA=1` | Medyayı kapatır; GStreamer kodekleri yoksa kullanışlıdır. |
| `NOXIDE_NO_ADBLOCK=1` | Yerel reklam/izleyici engellemeyi kapatır. |
| `NOXIDE_NO_USERSCRIPTS=1` | Kullanıcı betiklerini yüklemeyi kapatır. |
| `NOXIDE_A11Y=1` | Erişilebilirlik köprüsünü etkin bırakır (varsayılan kapalı). |
| `NOXIDE_START_URL` | Açılışta bu adresi yükler. |
| `NOXIDE_NO_RESTORE=1` | Oturum (sekme) geri yüklemeyi kapatır. |
| `NOXIDE_OPEN_PRIVATE=1` | Açılışta ek gizli pencere açar. |
| `NOXIDE_NON_UNIQUE=1` | Tek örnek kilidini devre dışı bırakır. |
| `NOXIDE_DEBUG=1` | Hata ayıklama günlüklerini açar. |

> **GPU notu:** Hibrit Intel+NVIDIA sistemlerde DMA-BUF kapatmak WebKit sürecini
> çökertiyor. Bu yüzden varsayılan `on`'dur; sorun yaşarsanız `NOXIDE_GPU_MODE=off`
> deneyin.

## Veri konumları

| Veri | Konum |
| --- | --- |
| Geçmiş + yer imleri + oturum | `~/.local/share/noxide/noxide.db` |
| Reklam filtre listeleri | `~/.local/share/noxide/filters/*.txt` (ABP/EasyList biçimi) |
| Kullanıcı betikleri | `~/.local/share/noxide/userscripts/*.js` |
| Önbellek | `~/.cache/noxide/` |

Flatpak ile kurulduğunda bu yollar `~/.var/app/org.noxide.Browser/...` altındadır.

## Proje yapısı

```
Noxide-Browser/
├── Cargo.toml
├── org.noxide.Browser.yml            # Flatpak manifest
├── cargo-sources.json                # Flatpak için vendored crate listesi
├── data/
│   ├── org.noxide.Browser.desktop    # masaüstü girdisi
│   ├── org.noxide.Browser.metainfo.xml # AppStream üst verisi
│   └── icons/org.noxide.Browser.png  # uygulama ikonu
├── resources/
│   ├── home.html                     # gömülü yeni sekme sayfası
│   ├── bg.jpg                        # yeni sekme arka planı
│   ├── noxide-logo.png               # marka logosu
│   └── filters/base.txt              # gömülü temel filtre listesi
└── src/
    ├── main.rs          # giriş noktası + GPU/a11y ortam ayarları
    ├── app.rs           # GtkApplication, temalar, eylemler, oturum
    ├── config.rs        # sabitler, CSS, arama URL'si
    ├── window.rs        # ana pencere, sekmeler, araç çubuğu, geçmiş/indirme
    ├── tab.rs           # sekme durumu + WebKit ayarları
    ├── address_bar.rs   # URL / arama normalleştirme
    ├── newtab.rs        # sx:// şeması, gömülü kaynaklar, Yenilikler
    ├── filter.rs        # ABP → WebKit içerik filtresi derleyici
    ├── userscripts.rs   # Greasemonkey tarzı betik yükleyici
    ├── whatsnew.rs      # sürüm notları sayfası
    └── storage.rs       # SQLite geçmiş, yer imleri, oturum, ayarlar
```

## Bilinen durumlar

- Yalnızca **Linux** hedeflenir (GTK4 + WebKitGTK).
- Video oynatma için GStreamer kodekleri gerekir (`gst-plugins-good`, `gst-libav`).
- **DRM korumalı yayınlar** (Netflix, Disney+ vb.) çalışmaz: WebKitGTK, Google
  Widevine CDM'i paketlemez. YouTube ve gündelik web sorunsuz çalışır.
- Tarayıcı eklentileri (Chrome/Firefox WebExtensions) desteklenmez; yerine yerel
  reklam filtresi ve userscript desteği sunulur.
- Bazı yoğun sitelerde WebKit süreci çökerse sayfa otomatik yeniden yüklenir; üst
  üste 3 çökmede hata sayfası gösterilir.

## Yol haritası

- [x] Oturum geri yükleme (sekmeleri yeniden açma)
- [x] Reklam/izleyici engelleme (ABP → WebKit içerik filtresi)
- [x] Çoklu pencere ve sekme sürükle-bırak sıralama
- [x] Yenilikler (sürüm notları) ekranı
- [ ] İndirmede "farklı kaydet" diyaloğu
- [ ] Yer imleri ve geçmiş için gelişmiş yönetim arayüzü
- [ ] AppImage / taşınabilir paket
- [ ] Widevine CDM algılama (kullanıcı sağlar)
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