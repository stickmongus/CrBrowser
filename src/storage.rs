use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}_{}", now_millis(), n)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub search_engine: String,
    pub custom_search_url: String,
    pub home_url: String,
    pub show_bookmark_bar: bool,
    pub restore_session: bool,
    pub close_window_on_last_tab: bool,
    pub adblock_enabled: bool,
    pub popup_blocker_enabled: bool,
    pub adblock_whitelist: Vec<String>,
    pub popup_whitelist: Vec<String>,
    pub accent_color: String,
    pub theme: String,
    pub force_dark_web: bool,
    pub auto_sleep_minutes: u32,
    pub ads_blocked_total: u64,
    pub window_bounds: Option<WindowBounds>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_engine: "google".to_string(),
            custom_search_url: "https://www.google.com/search?q={}".to_string(),
            home_url: "crbrowser://newtab".to_string(),
            show_bookmark_bar: true,
            restore_session: true,
            close_window_on_last_tab: true,
            adblock_enabled: true,
            popup_blocker_enabled: true,
            adblock_whitelist: Vec::new(),
            popup_whitelist: Vec::new(),
            accent_color: "#4f8cff".to_string(),
            theme: "dark".to_string(),
            force_dark_web: false,
            auto_sleep_minutes: 15,
            ads_blocked_total: 0,
            window_bounds: None,
        }
    }
}

impl Settings {
    pub fn search_url_for(&self, query: &str) -> String {
        let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        match self.search_engine.to_lowercase().as_str() {
            "naver" => format!("https://search.naver.com/search.naver?query={encoded}"),
            "bing" => format!("https://www.bing.com/search?q={encoded}"),
            "duckduckgo" => format!("https://duckduckgo.com/?q={encoded}"),
            "custom" if self.custom_search_url.contains("{}") => {
                self.custom_search_url.replace("{}", &encoded)
            }
            _ => format!("https://www.google.com/search?q={encoded}"),
        }
    }

    pub fn search_engine_display(&self) -> &'static str {
        match self.search_engine.to_lowercase().as_str() {
            "naver" => "Naver",
            "bing" => "Bing",
            "duckduckgo" => "DuckDuckGo",
            "custom" => "Custom",
            _ => "Google",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: String,
    pub title: String,
    pub url: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub title: String,
    pub url: String,
    pub visited_at: u64,
    pub visit_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedDialItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionData {
    pub tabs: Vec<SavedTab>,
    pub active_index: usize,
    pub split_right_index: Option<usize>,
    pub split_ratio: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub save_path: String,
    pub total_bytes: u64,
    pub received_bytes: u64,
    pub state: String, // "in_progress" | "completed" | "interrupted" | "cancelled"
    pub started_at: u64,
}

pub struct Storage {
    pub webview_data_dir: PathBuf,
    pub v2_dir: PathBuf,
    pub incognito: bool,
    pub settings: Settings,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub speed_dial: Vec<SpeedDialItem>,
    pub downloads: Vec<DownloadRecord>,
}

impl Storage {
    pub fn load(incognito: bool) -> Self {
        let local_appdata = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let base_dir = local_appdata.join("cBrowser_Data");
        let v2_dir = base_dir.join("cbrowser2");
        let _ = fs::create_dir_all(&v2_dir);

        let webview_data_dir = if incognito {
            let dir = std::env::temp_dir().join(format!(
                "cBrowser_Incognito_{}_{}",
                std::process::id(),
                now_millis()
            ));
            let _ = fs::create_dir_all(&dir);
            dir
        } else {
            let _ = fs::create_dir_all(&base_dir);
            base_dir.clone()
        };

        let mut settings: Settings = read_json(&v2_dir.join("settings.json")).unwrap_or_default();
        // Migrate legacy 1.5.3 engine_setting.txt if v2 settings file doesn't exist yet
        if !v2_dir.join("settings.json").exists() {
            if let Ok(legacy_engine) = fs::read_to_string(base_dir.join("engine_setting.txt")) {
                let e = legacy_engine.trim().to_lowercase();
                if e == "naver" || e == "google" {
                    settings.search_engine = e;
                }
            }
        }

        let mut bookmarks: Vec<Bookmark> =
            read_json(&v2_dir.join("bookmarks.json")).unwrap_or_default();
        if !v2_dir.join("bookmarks.json").exists() {
            if let Ok(legacy_bm) = fs::read_to_string(base_dir.join("bookmarks.txt")) {
                for line in legacy_bm.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Some((title, url)) = trimmed.split_once('|') {
                        bookmarks.push(Bookmark {
                            id: new_id(),
                            title: title.trim().to_string(),
                            url: url.trim().to_string(),
                            created_at: now_millis(),
                        });
                    }
                }
            }
            if bookmarks.is_empty() {
                bookmarks = default_bookmarks();
            }
        }

        let history: Vec<HistoryEntry> = if incognito {
            Vec::new()
        } else {
            read_json(&v2_dir.join("history.json")).unwrap_or_default()
        };

        let speed_dial: Vec<SpeedDialItem> = read_json(&v2_dir.join("speed_dial.json"))
            .unwrap_or_else(default_speed_dial);

        let downloads: Vec<DownloadRecord> = if incognito {
            Vec::new()
        } else {
            read_json(&v2_dir.join("downloads.json")).unwrap_or_default()
        };

        let storage = Self {
            webview_data_dir,
            v2_dir,
            incognito,
            settings,
            bookmarks,
            history,
            speed_dial,
            downloads,
        };
        if !incognito {
            storage.save_settings();
            storage.save_bookmarks();
            storage.save_speed_dial();
        }
        storage
    }

    pub fn save_settings(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("settings.json"), &self.settings);
        }
    }

    pub fn save_bookmarks(&self) {
        write_json(&self.v2_dir.join("bookmarks.json"), &self.bookmarks);
    }

    pub fn save_history(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("history.json"), &self.history);
        }
    }

    pub fn save_speed_dial(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("speed_dial.json"), &self.speed_dial);
        }
    }

    pub fn save_downloads(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("downloads.json"), &self.downloads);
        }
    }

    pub fn load_session(&self) -> Option<SessionData> {
        if self.incognito || !self.settings.restore_session {
            return None;
        }
        let s: SessionData = read_json(&self.v2_dir.join("session.json"))?;
        if s.tabs.is_empty() {
            None
        } else {
            Some(s)
        }
    }

    pub fn save_session(&self, session: &SessionData) {
        if !self.incognito {
            write_json(&self.v2_dir.join("session.json"), session);
        }
    }

    pub fn record_visit(&mut self, url: &str, title: &str) {
        if self.incognito
            || url.is_empty()
            || url.starts_with("crbrowser://")
            || url.starts_with("cbrowser://")
            || url.starts_with("https://cbrowser.example")
            || url.starts_with("about:")
            || url.starts_with("data:")
        {
            return;
        }
        let clean_title = if title.trim().is_empty() { url } else { title };
        let now = now_millis();
        if let Some(existing) = self.history.iter_mut().find(|h| h.url == url) {
            existing.title = clean_title.to_string();
            existing.visited_at = now;
            existing.visit_count = existing.visit_count.saturating_add(1);
        } else {
            self.history.insert(
                0,
                HistoryEntry {
                    id: new_id(),
                    title: clean_title.to_string(),
                    url: url.to_string(),
                    visited_at: now,
                    visit_count: 1,
                },
            );
        }
        self.history.sort_by(|a, b| b.visited_at.cmp(&a.visited_at));
        if self.history.len() > 2000 {
            self.history.truncate(2000);
        }
        self.save_history();
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| b.url == url)
    }

    pub fn toggle_bookmark(&mut self, title: &str, url: &str) -> bool {
        if url.is_empty()
            || url.starts_with("crbrowser://")
            || url.starts_with("cbrowser://")
            || url.starts_with("https://cbrowser.example")
        {
            return false;
        }
        if let Some(idx) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(idx);
            self.save_bookmarks();
            false
        } else {
            self.bookmarks.push(Bookmark {
                id: new_id(),
                title: if title.trim().is_empty() {
                    url.to_string()
                } else {
                    title.to_string()
                },
                url: url.to_string(),
                created_at: now_millis(),
            });
            self.save_bookmarks();
            true
        }
    }

    pub fn cleanup_incognito(&self) {
        if self.incognito {
            let _ = fs::remove_dir_all(&self.webview_data_dir);
        }
    }
}

fn default_bookmarks() -> Vec<Bookmark> {
    let now = now_millis();
    vec![
        Bookmark { id: "bm_google".into(), title: "Google".into(), url: "https://www.google.com".into(), created_at: now },
        Bookmark { id: "bm_youtube".into(), title: "YouTube".into(), url: "https://www.youtube.com".into(), created_at: now },
        Bookmark { id: "bm_naver".into(), title: "Naver".into(), url: "https://www.naver.com".into(), created_at: now },
        Bookmark { id: "bm_github".into(), title: "GitHub".into(), url: "https://github.com".into(), created_at: now },
    ]
}

fn default_speed_dial() -> Vec<SpeedDialItem> {
    vec![
        SpeedDialItem { id: "sd_1".into(), title: "Google".into(), url: "https://www.google.com".into(), color: "#4285f4".into() },
        SpeedDialItem { id: "sd_2".into(), title: "YouTube".into(), url: "https://www.youtube.com".into(), color: "#ff0033".into() },
        SpeedDialItem { id: "sd_3".into(), title: "Naver".into(), url: "https://www.naver.com".into(), color: "#03c75a".into() },
        SpeedDialItem { id: "sd_4".into(), title: "GitHub".into(), url: "https://github.com".into(), color: "#6e40c9".into() },
        SpeedDialItem { id: "sd_5".into(), title: "Gemini".into(), url: "https://gemini.google.com".into(), color: "#1a73e8".into() },
        SpeedDialItem { id: "sd_6".into(), title: "Wikipedia".into(), url: "https://ko.wikipedia.org".into(), color: "#636466".into() },
    ]
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_json<T: Serialize>(path: &Path, val: &T) {
    if let Ok(json) = serde_json::to_string_pretty(val) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, &json).is_ok() {
            let _ = fs::rename(&tmp, path);
        } else {
            let _ = fs::write(path, &json);
        }
    }
}
