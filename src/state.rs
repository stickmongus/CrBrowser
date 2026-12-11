use crate::adblock;
use crate::pages;
use crate::storage::{
    now_millis, Bookmark, DownloadRecord, SavedTab, SessionData, Settings, Storage, TabGroup,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2DownloadOperation,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ActivePane {
    #[default]
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopupKind {
    None,
    Omnibox,
    MainMenu,
    TabMenu(u64),
    Shield,
    Downloads,
    Update,
    CommandPalette,
    QrCode,
    SidePanel,
    SiteInfo,
    Profile,
    BookmarkEditor,
    BookmarkFolder,
    BookmarkMenu,
    BookmarkFolderMenu,
    BookmarkOverflow,
    Shortcuts,
    Extensions,
    Workspaces,
    DownloadComplete,
}

pub struct Tab {
    pub id: u64,
    pub title: String,
    pub url: String, // user-facing URL (e.g. crbrowser://newtab or https://...)
    pub favicon: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub pinned: bool,
    pub group_id: Option<String>,
    pub opener_tab_id: Option<u64>,
    pub muted: bool,
    pub audible: bool,
    pub mobile_view: bool,
    pub right_click_unlocked: bool,
    pub ads_blocked: u32,
    pub blocked_domains: HashMap<String, u32>,
    pub last_adblock_ui_ms: u64,
    pub blocked_popups: Vec<String>,
    pub zoom: f64,
    pub last_active_ms: u64,
    pub suspended: bool,
    pub webview_creating: bool,
    pub fetch_adblock_active: Option<bool>,
    pub early_adblock_script_id: Option<String>,
    pub early_adblock_desired: bool,
    pub early_yt_script_id: Option<String>,
    pub early_yt_desired: bool,
    pub last_cleaned_url: Option<String>,
    pub last_internal_url: Option<String>,
    pub pending_error_html: bool,
    pub https_upgraded_from: Option<String>,
    pub https_fallback_hosts: HashSet<String>,
    pub controller: Option<ICoreWebView2Controller>,
    pub webview: Option<ICoreWebView2>,
}

#[derive(Debug, Clone)]
pub struct ClosedTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClosedTabDto {
    pub index: usize,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TabUiDto {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub favicon: String,
    pub loading: bool,
    pub pinned: bool,
    pub group_id: Option<String>,
    pub muted: bool,
    pub audible: bool,
    pub mobile_view: bool,
    pub suspended: bool,
    pub is_left_active: bool,
    pub is_right_active: bool,
    pub is_focused_active: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActiveTabDetailDto {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub display_url: String,
    pub host: String,
    pub is_https: bool,
    pub is_internal: bool,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_bookmarked: bool,
    pub muted: bool,
    pub mobile_view: bool,
    pub right_click_unlocked: bool,
    pub ads_blocked: u32,
    pub blocked_domains: Vec<(String, u32)>,
    pub site_custom_cosmetic_count: usize,
    pub adblock_site_enabled: bool,
    pub blocked_popups: Vec<String>,
    pub popup_site_allowed: bool,
    pub zoom_percent: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct UiSnapshot {
    pub tabs: Vec<TabUiDto>,
    pub groups: Vec<TabGroup>,
    pub active: Option<ActiveTabDetailDto>,
    pub bookmarks: Vec<Bookmark>,
    pub settings: Settings,
    pub incognito: bool,
    pub app_mode: bool,
    pub profile_id: String,
    pub profile_name: String,
    pub maximized: bool,
    pub fullscreen: bool,
    pub always_on_top: bool,
    pub split_active: bool,
    pub active_pane: ActivePane,
    pub split_ratio: f32,
    pub all_muted: bool,
    pub active_downloads_count: usize,
    pub download_progress_pct: Option<u8>,
    pub latest_download: Option<DownloadRecord>,
    pub find_open: bool,
    pub find_query: String,
    pub find_current: usize,
    pub find_total: usize,
    pub toast: Option<ToastDto>,
    pub can_reopen_closed: bool,
    pub recent_closed: Vec<ClosedTabDto>,
    pub update_available: Option<String>,
    pub update_downloading: bool,
    pub extension_count: usize,
    pub workspace_count: usize,
    pub adblock_stats: adblock::AdblockStats,
    pub adblock_updating: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToastDto {
    pub id: u64,
    pub message: String,
    pub kind: String, // "info" | "success" | "warn"
}

pub struct ActiveDownloadTracker {
    pub op: ICoreWebView2DownloadOperation,
    pub last_sample_bytes: u64,
    pub last_sample_at: u64,
    pub last_progress_at: u64,
    pub last_bcast_at: u64,
    pub full_since: Option<u64>,
    pub confirm_prompted: bool,
}

pub struct BrowserState {
    pub storage: Storage,
    pub app_mode: bool,
    pub tabs: Vec<Tab>,
    pub groups: Vec<TabGroup>,
    pub next_tab_id: u64,
    pub left_tab_id: Option<u64>,
    pub right_tab_id: Option<u64>,
    pub active_pane: ActivePane,
    pub split_ratio: f32,
    pub closed_tabs: Vec<ClosedTab>,
    pub always_on_top: bool,
    pub fullscreen: bool,
    pub maximized: bool,
    pub all_muted: bool,
    pub find_open: bool,
    pub find_query: String,
    pub find_current: usize,
    pub find_total: usize,
    pub popup_kind: PopupKind,
    pub extra_incognito_dirs: Vec<PathBuf>,
    pub omnibox_urls: Vec<String>,
    pub omnibox_selected: Option<usize>,
    pub omnibox_query: String,
    pub omnibox_suggest_seq: u64,
    pub omnibox_anchor: (i32, i32, i32),
    pub newtab_suggest_seq: u64,
    pub newtab_suggest_query: String,
    pub toast: Option<ToastDto>,
    pub next_toast_id: u64,
    pub active_downloads: HashMap<String, ActiveDownloadTracker>,
    pub available_update: Option<crate::updater::UpdateInfo>,
    pub update_downloading: bool,
    pub update_progress_pct: u8,
    pub update_received_bytes: u64,
    pub update_total_bytes: u64,
    pub update_error: Option<String>,
    pub adblock_updating: bool,
}

impl BrowserState {
    pub fn new(incognito: bool, profile_id: &str, app_mode: bool) -> Self {
        let storage = Storage::load(incognito, profile_id);
        let _ = adblock::reload_engine(
            &storage.adblock_cache_dir(),
            &storage.settings.adblock_custom_domains,
            &storage.settings.adblock_allowed_domains,
        );
        Self {
            storage,
            app_mode,
            tabs: Vec::new(),
            groups: Vec::new(),
            next_tab_id: 1,
            left_tab_id: None,
            right_tab_id: None,
            active_pane: ActivePane::Left,
            split_ratio: 0.5,
            closed_tabs: Vec::new(),
            always_on_top: false,
            fullscreen: false,
            maximized: false,
            all_muted: false,
            find_open: false,
            find_query: String::new(),
            find_current: 0,
            find_total: 0,
            popup_kind: PopupKind::None,
            extra_incognito_dirs: Vec::new(),
            omnibox_urls: Vec::new(),
            omnibox_selected: None,
            omnibox_query: String::new(),
            omnibox_suggest_seq: 0,
            omnibox_anchor: (140, 82, 520),
            newtab_suggest_seq: 0,
            newtab_suggest_query: String::new(),
            toast: None,
            next_toast_id: 1,
            active_downloads: HashMap::new(),
            available_update: None,
            update_downloading: false,
            update_progress_pct: 0,
            update_received_bytes: 0,
            update_total_bytes: 0,
            update_error: None,
            adblock_updating: false,
        }
    }

    pub fn focused_tab_id(&self) -> Option<u64> {
        match self.active_pane {
            ActivePane::Right => self.right_tab_id.or(self.left_tab_id),
            ActivePane::Left => self.left_tab_id.or(self.right_tab_id),
        }
    }

    pub fn vertical_tabs_width_logical(&self) -> i32 {
        if self.fullscreen || self.app_mode || !self.storage.settings.vertical_tabs {
            0
        } else if self.storage.settings.vertical_tabs_collapsed {
            54
        } else {
            232
        }
    }

    pub fn focused_tab(&self) -> Option<&Tab> {
        let id = self.focused_tab_id()?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn focused_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.focused_tab_id()?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn tab_by_id(&self, id: u64) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn tab_by_id_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn alloc_tab(&mut self, url: String, title: String, pinned: bool) -> u64 {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let display_url = pages::to_display_url(&url);
        let init_title = if !title.trim().is_empty() {
            title
        } else {
            pages::internal_route_title(&display_url)
                .unwrap_or("새 탭")
                .to_string()
        };
        let init_internal = if pages::is_internal_url(&display_url) {
            Some(display_url.clone())
        } else {
            None
        };
        let tab = Tab {
            id,
            title: init_title,
            url: display_url,
            favicon: String::new(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            pinned,
            group_id: None,
            opener_tab_id: None,
            muted: self.all_muted,
            audible: false,
            mobile_view: false,
            right_click_unlocked: false,
            ads_blocked: 0,
            blocked_domains: HashMap::new(),
            last_adblock_ui_ms: 0,
            blocked_popups: Vec::new(),
            zoom: 1.0,
            last_active_ms: now_millis(),
            suspended: false,
            webview_creating: false,
            fetch_adblock_active: None,
            early_adblock_script_id: None,
            early_adblock_desired: false,
            early_yt_script_id: None,
            early_yt_desired: false,
            last_cleaned_url: None,
            last_internal_url: init_internal,
            pending_error_html: false,
            https_upgraded_from: None,
            https_fallback_hosts: HashSet::new(),
            controller: None,
            webview: None,
        };
        if pinned {
            let insert_at = self.tabs.iter().take_while(|t| t.pinned).count();
            self.tabs.insert(insert_at, tab);
        } else {
            self.tabs.push(tab);
        }
        id
    }

    pub fn set_toast(&mut self, message: impl Into<String>, kind: &str) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toast = Some(ToastDto {
            id,
            message: message.into(),
            kind: kind.to_string(),
        });
    }

    pub fn reorder_tab(&mut self, from_id: u64, to_id: u64) -> bool {
        if from_id == to_id {
            return false;
        }
        let from_idx = match self.tabs.iter().position(|t| t.id == from_id) {
            Some(i) => i,
            None => return false,
        };
        let to_idx = match self.tabs.iter().position(|t| t.id == to_id) {
            Some(i) => i,
            None => return false,
        };
        // Keep pinned tabs grouped on the left and unpinned on the right
        if self.tabs[from_idx].pinned != self.tabs[to_idx].pinned {
            return false;
        }
        let tab = self.tabs.remove(from_idx);
        self.tabs.insert(to_idx, tab);
        true
    }

    pub fn toggle_pin(&mut self, tab_id: u64) -> bool {
        let idx = match self.tabs.iter().position(|t| t.id == tab_id) {
            Some(i) => i,
            None => return false,
        };
        let mut tab = self.tabs.remove(idx);
        tab.pinned = !tab.pinned;
        if tab.pinned {
            tab.group_id = None;
        }
        let pinned_count = self.tabs.iter().take_while(|t| t.pinned).count();
        self.tabs.insert(pinned_count, tab);
        self.cleanup_empty_groups();
        true
    }

    pub fn cleanup_empty_groups(&mut self) {
        self.groups
            .retain(|g| self.tabs.iter().any(|t| t.group_id.as_deref() == Some(&g.id)));
    }

    pub fn build_session(&self) -> SessionData {
        let active_id = self.left_tab_id;
        let active_index = active_id
            .and_then(|id| self.tabs.iter().position(|t| t.id == id))
            .unwrap_or(0);
        let split_right_index = self
            .right_tab_id
            .and_then(|id| self.tabs.iter().position(|t| t.id == id));
        SessionData {
            tabs: self
                .tabs
                .iter()
                .map(|t| SavedTab {
                    url: t.url.clone(),
                    title: t.title.clone(),
                    pinned: t.pinned,
                    group_id: t.group_id.clone(),
                })
                .collect(),
            active_index,
            split_right_index,
            split_ratio: self.split_ratio,
            active_pane: self.active_pane,
            groups: self.groups.clone(),
        }
    }

    pub fn save_session(&self) {
        if !self.app_mode && !self.tabs.is_empty() {
            self.storage.save_session(&self.build_session());
        }
    }

    pub fn in_progress_downloads_count(&self) -> usize {
        self.storage
            .downloads
            .iter()
            .filter(|d| d.state == "in_progress")
            .count()
    }

    pub fn chrome_height_logical(&self) -> i32 {
        if self.fullscreen {
            return 0;
        }
        if self.app_mode {
            return 36 + if self.find_open { 40 } else { 0 };
        }
        // Tab bar (40) + Toolbar (44) + Bookmark bar (32 if visible) + Find bar (40 if open)
        let mut h = 84;
        if self.storage.settings.show_bookmark_bar {
            h += 32;
        }
        if self.find_open {
            h += 40;
        }
        h
    }

    pub fn ui_snapshot(&self) -> UiSnapshot {
        let focused_id = self.focused_tab_id();
        let tabs: Vec<TabUiDto> = self
            .tabs
            .iter()
            .map(|t| TabUiDto {
                id: t.id,
                title: t.title.clone(),
                url: t.url.clone(),
                favicon: t.favicon.clone(),
                loading: t.loading,
                pinned: t.pinned,
                group_id: t.group_id.clone(),
                muted: t.muted,
                audible: t.audible,
                mobile_view: t.mobile_view,
                suspended: t.suspended,
                is_left_active: self.left_tab_id == Some(t.id),
                is_right_active: self.right_tab_id == Some(t.id),
                is_focused_active: focused_id == Some(t.id),
            })
            .collect();

        let active = self.focused_tab().map(|t| {
            let is_internal = pages::is_internal_url(&t.url);
            let display_url = if is_internal && pages::internal_route_name(&t.url) == "newtab" {
                String::new()
            } else {
                t.url.clone()
            };
            let host = adblock::extract_host(&t.url).unwrap_or_default();
            let adblock_site_enabled = self.storage.settings.adblock_enabled
                && !is_internal
                && !host.is_empty()
                && !adblock::is_host_whitelisted(&host, &self.storage.settings.adblock_whitelist);
            let popup_site_allowed = !host.is_empty()
                && adblock::is_host_whitelisted(&host, &self.storage.settings.popup_whitelist);
            let site_custom_cosmetic_count = adblock::count_custom_cosmetic_for_host(
                &host,
                &self.storage.settings.adblock_custom_cosmetic,
            );
            let mut blocked_domains: Vec<(String, u32)> = t
                .blocked_domains
                .iter()
                .map(|(k, &v)| (k.clone(), v))
                .collect();
            blocked_domains.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            blocked_domains.truncate(12);
            ActiveTabDetailDto {
                id: t.id,
                title: t.title.clone(),
                url: t.url.clone(),
                display_url,
                host,
                is_https: t.url.len() >= 8
                    && t.url.is_char_boundary(8)
                    && t.url[..8].eq_ignore_ascii_case("https://"),
                is_internal,
                loading: t.loading,
                can_go_back: t.can_go_back,
                can_go_forward: t.can_go_forward,
                is_bookmarked: self.storage.is_bookmarked(&t.url),
                muted: t.muted,
                mobile_view: t.mobile_view,
                right_click_unlocked: t.right_click_unlocked,
                ads_blocked: t.ads_blocked,
                blocked_domains,
                site_custom_cosmetic_count,
                adblock_site_enabled,
                blocked_popups: t.blocked_popups.clone(),
                popup_site_allowed,
                zoom_percent: (t.zoom * 100.0).round() as u32,
            }
        });

        let active_downloads_count = self.in_progress_downloads_count();
        let download_progress_pct = if active_downloads_count > 0 {
            let (rec, tot) = self
                .storage
                .downloads
                .iter()
                .filter(|d| d.state == "in_progress" && d.total_bytes > 0)
                .fold((0u64, 0u64), |(r, t), d| {
                    (
                        r.saturating_add(d.received_bytes.min(d.total_bytes)),
                        t.saturating_add(d.total_bytes),
                    )
                });
            if tot > 0 {
                Some(rec.saturating_mul(100).checked_div(tot).unwrap_or(0).min(100) as u8)
            } else {
                None
            }
        } else {
            None
        };
        let latest_download = self.storage.downloads.first().cloned();

        let recent_closed: Vec<ClosedTabDto> = self
            .closed_tabs
            .iter()
            .enumerate()
            .rev()
            .take(10)
            .map(|(index, c)| ClosedTabDto {
                index,
                title: if c.title.trim().is_empty() {
                    c.url.clone()
                } else {
                    c.title.clone()
                },
                url: c.url.clone(),
            })
            .collect();

        UiSnapshot {
            tabs,
            groups: self.groups.clone(),
            active,
            bookmarks: self.storage.bookmarks.clone(),
            settings: self.storage.settings.clone(),
            incognito: self.storage.incognito,
            app_mode: self.app_mode,
            profile_id: self.storage.profile_id.clone(),
            profile_name: self.storage.profile_name.clone(),
            maximized: self.maximized,
            fullscreen: self.fullscreen,
            always_on_top: self.always_on_top,
            split_active: self.right_tab_id.is_some(),
            active_pane: self.active_pane,
            split_ratio: self.split_ratio,
            all_muted: self.all_muted,
            active_downloads_count,
            download_progress_pct,
            latest_download,
            find_open: self.find_open,
            find_query: self.find_query.clone(),
            find_current: self.find_current,
            find_total: self.find_total,
            toast: self.toast.clone(),
            can_reopen_closed: !self.closed_tabs.is_empty(),
            recent_closed,
            update_available: self
                .available_update
                .as_ref()
                .map(|u| u.latest_version.clone()),
            update_downloading: self.update_downloading,
            extension_count: self
                .storage
                .browser_extensions
                .iter()
                .filter(|e| e.enabled)
                .count(),
            workspace_count: self.storage.workspaces.len(),
            adblock_stats: adblock::engine_stats(),
            adblock_updating: self.adblock_updating,
        }
    }
}
