use std::cell::RefCell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gtk::glib;
use rusqlite::{params, Connection};

pub type Db = Rc<RefCell<Connection>>;

#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    #[allow(dead_code)]
    pub visited_at: i64,
}

#[derive(Clone, Debug)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
}

/// SQLite veritabanını XDG veri dizininde açar. Dosya açılamazsa belleğe düşer.
pub fn open() -> Db {
    let conn = match file_connection() {
        Ok(conn) => conn,
        Err(err) => {
            eprintln!("[noxide] veritabanı açılamadı, belleğe geçiliyor: {err}");
            Connection::open_in_memory().expect("bellek veritabanı")
        }
    };
    if let Err(err) = init_schema(&conn) {
        eprintln!("[noxide] şema oluşturulamadı: {err}");
    }
    Rc::new(RefCell::new(conn))
}

fn file_connection() -> rusqlite::Result<Connection> {
    let dir = glib::user_data_dir().join("noxide");
    std::fs::create_dir_all(&dir).map_err(|e| {
        rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
            Some(e.to_string()),
        )
    })?;
    Connection::open(dir.join("noxide.db"))
}

fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         CREATE TABLE IF NOT EXISTS history (
             id INTEGER PRIMARY KEY,
             url TEXT NOT NULL,
             title TEXT,
             visited_at INTEGER NOT NULL,
             visit_count INTEGER NOT NULL DEFAULT 1,
             UNIQUE(url)
         );
         CREATE TABLE IF NOT EXISTS bookmarks (
             id INTEGER PRIMARY KEY,
             url TEXT NOT NULL UNIQUE,
             title TEXT,
             created_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS zoom (
             host TEXT PRIMARY KEY,
             level REAL NOT NULL
         );
         CREATE TABLE IF NOT EXISTS permissions (
             host TEXT NOT NULL,
             kind TEXT NOT NULL,
             decision TEXT NOT NULL,
             PRIMARY KEY (host, kind)
         );
         CREATE TABLE IF NOT EXISTS session_tabs (
             url TEXT NOT NULL,
             pos INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS settings (
             key TEXT PRIMARY KEY,
             value TEXT
         );",
    )
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn record_visit(db: &Db, url: &str, title: Option<&str>) {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return;
    }
    let conn = db.borrow();
    let _ = conn.execute(
        "INSERT INTO history (url, title, visited_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(url) DO UPDATE SET
             visited_at = excluded.visited_at,
             title = COALESCE(excluded.title, history.title),
             visit_count = history.visit_count + 1",
        params![url, title, now()],
    );
}

pub fn recent_history(db: &Db, limit: usize) -> Vec<HistoryEntry> {
    let conn = db.borrow();
    let Ok(mut stmt) = conn.prepare(
        "SELECT url, COALESCE(title, ''), visited_at FROM history
         ORDER BY visited_at DESC LIMIT ?1",
    ) else {
        return Vec::new();
    };
    let rows = stmt.query_map(params![limit as i64], |row| {
        Ok(HistoryEntry {
            url: row.get(0)?,
            title: row.get(1)?,
            visited_at: row.get(2)?,
        })
    });
    match rows {
        Ok(iter) => iter.filter_map(Result::ok).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn clear_history(db: &Db) {
    let conn = db.borrow();
    let _ = conn.execute("DELETE FROM history", []);
}

pub fn is_bookmarked(db: &Db, url: &str) -> bool {
    let conn = db.borrow();
    conn.query_row("SELECT 1 FROM bookmarks WHERE url = ?1", params![url], |_| {
        Ok(())
    })
    .is_ok()
}

pub fn add_bookmark(db: &Db, url: &str, title: Option<&str>) {
    let conn = db.borrow();
    let _ = conn.execute(
        "INSERT INTO bookmarks (url, title, created_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(url) DO UPDATE SET title = COALESCE(excluded.title, bookmarks.title)",
        params![url, title, now()],
    );
}

pub fn remove_bookmark(db: &Db, url: &str) {
    let conn = db.borrow();
    let _ = conn.execute("DELETE FROM bookmarks WHERE url = ?1", params![url]);
}

pub fn list_bookmarks(db: &Db) -> Vec<Bookmark> {
    let conn = db.borrow();
    let Ok(mut stmt) =
        conn.prepare("SELECT url, COALESCE(title, '') FROM bookmarks ORDER BY created_at ASC")
    else {
        return Vec::new();
    };
    let rows = stmt.query_map([], |row| {
        Ok(Bookmark {
            url: row.get(0)?,
            title: row.get(1)?,
        })
    });
    match rows {
        Ok(iter) => iter.filter_map(Result::ok).collect(),
        Err(_) => Vec::new(),
    }
}

/// İlk çalıştırmada yer imi çubuğunu varsayılan kısayollarla doldurur.
pub fn seed_defaults(db: &Db) {
    if !list_bookmarks(db).is_empty() {
        return;
    }
    for (title, url) in [
        ("YouTube", "https://www.youtube.com"),
        ("GitHub", "https://github.com"),
        ("Reddit", "https://www.reddit.com"),
        ("Wikipedia", "https://www.wikipedia.org"),
    ] {
        add_bookmark(db, url, Some(title));
    }
}

pub fn get_zoom(db: &Db, host: &str) -> Option<f64> {
    let conn = db.borrow();
    conn.query_row(
        "SELECT level FROM zoom WHERE host = ?1",
        params![host],
        |row| row.get(0),
    )
    .ok()
}

pub fn set_zoom(db: &Db, host: &str, level: f64) {
    let conn = db.borrow();
    let _ = conn.execute(
        "INSERT INTO zoom (host, level) VALUES (?1, ?2)
         ON CONFLICT(host) DO UPDATE SET level = excluded.level",
        params![host, level],
    );
}

/// Daha önce verilmiş izin kararını döndürür: "allow" / "deny".
pub fn get_permission(db: &Db, host: &str, kind: &str) -> Option<String> {
    let conn = db.borrow();
    conn.query_row(
        "SELECT decision FROM permissions WHERE host = ?1 AND kind = ?2",
        params![host, kind],
        |row| row.get(0),
    )
    .ok()
}

pub fn set_permission(db: &Db, host: &str, kind: &str, decision: &str) {
    let conn = db.borrow();
    let _ = conn.execute(
        "INSERT INTO permissions (host, kind, decision) VALUES (?1, ?2, ?3)
         ON CONFLICT(host, kind) DO UPDATE SET decision = excluded.decision",
        params![host, kind, decision],
    );
}

/// Adres çubuğu otomatik tamamlama için geçmiş + yer imlerinden URL'ler.
pub fn completion_urls(db: &Db, limit: usize) -> Vec<String> {
    let conn = db.borrow();
    let mut out: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Ok(mut stmt) =
        conn.prepare("SELECT url FROM history ORDER BY visited_at DESC LIMIT ?1")
    {
        if let Ok(rows) = stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0)) {
            for url in rows.flatten() {
                if seen.insert(url.clone()) {
                    out.push(url);
                }
            }
        }
    }
    if let Ok(mut stmt) =
        conn.prepare("SELECT url FROM bookmarks ORDER BY created_at DESC LIMIT ?1")
    {
        if let Ok(rows) = stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0)) {
            for url in rows.flatten() {
                if seen.insert(url.clone()) {
                    out.push(url);
                }
            }
        }
    }
    out
}

/// Açık sekmelerin URL listesini oturum olarak kaydeder (tek pencere için).
pub fn save_session(db: &Db, urls: &[String]) {
    let conn = db.borrow();
    let _ = conn.execute("DELETE FROM session_tabs", []);
    for (i, url) in urls.iter().enumerate() {
        let _ = conn.execute(
            "INSERT INTO session_tabs (url, pos) VALUES (?1, ?2)",
            params![url, i as i64],
        );
    }
}

pub fn load_session(db: &Db) -> Vec<String> {
    let conn = db.borrow();
    let Ok(mut stmt) = conn.prepare("SELECT url FROM session_tabs ORDER BY pos ASC") else {
        return Vec::new();
    };
    let rows = stmt.query_map([], |r| r.get::<_, String>(0));
    match rows {
        Ok(iter) => iter.filter_map(Result::ok).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn get_setting(db: &Db, key: &str) -> Option<String> {
    let conn = db.borrow();
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .ok()
}

pub fn set_setting(db: &Db, key: &str, value: &str) {
    let conn = db.borrow();
    let _ = conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    );
}