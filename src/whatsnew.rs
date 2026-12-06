use std::sync::atomic::{AtomicBool, Ordering};

static TICKET: AtomicBool = AtomicBool::new(false);

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Süreç başına yalnızca bir kez "true" döner; Yenilikler ekranının tek
/// pencerede açılmasını sağlar.
pub fn first_time() -> bool {
    !TICKET.swap(true, Ordering::SeqCst)
}

/// Verilen sürümün yama notlarını (HTML parçası) döndürür.
fn notes_for(version: &str) -> &'static str {
    match version {
        "0.1.0" => {
            r#"
            <ul>
              <li><b>Sekmeler:</b> sürükle-bırak ile yeniden sıralama, orta tıkla kapatma, sağ tık menüsü (çoğalt / sessize al / kapat).</li>
              <li><b>Adres çubuğu:</b> DuckDuckGo arama + geçmiş/yer imlerinden otomatik tamamlama.</li>
              <li><b>Yer imleri &amp; geçmiş:</b> SQLite ile kalıcı kayıt.</li>
              <li><b>Gizli mod:</b> geçici oturum ve ayrı pencere.</li>
              <li><b>İndirmeler:</b> ilerleme, iptal ve "dosyayı aç" düğmeleri.</li>
              <li><b>Oturum geri yükleme:</b> kapatınca açık sekmeler geri gelir (Ctrl+Shift+T ile son kapatılan sekme).</li>
              <li><b>Bul &amp; yakınlaştırma:</b> Ctrl+F, Ctrl (+/-/0), site başına kalıcı zoom.</li>
              <li><b>Yerel reklam/izleyici engelleme:</b> gömülü filtre listesi + kozmetik gizleme.</li>
              <li><b>UserScript:</b> Greasemonkey tarzı betik desteği.</li>
              <li><b>Video &amp; performans:</b> YouTube donma/çökme düzeltmeleri, erişilebilirlik köprüsü uyarıları giderildi.</li>
            </ul>
            "#
        }
        _ => "",
    }
}

/// `sx://whatsnew` sayfasını (tam HTML) üretir.
pub fn page_html() -> String {
    let version = current_version();
    let notes = notes_for(version);
    let notes = if notes.is_empty() {
        "<p>Bu sürüm için not bulunmuyor.</p>".to_string()
    } else {
        notes.to_string()
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="tr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Yenilikler</title>
<style>
  :root {{ color-scheme: dark light; }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; min-height: 100vh; display: flex; align-items: center; justify-content: center;
    font-family: system-ui, "Noto Sans", sans-serif;
    background: radial-gradient(circle at 30% 20%, #1b2b4a 0%, #0d1117 55%, #05070c 100%);
    color: #e6edf3; padding: 32px;
  }}
  .card {{
    max-width: 680px; width: 100%;
    background: rgba(22, 27, 34, 0.72);
    border: 1px solid rgba(255,255,255,0.09);
    border-radius: 20px; padding: 32px 36px;
    box-shadow: 0 20px 60px rgba(0,0,0,0.5);
    backdrop-filter: blur(10px);
  }}
  .badge {{
    display: inline-block; font-size: 12px; letter-spacing: .12em; text-transform: uppercase;
    color: #8ab4f8; border: 1px solid rgba(138,180,248,.4); border-radius: 999px;
    padding: 4px 12px; margin-bottom: 16px;
  }}
  h1 {{ margin: 0 0 6px; font-size: 28px; }}
  .version {{ color: #8b949e; font-size: 14px; margin-bottom: 24px; }}
  ul {{ margin: 0; padding-left: 20px; line-height: 1.7; }}
  li {{ margin-bottom: 8px; }}
  b {{ color: #ffffff; }}
  .foot {{ margin-top: 28px; font-size: 13px; color: #8b949e; }}
</style>
</head>
<body>
  <main class="card">
    <span class="badge">Noxide Browser</span>
    <h1>Yenilikler</h1>
    <div class="version">Sürüm v{version}</div>
    {notes}
    <div class="foot">Bu pencere sürüm güncellendiğinde otomatik olarak gösterilir.</div>
  </main>
</body>
</html>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_has_version_and_notes() {
        let html = page_html();
        assert!(html.contains(current_version()));
        assert!(html.contains("Yenilikler"));
    }
}
