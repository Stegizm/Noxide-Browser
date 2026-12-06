pub const APP_ID: &str = "org.noxide.Browser";
pub const APP_NAME: &str = "Noxide Browser";
pub const NEWTAB_URI: &str = "sx://newtab/";
pub const SEARCH_PREFIX: &str = "https://duckduckgo.com/?q=";

pub fn search_url(query: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    format!("{SEARCH_PREFIX}{encoded}")
}

pub const CSS: &str = r#"
.tab-bar {
    padding: 6px 8px 0 8px;
    background: alpha(currentColor, 0.04);
}
.tab-strip {
    padding: 0;
}
.tab {
    border-radius: 8px;
    padding: 2px 6px;
    min-height: 30px;
}
.tab.active {
    background: alpha(currentColor, 0.14);
}
.nox-toolbar {
    padding: 6px 8px;
}
.nox-address {
    border-radius: 8px;
    min-height: 34px;
    padding-left: 12px;
    padding-right: 12px;
}
.bookmarks-bar {
    padding: 2px 10px 6px 10px;
}
.find-bar {
    padding: 6px 10px;
    background: alpha(currentColor, 0.06);
}
.load-progress {
    min-height: 3px;
}
.load-progress trough {
    min-height: 3px;
    border-radius: 0;
}
.load-progress progress {
    min-height: 3px;
    border-radius: 0;
}
.private-badge {
    background: alpha(currentColor, 0.14);
    border-radius: 8px;
    padding: 3px 10px;
    margin-right: 6px;
    font-weight: bold;
    font-size: 12px;
}
"#;