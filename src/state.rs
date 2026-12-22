use crate::adblock;
use crate::pages;
use crate::storage::{
    now_millis, Bookmark, DownloadRecord, SavedTab, SessionData, Settings, Storage, TabGroup,
};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2DownloadOperation,
};

/// Dynamic indirection held by a content tab's WebView2 COM event handlers so a live
/// `ICoreWebView2Controller` can be reparented across in-process `BrowserApp` windows via
/// `SetParentWindow` without losing events, leaking `Rc` cycles, or reloading the page.
pub struct TabHostRef {
    app: RefCell<Weak<crate::window::BrowserApp>>,
    tab_id: Cell<u64>,
}

impl TabHostRef {
    pub fn new(app: &Rc<crate::window::BrowserApp>, tab_id: u64) -> Rc<Self> {
        Rc::new(Self {
            app: RefCell::new(Rc::downgrade(app)),
            tab_id: Cell::new(tab_id),
        })
    }

    pub fn resolve(&self) -> Option<(Rc<crate::window::BrowserApp>, u64)> {
        self.app.borrow().upgrade().map(|a| (a, self.tab_id.get()))
    }

    pub fn rebind(&self, new_app: &Rc<crate::window::BrowserApp>, new_tab_id: u64) {
        *self.app.borrow_mut() = Rc::downgrade(new_app);
        self.tab_id.set(new_tab_id);
    }
}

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
    pub renderer_unresponsive: bool,
    pub last_crash_recovery_ms: u64,
    pub webview_creating: bool,
    pub fetch_adblock_active: Option<bool>,
    pub cdp_auto_dark_applied: Option<bool>,
    pub cdp_reduced_motion_applied: bool,
    pub cdp_emulation_origin: String,
    pub memory_low_applied: Option<bool>,
    pub early_adblock_script_id: Option<String>,
    pub early_adblock_desired: bool,
    pub early_adblock_gen: u64,
    pub early_spotify_script_id: Option<String>,
    pub early_spotify_desired: bool,
    pub early_spotify_gen: u64,
    pub last_cleaned_url: Option<String>,
    pub last_internal_url: Option<String>,
    pub pending_internal_load: bool,
    pub internal_page_ready: bool,
    pub pending_error_html: bool,
    pub https_upgraded_from: Option<String>,
    pub https_fallback_hosts: HashSet<String>,
    pub controller: Option<ICoreWebView2Controller>,
    pub webview: Option<ICoreWebView2>,
    pub host_ref: Option<Rc<TabHostRef>>,
}

impl Tab {
    /// Clears live WebView2 handles and every per-WebView cached runtime flag so a recreated
    /// controller/renderer starts from a clean slate (never inheriting stale CDP/early-script/memory state).
    pub fn reset_webview_runtime_state(&mut self) {
        self.controller = None;
        self.webview = None;
        self.host_ref = None;
        self.webview_creating = false;
        self.fetch_adblock_active = None;
        self.cdp_auto_dark_applied = None;
        self.cdp_reduced_motion_applied = false;
        self.cdp_emulation_origin.clear();
        self.memory_low_applied = None;
        self.early_adblock_script_id = None;
        self.early_adblock_desired = false;
        self.early_adblock_gen = self.early_adblock_gen.wrapping_add(1);
        self.early_spotify_script_id = None;
        self.early_spotify_desired = false;
        self.early_spotify_gen = self.early_spotify_gen.wrapping_add(1);
        self.suspended = false;
        self.renderer_unresponsive = false;
        self.loading = false;
        self.pending_internal_load = false;
        self.internal_page_ready = false;
        self.pending_error_html = false;
    }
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
    pub auto_dark_site_enabled: bool,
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
    pub side_panel_open: bool,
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
pub struct ChromeSettingsDto {
    pub theme: String,
    pub accent_color: String,
    pub vertical_tabs: bool,
    pub vertical_tabs_collapsed: bool,
    pub search_engine: String,
    pub adblock_enabled: bool,
    pub show_bookmark_bar: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChromeActiveTabDto {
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
    pub ads_blocked: u32,
    pub adblock_site_enabled: bool,
    pub auto_dark_site_enabled: bool,
    pub blocked_popups: Vec<String>,
    pub zoom_percent: u32,
}

/// Lightweight 24ms push payload for `chrome.html` and `vtabs.html`.
/// Avoids cloning full `Settings` (whitelists/cosmetic rules/permissions), `recent_closed`,
/// `latest_download`, `adblock_stats` (mutex), `blocked_domains` sorting, and unchanged `bookmarks`.
#[derive(Debug, Clone, Serialize)]
pub struct ChromeUiSnapshot {
    pub tabs: Vec<TabUiDto>,
    pub groups: Vec<TabGroup>,
    pub active: Option<ChromeActiveTabDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bookmarks: Option<Vec<Bookmark>>,
    pub settings: ChromeSettingsDto,
    pub chrome_height: i32,
    pub incognito: bool,
    pub app_mode: bool,
    pub profile_id: String,
    pub profile_name: String,
    pub maximized: bool,
    pub always_on_top: bool,
    pub split_active: bool,
    pub side_panel_open: bool,
    pub active_downloads_count: usize,
    pub download_progress_pct: Option<u8>,
    pub find_open: bool,
    pub find_query: String,
    pub find_current: usize,
    pub find_total: usize,
    pub toast: Option<ToastDto>,
    pub update_available: Option<String>,
    pub update_downloading: bool,
    pub extension_count: usize,
    pub workspace_count: usize,
}

/// Fast non-zero fingerprint for `storage.bookmarks` so `flush_ui_state_now` only clones &
/// serializes bookmarks to `chrome.html` when the bookmark bar is visible and contents changed.
pub fn bookmarks_fingerprint(bookmarks: &[Bookmark]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bookmarks.len().hash(&mut h);
    for b in bookmarks {
        b.id.hash(&mut h);
        b.title.hash(&mut h);
        b.url.hash(&mut h);
        b.folder.hash(&mut h);
    }
    let out = h.finish();
    if out == 0 { 1 } else { out }
}

#[derive(Debug, Clone, Serialize)]
pub struct ToastDto {
    pub id: u64,
    pub message: String,
    pub kind: String, // "info" | "success" | "warn"
}

pub struct ActiveDownloadTracker {
    pub op: ICoreWebView2DownloadOperation,
    pub origin_wv: Option<ICoreWebView2>,
    pub last_sample_bytes: u64,
    pub last_sample_at: u64,
    pub last_progress_at: u64,
    pub last_bcast_at: u64,
    pub dirty_bcast: bool,
    pub full_since: Option<u64>,
    pub confirm_prompted: bool,
}

/// Computes an accurate logical height for the floating Downloads popup so progress bars
/// and action buttons are never clipped at the bottom.
pub fn downloads_popup_height_logical(dls: &[DownloadRecord]) -> i32 {
    if dls.is_empty() {
        170
    } else {
        let cards_h: i32 = dls
            .iter()
            .map(|d| if d.state == "in_progress" { 108 } else { 94 })
            .sum();
        (76 + cards_h).clamp(184, 520)
    }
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
    pub html5_fullscreen: bool,
    pub maximized: bool,
    pub all_muted: bool,
    pub find_open: bool,
    pub find_query: String,
    pub find_current: usize,
    pub find_total: usize,
    pub popup_kind: PopupKind,
    pub side_panel_open: bool,
    pub side_panel_tab: String,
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
    pub direct_downloads: HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>,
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
            html5_fullscreen: false,
            maximized: false,
            all_muted: false,
            find_open: false,
            find_query: String::new(),
            find_current: 0,
            find_total: 0,
            popup_kind: PopupKind::None,
            side_panel_open: false,
            side_panel_tab: "notes".to_string(),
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
            direct_downloads: HashMap::new(),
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

    pub fn side_panel_width_logical(&self) -> i32 {
        if self.fullscreen || self.app_mode || !self.side_panel_open {
            0
        } else {
            344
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
            renderer_unresponsive: false,
            last_crash_recovery_ms: 0,
            webview_creating: false,
            fetch_adblock_active: None,
            cdp_auto_dark_applied: None,
            cdp_reduced_motion_applied: false,
            cdp_emulation_origin: String::new(),
            memory_low_applied: None,
            early_adblock_script_id: None,
            early_adblock_desired: false,
            early_adblock_gen: 0,
            early_spotify_script_id: None,
            early_spotify_desired: false,
            early_spotify_gen: 0,
            last_cleaned_url: None,
            last_internal_url: init_internal,
            pending_internal_load: false,
            internal_page_ready: false,
            pending_error_html: false,
            https_upgraded_from: None,
            https_fallback_hosts: HashSet::new(),
            controller: None,
            webview: None,
            host_ref: None,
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

    /// Reorders `from_id` strictly before (`after == false`) or after (`after == true`) `to_id`.
    /// Preserves pinned/unpinned separation and updates group membership when dropped onto a grouped
    /// tab (or between tabs of the same group) so group chips never split visually.
    pub fn reorder_tab_ex(&mut self, from_id: u64, to_id: u64, after: bool) -> bool {
        if from_id == to_id {
            return false;
        }
        let Some(from_idx) = self.tabs.iter().position(|t| t.id == from_id) else {
            return false;
        };
        let Some(to_idx) = self.tabs.iter().position(|t| t.id == to_id) else {
            return false;
        };
        // Keep pinned tabs grouped on the left and unpinned on the right
        if self.tabs[from_idx].pinned != self.tabs[to_idx].pinned {
            return false;
        }
        let target_group = self.tabs[to_idx].group_id.clone();
        let mut insert_idx = if after { to_idx + 1 } else { to_idx };
        if from_idx < insert_idx {
            insert_idx = insert_idx.saturating_sub(1);
        }
        let mut tab = self.tabs.remove(from_idx);
        let prev_group = tab.group_id.clone();
        let insert_idx = insert_idx.min(self.tabs.len());

        // Keep tab groups contiguous: if inserted next to a grouped target (or sandwiched inside a group),
        // adopt that group's id; if moved next to an ungrouped tab outside any group, clear group_id.
        if !tab.pinned {
            let left_gid = insert_idx
                .checked_sub(1)
                .and_then(|i| self.tabs.get(i))
                .and_then(|t| t.group_id.clone());
            let right_gid = self.tabs.get(insert_idx).and_then(|t| t.group_id.clone());
            if left_gid.is_some() && left_gid == right_gid {
                tab.group_id = left_gid;
            } else if target_group.is_some() {
                tab.group_id = target_group;
            } else if tab.group_id.is_some()
                && tab.group_id != left_gid
                && tab.group_id != right_gid
            {
                tab.group_id = None;
            }
        }

        let moved = insert_idx != from_idx || prev_group != tab.group_id;
        self.tabs.insert(insert_idx, tab);
        self.cleanup_empty_groups();
        moved
    }

    /// Moves `tab_id` to the beginning (`to_end == false`) or end (`to_end == true`) of its
    /// pinned or unpinned section.
    pub fn move_tab_to_edge(&mut self, tab_id: u64, to_end: bool) -> bool {
        let Some(from_idx) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return false;
        };
        let is_pinned = self.tabs[from_idx].pinned;
        let pinned_count = self.tabs.iter().take_while(|t| t.pinned).count();
        let (sec_start, sec_end) = if is_pinned {
            (0, pinned_count)
        } else {
            (pinned_count, self.tabs.len())
        };
        if sec_end.saturating_sub(sec_start) <= 1 {
            return false;
        }
        let target_idx = if to_end { sec_end - 1 } else { sec_start };
        if from_idx == target_idx {
            // Even if already at edge, allow leaving a group when explicitly dropped at empty end
            if to_end && self.tabs[from_idx].group_id.is_some() {
                self.tabs[from_idx].group_id = None;
                self.cleanup_empty_groups();
                return true;
            }
            return false;
        }
        let mut tab = self.tabs.remove(from_idx);
        if !tab.pinned {
            let neighbor_gid = if to_end {
                self.tabs.last().and_then(|t| t.group_id.clone())
            } else {
                self.tabs.get(sec_start).and_then(|t| t.group_id.clone())
            };
            if tab.group_id != neighbor_gid {
                tab.group_id = None;
            }
        }
        let insert_idx = target_idx.min(self.tabs.len());
        self.tabs.insert(insert_idx, tab);
        self.cleanup_empty_groups();
        true
    }

    /// Moves `tab_id` by `delta` (-1 left/up, +1 right/down) within its pinned/unpinned section.
    pub fn move_tab_step(&mut self, tab_id: u64, delta: isize) -> bool {
        if delta == 0 {
            return false;
        }
        let Some(from_idx) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return false;
        };
        let is_pinned = self.tabs[from_idx].pinned;
        let pinned_count = self.tabs.iter().take_while(|t| t.pinned).count();
        let (sec_start, sec_end) = if is_pinned {
            (0, pinned_count)
        } else {
            (pinned_count, self.tabs.len())
        };
        let next_idx = (from_idx as isize) + delta;
        if next_idx < sec_start as isize || next_idx >= sec_end as isize {
            return false;
        }
        let target_id = self.tabs[next_idx as usize].id;
        self.reorder_tab_ex(tab_id, target_id, delta > 0)
    }

    /// Moves an entire tab group (`group_id`) as a contiguous block to `target_idx` in the unpinned section.
    pub fn reorder_group(&mut self, group_id: &str, target_idx: usize) -> bool {
        let pinned_count = self.tabs.iter().take_while(|t| t.pinned).count();
        let mut extracted: Vec<Tab> = Vec::new();
        let mut orig_positions: Vec<usize> = Vec::new();
        let mut kept: Vec<Tab> = Vec::with_capacity(self.tabs.len());

        for (i, t) in self.tabs.drain(..).enumerate() {
            if !t.pinned && t.group_id.as_deref() == Some(group_id) {
                orig_positions.push(i);
                extracted.push(t);
            } else {
                kept.push(t);
            }
        }
        if extracted.is_empty() {
            self.tabs = kept;
            return false;
        }
        let orig_first = orig_positions[0];
        let clamped_target = target_idx.clamp(pinned_count, kept.len());
        // Avoid splitting another group when dropping a group block
        let mut ins = clamped_target;
        if ins > pinned_count && ins < kept.len() {
            let lg = kept[ins - 1].group_id.as_deref();
            let rg = kept[ins].group_id.as_deref();
            if lg.is_some() && lg == rg {
                // Snap just past the end of that group
                while ins < kept.len() && kept[ins].group_id.as_deref() == lg {
                    ins += 1;
                }
            }
        }
        let changed = ins != orig_first;
        for (offset, t) in extracted.into_iter().enumerate() {
            kept.insert(ins + offset, t);
        }
        self.tabs = kept;
        changed
    }

    /// Extracts a tab cleanly for live cross-window transfer (does NOT add to `closed_tabs`).
    pub fn extract_tab_for_transfer(&mut self, tab_id: u64) -> Option<Tab> {
        let pos = self.tabs.iter().position(|t| t.id == tab_id)?;
        let mut tab = self.tabs.remove(pos);
        // Any in-flight controller creation was bound to the source window's HWND and old tab ID,
        // so its completion handler will discard it; clear the flag so the destination can create one.
        if tab.controller.is_none() {
            tab.webview_creating = false;
        }

        if self.left_tab_id == Some(tab_id) {
            let fallback = self
                .tabs
                .get(pos.min(self.tabs.len().saturating_sub(1)))
                .map(|t| t.id)
                .filter(|id| Some(*id) != self.right_tab_id)
                .or_else(|| self.tabs.iter().find(|t| Some(t.id) != self.right_tab_id).map(|t| t.id));
            if let Some(next_id) = fallback {
                self.left_tab_id = Some(next_id);
            } else if let Some(rid) = self.right_tab_id.take() {
                self.left_tab_id = Some(rid);
                self.active_pane = ActivePane::Left;
            } else {
                self.left_tab_id = None;
            }
        }
        if self.right_tab_id == Some(tab_id) {
            let fallback = self
                .tabs
                .get(pos.min(self.tabs.len().saturating_sub(1)))
                .map(|t| t.id)
                .filter(|id| Some(*id) != self.left_tab_id)
                .or_else(|| self.tabs.iter().find(|t| Some(t.id) != self.left_tab_id).map(|t| t.id));
            self.right_tab_id = fallback;
            if self.right_tab_id.is_none() {
                self.active_pane = ActivePane::Left;
            }
        }
        self.cleanup_empty_groups();
        Some(tab)
    }

    /// Inserts an already-live transferred `Tab` at an optional exact index, assigning a fresh
    /// `id` in this window and activating it in the focused pane.
    pub fn insert_transferred_tab(&mut self, mut tab: Tab, insert_index: Option<usize>) -> u64 {
        let new_id = self.next_tab_id;
        self.next_tab_id += 1;
        tab.id = new_id;
        tab.opener_tab_id = None;
        tab.group_id = None;
        tab.last_active_ms = now_millis();

        let pinned_count = self.tabs.iter().take_while(|t| t.pinned).count();
        let ins = if tab.pinned {
            insert_index.map(|i| i.min(pinned_count)).unwrap_or(pinned_count)
        } else {
            let base = insert_index
                .map(|i| i.clamp(pinned_count, self.tabs.len()))
                .unwrap_or(self.tabs.len());
            // Adopt surrounding group if inserted strictly inside a group
            let left_gid = base
                .checked_sub(1)
                .and_then(|i| self.tabs.get(i))
                .and_then(|t| t.group_id.clone());
            let right_gid = self.tabs.get(base).and_then(|t| t.group_id.clone());
            if left_gid.is_some() && left_gid == right_gid {
                tab.group_id = left_gid;
            }
            base
        };

        self.tabs.insert(ins, tab);
        if self.right_tab_id.is_some() && self.active_pane == ActivePane::Right {
            self.right_tab_id = Some(new_id);
        } else {
            self.left_tab_id = Some(new_id);
            self.active_pane = ActivePane::Left;
        }
        new_id
    }

    /// Docks `tab_id` into the requested Split View pane (`Left` or `Right`), preserving a distinct
    /// tab in the opposite pane so drag-to-split always produces a valid two-pane split.
    pub fn dock_tab_to_split_pane(&mut self, tab_id: u64, pane: ActivePane) -> bool {
        if self.tabs.len() < 2 || !self.tabs.iter().any(|t| t.id == tab_id) {
            return false;
        }
        let prev_left = self.left_tab_id;
        let prev_right = self.right_tab_id;
        let other = [prev_left, prev_right]
            .into_iter()
            .flatten()
            .find(|&id| id != tab_id && self.tabs.iter().any(|t| t.id == id))
            .or_else(|| self.tabs.iter().find(|t| t.id != tab_id).map(|t| t.id));
        let Some(other_id) = other else {
            return false;
        };
        match pane {
            ActivePane::Left => {
                self.left_tab_id = Some(tab_id);
                self.right_tab_id = Some(other_id);
                self.active_pane = ActivePane::Left;
            }
            ActivePane::Right => {
                self.left_tab_id = Some(other_id);
                self.right_tab_id = Some(tab_id);
                self.active_pane = ActivePane::Right;
            }
        }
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

    fn download_progress_summary(&self) -> (usize, Option<u8>) {
        let active_downloads_count = self.in_progress_downloads_count();
        let download_progress_pct = if active_downloads_count > 0 {
            let has_running = self
                .storage
                .downloads
                .iter()
                .any(|d| d.state == "in_progress" && !d.paused);
            let (rec, tot) = self
                .storage
                .downloads
                .iter()
                .filter(|d| {
                    d.state == "in_progress"
                        && (!has_running || !d.paused)
                        && d.total_bytes > 0
                        && d.received_bytes <= d.total_bytes
                })
                .fold((0u64, 0u64), |(r, t), d| {
                    (
                        r.saturating_add(d.received_bytes),
                        t.saturating_add(d.total_bytes),
                    )
                });
            if tot > 0 {
                Some(rec.saturating_mul(100).checked_div(tot).unwrap_or(0).min(100) as u8)
            } else if !has_running {
                // All active downloads are paused with unknown total -> show static 0% instead of pulsing
                Some(0)
            } else {
                None
            }
        } else {
            None
        };
        (active_downloads_count, download_progress_pct)
    }

    pub fn chrome_ui_snapshot(&self, include_bookmarks: bool) -> ChromeUiSnapshot {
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
            ChromeActiveTabDto {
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
                ads_blocked: t.ads_blocked,
                adblock_site_enabled,
                auto_dark_site_enabled: self.storage.settings.is_auto_dark_enabled_for_url(&t.url),
                blocked_popups: t.blocked_popups.clone(),
                zoom_percent: (t.zoom * 100.0).round() as u32,
            }
        });

        let (active_downloads_count, download_progress_pct) = self.download_progress_summary();
        let s = &self.storage.settings;

        ChromeUiSnapshot {
            tabs,
            groups: self.groups.clone(),
            active,
            bookmarks: if include_bookmarks {
                Some(self.storage.bookmarks.clone())
            } else {
                None
            },
            settings: ChromeSettingsDto {
                theme: s.theme.clone(),
                accent_color: s.accent_color.clone(),
                vertical_tabs: s.vertical_tabs,
                vertical_tabs_collapsed: s.vertical_tabs_collapsed,
                search_engine: s.search_engine.clone(),
                adblock_enabled: s.adblock_enabled,
                show_bookmark_bar: s.show_bookmark_bar,
            },
            chrome_height: self.chrome_height_logical(),
            incognito: self.storage.incognito,
            app_mode: self.app_mode,
            profile_id: self.storage.profile_id.clone(),
            profile_name: self.storage.profile_name.clone(),
            maximized: self.maximized,
            always_on_top: self.always_on_top,
            split_active: self.right_tab_id.is_some(),
            side_panel_open: self.side_panel_open,
            active_downloads_count,
            download_progress_pct,
            find_open: self.find_open,
            find_query: self.find_query.clone(),
            find_current: self.find_current,
            find_total: self.find_total,
            toast: self.toast.clone(),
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
        }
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
                auto_dark_site_enabled: self.storage.settings.is_auto_dark_enabled_for_url(&t.url),
                blocked_popups: t.blocked_popups.clone(),
                popup_site_allowed,
                zoom_percent: (t.zoom * 100.0).round() as u32,
            }
        });

        let (active_downloads_count, download_progress_pct) = self.download_progress_summary();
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
            side_panel_open: self.side_panel_open,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_reorder_directional_and_edges() {
        let mut st = BrowserState::new(true, "default", false);
        let p1 = st.alloc_tab("https://p1.example".into(), "P1".into(), true);
        let a = st.alloc_tab("https://a.example".into(), "A".into(), false);
        let b = st.alloc_tab("https://b.example".into(), "B".into(), false);
        let c = st.alloc_tab("https://c.example".into(), "C".into(), false);
        let ids = |s: &BrowserState| s.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(ids(&st), vec![p1, a, b, c]);

        // Pinned/unpinned cannot cross
        assert!(!st.reorder_tab_ex(a, p1, false));
        // Insert A after B -> [p1, b, a, c]
        assert!(st.reorder_tab_ex(a, b, true));
        assert_eq!(ids(&st), vec![p1, b, a, c]);
        // Insert C before B -> [p1, c, b, a]
        assert!(st.reorder_tab_ex(c, b, false));
        assert_eq!(ids(&st), vec![p1, c, b, a]);
        // Step right on C -> [p1, b, c, a]
        assert!(st.move_tab_step(c, 1));
        assert_eq!(ids(&st), vec![p1, b, c, a]);
        // Move A to start of unpinned -> [p1, a, b, c]
        assert!(st.move_tab_to_edge(a, false));
        assert_eq!(ids(&st), vec![p1, a, b, c]);
        // Move A to end -> [p1, b, c, a]
        assert!(st.move_tab_to_edge(a, true));
        assert_eq!(ids(&st), vec![p1, b, c, a]);
    }

    #[test]
    fn tab_reorder_preserves_group_contiguity() {
        let mut st = BrowserState::new(true, "default", false);
        let a = st.alloc_tab("https://a.example".into(), "A".into(), false);
        let b = st.alloc_tab("https://b.example".into(), "B".into(), false);
        let c = st.alloc_tab("https://c.example".into(), "C".into(), false);
        st.groups.push(TabGroup {
            id: "g1".into(),
            name: "Work".into(),
            color: "#4f8cff".into(),
            collapsed: false,
        });
        st.tab_by_id_mut(a).unwrap().group_id = Some("g1".into());
        st.tab_by_id_mut(b).unwrap().group_id = Some("g1".into());

        // Drop ungrouped C between grouped A and B -> C joins g1
        assert!(st.reorder_tab_ex(c, a, true));
        assert_eq!(st.tab_by_id(c).unwrap().group_id.as_deref(), Some("g1"));
    }

    #[test]
    fn group_reorder_and_live_transfer_and_split_dock() {
        let mut src = BrowserState::new(true, "default", false);
        let p1 = src.alloc_tab("https://p1.example".into(), "P1".into(), true);
        let a = src.alloc_tab("https://a.example".into(), "A".into(), false);
        let b = src.alloc_tab("https://b.example".into(), "B".into(), false);
        let c = src.alloc_tab("https://c.example".into(), "C".into(), false);
        src.groups.push(TabGroup {
            id: "g1".into(),
            name: "G1".into(),
            color: "#4f8cff".into(),
            collapsed: false,
        });
        src.tab_by_id_mut(a).unwrap().group_id = Some("g1".into());
        src.tab_by_id_mut(b).unwrap().group_id = Some("g1".into());
        src.left_tab_id = Some(a);

        let ids = |s: &BrowserState| s.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
        // Move group [a, b] to end -> [p1, c, a, b]
        assert!(src.reorder_group("g1", 3));
        assert_eq!(ids(&src), vec![p1, c, a, b]);

        // Dock b to right split pane -> left=a, right=b
        assert!(src.dock_tab_to_split_pane(b, ActivePane::Right));
        assert_eq!(src.left_tab_id, Some(a));
        assert_eq!(src.right_tab_id, Some(b));
        assert_eq!(src.active_pane, ActivePane::Right);

        // Extract b for live transfer -> src exits split cleanly, no closed_tabs pollution
        let moved = src.extract_tab_for_transfer(b).unwrap();
        assert_eq!(moved.url, "https://b.example");
        assert!(src.closed_tabs.is_empty());
        assert_eq!(src.left_tab_id, Some(a));

        // Insert into another window at exact index 1
        let mut dst = BrowserState::new(true, "default", false);
        let d1 = dst.alloc_tab("https://d1.example".into(), "D1".into(), false);
        let d2 = dst.alloc_tab("https://d2.example".into(), "D2".into(), false);
        dst.left_tab_id = Some(d1);
        let new_id = dst.insert_transferred_tab(moved, Some(1));
        assert_eq!(ids(&dst), vec![d1, new_id, d2]);
        assert_eq!(dst.left_tab_id, Some(new_id));
    }

    #[test]
    fn extract_tab_for_transfer_clears_inflight_webview_creating() {
        let mut src = BrowserState::new(true, "default", false);
        let a = src.alloc_tab("https://a.example".into(), "A".into(), false);
        let b = src.alloc_tab("https://b.example".into(), "B".into(), false);
        src.left_tab_id = Some(b);
        src.tab_by_id_mut(b).unwrap().webview_creating = true;

        let moved = src.extract_tab_for_transfer(b).unwrap();
        assert!(
            !moved.webview_creating,
            "transferring a tab without a controller must clear stale webview_creating flag"
        );
        assert_eq!(src.left_tab_id, Some(a));
    }

    #[test]
    fn download_progress_handles_paused_and_compressed_overflow() {
        let mut st = BrowserState::new(true, "default", false);
        st.storage.downloads = vec![
            DownloadRecord {
                id: "1".into(),
                filename: "active.bin".into(),
                url: "https://example.com/a".into(),
                save_path: String::new(),
                total_bytes: 100,
                received_bytes: 25,
                state: "in_progress".into(),
                started_at: 1,
                speed_bps: 10,
                paused: false,
                needs_confirm: false,
                security_blocked: false,
                direct_mode: false,
            },
            DownloadRecord {
                id: "2".into(),
                filename: "paused.bin".into(),
                url: "https://example.com/b".into(),
                save_path: String::new(),
                total_bytes: 100,
                received_bytes: 90,
                state: "in_progress".into(),
                started_at: 1,
                speed_bps: 0,
                paused: true,
                needs_confirm: false,
                security_blocked: false,
                direct_mode: false,
            },
            DownloadRecord {
                id: "3".into(),
                filename: "gzip.bin".into(),
                url: "https://example.com/c".into(),
                save_path: String::new(),
                total_bytes: 50,
                received_bytes: 120,
                state: "in_progress".into(),
                started_at: 1,
                speed_bps: 20,
                paused: false,
                needs_confirm: false,
                security_blocked: false,
                direct_mode: false,
            },
        ];
        let snap = st.ui_snapshot();
        // Paused item (90%) and compressed overflow item (120 > 50) must not skew active 25/100 = 25%
        assert_eq!(snap.download_progress_pct, Some(25));
        assert!(downloads_popup_height_logical(&st.storage.downloads) >= 350);

        // When the ONLY active download is paused with unknown total, return static Some(0) (not indeterminate None)
        st.storage.downloads = vec![DownloadRecord {
            id: "4".into(),
            filename: "paused-stream.bin".into(),
            url: "https://example.com/d".into(),
            save_path: String::new(),
            total_bytes: 0,
            received_bytes: 4096,
            state: "in_progress".into(),
            started_at: 1,
            speed_bps: 0,
            paused: true,
            needs_confirm: false,
            security_blocked: false,
            direct_mode: false,
        }];
        assert_eq!(st.ui_snapshot().download_progress_pct, Some(0));
    }

    #[test]
    fn tab_reset_webview_runtime_state_clears_all_cached_flags() {
        let mut st = BrowserState::new(true, "default", false);
        let id = st.alloc_tab("https://example.com".into(), "Ex".into(), false);
        let t = st.tab_by_id_mut(id).unwrap();
        t.webview_creating = true;
        t.fetch_adblock_active = Some(true);
        t.cdp_auto_dark_applied = Some(true);
        t.cdp_reduced_motion_applied = true;
        t.cdp_emulation_origin = "https://drive.google.com".into();
        t.memory_low_applied = Some(true);
        t.early_adblock_script_id = Some("s1".into());
        t.early_adblock_desired = true;
        t.early_spotify_script_id = Some("s2".into());
        t.early_spotify_desired = true;
        t.suspended = true;
        t.renderer_unresponsive = true;
        t.loading = true;
        t.pending_internal_load = true;
        t.internal_page_ready = true;
        t.pending_error_html = true;

        t.reset_webview_runtime_state();

        assert!(!t.webview_creating);
        assert_eq!(t.fetch_adblock_active, None);
        assert_eq!(t.cdp_auto_dark_applied, None);
        assert!(!t.cdp_reduced_motion_applied);
        assert!(t.cdp_emulation_origin.is_empty());
        assert_eq!(t.memory_low_applied, None);
        assert_eq!(t.early_adblock_script_id, None);
        assert!(!t.early_adblock_desired);
        assert_eq!(t.early_adblock_gen, 1);
        assert_eq!(t.early_spotify_script_id, None);
        assert!(!t.early_spotify_desired);
        assert_eq!(t.early_spotify_gen, 1);
        assert!(!t.suspended);
        assert!(!t.renderer_unresponsive);
        assert!(!t.loading);
        assert!(!t.pending_internal_load);
        assert!(!t.internal_page_ready);
        assert!(!t.pending_error_html);
    }

    #[test]
    fn chrome_ui_snapshot_omits_unchanged_bookmarks_and_tracks_height() {
        let mut st = BrowserState::new(true, "default", false);
        st.storage.bookmarks.clear();
        st.alloc_tab("https://example.com".into(), "Ex".into(), false);
        st.storage.settings.show_bookmark_bar = false;
        st.find_open = false;

        let fp_empty = bookmarks_fingerprint(&st.storage.bookmarks);
        assert_ne!(fp_empty, 0, "empty bookmark fingerprint must be non-zero");

        let s1 = st.chrome_ui_snapshot(false);
        assert!(s1.bookmarks.is_none());
        assert_eq!(s1.chrome_height, 84);

        st.storage.settings.show_bookmark_bar = true;
        st.find_open = true;
        st.storage.bookmarks.push(Bookmark {
            id: "b1".into(),
            title: "Example".into(),
            url: "https://example.com".into(),
            folder: String::new(),
            created_at: 1,
        });
        let fp_one = bookmarks_fingerprint(&st.storage.bookmarks);
        assert_ne!(fp_one, 0);
        assert_ne!(fp_one, fp_empty);

        let s2 = st.chrome_ui_snapshot(true);
        assert_eq!(s2.bookmarks.as_ref().map(|v| v.len()), Some(1));
        assert_eq!(s2.chrome_height, 156);
    }
}
