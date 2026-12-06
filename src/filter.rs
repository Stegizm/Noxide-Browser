use gtk::glib;
use webkit6::{UserContentFilterStore, UserContentManager};

const BASE_FILTERS: &str = include_str!("../resources/filters/base.txt");

/// ABP (Adblock Plus) sözdizimindeki kuralları WebKit content-blocker JSON'una
/// çevirir. Desteklenmeyen/karmaşık kurallar sessizce atlanır.
pub fn compile(abp: &str) -> String {
    let mut rules: Vec<serde_json::Value> = Vec::new();
    let mut global_selectors: Vec<String> = Vec::new();

    for raw in abp.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
            continue;
        }
        if line.starts_with("@@") {
            continue;
        }

        if let Some(index) = line.find("##") {
            let domain_part = &line[..index];
            let selector = line[index + 2..].trim();
            if selector.is_empty() || domain_part.contains('#') {
                continue;
            }
            if domain_part.is_empty() {
                global_selectors.push(selector.to_string());
            } else {
                let domains: Vec<String> = domain_part
                    .split(',')
                    .filter(|d| !d.is_empty())
                    .map(|d| format!("*{}", d.trim()))
                    .collect();
                rules.push(serde_json::json!({
                    "trigger": { "url-filter": ".*", "if-domain": domains },
                    "action": { "type": "css-display-none", "selector": selector }
                }));
            }
            continue;
        }

        let (pattern, options) = match line.split_once('$') {
            Some((p, o)) => (p, o),
            None => (line, ""),
        };
        if let Some(trigger) = network_trigger(pattern, options) {
            rules.push(serde_json::json!({
                "trigger": trigger,
                "action": { "type": "block" }
            }));
        }
    }

    if !global_selectors.is_empty() {
        rules.push(serde_json::json!({
            "trigger": { "url-filter": ".*" },
            "action": { "type": "css-display-none", "selector": global_selectors.join(",") }
        }));
    }

    serde_json::to_string(&rules).unwrap_or_else(|_| "[]".into())
}

fn network_trigger(pattern: &str, options: &str) -> Option<serde_json::Value> {
    if pattern.is_empty() {
        return None;
    }

    let mut third_party = false;
    let mut include_domains: Vec<String> = Vec::new();
    let mut exclude_domains: Vec<String> = Vec::new();

    for option in options.split(',') {
        match option.trim() {
            "third-party" => third_party = true,
            "" | "~third-party" => {}
            other if other.starts_with("domain=") => {
                for domain in other["domain=".len()..].split('|') {
                    if let Some(excluded) = domain.strip_prefix('~') {
                        exclude_domains.push(format!("*{excluded}"));
                    } else if !domain.is_empty() {
                        include_domains.push(format!("*{domain}"));
                    }
                }
            }
            _ => {}
        }
    }

    let url_filter = pattern_to_regex(pattern);
    if url_filter.is_empty() {
        return None;
    }

    let mut trigger = serde_json::Map::new();
    trigger.insert("url-filter".into(), serde_json::json!(url_filter));
    if third_party {
        trigger.insert("load-type".into(), serde_json::json!(["third-party"]));
    }
    if !include_domains.is_empty() {
        trigger.insert("if-domain".into(), serde_json::json!(include_domains));
    }
    if !exclude_domains.is_empty() {
        trigger.insert("unless-domain".into(), serde_json::json!(exclude_domains));
    }
    Some(serde_json::Value::Object(trigger))
}

fn pattern_to_regex(pattern: &str) -> String {
    let mut body = pattern;
    let mut out = String::new();

    if let Some(rest) = body.strip_prefix("||") {
        out.push_str("^[^:]+://+([^:/]+\\.)?");
        body = rest;
    } else if let Some(rest) = body.strip_prefix('|') {
        out.push('^');
        body = rest;
    }

    let suffix = body.ends_with('|');
    if suffix {
        body = &body[..body.len() - 1];
    }

    let mut literal = String::new();
    for ch in body.chars() {
        match ch {
            '*' => {
                out.push_str(&regex_escape(&literal));
                literal.clear();
                out.push_str(".*");
            }
            '^' => {
                out.push_str(&regex_escape(&literal));
                literal.clear();
                out.push_str("[/:&?]");
            }
            _ => literal.push(ch),
        }
    }
    out.push_str(&regex_escape(&literal));
    if suffix {
        out.push('$');
    }
    out
}

fn regex_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ".*+?()[]{}|\\$^".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn cache_dir() -> std::path::PathBuf {
    glib::user_cache_dir().join("noxide")
}

/// Tüm kaynakları (gömülü + kullanıcı listeleri) birleştirip UserContentManager'a
/// ağ + kozmetik filtreyi kurar.
pub fn install(ucm: &UserContentManager) {
    let mut input = String::from(BASE_FILTERS);

    let user_dir = glib::user_data_dir().join("noxide").join("filters");
    if let Ok(entries) = std::fs::read_dir(&user_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("txt") {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    input.push('\n');
                    input.push_str(&text);
                }
            }
        }
    }

    let rules_json = compile(&input);
    install_rules(ucm, rules_json);
}

fn install_rules(ucm: &UserContentManager, rules_json: String) {
    if rules_json.trim().is_empty() || rules_json == "[]" {
        return;
    }

    let dir = cache_dir();
    if let Err(err) = std::fs::create_dir_all(&dir) {
        eprintln!("[noxide] filtre dizini oluşturulamadı: {err}");
        return;
    }
    let store = UserContentFilterStore::new(&dir.to_string_lossy());
    let source = glib::Bytes::from(rules_json.as_bytes());
    let ucm = ucm.clone();

    glib::spawn_future_local(async move {
        match store.save_future("noxide-base", &source).await {
            Ok(filter) => ucm.add_filter(&filter),
            Err(err) => eprintln!("[noxide] içerik filtresi yüklenemedi: {err}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_rule_becomes_block() {
        let out = compile("||doubleclick.net^");
        assert!(out.contains("\"type\":\"block\""));
        assert!(out.contains("doubleclick"));
        assert!(out.contains("[^:]+"));
    }

    #[test]
    fn cosmetic_rule_becomes_css_display_none() {
        let out = compile("##.adsbygoogle");
        assert!(out.contains("css-display-none"));
        assert!(out.contains("adsbygoogle"));
    }

    #[test]
    fn generated_json_parses() {
        let out = compile("||ads.example^\n##.banner\n||x.example^$third-party");
        assert!(serde_json::from_str::<serde_json::Value>(&out).is_ok());
    }
}