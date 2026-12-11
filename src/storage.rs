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

        let mut settings: Settings = read_json(&v2_dir.join("settings.json")).unwrap_or_default();
        // Migrate legacy cbrowser:// home URL prefix to crbrowser://
        if let Some(rest) = settings.home_url.strip_prefix("cbrowser://") {
            settings.home_url = format!("crbrowser://{rest}");
            if !incognito {
                write_json(&v2_dir.join("settings.json"), &settings);
            }
        }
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
                            folder: String::new(),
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
                d.speed_bps = 0;
                fixed_stale_downloads = true;
            } else if d.needs_confirm {
                d.needs_confirm = false;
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
            storage.save_settings();
            storage.save_bookmarks();
            storage.save_speed_dial();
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
            color: if color.starts_with('#') && color.len() == 7 {
                color.to_string()
            } else {
                "#30a46c".to_string()
            },
        };
        profiles.push(info.clone());
        write_json(&self.base_dir.join("profiles.json"), &profiles);
        info
    }

    pub fn delete_profile(&self, id: &str) -> bool {
        if id == "default" || id == self.profile_id {
            return false;
        }
        let mut profiles = self.list_profiles();
        let before = profiles.len();
        profiles.retain(|p| p.id != id);
        if profiles.len() == before {
            return false;
        }
        write_json(&self.base_dir.join("profiles.json"), &profiles);
        let pdir = self.base_dir.join("profiles").join(id);
        let _ = fs::remove_dir_all(pdir);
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
        for (title, url, folder) in collected {
            if !self.bookmarks.iter().any(|b| b.url == url) {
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

        let unescape = |s: &str| {
            s.replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&#39;", "'")
        };

        while idx < lower.len() {
            let Some(lt_rel) = lower[idx..].find('<') else {
                break;
            };
            let start = idx + lt_rel;
            let Some(gt_rel) = lower[start..].find('>') else {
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
            } else if tag_lower.starts_with("<a ") {
                if let Some(close_rel) = lower[tag_end + 1..].find("</a>") {
                    let title_raw = html[tag_end + 1..tag_end + 1 + close_rel].trim();
                    idx = tag_end + 1 + close_rel + 4;

                    if let Some(hpos) = tag_lower.find("href=") {
                        let after = &tag_str[hpos + 5..];
                        let url_raw = if let Some(rest) = after.strip_prefix('"') {
                            rest.split('"').next().unwrap_or("")
                        } else if let Some(rest) = after.strip_prefix('\'') {
                            rest.split('\'').next().unwrap_or("")
                        } else {
                            after.split_whitespace().next().unwrap_or("")
                        };
                        let url_val = unescape(url_raw);
                        if (url_val.starts_with("http://") || url_val.starts_with("https://"))
                            && !self.bookmarks.iter().any(|b| b.url == url_val)
                        {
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
        fs::write(&path, out).map_err(|e| e.to_string())?;
        Ok(path)
    }

    pub fn save_userscripts(&self) {
        write_json(&self.v2_dir.join("userscripts.json"), &self.userscripts);
    }

    pub fn workspace_dir(&self) -> PathBuf {
        let dir = self.v2_dir.join("workspace");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    fn safe_workspace_path(&self, filename: &str) -> Option<PathBuf> {
        let clean = filename.trim().replace('\\', "/");
        if clean.is_empty()
            || clean.contains("..")
            || clean.starts_with('/')
            || clean.contains(':')
            || clean.contains('/')
        {
            return None;
        }
        Some(self.workspace_dir().join(clean))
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
            fs::write(p, content).is_ok()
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
        write_json(&self.v2_dir.join("bookmarks.json"), &self.bookmarks);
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
        self.history.sort_by_key(|a| std::cmp::Reverse(a.visited_at));
        if self.history.len() > 2000 {
            self.history.truncate(2000);
        }
        self.save_history();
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
        if url.is_empty()
            || url.starts_with("crbrowser://")
            || url.starts_with("cbrowser://")
            || url.starts_with("https://cbrowser.example")
        {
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
            let key = b.url.trim().trim_end_matches('/').to_ascii_lowercase();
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
            let _ = fs::remove_dir_all(&self.webview_data_dir);
        }
    }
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

fn disk_writer() -> &'static std::sync::mpsc::Sender<DiskJob> {
    static TX: std::sync::OnceLock<std::sync::mpsc::Sender<DiskJob>> = std::sync::OnceLock::new();
    TX.get_or_init(|| {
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
                    let pid = std::process::id();
                    let tmp_ext = format!("json.{pid}.tmp");
                    let tmp = path.with_extension(&tmp_ext);
                    if fs::write(&tmp, &json).is_ok() {
                        let mut renamed = false;
                        for attempt in 0..3 {
                            if fs::rename(&tmp, &path).is_ok() {
                                renamed = true;
                                break;
                            }
                            if attempt < 2 {
                                std::thread::sleep(std::time::Duration::from_millis(15));
                            }
                        }
                        if !renamed {
                            let _ = fs::write(&path, &json);
                            let _ = fs::remove_file(&tmp);
                        }
                    } else {
                        let _ = fs::write(&path, &json);
                    }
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
    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
    if disk_writer().send(DiskJob::Flush(ack_tx)).is_ok() {
        let _ = ack_rx.recv_timeout(std::time::Duration::from_millis(1500));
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
