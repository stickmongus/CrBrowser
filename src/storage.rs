use crate::ext_store::BrowserExtensionMeta;
use crate::extensions::UserScript;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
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
    pub adblock_auto_update: bool,
    pub adblock_last_updated_ms: u64,
    pub adblock_custom_domains: Vec<String>,
    pub adblock_allowed_domains: Vec<String>,
    pub adblock_custom_cosmetic: Vec<String>,
    pub popup_whitelist: Vec<String>,
    pub accent_color: String,
    pub theme: String,
    pub force_dark_web: bool,
    pub force_dark_sites: Vec<String>,
    pub force_dark_excluded_sites: Vec<String>,
    pub auto_sleep_minutes: u32,
    pub ads_blocked_total: u64,
    pub window_bounds: Option<WindowBounds>,
    pub ext_youtube_enhancer: bool,
    pub ext_youtube_hide_shorts: bool,
    pub ext_cookie_blocker: bool,
    pub ext_clear_urls: bool,
    pub ext_inline_translate: bool,
    pub site_zooms: HashMap<String, f64>,
    pub block_notifications_by_default: bool,
    pub https_first: bool,
    pub site_permissions: HashMap<String, HashMap<String, String>>,
    pub vertical_tabs: bool,
    pub vertical_tabs_collapsed: bool,
    pub search_suggestions: bool,
    pub autofill_enabled: bool,
    pub password_autosave: bool,
    pub clear_on_exit: bool,
    pub confirm_close_multiple_tabs: bool,
    pub download_dir: String,
    pub ask_download_location: bool,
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
            adblock_auto_update: true,
            adblock_last_updated_ms: 0,
            adblock_custom_domains: Vec::new(),
            adblock_allowed_domains: Vec::new(),
            adblock_custom_cosmetic: Vec::new(),
            popup_whitelist: Vec::new(),
            accent_color: "#4f8cff".to_string(),
            theme: "dark".to_string(),
            force_dark_web: false,
            force_dark_sites: Vec::new(),
            force_dark_excluded_sites: Vec::new(),
            auto_sleep_minutes: 15,
            ads_blocked_total: 0,
            window_bounds: None,
            ext_youtube_enhancer: true,
            ext_youtube_hide_shorts: false,
            ext_cookie_blocker: true,
            ext_clear_urls: true,
            ext_inline_translate: true,
            site_zooms: HashMap::new(),
            block_notifications_by_default: true,
            https_first: false,
            site_permissions: HashMap::new(),
            vertical_tabs: false,
            vertical_tabs_collapsed: false,
            search_suggestions: true,
            autofill_enabled: true,
            password_autosave: true,
            clear_on_exit: false,
            confirm_close_multiple_tabs: false,
            download_dir: String::new(),
            ask_download_location: false,
        }
    }
}

impl Settings {
    /// Returns true if Chromium Auto Dark (`Emulation.setAutoDarkModeOverride`) should be applied
    /// to `host` under the current theme, global `force_dark_web`, and per-site lists.
    pub fn is_auto_dark_enabled_for_host(&self, raw_host: &str) -> bool {
        if self.theme == "light" {
            return false;
        }
        let host = raw_host.trim().trim_end_matches('.').to_ascii_lowercase();
        if host.is_empty() {
            return false;
        }
        if self.force_dark_web {
            !crate::adblock::is_host_whitelisted(&host, &self.force_dark_excluded_sites)
        } else {
            crate::adblock::is_host_whitelisted(&host, &self.force_dark_sites)
        }
    }

    pub fn is_auto_dark_enabled_for_url(&self, url: &str) -> bool {
        if url.is_empty() || crate::pages::is_internal_url(url) {
            return false;
        }
        let Some(host) = crate::adblock::extract_host(url) else {
            return false;
        };
        self.is_auto_dark_enabled_for_host(&host)
    }

    /// Toggles Auto Dark for a specific `host` (adds/removes from `force_dark_excluded_sites` when
    /// global `force_dark_web` is ON, or `force_dark_sites` when global `force_dark_web` is OFF).
    /// Returns `Some((normalized_host, now_enabled_for_site))`.
    pub fn toggle_site_force_dark(&mut self, raw_host: &str) -> Option<(String, bool)> {
        let host = raw_host.trim().trim_end_matches('.').to_ascii_lowercase();
        if host.is_empty() {
            return None;
        }
        if self.force_dark_web {
            self.force_dark_sites.retain(|h| !h.eq_ignore_ascii_case(&host));
            if self.force_dark_excluded_sites.iter().any(|h| h.eq_ignore_ascii_case(&host)) {
                self.force_dark_excluded_sites
                    .retain(|h| !h.eq_ignore_ascii_case(&host));
                Some((host, true))
            } else {
                self.force_dark_excluded_sites.push(host.clone());
                Some((host, false))
            }
        } else {
            self.force_dark_excluded_sites
                .retain(|h| !h.eq_ignore_ascii_case(&host));
            if self.force_dark_sites.iter().any(|h| h.eq_ignore_ascii_case(&host)) {
                self.force_dark_sites.retain(|h| !h.eq_ignore_ascii_case(&host));
                Some((host, false))
            } else {
                self.force_dark_sites.push(host.clone());
                Some((host, true))
            }
        }
    }

    pub fn search_url_for(&self, query: &str) -> String {
        let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        match self.search_engine.to_lowercase().as_str() {
            "naver" => format!("https://search.naver.com/search.naver?query={encoded}"),
            "bing" => format!("https://www.bing.com/search?q={encoded}"),
            "duckduckgo" => format!("https://duckduckgo.com/?q={encoded}"),
            "custom"
                if self.custom_search_url.contains("{}")
                    && is_http_or_https_url(self.custom_search_url.trim()) =>
            {
                self.custom_search_url.trim().replace("{}", &encoded)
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
    #[serde(default)]
    pub folder: String,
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
pub struct TabGroup {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub collapsed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileInfo {
    pub id: String,
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
    #[serde(default)]
    pub group_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionData {
    pub tabs: Vec<SavedTab>,
    pub active_index: usize,
    pub split_right_index: Option<usize>,
    pub split_ratio: f32,
    #[serde(default)]
    pub active_pane: crate::state::ActivePane,
    #[serde(default)]
    pub groups: Vec<TabGroup>,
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
    #[serde(default)]
    pub speed_bps: u64,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub needs_confirm: bool,
    #[serde(default)]
    pub security_blocked: bool,
    #[serde(default)]
    pub direct_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceFile {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuickNote {
    pub content: String,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub host: String,
    pub excerpt: String,
    #[serde(default)]
    pub tag: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspacePreset {
    pub id: String,
    pub name: String,
    pub color: String,
    pub tabs: Vec<SavedTab>,
    pub created_at: u64,
}

pub struct Storage {
    pub base_dir: PathBuf,
    pub profile_id: String,
    pub profile_name: String,
    pub webview_data_dir: PathBuf,
    pub v2_dir: PathBuf,
    pub incognito: bool,
    pub settings: Settings,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub speed_dial: Vec<SpeedDialItem>,
    pub downloads: Vec<DownloadRecord>,
    pub userscripts: Vec<UserScript>,
    pub quick_note: QuickNote,
    pub scraps: Vec<ScrapItem>,
    pub browser_extensions: Vec<BrowserExtensionMeta>,
    pub workspaces: Vec<WorkspacePreset>,
}

pub fn is_http_or_https_url(raw: &str) -> bool {
    let t = raw.trim();
    (t.len() >= 7 && t.is_char_boundary(7) && t[..7].eq_ignore_ascii_case("http://"))
        || (t.len() >= 8 && t.is_char_boundary(8) && t[..8].eq_ignore_ascii_case("https://"))
}

pub fn is_valid_hex_color(raw: &str) -> bool {
    let t = raw.trim();
    t.len() == 7 && t.starts_with('#') && t[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn sanitize_hex_color(raw: &str, fallback: &str) -> String {
    let t = raw.trim();
    if is_valid_hex_color(t) {
        t.to_string()
    } else {
        fallback.to_string()
    }
}

pub fn sanitize_home_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return "crbrowser://newtab".to_string();
    }
    if let Some(rest) = t.strip_prefix("cbrowser://") {
        let route = rest.trim();
        return if route.is_empty() {
            "crbrowser://newtab".to_string()
        } else {
            format!("crbrowser://{route}")
        };
    }
    if crate::pages::is_internal_url(t) || is_http_or_https_url(t) {
        t.to_string()
    } else {
        "crbrowser://newtab".to_string()
    }
}

pub fn sanitize_custom_search_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    if is_http_or_https_url(t) && t.contains("{}") {
        t.to_string()
    } else {
        String::new()
    }
}

/// Normalizes a URL for deduplication: lowercases ONLY scheme & host, trims trailing slash on
/// path (preserving case sensitivity of path, query, and fragment per RFC 3986).
pub fn canonical_url_dedupe_key(raw: &str) -> String {
    let t = raw.trim();
    if let Ok(mut parsed) = url::Url::parse(t) {
        let mut s = parsed.as_str().to_string();
        if parsed.query().is_none() && parsed.fragment().is_none() && parsed.path() == "/" {
            s = s.trim_end_matches('/').to_string();
        } else if parsed.query().is_none()
            && parsed.fragment().is_none()
            && parsed.path().ends_with('/')
            && parsed.path().len() > 1
        {
            let trimmed_path = parsed.path().trim_end_matches('/').to_string();
            parsed.set_path(&trimmed_path);
            s = parsed.as_str().to_string();
        }
        s
    } else {
        t.trim_end_matches('/').to_string()
    }
}

pub fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim();
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn cleanup_incognito_dir(dir: &Path) {
    for attempt in 0..4 {
        if !dir.exists() {
            return;
        }
        if fs::remove_dir_all(dir).is_ok() {
            return;
        }
        if attempt < 3 {
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }
}

pub fn sanitize_profile_id(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(32)
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}

fn default_profiles() -> Vec<ProfileInfo> {
    vec![ProfileInfo {
        id: "default".to_string(),
        name: "기본 프로필".to_string(),
        color: "#4f8cff".to_string(),
    }]
}

impl Storage {
    pub fn adblock_cache_dir(&self) -> PathBuf {
        self.base_dir.join("adblock_lists")
    }
    pub fn load(incognito: bool, raw_profile_id: &str) -> Self {
        let local_appdata = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let base_dir = local_appdata.join("cBrowser_Data");
        let _ = fs::create_dir_all(&base_dir);

        let profile_id = sanitize_profile_id(raw_profile_id);
        let profiles_path = base_dir.join("profiles.json");
        let mut profiles: Vec<ProfileInfo> =
            read_json(&profiles_path).unwrap_or_else(default_profiles);
        if !profiles.iter().any(|p| p.id == "default") {
            profiles.insert(
                0,
                ProfileInfo {
                    id: "default".to_string(),
                    name: "기본 프로필".to_string(),
                    color: "#4f8cff".to_string(),
                },
            );
        }
        let profile_name = profiles
            .iter()
            .find(|p| p.id == profile_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| {
                if profile_id == "default" {
                    "기본 프로필".to_string()
                } else {
                    profile_id.clone()
                }
            });

        let (profile_root, v2_dir) = if profile_id == "default" {
            (base_dir.clone(), base_dir.join("cbrowser2"))
        } else {
            let proot = base_dir.join("profiles").join(&profile_id);
            (proot.clone(), proot.join("cbrowser2"))
        };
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
            let _ = fs::create_dir_all(&profile_root);
            profile_root
        };

        let settings_path = v2_dir.join("settings.json");
        let settings_existed = settings_path.exists();
        let (mut settings, settings_read_ok) = read_json_with_backup::<Settings>(&settings_path);
        let mut settings_needs_save = !settings_existed;
        // Migrate legacy cbrowser:// home URL prefix to crbrowser://
        if let Some(rest) = settings.home_url.strip_prefix("cbrowser://") {
            settings.home_url = format!("crbrowser://{rest}");
            settings_needs_save = true;
        }
        // Migrate legacy 1.5.3 engine_setting.txt ONLY for the default profile on first v2 run
        if !settings_existed && profile_id == "default" {
            if let Ok(legacy_engine) = fs::read_to_string(base_dir.join("engine_setting.txt")) {
                let e = legacy_engine.trim().to_lowercase();
                if e == "naver" || e == "google" {
                    settings.search_engine = e;
                }
            }
        }

        let bm_path = v2_dir.join("bookmarks.json");
        let bm_existed = bm_path.exists();
        let (mut bookmarks, bm_read_ok) = read_json_with_backup::<Vec<Bookmark>>(&bm_path);
        let bm_needs_save = !bm_existed;
        if !bm_existed {
            if profile_id == "default" {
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
                                folder: String::new(),
                                created_at: now_millis(),
                            });
                        }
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

        let sd_path = v2_dir.join("speed_dial.json");
        let sd_existed = sd_path.exists();
        let (speed_dial, sd_read_ok) = match read_json_status::<Vec<SpeedDialItem>>(&sd_path) {
            JsonLoad::Ok(v) => (v, true),
            JsonLoad::Missing => (default_speed_dial(), true),
            JsonLoad::Corrupt => {
                backup_corrupt_file(&sd_path);
                (default_speed_dial(), true)
            }
            JsonLoad::IoError => (default_speed_dial(), false),
        };
        let sd_needs_save = !sd_existed;

        let mut downloads: Vec<DownloadRecord> = if incognito {
            Vec::new()
        } else {
            read_json(&v2_dir.join("downloads.json")).unwrap_or_default()
        };
        let mut fixed_stale_downloads = false;
        for d in &mut downloads {
            if d.state == "in_progress" {
                d.state = "interrupted".to_string();
                d.paused = false;
                d.needs_confirm = false;
                d.direct_mode = false;
                d.speed_bps = 0;
                fixed_stale_downloads = true;
            } else if d.needs_confirm || d.direct_mode {
                d.needs_confirm = false;
                d.direct_mode = false;
                fixed_stale_downloads = true;
            }
        }

        let userscripts: Vec<UserScript> =
            read_json(&v2_dir.join("userscripts.json")).unwrap_or_default();

        let quick_note: QuickNote = read_json(&v2_dir.join("notes.json")).unwrap_or_default();
        let scraps: Vec<ScrapItem> = read_json(&v2_dir.join("scraps.json")).unwrap_or_default();
        let browser_extensions: Vec<BrowserExtensionMeta> =
            read_json(&v2_dir.join("browser_extensions.json")).unwrap_or_default();
        let workspaces: Vec<WorkspacePreset> =
            read_json(&v2_dir.join("workspaces.json")).unwrap_or_default();

        let storage = Self {
            base_dir,
            profile_id,
            profile_name,
            webview_data_dir,
            v2_dir,
            incognito,
            settings,
            bookmarks,
            history,
            speed_dial,
            downloads,
            userscripts,
            quick_note,
            scraps,
            browser_extensions,
            workspaces,
        };
        if !incognito {
            if settings_needs_save && settings_read_ok {
                storage.save_settings();
            }
            if bm_needs_save && bm_read_ok {
                storage.save_bookmarks();
            }
            if sd_needs_save && sd_read_ok {
                storage.save_speed_dial();
            }
            if fixed_stale_downloads {
                storage.save_downloads();
            }
        }
        storage
    }

    pub fn list_profiles(&self) -> Vec<ProfileInfo> {
        let mut profiles: Vec<ProfileInfo> =
            read_json(&self.base_dir.join("profiles.json")).unwrap_or_else(default_profiles);
        if !profiles.iter().any(|p| p.id == "default") {
            profiles.insert(
                0,
                ProfileInfo {
                    id: "default".to_string(),
                    name: "기본 프로필".to_string(),
                    color: "#4f8cff".to_string(),
                },
            );
        }
        profiles
    }

    pub fn create_profile(&self, name: &str, color: &str) -> ProfileInfo {
        let mut profiles = self.list_profiles();
        let trimmed = name.trim();
        let display = if trimmed.is_empty() { "새 프로필" } else { trimmed };
        let base_id = sanitize_profile_id(display);
        let mut id = if base_id == "default" {
            format!("p_{}", now_millis() % 100_000)
        } else {
            base_id
        };
        let mut suffix = 2u32;
        while profiles.iter().any(|p| p.id == id) {
            id = format!("p_{}_{suffix}", now_millis() % 10_000);
            suffix += 1;
        }
        let info = ProfileInfo {
            id,
            name: display.to_string(),
            color: sanitize_hex_color(color, "#30a46c"),
        };
        profiles.push(info.clone());
        if let Ok(json) = serde_json::to_string_pretty(&profiles) {
            let _ = write_file_atomic(&self.base_dir.join("profiles.json"), json.as_bytes());
        }
        info
    }

    pub fn delete_profile(&self, id: &str) -> bool {
        if id == "default" || id == self.profile_id || id != sanitize_profile_id(id) {
            return false;
        }
        let mut profiles = self.list_profiles();
        let before = profiles.len();
        profiles.retain(|p| p.id != id);
        if profiles.len() == before {
            return false;
        }
        if let Ok(json) = serde_json::to_string_pretty(&profiles) {
            let _ = write_file_atomic(&self.base_dir.join("profiles.json"), json.as_bytes());
        }
        let profiles_root = self.base_dir.join("profiles");
        let pdir = profiles_root.join(id);
        if pdir.parent() == Some(profiles_root.as_path()) {
            let _ = fs::remove_dir_all(pdir);
        }
        true
    }

    pub fn save_quick_note(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("notes.json"), &self.quick_note);
        }
    }

    pub fn import_chromium_bookmarks(&mut self, browser: &str) -> Result<usize, String> {
        let local = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .map_err(|_| "LOCALAPPDATA 경로를 찾을 수 없습니다".to_string())?;
        let rel = match browser {
            "chrome" => r"Google\Chrome\User Data\Default\Bookmarks",
            "edge" => r"Microsoft\Edge\User Data\Default\Bookmarks",
            _ => return Err("지원하지 않는 브라우저입니다".to_string()),
        };
        let path = local.join(rel);
        let text = fs::read_to_string(&path)
            .map_err(|_| format!("{} 북마크 파일을 찾을 수 없습니다", if browser == "chrome" { "Chrome" } else { "Edge" }))?;
        let root: serde_json::Value =
            serde_json::from_str(&text).map_err(|_| "북마크 JSON 파싱 실패".to_string())?;

        let mut collected: Vec<(String, String, String)> = Vec::new();
        fn walk(
            node: &serde_json::Value,
            folder: &str,
            depth: usize,
            out: &mut Vec<(String, String, String)>,
        ) {
            if let Some(t) = node.get("type").and_then(|v| v.as_str()) {
                if t == "url" {
                    if let Some(u) = node.get("url").and_then(|v| v.as_str()) {
                        if u.starts_with("http://") || u.starts_with("https://") {
                            let name = node
                                .get("name")
                                .and_then(|v| v.as_str())
                                .unwrap_or(u)
                                .trim()
                                .to_string();
                            out.push((
                                if name.is_empty() { u.to_string() } else { name },
                                u.to_string(),
                                folder.to_string(),
                            ));
                        }
                    }
                    return;
                }
            }
            let next_folder = if depth >= 1 {
                node.get("name")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(folder)
            } else {
                ""
            };
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for ch in children {
                    walk(ch, next_folder, depth + 1, out);
                }
            }
        }

        if let Some(roots) = root.get("roots").and_then(|v| v.as_object()) {
            for (_, v) in roots {
                walk(v, "", 0, &mut collected);
            }
        }
        let mut added = 0usize;
        let now = now_millis();
        let mut existing_urls: std::collections::HashSet<String> =
            self.bookmarks.iter().map(|b| b.url.clone()).collect();
        for (title, url, folder) in collected {
            if existing_urls.insert(url.clone()) {
                self.bookmarks.push(Bookmark {
                    id: new_id(),
                    title,
                    url,
                    folder,
                    created_at: now,
                });
                added += 1;
            }
        }
        if added > 0 {
            self.save_bookmarks();
        }
        Ok(added)
    }

    pub fn import_bookmarks_html(&mut self, path: &Path) -> Result<usize, String> {
        let html = fs::read_to_string(path).map_err(|e| e.to_string())?;
        // ASCII-only lowercasing preserves exact UTF-8 byte indices so slicing `html` never panics!
        let lower = html.to_ascii_lowercase();
        let mut added = 0usize;
        let mut idx = 0usize;
        let now = now_millis();
        let mut folder_stack: Vec<String> = Vec::new();
        let mut pending_folder: Option<String> = None;
        let mut existing_urls: std::collections::HashSet<String> =
            self.bookmarks.iter().map(|b| b.url.clone()).collect();

        // Replace `&amp;` LAST to avoid double-unescaping `&amp;lt;` into `<`
        let unescape = |s: &str| {
            s.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&#39;", "'")
                .replace("&amp;", "&")
        };

        while idx < lower.len() {
            let Some(lt_rel) = lower[idx..].find('<') else {
                break;
            };
            let start = idx + lt_rel;
            let Some(gt_rel) = find_tag_close(&lower[start..]) else {
                break;
            };
            let tag_end = start + gt_rel;
            let tag_lower = &lower[start..tag_end];
            let tag_str = &html[start..tag_end];

            if tag_lower.starts_with("<h3") {
                if let Some(close_rel) = lower[tag_end + 1..].find("</h3>") {
                    let raw_name = html[tag_end + 1..tag_end + 1 + close_rel].trim();
                    let name = unescape(raw_name);
                    if !name.is_empty()
                        && !name.eq_ignore_ascii_case("bookmarks bar")
                        && !name.eq_ignore_ascii_case("북마크바")
                        && !name.eq_ignore_ascii_case("favorites bar")
                    {
                        pending_folder = Some(name);
                    } else {
                        pending_folder = Some(String::new());
                    }
                    idx = tag_end + 1 + close_rel + 5;
                    continue;
                }
            } else if tag_lower.starts_with("<dl") {
                if let Some(f) = pending_folder.take() {
                    folder_stack.push(f);
                } else {
                    folder_stack.push(String::new());
                }
                idx = tag_end + 1;
                continue;
            } else if tag_lower.starts_with("</dl") {
                folder_stack.pop();
                idx = tag_end + 1;
                continue;
            } else if tag_lower.starts_with("<a")
                && tag_lower
                    .as_bytes()
                    .get(2)
                    .is_some_and(|b| b.is_ascii_whitespace())
            {
                if let Some(close_rel) = lower[tag_end + 1..].find("</a>") {
                    let title_raw = html[tag_end + 1..tag_end + 1 + close_rel].trim();
                    idx = tag_end + 1 + close_rel + 4;

                    if let Some(hpos) = find_attr_value_start(tag_lower, "href") {
                        let after = tag_str[hpos..].trim_start();
                        let url_raw = if let Some(rest) = after.strip_prefix('"') {
                            rest.split('"').next().unwrap_or("")
                        } else if let Some(rest) = after.strip_prefix('\'') {
                            rest.split('\'').next().unwrap_or("")
                        } else {
                            after.split_whitespace().next().unwrap_or("")
                        };
                        let url_val = unescape(url_raw);
                        if is_http_or_https_url(&url_val) && existing_urls.insert(url_val.clone()) {
                            let title = if title_raw.is_empty() {
                                url_val.clone()
                            } else {
                                unescape(title_raw)
                            };
                            let cur_folder = folder_stack
                                .iter()
                                .rev()
                                .find(|f| !f.is_empty())
                                .cloned()
                                .unwrap_or_default();
                            self.bookmarks.push(Bookmark {
                                id: new_id(),
                                title,
                                url: url_val,
                                folder: cur_folder,
                                created_at: now,
                            });
                            added += 1;
                        }
                    }
                    continue;
                }
            }
            idx = tag_end + 1;
        }
        if added > 0 {
            self.save_bookmarks();
        }
        Ok(added)
    }

    pub fn export_bookmarks_html(&self) -> Result<PathBuf, String> {
        let dl_dir = if !self.settings.download_dir.trim().is_empty() {
            let custom = PathBuf::from(self.settings.download_dir.trim());
            let _ = fs::create_dir_all(&custom);
            if custom.is_dir() {
                custom
            } else {
                std::env::var("USERPROFILE")
                    .map(|p| PathBuf::from(p).join("Downloads"))
                    .unwrap_or_else(|_| std::env::temp_dir())
            }
        } else {
            std::env::var("USERPROFILE")
                .map(|p| PathBuf::from(p).join("Downloads"))
                .unwrap_or_else(|_| std::env::temp_dir())
        };
        let _ = fs::create_dir_all(&dl_dir);
        let path = dl_dir.join(format!("CrBrowser_bookmarks_{}.html", now_millis()));
        let mut out = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
             <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
             <TITLE>CrBrowser Bookmarks</TITLE>\n\
             <H1>CrBrowser Bookmarks</H1>\n\
             <DL><p>\n",
        );
        let esc_html = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        };
        for b in self.bookmarks.iter().filter(|b| b.folder.trim().is_empty()) {
            let u = b
                .url
                .replace('&', "&amp;")
                .replace('"', "&quot;")
                .replace('<', "&lt;");
            let t = esc_html(&b.title);
            let ts = b.created_at / 1000;
            out.push_str(&format!("    <DT><A HREF=\"{u}\" ADD_DATE=\"{ts}\">{t}</A>\n"));
        }
        for folder in self.bookmark_folders() {
            let f_esc = esc_html(&folder);
            out.push_str(&format!("    <DT><H3>{f_esc}</H3>\n    <DL><p>\n"));
            for b in self.bookmarks.iter().filter(|b| b.folder.trim() == folder) {
                let u = b
                    .url
                    .replace('&', "&amp;")
                    .replace('"', "&quot;")
                    .replace('<', "&lt;");
                let t = esc_html(&b.title);
                let ts = b.created_at / 1000;
                out.push_str(&format!(
                    "        <DT><A HREF=\"{u}\" ADD_DATE=\"{ts}\">{t}</A>\n"
                ));
            }
            out.push_str("    </DL><p>\n");
        }
        out.push_str("</DL><p>\n");
        write_file_atomic(&path, out.as_bytes()).map_err(|e| e.to_string())?;
        Ok(path)
    }

    pub fn save_userscripts(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("userscripts.json"), &self.userscripts);
        }
    }

    pub fn workspace_dir(&self) -> PathBuf {
        let dir = if self.incognito {
            self.webview_data_dir.join("workspace")
        } else {
            self.v2_dir.join("workspace")
        };
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn safe_workspace_path(&self, filename: &str) -> Option<PathBuf> {
        let clean = filename.trim();
        if clean.is_empty()
            || clean == "."
            || clean == ".."
            || clean.ends_with('.')
            || clean.ends_with(' ')
            || clean.len() > 160
            || clean.chars().any(|c| {
                c.is_control()
                    || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            })
            || is_windows_reserved_name(clean)
        {
            return None;
        }
        let mut comps = Path::new(clean).components();
        match (comps.next(), comps.next()) {
            (Some(std::path::Component::Normal(_)), None) => Some(self.workspace_dir().join(clean)),
            _ => None,
        }
    }

    pub fn list_workspace_files(&self) -> Vec<WorkspaceFile> {
        let dir = self.workspace_dir();
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir(&dir) {
            for ent in entries.flatten() {
                let path = ent.path();
                if path.is_file() {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        let content = fs::read_to_string(&path).unwrap_or_default();
                        out.push(WorkspaceFile {
                            name: name.to_string(),
                            content,
                        });
                    }
                }
            }
        }
        if out.is_empty() {
            let defaults = vec![
                (
                    "index.html",
                    "<!DOCTYPE html>\n<html lang=\"ko\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>CrBrowser Code</title>\n  <link rel=\"stylesheet\" href=\"style.css\">\n</head>\n<body>\n  <main class=\"card\">\n    <h1>Hello, CrBrowser Code!</h1>\n    <p>왼쪽에서 HTML/CSS/JS를 수정하면 오른쪽 미리보기가 실시간으로 반영됩니다.</p>\n    <button id=\"btn\">클릭 카운트: 0</button>\n  </main>\n  <script src=\"app.js\"></script>\n</body>\n</html>\n",
                ),
                (
                    "style.css",
                    "body {\n  margin: 0;\n  min-height: 100vh;\n  display: grid;\n  place-items: center;\n  background: #0f172a;\n  color: #f8fafc;\n  font-family: 'Segoe UI', 'Malgun Gothic', sans-serif;\n}\n.card {\n  padding: 28px 32px;\n  border-radius: 16px;\n  background: #1e293b;\n  border: 1px solid rgba(255,255,255,0.1);\n  text-align: center;\n}\nbutton {\n  margin-top: 12px;\n  padding: 10px 18px;\n  border: 0;\n  border-radius: 10px;\n  background: #4f8cff;\n  color: #fff;\n  font-weight: 600;\n  cursor: pointer;\n}\n",
                ),
                (
                    "app.js",
                    "let count = 0;\nconst btn = document.getElementById('btn');\nif (btn) {\n  btn.addEventListener('click', () => {\n    count += 1;\n    btn.textContent = `클릭 카운트: ${count}`;\n    console.log('Button clicked:', count);\n  });\n}\n",
                ),
            ];
            for (name, content) in defaults {
                let _ = fs::write(dir.join(name), content);
                out.push(WorkspaceFile {
                    name: name.to_string(),
                    content: content.to_string(),
                });
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub fn save_workspace_file(&self, filename: &str, content: &str) -> bool {
        if let Some(p) = self.safe_workspace_path(filename) {
            write_file_atomic(&p, content.as_bytes()).is_ok()
        } else {
            false
        }
    }

    pub fn delete_workspace_file(&self, filename: &str) -> bool {
        if let Some(p) = self.safe_workspace_path(filename) {
            fs::remove_file(p).is_ok()
        } else {
            false
        }
    }

    pub fn save_settings(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("settings.json"), &self.settings);
        }
    }

    pub fn save_bookmarks(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("bookmarks.json"), &self.bookmarks);
        }
    }

    pub fn save_history(&self) {
        if !self.incognito {
            write_json_compact(&self.v2_dir.join("history.json"), &self.history);
        }
    }

    pub fn save_speed_dial(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("speed_dial.json"), &self.speed_dial);
        }
    }

    pub fn save_downloads(&self) {
        if !self.incognito {
            write_json_compact(&self.v2_dir.join("downloads.json"), &self.downloads);
        }
    }

    pub fn save_scraps(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("scraps.json"), &self.scraps);
        }
    }

    pub fn save_browser_extensions(&self) {
        if !self.incognito {
            write_json(
                &self.v2_dir.join("browser_extensions.json"),
                &self.browser_extensions,
            );
        }
    }

    pub fn save_workspaces(&self) {
        if !self.incognito {
            write_json(&self.v2_dir.join("workspaces.json"), &self.workspaces);
        }
    }

    pub fn extensions_dir(&self) -> PathBuf {
        let dir = if self.incognito {
            self.webview_data_dir.join("browser_extensions")
        } else {
            self.v2_dir.join("browser_extensions")
        };
        let _ = fs::create_dir_all(&dir);
        dir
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
            write_json_compact(&self.v2_dir.join("session.json"), session);
        }
    }

    /// Updates in-memory visit history (deduplicating and moving the visited URL to index 0
    /// without re-sorting all 2,000 items). Returns `true` if a visit was recorded.
    pub fn record_visit_in_memory(&mut self, url: &str, title: &str) -> bool {
        let lower_prefix = url.len() >= 6 && url.is_char_boundary(6);
        let is_about = lower_prefix && url[..6].eq_ignore_ascii_case("about:");
        let is_data = url.len() >= 5 && url.is_char_boundary(5) && url[..5].eq_ignore_ascii_case("data:");
        if self.incognito
            || url.is_empty()
            || crate::pages::is_internal_url(url)
            || is_about
            || is_data
        {
            return false;
        }
        let clean_title = if title.trim().is_empty() { url } else { title };
        let now = now_millis();
        if let Some(pos) = self.history.iter().position(|h| h.url == url) {
            let mut existing = self.history.remove(pos);
            existing.title = clean_title.to_string();
            existing.visited_at = now;
            existing.visit_count = existing.visit_count.saturating_add(1);
            self.history.insert(0, existing);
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
        if self.history.len() > 2000 {
            self.history.truncate(2000);
        }
        true
    }

    pub fn record_visit(&mut self, url: &str, title: &str) -> bool {
        if self.record_visit_in_memory(url, title) {
            self.save_history();
            true
        } else {
            false
        }
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| b.url == url)
    }

    pub fn bookmark_folders(&self) -> Vec<String> {
        let mut folders: Vec<String> = Vec::new();
        for b in &self.bookmarks {
            let f = b.folder.trim();
            if !f.is_empty() && !folders.iter().any(|x| x == f) {
                folders.push(f.to_string());
            }
        }
        folders
    }

    pub fn ensure_bookmarked(&mut self, title: &str, url: &str) -> Option<(Bookmark, bool)> {
        if url.is_empty() || crate::pages::is_internal_url(url) {
            return None;
        }
        if let Some(existing) = self.bookmarks.iter().find(|b| b.url == url) {
            return Some((existing.clone(), false));
        }
        let bm = Bookmark {
            id: new_id(),
            title: if title.trim().is_empty() {
                url.to_string()
            } else {
                title.to_string()
            },
            url: url.to_string(),
            folder: String::new(),
            created_at: now_millis(),
        };
        self.bookmarks.push(bm.clone());
        self.save_bookmarks();
        Some((bm, true))
    }

    pub fn reorder_bookmark(&mut self, from_id: &str, to_id: &str) -> bool {
        if from_id == to_id {
            return false;
        }
        let Some(from_idx) = self.bookmarks.iter().position(|b| b.id == from_id) else {
            return false;
        };
        let Some(to_idx) = self.bookmarks.iter().position(|b| b.id == to_id) else {
            return false;
        };
        let item = self.bookmarks.remove(from_idx);
        let insert_idx = to_idx.min(self.bookmarks.len());
        self.bookmarks.insert(insert_idx, item);
        self.save_bookmarks();
        true
    }

    pub fn dedupe_bookmarks(&mut self) -> usize {
        let mut seen = std::collections::HashSet::new();
        let before = self.bookmarks.len();
        self.bookmarks.retain(|b| {
            let key = canonical_url_dedupe_key(&b.url);
            seen.insert(key)
        });
        let removed = before.saturating_sub(self.bookmarks.len());
        if removed > 0 {
            self.save_bookmarks();
        }
        removed
    }

    pub fn rename_bookmark_folder(&mut self, old_name: &str, new_name: &str) -> usize {
        let old_t = old_name.trim();
        let new_t = new_name.trim();
        if old_t.is_empty() || new_t.is_empty() || old_t == new_t {
            return 0;
        }
        let mut count = 0usize;
        for b in &mut self.bookmarks {
            if b.folder.trim() == old_t {
                b.folder = new_t.to_string();
                count += 1;
            }
        }
        if count > 0 {
            self.save_bookmarks();
        }
        count
    }

    pub fn delete_bookmark_folder(&mut self, folder: &str, move_to_root: bool) -> usize {
        let f = folder.trim();
        if f.is_empty() {
            return 0;
        }
        let mut count = 0usize;
        if move_to_root {
            for b in &mut self.bookmarks {
                if b.folder.trim() == f {
                    b.folder.clear();
                    count += 1;
                }
            }
        } else {
            let before = self.bookmarks.len();
            self.bookmarks.retain(|b| b.folder.trim() != f);
            count = before.saturating_sub(self.bookmarks.len());
        }
        if count > 0 {
            self.save_bookmarks();
        }
        count
    }

    pub fn move_bookmark_to_folder(&mut self, id: &str, folder: &str) -> bool {
        if let Some(b) = self.bookmarks.iter_mut().find(|b| b.id == id) {
            b.folder = folder.trim().to_string();
            self.save_bookmarks();
            true
        } else {
            false
        }
    }

    pub fn cleanup_incognito(&self) {
        if self.incognito {
            cleanup_incognito_dir(&self.webview_data_dir);
        }
    }
}

fn find_tag_close(s: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (i, b) in s.bytes().enumerate() {
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => {
                if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    return Some(i);
                }
            }
        }
    }
    None
}

fn find_attr_value_start(tag_lower: &str, attr_name: &str) -> Option<usize> {
    let needle = format!("{attr_name}=");
    let mut search_from = 0usize;
    while let Some(rel) = tag_lower[search_from..].find(&needle) {
        let pos = search_from + rel;
        let boundary_ok = pos > 0
            && tag_lower
                .as_bytes()
                .get(pos - 1)
                .is_some_and(|b| b.is_ascii_whitespace());
        if boundary_ok {
            return Some(pos + needle.len());
        }
        search_from = pos + needle.len();
    }
    None
}

enum JsonLoad<T> {
    Ok(T),
    Missing,
    Corrupt,
    IoError,
}

fn read_json_status<T: for<'de> Deserialize<'de>>(path: &Path) -> JsonLoad<T> {
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(val) => JsonLoad::Ok(val),
            Err(_) => JsonLoad::Corrupt,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => JsonLoad::Missing,
        Err(_) => JsonLoad::IoError,
    }
}

fn backup_corrupt_file(path: &Path) {
    let mut backup_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "data.json".to_string());
    backup_name.push_str(&format!(".corrupt.{}", now_millis()));
    let backup_path = path.with_file_name(backup_name);
    let _ = fs::rename(path, backup_path);
}

fn read_json_with_backup<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> (T, bool) {
    match read_json_status::<T>(path) {
        JsonLoad::Ok(v) => (v, true),
        JsonLoad::Missing => (T::default(), true),
        JsonLoad::Corrupt => {
            backup_corrupt_file(path);
            (T::default(), true)
        }
        JsonLoad::IoError => (T::default(), false),
    }
}

/// Atomically writes `data` to `path` via temp file + `sync_all` + Win32 `MoveFileExW`.
/// Never falls back to truncating the live target file in place.
pub fn write_file_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let pid = std::process::id();
    let seq = new_id();
    let mut tmp_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    tmp_name.push_str(&format!(".{pid}.{seq}.tmp"));
    let tmp = path.with_file_name(tmp_name);

    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }

    let tmp_w: Vec<u16> = tmp
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let dst_w: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    for attempt in 0..5 {
        let ok = unsafe {
            MoveFileExW(
                PCWSTR(tmp_w.as_ptr()),
                PCWSTR(dst_w.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
            .is_ok()
        };
        if ok {
            return Ok(());
        }
        if attempt < 4 {
            std::thread::sleep(std::time::Duration::from_millis(15 * (attempt + 1)));
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(std::io::Error::other("atomic MoveFileExW failed"))
}

fn default_bookmarks() -> Vec<Bookmark> {
    let now = now_millis();
    vec![
        Bookmark { id: "bm_google".into(), title: "Google".into(), url: "https://www.google.com".into(), folder: String::new(), created_at: now },
        Bookmark { id: "bm_youtube".into(), title: "YouTube".into(), url: "https://www.youtube.com".into(), folder: String::new(), created_at: now },
        Bookmark { id: "bm_naver".into(), title: "Naver".into(), url: "https://www.naver.com".into(), folder: String::new(), created_at: now },
        Bookmark { id: "bm_github".into(), title: "GitHub".into(), url: "https://github.com".into(), folder: String::new(), created_at: now },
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

enum DiskJob {
    Write(PathBuf, String),
    Flush(std::sync::mpsc::SyncSender<()>),
}

static WRITER_STARTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn disk_writer() -> &'static std::sync::mpsc::Sender<DiskJob> {
    static TX: std::sync::OnceLock<std::sync::mpsc::Sender<DiskJob>> = std::sync::OnceLock::new();
    TX.get_or_init(|| {
        WRITER_STARTED.store(true, std::sync::atomic::Ordering::Release);
        let (tx, rx) = std::sync::mpsc::channel::<DiskJob>();
        std::thread::spawn(move || {
            use std::collections::HashMap;
            while let Ok(first) = rx.recv() {
                let mut pending: HashMap<PathBuf, String> = HashMap::new();
                let mut flushers = Vec::new();
                match first {
                    DiskJob::Write(p, s) => {
                        pending.insert(p, s);
                    }
                    DiskJob::Flush(ack) => flushers.push(ack),
                }
                // Coalesce any back-to-back writes to the same file before touching NTFS
                while let Ok(next) = rx.try_recv() {
                    match next {
                        DiskJob::Write(p, s) => {
                            pending.insert(p, s);
                        }
                        DiskJob::Flush(ack) => flushers.push(ack),
                    }
                }
                for (path, json) in pending {
                    let _ = write_file_atomic(&path, json.as_bytes());
                }
                for ack in flushers {
                    let _ = ack.send(());
                }
            }
        });
        tx
    })
}

/// Blocks briefly on app exit until all background JSON writes have completed cleanly.
pub fn flush_disk_writes() {
    if !WRITER_STARTED.load(std::sync::atomic::Ordering::Acquire) {
        return;
    }
    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
    if disk_writer().send(DiskJob::Flush(ack_tx)).is_ok() {
        let _ = ack_rx.recv_timeout(std::time::Duration::from_millis(3000));
    }
}

fn write_json<T: Serialize>(path: &Path, val: &T) {
    if let Ok(json) = serde_json::to_string_pretty(val) {
        let _ = disk_writer().send(DiskJob::Write(path.to_path_buf(), json));
    }
}

fn write_json_compact<T: Serialize>(path: &Path, val: &T) {
    if let Ok(json) = serde_json::to_string(val) {
        let _ = disk_writer().send(DiskJob::Write(path.to_path_buf(), json));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_dedupe_preserves_path_and_query_case() {
        assert_eq!(
            canonical_url_dedupe_key("HTTPS://Example.COM/"),
            canonical_url_dedupe_key("https://example.com")
        );
        assert_ne!(
            canonical_url_dedupe_key("https://www.youtube.com/watch?v=AbCdEf"),
            canonical_url_dedupe_key("https://www.youtube.com/watch?v=abcdef")
        );
    }

    #[test]
    fn hex_color_validation_strict() {
        assert!(is_valid_hex_color("#4f8cff"));
        assert!(!is_valid_hex_color("#0;a:b"));
        assert!(!is_valid_hex_color("#빨강"));
        assert_eq!(sanitize_hex_color("#12345z", "#4f8cff"), "#4f8cff");
    }

    #[test]
    fn reserved_windows_names_rejected() {
        assert!(is_windows_reserved_name("CON"));
        assert!(is_windows_reserved_name("nul.txt"));
        assert!(is_windows_reserved_name("Com1.js"));
        assert!(!is_windows_reserved_name("console.js"));
    }

    #[test]
    fn custom_search_url_rejects_javascript_scheme() {
        let s = Settings {
            search_engine: "custom".to_string(),
            custom_search_url: "javascript:alert('{}')".to_string(),
            ..Settings::default()
        };
        assert!(s.search_url_for("test").starts_with("https://www.google.com/"));
    }

    #[test]
    fn attr_finder_respects_boundaries() {
        let tag = r#"<a data-href="https://bad.com" href="https://good.com">"#;
        let pos = find_attr_value_start(tag, "href").unwrap();
        assert!(tag[pos..].starts_with("\"https://good.com\""));
    }

    #[test]
    fn setting_url_sanitizers_normalize_and_reject_unsafe_schemes() {
        assert_eq!(sanitize_home_url(""), "crbrowser://newtab");
        assert_eq!(sanitize_home_url("cbrowser://newtab"), "crbrowser://newtab");
        assert_eq!(sanitize_home_url("crbrowser://bookmarks"), "crbrowser://bookmarks");
        assert_eq!(sanitize_home_url("https://naver.com"), "https://naver.com");
        assert_eq!(sanitize_home_url("javascript:alert(1)"), "crbrowser://newtab");
        assert_eq!(sanitize_home_url("file:///C:/Windows/win.ini"), "crbrowser://newtab");

        assert_eq!(
            sanitize_custom_search_url("https://search.example/?q={}"),
            "https://search.example/?q={}"
        );
        assert_eq!(sanitize_custom_search_url("javascript:alert('{}')"), "");
        assert_eq!(sanitize_custom_search_url("https://no-placeholder.example"), "");
        assert_eq!(sanitize_custom_search_url("   "), "");
    }

    #[test]
    fn record_visit_in_memory_dedupes_and_moves_latest_to_front() {
        let mut st = Storage::load(true, "default");
        // Incognito must never record visits
        assert!(!st.record_visit_in_memory("https://a.example", "A"));
        assert!(st.history.is_empty());

        st.incognito = false;
        assert!(!st.record_visit_in_memory("crbrowser://newtab", "New Tab"));
        assert!(!st.record_visit_in_memory("about:blank", ""));
        assert!(!st.record_visit_in_memory("data:text/html,hi", ""));

        assert!(st.record_visit_in_memory("https://a.example", "A"));
        assert!(st.record_visit_in_memory("https://b.example", "B"));
        assert_eq!(st.history.len(), 2);
        assert_eq!(st.history[0].url, "https://b.example");

        // Re-visiting A moves it back to front and increments visit_count without duplicates
        assert!(st.record_visit_in_memory("https://a.example", "A Updated"));
        assert_eq!(st.history.len(), 2);
        assert_eq!(st.history[0].url, "https://a.example");
        assert_eq!(st.history[0].title, "A Updated");
        assert_eq!(st.history[0].visit_count, 2);
    }

    #[test]
    fn per_site_auto_dark_handles_global_toggle_exclusions_and_light_theme() {
        let mut s = Settings::default();
        assert_eq!(s.theme, "dark");
        assert!(!s.force_dark_web);
        assert!(!s.is_auto_dark_enabled_for_url("https://drive.google.com/drive/my-drive"));

        // Global OFF -> enabling per-site Auto Dark on drive.google.com applies only to drive.google.com
        let res = s.toggle_site_force_dark("Drive.Google.com");
        assert_eq!(res, Some(("drive.google.com".to_string(), true)));
        assert!(s.is_auto_dark_enabled_for_url("https://drive.google.com/drive/my-drive"));
        assert!(!s.is_auto_dark_enabled_for_url("https://gemini.google.com/app"));
        assert!(!s.is_auto_dark_enabled_for_url("crbrowser://settings"));

        // Light theme always disables Auto Dark
        s.theme = "light".to_string();
        assert!(!s.is_auto_dark_enabled_for_url("https://drive.google.com/drive/my-drive"));
        s.theme = "dark".to_string();

        // Global ON -> applies to all external sites except explicitly excluded ones
        s.force_dark_web = true;
        assert!(s.is_auto_dark_enabled_for_url("https://docs.google.com/document/u/0/"));
        let ex = s.toggle_site_force_dark("docs.google.com");
        assert_eq!(ex, Some(("docs.google.com".to_string(), false)));
        assert!(!s.is_auto_dark_enabled_for_url("https://docs.google.com/document/u/0/"));
        assert!(s.is_auto_dark_enabled_for_url("https://drive.google.com/drive/my-drive"));
    }
}
