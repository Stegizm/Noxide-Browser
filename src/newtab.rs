use std::sync::Once;

const HOME_HTML: &[u8] = include_bytes!("../resources/home.html");
const BG_JPG: &[u8] = include_bytes!("../resources/bg.jpg");
const LOGO_PNG: &[u8] = include_bytes!("../resources/noxide-logo.png");

static REGISTER: Once = Once::new();

/// Yeni sekme sayfasını, Cargo sürümü gömülü olacak şekilde üretir.
pub fn home_html() -> String {
    let version = format!("v{} Alpha", env!("CARGO_PKG_VERSION"));
    String::from_utf8_lossy(HOME_HTML).replace("__NOXIDE_VERSION__", &version)
}

/// `sx://newtab/...` özel şemasını WebKit'e kaydeder ve gömülü kaynakları sunar.
pub fn register_scheme() {
    REGISTER.call_once(|| {
        let Some(context) = webkit6::WebContext::default() else {
            return;
        };

        context.register_uri_scheme("sx", |request| {
            let uri = request.uri().map(|u| u.to_string()).unwrap_or_default();
            let host = url::Url::parse(&uri)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_default();

            if host == "whatsnew" {
                let body = crate::whatsnew::page_html().into_bytes();
                let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from(&body[..]));
                request.finish(&stream, body.len() as i64, Some("text/html; charset=utf-8"));
                return;
            }

            let path = request.path().map(|p| p.to_string()).unwrap_or_default();
            let name = path.trim_start_matches('/');
            let name = if name.is_empty() { "index.html" } else { name };

            if matches!(name, "index.html" | "home.html") {
                let body = home_html().into_bytes();
                let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from(&body[..]));
                request.finish(&stream, body.len() as i64, Some("text/html; charset=utf-8"));
                return;
            }

            let (bytes, content_type): (&'static [u8], &'static str) = match name {
                "bg.jpg" => (BG_JPG, "image/jpeg"),
                "noxide-logo.png" => (LOGO_PNG, "image/png"),
                _ => {
                    let body: &'static [u8] = b"Not Found";
                    let stream =
                        gio::MemoryInputStream::from_bytes(&glib::Bytes::from_static(body));
                    request.finish(&stream, body.len() as i64, Some("text/plain"));
                    return;
                }
            };

            let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_static(bytes));
            request.finish(&stream, bytes.len() as i64, Some(content_type));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_html_has_version() {
        let html = home_html();
        assert!(html.contains("id=\"version\""));
        assert!(html.contains(&format!("v{} Alpha", env!("CARGO_PKG_VERSION"))));
        assert!(!html.contains("__NOXIDE_VERSION__"));
    }
}