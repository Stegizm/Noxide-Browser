use crate::config;

/// Kullanıcının adres çubuğuna yazdığı metni bir yükleme adresine çevirir.
/// - Açıkça bir şema varsa (http/https/file/sx/about) olduğu gibi bırakır.
/// - Boşluksuz ve nokta içeren girdileri https:// varsayarak dener.
/// - Kalan her şeyi arama sorgusu olarak kabul eder.
pub fn normalize(input: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }

    let lower = input.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.starts_with("sx://")
        || lower.starts_with("about:")
    {
        return Some(input.to_string());
    }

    if !input.contains(char::is_whitespace) && input.contains('.') {
        if let Ok(parsed) = url::Url::parse(&format!("https://{input}")) {
            if parsed.host_str().is_some() {
                return Some(parsed.to_string());
            }
        }
    }

    Some(config::search_url(input))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_returns_none() {
        assert_eq!(normalize("   "), None);
    }

    #[test]
    fn explicit_scheme_is_kept() {
        assert_eq!(
            normalize("https://example.com/x"),
            Some("https://example.com/x".to_string())
        );
    }

    #[test]
    fn bare_domain_gets_https() {
        assert_eq!(
            normalize("example.com"),
            Some("https://example.com/".to_string())
        );
    }

    #[test]
    fn plain_text_becomes_search() {
        let result = normalize("rust programlama").unwrap();
        assert!(result.starts_with(config::SEARCH_PREFIX));
        assert!(result.contains("rust"));
    }
}