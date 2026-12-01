// SPDX-License-Identifier: GPL-3.0-or-later
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    pub ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub url: String,
    pub name: String,
    pub path: String,
    pub ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionRecord {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub source: String,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    #[serde(default)]
    pub pinned: bool,
}

fn enabled_by_default() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClosedTab {
    pub title: String,
    pub url: String,
    pub ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {

    pub download_dir: String,
    pub history: Vec<HistoryEntry>,
    pub bookmarks: Vec<Bookmark>,
    pub recently_closed: Vec<ClosedTab>,
    pub last_session: Vec<String>,
    pub restore_session: bool,

    pub suspend_after_min: u32,

    pub suspend_on_new_tab: bool,

    pub max_live_tabs: u32,

    #[serde(default)]
    pub extreme_ram_saver: bool,

    pub accent_color: String,

    pub theme: String,
    pub dark_mode: bool,

    pub downloads: Vec<DownloadRecord>,

    pub extensions: Vec<ExtensionRecord>,
    pub text_scale: u32,
    pub font_family: String,
    pub show_bookmarks_bar: bool,

    pub search_engine: String,

    pub homepage: String,

    pub startup_behavior: String,

    pub shields_enabled: bool,
    pub shields_adblock_mode: String,
    pub shields_youtube_adblock: bool,
    pub shields_cookie_block: bool,
    pub shields_fingerprint_block: bool,
    pub shields_total_blocked: u64,

    pub block_trackers: bool,
    pub https_only: bool,
    pub do_not_track: bool,
    pub block_popups: bool,
    pub clear_on_exit: bool,

    pub hardware_acceleration: bool,
    pub preload_pages: bool,
    pub enable_smooth_scrolling: bool,

    pub google_name: String,
    pub google_email: String,
    pub google_avatar_url: String,

    pub enable_spell_check: bool,
    pub custom_user_agent: String,

    pub identity_json: String,

    pub proxy_url: String,

    #[serde(skip)]
    pub dirty: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            download_dir: downloads_dir().display().to_string(),
            history: Vec::new(),
            bookmarks: Vec::new(),
            recently_closed: Vec::new(),
            last_session: Vec::new(),
            restore_session: true,
            suspend_after_min: 1,
            suspend_on_new_tab: true,
            max_live_tabs: 1,
            extreme_ram_saver: true,
            accent_color: "#7c6bff".into(),
            theme: "midnight".into(),
            dark_mode: true,
            downloads: Vec::new(),
            extensions: Vec::new(),
            text_scale: 100,
            font_family: "system".into(),
            show_bookmarks_bar: false,
            search_engine: "google".into(),
            homepage: String::new(),
            startup_behavior: "restore".into(),
            shields_enabled: true,
            shields_adblock_mode: "aggressive".into(),
            shields_youtube_adblock: true,
            shields_cookie_block: true,
            shields_fingerprint_block: true,
            shields_total_blocked: 0,
            block_trackers: true,
            https_only: true,
            do_not_track: true,
            block_popups: true,
            clear_on_exit: false,
            hardware_acceleration: true,
            preload_pages: false,
            enable_smooth_scrolling: true,
            google_name: String::new(),
            google_email: String::new(),
            google_avatar_url: String::new(),
            enable_spell_check: true,
            custom_user_agent: String::new(),
            identity_json: String::new(),
            proxy_url: String::new(),
            dirty: false,
        }
    }
}

impl Profile {
    pub fn load() -> Self {
        let path = profile_path();
        let Ok(bytes) = fs::read_to_string(&path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&bytes) {
            Ok(profile) => profile,
            Err(err) => {

                eprintln!("[ARther] profile.json is unreadable ({err}); keeping a backup");
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let backup = path.with_extension(format!("json.corrupt-{stamp}"));
                let _ = fs::write(&backup, bytes.as_bytes());
                Self::default()
            }
        }
    }

    pub fn save(&self) {
        if is_private() {
            return;
        }
        let p = profile_path();
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = p.with_extension("json.tmp");
        if fs::write(&tmp, serde_json::to_vec(self).unwrap_or_default()).is_ok() {
            let _ = fs::rename(&tmp, &p);
        }
    }

    pub fn flush_if_dirty(&mut self) {
        if self.dirty {
            self.dirty = false;
            self.save();
        }
    }

    pub fn push_history(&mut self, url: &str, title: &str) {
        if is_private() {
            return;
        }
        if url.is_empty() || url.starts_with("arther:") {
            return;
        }
        let ts = now();
        let mut last_is_same = false;
        if let Some(last) = self.history.last_mut() {
            if last.url == url {
                last.ts = ts;
                if !title.is_empty() {
                    last.title = title.into();
                }
                last_is_same = true;
            }
        }
        if !last_is_same {
            self.history.push(HistoryEntry {
                url: url.into(),
                title: title.into(),
                ts,
            });
        }

        if self.history.len() > 5000 {
            self.history.drain(0..self.history.len() - 5000);
        }
        self.dirty = true;
    }

    pub fn delete_history_item(&mut self, url: &str, ts: u64) {
        self.history.retain(|h| !(h.url == url && (ts == 0 || h.ts == ts)));
        self.save();
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.save();
    }

    pub fn clear_history_range(&mut self, hours: u64) {
        if hours == 0 {
            self.clear_history();
            return;
        }
        let cutoff = now().saturating_sub(hours * 3600);
        self.history.retain(|h| h.ts < cutoff);
        self.save();
    }

    pub fn toggle_bookmark(&mut self, url: &str, title: &str) -> bool {
        if let Some(idx) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(idx);
            self.save();
            false
        } else {
            self.bookmarks.push(Bookmark {
                title: title.into(),
                url: url.into(),
                ts: now(),
            });
            self.save();
            true
        }
    }

    pub fn remove_bookmark(&mut self, url: &str) -> bool {
        if let Some(idx) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(idx);
            self.save();
            true
        } else {
            false
        }
    }

    pub fn update_bookmark(&mut self, old_url: &str, title: &str, url: &str) -> bool {
        if let Some(b) = self.bookmarks.iter_mut().find(|b| b.url == old_url) {
            b.title = title.to_string();
            b.url = url.to_string();
            self.save();
            true
        } else {
            false
        }
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| b.url == url)
    }

    pub fn push_download(&mut self, url: &str, name: &str, path: &str) {
        self.downloads.retain(|d| d.path != path);
        self.downloads.push(DownloadRecord {
            url: url.into(),
            name: name.into(),
            path: path.into(),
            ts: now(),
        });
        if self.downloads.len() > 100 {
            self.downloads.drain(0..self.downloads.len() - 100);
        }
        self.dirty = true;
    }

    pub fn upsert_extension(&mut self, ext: ExtensionRecord) {
        if let Some(existing) = self.extensions.iter_mut().find(|e| e.id == ext.id) {
            *existing = ext;
        } else {
            self.extensions.push(ext);
        }
        self.dirty = true;
    }

    pub fn remove_extension(&mut self, id: &str) {
        self.extensions.retain(|e| e.id != id);
        self.dirty = true;
    }

    pub fn increment_shields_blocked(&mut self, count: u64) {
        self.shields_total_blocked = self.shields_total_blocked.saturating_add(count);
        self.dirty = true;
    }

    pub fn push_closed(&mut self, title: &str, url: &str) {
        if url.is_empty() || url == "about:blank" {
            return;
        }
        self.recently_closed.insert(
            0,
            ClosedTab {
                title: title.into(),
                url: url.into(),
                ts: now(),
            },
        );
        self.recently_closed.truncate(50);
        self.save();
    }

    pub fn pop_closed(&mut self) -> Option<ClosedTab> {
        let t = self.recently_closed.first().cloned();
        if t.is_some() {
            self.recently_closed.remove(0);
            self.save();
        }
        t
    }

    pub fn search_url(&self) -> &str {
        match self.search_engine.as_str() {
            "bing" => "https://www.bing.com/search?q=",
            "duckduckgo" => "https://duckduckgo.com/?q=",
            "yahoo" => "https://search.yahoo.com/search?p=",
            "ecosia" => "https://www.ecosia.org/search?q=",
            _ => "https://www.google.com/search?q=",
        }
    }
}

pub fn bootstrap_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ARther")
}

pub fn custom_data_dir() -> Option<PathBuf> {
    let text = fs::read_to_string(bootstrap_dir().join("location.txt")).ok()?;
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let p = PathBuf::from(text);
    if p.is_absolute() && fs::create_dir_all(&p).is_ok() {
        Some(p)
    } else {
        None
    }
}

pub static ACCOUNT_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
pub static PRIVATE_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn is_private() -> bool {
    PRIVATE_MODE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn data_dir() -> PathBuf {
    if let Some(p) = ACCOUNT_DIR.get() {
        return p.clone();
    }
    custom_data_dir().unwrap_or_else(bootstrap_dir)
}

pub fn set_custom_data_dir(target: &Path) -> std::io::Result<()> {
    fs::create_dir_all(target)?;
    let probe = target.join(".arther-write-test");
    fs::write(&probe, b"ok")?;
    let _ = fs::remove_file(&probe);
    let from = data_dir();
    for name in ["profile.json", "vault.json"] {
        let src = from.join(name);
        let dst = target.join(name);
        if src.is_file() && !dst.exists() {
            fs::copy(&src, &dst)?;
        }
    }
    let boot = bootstrap_dir();
    fs::create_dir_all(&boot)?;
    fs::write(boot.join("location.txt"), target.display().to_string())
}

fn profile_path() -> PathBuf {
    data_dir().join("profile.json")
}

pub fn downloads_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Downloads")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
