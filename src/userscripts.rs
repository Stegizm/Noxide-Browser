use gtk::glib;
use webkit6::{
    UserContentInjectedFrames, UserContentManager, UserScript, UserScriptInjectionTime,
};

#[derive(Default)]
struct Metadata {
    matches: Vec<String>,
    excludes: Vec<String>,
    run_at_start: bool,
}

/// `~/.local/share/noxide/userscripts/*.js` altındaki kullanıcı betiklerini
/// (Greasemonkey tarzı) okur ve WebKit'e enjekte eder.
pub fn install(ucm: &UserContentManager) {
    let dir = glib::user_data_dir().join("noxide").join("userscripts");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("js") {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let meta = parse_metadata(&source);
        let allow: Vec<&str> = meta.matches.iter().map(|s| s.as_str()).collect();
        let block: Vec<&str> = meta.excludes.iter().map(|s| s.as_str()).collect();
        let time = if meta.run_at_start {
            UserScriptInjectionTime::Start
        } else {
            UserScriptInjectionTime::End
        };
        let script = UserScript::new(
            &source,
            UserContentInjectedFrames::AllFrames,
            time,
            &allow,
            &block,
        );
        ucm.add_script(&script);
        if std::env::var_os("NOXIDE_DEBUG").is_some() {
            eprintln!("[noxide] userscript yüklendi: {}", path.display());
        }
    }
}

fn parse_metadata(source: &str) -> Metadata {
    let mut meta = Metadata::default();
    for line in source.lines() {
        let line = line.trim();
        let Some(rest) = line
            .strip_prefix("//")
            .or_else(|| line.strip_prefix("/*"))
            .or_else(|| line.strip_prefix('*'))
        else {
            continue;
        };
        let rest = rest.trim().trim_end_matches("*/").trim();
        if let Some(value) = rest.strip_prefix("@match").or_else(|| rest.strip_prefix("@include"))
        {
            if let Some(domain) = host_from_pattern(value.trim()) {
                meta.matches.push(domain);
            }
        } else if let Some(value) = rest.strip_prefix("@exclude") {
            if let Some(domain) = host_from_pattern(value.trim()) {
                meta.excludes.push(domain);
            }
        } else if rest.starts_with("@run-at") && rest.contains("document-start") {
            meta.run_at_start = true;
        }
    }
    meta
}

/// Eşleşme deseninden alan adını çıkarır (WebKit allow/block listesi alan adı
/// bekler): `*://*.youtube.com/*` -> `*.youtube.com`, `*` -> `*`.
fn host_from_pattern(pattern: &str) -> Option<String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return None;
    }
    if pattern == "*" {
        return Some("*".to_string());
    }
    let after_scheme = match pattern.split_once("://") {
        Some((_, rest)) => rest,
        None => pattern,
    };
    let host = after_scheme.split('/').next().unwrap_or(after_scheme);
    let host = host.trim_start_matches('.');
    if host.is_empty() || host == "*" {
        Some("*".to_string())
    } else {
        Some(host.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_hosts() {
        assert_eq!(
            host_from_pattern("*://*.youtube.com/*").as_deref(),
            Some("*.youtube.com")
        );
        assert_eq!(host_from_pattern("https://example.com/").as_deref(), Some("example.com"));
        assert_eq!(host_from_pattern("*").as_deref(), Some("*"));
    }

    #[test]
    fn parses_metadata() {
        let src = "// ==UserScript==\n// @match *://*.example.com/*\n// @run-at document-start\n// ==/UserScript==\nconsole.log(1);";
        let meta = parse_metadata(src);
        assert_eq!(meta.matches, vec!["*.example.com".to_string()]);
        assert!(meta.run_at_start);
    }
}