use std::sync::Once;

const HOME_HTML: &[u8] = include_bytes!("../resources/home.html");
const BG_JPG: &[u8] = include_bytes!("../resources/bg.jpg");
const LOGO_PNG: &[u8] = include_bytes!("../resources/noxide-logo.png");

static REGISTER: Once = Once::new();

/// `sx://newtab/...` özel şemasını WebKit'e kaydeder ve gömülü kaynakları sunar.
pub fn register_scheme() {
    REGISTER.call_once(|| {
        let Some(context) = webkit6::WebContext::default() else {
            return;
        };

        context.register_uri_scheme("sx", |request| {
            let path = request.path().map(|p| p.to_string()).unwrap_or_default();
            let name = path.trim_start_matches('/');
            let name = if name.is_empty() { "index.html" } else { name };

            let (bytes, content_type): (&'static [u8], &'static str) = match name {
                "index.html" | "home.html" => (HOME_HTML, "text/html; charset=utf-8"),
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