use crate::adblock;
use crate::code_runner;
use crate::ext_store::{self, BrowserExtensionMeta};
use crate::extensions;
use crate::pages;
use crate::state::{ActiveDownloadTracker, ActivePane, ClosedTab, PopupKind, Tab, TabHostRef};
use crate::storage::{
    new_id, now_millis, Bookmark, DownloadRecord, SavedTab, ScrapItem, SpeedDialItem, TabGroup,
    WorkspacePreset,
};
use crate::updater;
use crate::window::{BrowserApp, DeferredAction};
use serde_json::{json, Value};
use std::rc::Rc;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Controller2, ICoreWebView2Controller4,
    ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler, ICoreWebView2Deferral,
    ICoreWebView2DownloadStartingEventArgs, ICoreWebView2Environment,
    ICoreWebView2Environment6, ICoreWebView2Environment9, ICoreWebView2EnvironmentOptions,
    ICoreWebView2NavigationCompletedEventArgs2, ICoreWebView2NewWindowRequestedEventArgs,
    ICoreWebView2Profile2, ICoreWebView2Profile7, ICoreWebView2Settings2, ICoreWebView2Settings4,
    ICoreWebView2_11, ICoreWebView2_13, ICoreWebView2_15, ICoreWebView2_16, ICoreWebView2_19,
    ICoreWebView2_2, ICoreWebView2_3, ICoreWebView2_4, ICoreWebView2_7, ICoreWebView2_8,
    ICoreWebView2_9,
    COREWEBVIEW2_BROWSING_DATA_KINDS, COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE,
    COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
    COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE, COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES,
    COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE, COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY,
    COREWEBVIEW2_COLOR,
    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR,
    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_ACCESS_DENIED,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_BLOCKED_BY_POLICY,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_MALICIOUS,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_NO_SPACE,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_SECURITY_CHECK_FAILED,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_DISCONNECTED,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_FAILED,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_TIMEOUT,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_FAILED,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_FORBIDDEN,
    COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED,
    COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED, COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED,
    COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
    COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_CAMERA,
    COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ, COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT, COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER,
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    COREWEBVIEW2_WEB_ERROR_STATUS, COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET,
    COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE,
    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
    COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE, COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
};
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler,
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, BrowserExtensionEnableCompletedHandler,
    BrowserExtensionRemoveCompletedHandler, BytesReceivedChangedEventHandler,
    CallDevToolsProtocolMethodCompletedHandler, ClearBrowsingDataCompletedHandler,
    ContainsFullScreenElementChangedEventHandler, ContextMenuRequestedEventHandler,
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, CustomItemSelectedEventHandler,
    DOMContentLoadedEventHandler, DevToolsProtocolEventReceivedEventHandler,
    DocumentTitleChangedEventHandler, DownloadStartingEventHandler, ExecuteScriptCompletedHandler,
    FaviconChangedEventHandler, FocusChangedEventHandler, GetCookiesCompletedHandler,
    HistoryChangedEventHandler, IsDefaultDownloadDialogOpenChangedEventHandler,
    IsDocumentPlayingAudioChangedEventHandler,
    IsMutedChangedEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, PrintToPdfCompletedHandler,
    ProcessFailedEventHandler, ProfileAddBrowserExtensionCompletedHandler,
    ProfileGetBrowserExtensionsCompletedHandler, SourceChangedEventHandler,
    StateChangedEventHandler, TrySuspendCompletedHandler, WebMessageReceivedEventHandler,
    WindowCloseRequestedEventHandler, ZoomFactorChangedEventHandler,
};
use windows::core::{s, w, Interface, PCWSTR, PWSTR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::WinRT::EventRegistrationToken;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONWARNING, MB_YESNO};

const MOBILE_USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Mobile Safari/537.36";

const UNLOCK_RIGHT_CLICK_JS: &str = r#"
(function() {
  const stop = e => e.stopPropagation();
  ['contextmenu','selectstart','copy','cut','dragstart','mousedown'].forEach(ev => {
    window.addEventListener(ev, stop, true);
    document.addEventListener(ev, stop, true);
  });
  const st = document.createElement('style');
  st.textContent = '* { user-select: text !important; -webkit-user-select: text !important; }';
  (document.head || document.documentElement).appendChild(st);
})();
"#;

const VIDEO_PIP_JS: &str = r#"
(async function() {
  const send = (status) => {
    try { window.chrome?.webview?.postMessage({ __cr_ext: 'pip_result', status }); } catch {}
  };
  const videos = Array.from(document.querySelectorAll('video')).filter(v => v.readyState >= 2);
  const v = videos.find(x => !x.paused) || videos[0];
  if (!v) { send('NO_VIDEO'); return; }
  try {
    if (document.pictureInPictureElement) {
      await document.exitPictureInPicture();
      send('EXITED');
      return;
    }
    v.removeAttribute('disablePictureInPicture');
    await v.requestPictureInPicture();
    send('ENTERED');
  } catch (e) {
    send('ERR:' + (e && e.message ? e.message : 'failed'));
  }
})();
"#;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn internal_bridge_token() -> &'static str {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| format!("cr_{}_{}", std::process::id(), now_millis()))
}

fn theme_bg_color(app: &BrowserApp) -> COREWEBVIEW2_COLOR {
    let theme = app.state.borrow().storage.settings.theme.clone();
    match theme.as_str() {
        "light" => COREWEBVIEW2_COLOR {
            A: 255,
            R: 241,
            G: 244,
            B: 249,
        },
        "midnight" => COREWEBVIEW2_COLOR {
            A: 255,
            R: 13,
            G: 15,
            B: 20,
        },
        _ => COREWEBVIEW2_COLOR {
            A: 255,
            R: 24,
            G: 25,
            B: 30,
        },
    }
}

fn set_theme_bg(app: &BrowserApp, ctrl: &ICoreWebView2Controller) {
    if let Ok(c2) = ctrl.cast::<ICoreWebView2Controller2>() {
        let color = theme_bg_color(app);
        unsafe {
            let _ = c2.SetDefaultBackgroundColor(color);
        }
    }
}

#[inline]
fn should_use_low_memory_target(is_visible: bool, is_audible: bool) -> bool {
    !is_visible && !is_audible
}

#[inline]
fn tab_is_visible_in_layout(
    tab_id: u64,
    left_id: Option<u64>,
    right_id: Option<u64>,
    right_visible: bool,
    window_minimized: bool,
) -> bool {
    !window_minimized
        && (Some(tab_id) == left_id || (right_visible && Some(tab_id) == right_id))
}

/// Applies `ICoreWebView2_19::SetMemoryUsageTargetLevel` to a single WebView using a per-WebView
/// `Cell<Option<bool>>` cache so unchanged targets incur zero COM calls.
pub fn set_webview_memory_low(
    wv: &ICoreWebView2,
    cache: &std::cell::Cell<Option<bool>>,
    want_low: bool,
) {
    if cache.get() == Some(want_low) {
        return;
    }
    cache.set(Some(want_low));
    if let Ok(wv19) = wv.cast::<ICoreWebView2_19>() {
        let level = if want_low {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        unsafe {
            let _ = wv19.SetMemoryUsageTargetLevel(level);
        }
    }
}

/// Synchronizes `SetMemoryUsageTargetLevel(LOW / NORMAL)` for auxiliary UI WebViews
/// (`vtabs_wv`, `sidepanel_wv`, `popup_wv`, `submenu_wv`) based on their actual visibility.
pub fn sync_aux_memory_target_level(app: &BrowserApp, window_minimized: bool) {
    let (vtabs_vis, sp_vis, popup_open) = {
        let st = app.state.borrow();
        let vt = !window_minimized && st.vertical_tabs_width_logical() > 0;
        let sp = !window_minimized && st.side_panel_open && !st.app_mode && !st.fullscreen;
        let pop = !window_minimized && st.popup_kind != PopupKind::None;
        (vt, sp, pop)
    };
    if let Some(wv) = app.vtabs_wv.borrow().clone() {
        set_webview_memory_low(&wv, &app.vtabs_mem_low, !vtabs_vis);
    }
    if let Some(wv) = app.sidepanel_wv.borrow().clone() {
        set_webview_memory_low(&wv, &app.sidepanel_mem_low, !sp_vis);
    }
    if let Some(wv) = app.popup_wv.borrow().clone() {
        if !popup_open {
            set_webview_memory_low(&wv, &app.popup_mem_low, true);
        }
    }
    if window_minimized {
        if let Some(wv) = app.submenu_wv.borrow().clone() {
            set_webview_memory_low(&wv, &app.submenu_mem_low, true);
        }
    }
}

fn arm_aux_idle_timer(app: &BrowserApp, delay_ms: u32) {
    let hwnd = app.hwnd.get();
    if !hwnd.0.is_null() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                hwnd,
                crate::window::TIMER_AUX_IDLE,
                delay_ms,
                None,
            );
        }
    }
}

fn cancel_aux_idle_timer(app: &BrowserApp) {
    let hwnd = app.hwnd.get();
    if !hwnd.0.is_null() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                hwnd,
                crate::window::TIMER_AUX_IDLE,
            );
        }
    }
}

fn release_vtabs_webview(app: &BrowserApp) {
    app.vtabs_creating.set(false);
    app.vtabs_mem_low.set(None);
    let ctrl = app.vtabs_ctrl.borrow_mut().take();
    let wv = app.vtabs_wv.borrow_mut().take();
    if let Some(c) = ctrl {
        app.defer_close_webview(c, wv);
    }
}

fn release_sidepanel_webview(app: &BrowserApp) {
    app.sidepanel_creating.set(false);
    app.sidepanel_mem_low.set(None);
    let ctrl = app.sidepanel_ctrl.borrow_mut().take();
    let wv = app.sidepanel_wv.borrow_mut().take();
    if let Some(c) = ctrl {
        app.defer_close_webview(c, wv);
    }
}

fn release_submenu_webview(app: &BrowserApp) {
    app.submenu_creating.set(false);
    app.submenu_ready.set(false);
    app.submenu_mem_low.set(None);
    app.pending_submenu.borrow_mut().take();
    let sub_hwnd = app.submenu_hwnd.get();
    if !sub_hwnd.0.is_null() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                sub_hwnd,
                windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
            );
        }
    }
    let ctrl = app.submenu_ctrl.borrow_mut().take();
    let wv = app.submenu_wv.borrow_mut().take();
    if let Some(c) = ctrl {
        app.defer_close_webview(c, wv);
    }
}

pub fn handle_aux_idle_timer(app: &BrowserApp) {
    if app.closing.get() {
        return;
    }
    if !app.state.borrow().side_panel_open && app.sidepanel_ctrl.borrow().is_some() {
        release_sidepanel_webview(app);
    }
}

fn release_idle_aux_webviews_now(app: &BrowserApp) {
    if app.state.borrow().popup_kind != PopupKind::MainMenu
        && app.submenu_ctrl.borrow().is_some()
    {
        release_submenu_webview(app);
    }
    if !app.state.borrow().side_panel_open
        && app.sidepanel_ctrl.borrow().is_some()
        && now_millis().saturating_sub(app.sidepanel_closed_ms.get()) >= 1_500
    {
        cancel_aux_idle_timer(app);
        release_sidepanel_webview(app);
    }
    sync_aux_memory_target_level(app, false);
}

/// Applies WebView2's official `ICoreWebView2_19::SetMemoryUsageTargetLevel` (LOW for hidden,
/// non-audible tabs; NORMAL for visible or audio-playing tabs) using per-tab caching so
/// unchanged tabs incur zero COM calls during window resize or focus changes.
pub fn sync_tabs_memory_target_level(app: &BrowserApp, window_minimized: bool) {
    let right_visible = !window_minimized && app.split_divider_rect().is_some();
    let updates: Vec<(ICoreWebView2, bool)> = {
        let mut st = app.state.borrow_mut();
        let left_id = st.left_tab_id;
        let right_id = st.right_tab_id;
        let mut out = Vec::new();
        for t in &mut st.tabs {
            let Some(wv) = t.webview.as_ref() else {
                continue;
            };
            let is_visible = tab_is_visible_in_layout(
                t.id,
                left_id,
                right_id,
                right_visible,
                window_minimized,
            );
            let want_low = should_use_low_memory_target(is_visible, t.audible);
            if t.memory_low_applied != Some(want_low) {
                t.memory_low_applied = Some(want_low);
                out.push((wv.clone(), want_low));
            }
        }
        out
    };
    for (wv, want_low) in updates {
        if let Ok(wv19) = wv.cast::<ICoreWebView2_19>() {
            let level = if want_low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            unsafe {
                let _ = wv19.SetMemoryUsageTargetLevel(level);
            }
        }
    }
}

fn emulation_origin_key(url: &str, is_internal: bool) -> String {
    if is_internal || url.is_empty() {
        return "internal".to_string();
    }
    if let Ok(parsed) = url::Url::parse(url) {
        if let Some(host) = parsed.host_str() {
            let mut key = format!(
                "{}://{}",
                parsed.scheme().to_ascii_lowercase(),
                host.to_ascii_lowercase()
            );
            if let Some(port) = parsed.port() {
                key.push(':');
                key.push_str(&port.to_string());
            }
            return key;
        }
    }
    adblock::extract_host(url)
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn apply_content_color_scheme(
    app: &BrowserApp,
    tab_id: u64,
    ctrl: &ICoreWebView2Controller,
    wv: &ICoreWebView2,
    tab_url: &str,
    commit_origin: bool,
) {
    let is_internal = pages::is_internal_url(tab_url);
    let (is_dark_theme, use_auto_dark) = {
        let st = app.state.borrow();
        let dark = st.storage.settings.theme != "light";
        let auto_dark = !is_internal && st.storage.settings.is_auto_dark_enabled_for_url(tab_url);
        (dark, auto_dark)
    };

    // 1. Sync prefers-color-scheme on WebView2 profile (cached on BrowserApp so unchanged navigations skip COM calls)
    if app.last_profile_dark_scheme.get() != Some(is_dark_theme) {
        if let Ok(wv13) = wv.cast::<ICoreWebView2_13>() {
            if let Ok(profile) = unsafe { wv13.Profile() } {
                let scheme = if is_dark_theme {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
                } else {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
                };
                unsafe {
                    if profile.SetPreferredColorScheme(scheme).is_ok() {
                        app.last_profile_dark_scheme.set(Some(is_dark_theme));
                    }
                }
            }
        }
    }

    // 2. Canvas background: dark/theme for internal crbrowser:// pages (zero flash),
    //    standard white (#ffffff) for external pages (prevents black-text-on-dark-bg!)
    //    unless native Auto-Dark override is enabled.
    if let Ok(c2) = ctrl.cast::<ICoreWebView2Controller2>() {
        let bg = if is_internal || use_auto_dark {
            theme_bg_color(app)
        } else {
            COREWEBVIEW2_COLOR {
                A: 255,
                R: 255,
                G: 255,
                B: 255,
            }
        };
        unsafe {
            let _ = c2.SetDefaultBackgroundColor(bg);
        }
    }

    // 3. Always keep Chromium's harsh Emulation.setAutoDarkModeOverride OFF (it makes dark text/icons
    //    invisible on Google Drive/Docs/complex SPAs) and use CrBrowser's contrast-preserving Smart Dark
    //    engine (`SMART_DARK_JS`) instead! Re-apply `prefers-reduced-motion: no-preference` on cross-origin commits.
    let origin_key = emulation_origin_key(tab_url, is_internal);
    let (prev_auto_dark, send_clear_cdp_auto_dark, send_reduced_motion) = {
        let mut st = app.state.borrow_mut();
        if let Some(tab) = st.tab_by_id_mut(tab_id) {
            let origin_changed = tab.cdp_emulation_origin != origin_key;
            let prev = tab.cdp_auto_dark_applied;
            let need_clear_cdp = prev != Some(use_auto_dark) || (commit_origin && origin_changed);
            tab.cdp_auto_dark_applied = Some(use_auto_dark);
            let rm_needed = !tab.cdp_reduced_motion_applied || (commit_origin && origin_changed);
            if rm_needed {
                tab.cdp_reduced_motion_applied = true;
            }
            if commit_origin {
                tab.cdp_emulation_origin = origin_key;
            }
            (prev, need_clear_cdp, rm_needed)
        } else {
            (None, true, true)
        }
    };
    unsafe {
        if send_clear_cdp_auto_dark {
            let _ = wv.CallDevToolsProtocolMethod(
                w!("Emulation.setAutoDarkModeOverride"),
                w!("{}"),
                None,
            );
        }
        if send_reduced_motion {
            // Ensure web app animations (e.g. Gemini thinking dots) stay active even when Windows
            // disables OS client-area animations (`SPI_GETCLIENTAREAANIMATION = FALSE`).
            let _ = wv.CallDevToolsProtocolMethod(
                w!("Emulation.setEmulatedMedia"),
                w!(r#"{"features":[{"name":"prefers-reduced-motion","value":"no-preference"}]}"#),
                None,
            );
        }
        if !is_internal {
            if use_auto_dark && (commit_origin || prev_auto_dark == Some(false)) {
                let js_w = to_wide(extensions::SMART_DARK_JS);
                let _ = wv.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
            } else if !use_auto_dark && prev_auto_dark == Some(true) {
                let js_w = to_wide(extensions::SMART_DARK_DISABLE_JS);
                let _ = wv.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
            }
        }
    }
}

#[derive(serde::Deserialize)]
struct CdpFetchPaused {
    #[serde(rename = "requestId")]
    request_id: String,
    #[serde(default)]
    request: CdpFetchRequest,
    #[serde(rename = "resourceType", default)]
    resource_type: String,
}

#[derive(Default, serde::Deserialize)]
struct CdpFetchRequest {
    #[serde(default)]
    url: String,
}

/// Extracts a single HTTP header value (case-insensitive) from a raw CDP `Fetch.requestPaused`
/// JSON payload ONLY when needed (`Document` `sec-fetch-dest` or Spotify `Media` `range`),
/// avoiding per-request `HashMap<String, String>` allocation on ~95%+ of subresource requests.
fn extract_cdp_request_header_ci(payload: &str, target_name: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(payload).ok()?;
    let hdrs = v.get("request")?.get("headers")?.as_object()?;
    for (k, val) in hdrs {
        if k.eq_ignore_ascii_case(target_name) {
            return val.as_str().map(str::to_string);
        }
    }
    None
}

fn is_cdp_document_subframe(payload: &str) -> bool {
    extract_cdp_request_header_ci(payload, "sec-fetch-dest").is_some_and(|dest| {
        matches!(
            dest.to_ascii_lowercase().as_str(),
            "iframe" | "frame" | "embed" | "object" | "fencedframe"
        )
    })
}

fn should_arm_fetch_for_tab(app: &BrowserApp, tab_id: u64) -> bool {
    let st = app.state.borrow();
    if !st.storage.settings.adblock_enabled {
        return false;
    }
    let url = st
        .tab_by_id(tab_id)
        .map(|t| t.url.as_str())
        .unwrap_or("");
    if url.is_empty() || pages::is_internal_url(url) {
        return true;
    }
    match adblock::extract_host(url) {
        Some(host) => !adblock::is_host_whitelisted(&host, &st.storage.settings.adblock_whitelist),
        None => true,
    }
}

fn restore_tab_fetch_adblock(app: &BrowserApp, tab_id: u64, wv: &ICoreWebView2) {
    let desired = should_arm_fetch_for_tab(app, tab_id);
    sync_tab_fetch_adblock(app, tab_id, wv, desired);
}

fn sync_tab_fetch_adblock(app: &BrowserApp, tab_id: u64, wv: &ICoreWebView2, desired: bool) {
    let changed = {
        let mut st = app.state.borrow_mut();
        if let Some(tab) = st.tab_by_id_mut(tab_id) {
            if tab.fetch_adblock_active == Some(desired) {
                false
            } else {
                tab.fetch_adblock_active = Some(desired);
                true
            }
        } else {
            false
        }
    };
    if changed {
        unsafe {
            if desired {
                let _ = wv.CallDevToolsProtocolMethod(
                    w!("Fetch.enable"),
                    w!(r#"{"patterns":[{"urlPattern":"http://*","requestStage":"Request"},{"urlPattern":"https://*","requestStage":"Request"}]}"#),
                    None,
                );
            } else {
                let _ = wv.CallDevToolsProtocolMethod(w!("Fetch.disable"), w!("{}"), None);
            }
        }
    }
}

/// Flushes any potentially wedged CDP Fetch paused requests on a tab before reload,
/// sequencing `Fetch.enable` inside `Fetch.disable`'s completion callback so the two calls
/// cannot race or re-arm a tab whose adblock/suspend state changed in the meantime.
fn reset_tab_fetch_adblock(app: &Rc<BrowserApp>, tab_id: u64, wv: &ICoreWebView2) {
    let (was_active, host_opt) = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id)
            .map(|t| (t.fetch_adblock_active.unwrap_or(false), t.host_ref.clone()))
            .unwrap_or((false, None))
    };
    if was_active {
        let app_fallback = Rc::clone(app);
        let wv_c = wv.clone();
        let cb = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, _| {
            let Some((app_c, cur_tab_id)) = (match host_opt.as_ref() {
                Some(hr) => hr.resolve(),
                None => Some((Rc::clone(&app_fallback), tab_id)),
            }) else {
                return Ok(());
            };
            if app_c.closing.get() {
                return Ok(());
            }
            let still_active = app_c
                .state
                .borrow()
                .tab_by_id(cur_tab_id)
                .is_some_and(|t| !t.suspended && t.fetch_adblock_active == Some(true));
            if still_active {
                unsafe {
                    let _ = wv_c.CallDevToolsProtocolMethod(
                        w!("Fetch.enable"),
                        w!(r#"{"patterns":[{"urlPattern":"http://*","requestStage":"Request"},{"urlPattern":"https://*","requestStage":"Request"}]}"#),
                        None,
                    );
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = wv.CallDevToolsProtocolMethod(w!("Fetch.disable"), w!("{}"), &cb);
        }
    }
}

fn should_enable_adblock_for_url(app: &BrowserApp, url: &str) -> bool {
    let st = app.state.borrow();
    if !st.storage.settings.adblock_enabled {
        return false;
    }
    if url.is_empty() || pages::is_internal_url(url) {
        return false;
    }
    if let Some(host) = adblock::extract_host(url) {
        if adblock::is_host_whitelisted(&host, &st.storage.settings.adblock_whitelist) {
            return false;
        }
    }
    true
}

fn is_youtube_host(host: &str) -> bool {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    h == "youtube.com"
        || h.ends_with(".youtube.com")
        || h == "youtube-nocookie.com"
        || h.ends_with(".youtube-nocookie.com")
        || h == "youtu.be"
        || h.ends_with(".youtu.be")
}

fn is_spotify_host(host: &str) -> bool {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    h == "spotify.com" || h.ends_with(".spotify.com")
}

/// Synchronizes `AddScriptToExecuteOnDocumentCreated` / `RemoveScriptToExecuteOnDocumentCreated`
/// for early cosmetic adblock CSS and Spotify silent-media helper independently so:
/// 1. Only Spotify tabs compile/inject Spotify's ~10 KB early script (zero overhead on other sites).
/// 2. Generation counters prevent async `true -> false -> true` races from leaking duplicate script IDs.
fn sync_tab_early_scripts(
    app: &Rc<BrowserApp>,
    tab_id: u64,
    wv: &ICoreWebView2,
    want_ad: bool,
    want_spotify: bool,
) {
    let (add_ad_gen, rm_ad, add_sp_gen, rm_sp) = {
        let mut st = app.state.borrow_mut();
        let Some(tab) = st.tab_by_id_mut(tab_id) else {
            return;
        };

        let (add_ad_gen, rm_ad) = if want_ad {
            if !tab.early_adblock_desired {
                tab.early_adblock_desired = true;
                tab.early_adblock_gen = tab.early_adblock_gen.wrapping_add(1);
                let g = tab.early_adblock_gen;
                (
                    if tab.early_adblock_script_id.is_none() { Some(g) } else { None },
                    None,
                )
            } else {
                (None, None)
            }
        } else {
            if tab.early_adblock_desired {
                tab.early_adblock_desired = false;
                tab.early_adblock_gen = tab.early_adblock_gen.wrapping_add(1);
            }
            (None, tab.early_adblock_script_id.take())
        };

        let (add_sp_gen, rm_sp) = if want_spotify {
            if !tab.early_spotify_desired {
                tab.early_spotify_desired = true;
                tab.early_spotify_gen = tab.early_spotify_gen.wrapping_add(1);
                let g = tab.early_spotify_gen;
                (
                    if tab.early_spotify_script_id.is_none() { Some(g) } else { None },
                    None,
                )
            } else {
                (None, None)
            }
        } else {
            if tab.early_spotify_desired {
                tab.early_spotify_desired = false;
                tab.early_spotify_gen = tab.early_spotify_gen.wrapping_add(1);
            }
            (None, tab.early_spotify_script_id.take())
        };

        (add_ad_gen, rm_ad, add_sp_gen, rm_sp)
    };

    unsafe {
        if let Some(id) = rm_ad {
            let id_w = to_wide(&id);
            let _ = wv.RemoveScriptToExecuteOnDocumentCreated(PCWSTR(id_w.as_ptr()));
        }
        if let Some(id) = rm_sp {
            let id_w = to_wide(&id);
            let _ = wv.RemoveScriptToExecuteOnDocumentCreated(PCWSTR(id_w.as_ptr()));
        }
    }

    if let Some(my_gen) = add_ad_gen {
        let early_css_js = format!(
            "if ((location.protocol === 'http:' || location.protocol === 'https:') && location.hostname !== 'cbrowser.example') {{ {} }}",
            adblock::COSMETIC_ADBLOCK_SCRIPT
        );
        let early_w = to_wide(&early_css_js);
        let app_c = Rc::clone(app);
        let wv_c = wv.clone();
        let handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
            move |res, script_id| {
                if res.is_ok() && !script_id.is_empty() {
                    let remove_now = {
                        let mut st = app_c.state.borrow_mut();
                        if let Some(t) = st.tab_by_id_mut(tab_id) {
                            if t.early_adblock_desired && t.early_adblock_gen == my_gen {
                                t.early_adblock_script_id = Some(script_id.clone());
                                false
                            } else {
                                true
                            }
                        } else {
                            true
                        }
                    };
                    if remove_now {
                        let id_w = to_wide(&script_id);
                        unsafe {
                            let _ = wv_c.RemoveScriptToExecuteOnDocumentCreated(PCWSTR(id_w.as_ptr()));
                        }
                    }
                }
                Ok(())
            },
        ));
        unsafe {
            let _ = wv.AddScriptToExecuteOnDocumentCreated(PCWSTR(early_w.as_ptr()), &handler);
        }
    }

    if let Some(my_gen) = add_sp_gen {
        let sp_js = adblock::spotify_adblock_early_js();
        let sp_w = to_wide(sp_js);
        let app_c = Rc::clone(app);
        let wv_c = wv.clone();
        let handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
            move |res, script_id| {
                if res.is_ok() && !script_id.is_empty() {
                    let remove_now = {
                        let mut st = app_c.state.borrow_mut();
                        if let Some(t) = st.tab_by_id_mut(tab_id) {
                            if t.early_spotify_desired && t.early_spotify_gen == my_gen {
                                t.early_spotify_script_id = Some(script_id.clone());
                                false
                            } else {
                                true
                            }
                        } else {
                            true
                        }
                    };
                    if remove_now {
                        let id_w = to_wide(&script_id);
                        unsafe {
                            let _ = wv_c.RemoveScriptToExecuteOnDocumentCreated(PCWSTR(id_w.as_ptr()));
                        }
                    }
                }
                Ok(())
            },
        ));
        unsafe {
            let _ = wv.AddScriptToExecuteOnDocumentCreated(PCWSTR(sp_w.as_ptr()), &handler);
        }
    }
}

fn sync_adblock_to_all_tabs(app: &Rc<BrowserApp>) {
    sync_adblock_to_all_tabs_inner(app, false);
}

fn force_sync_adblock_to_all_tabs(app: &Rc<BrowserApp>) {
    sync_adblock_to_all_tabs_inner(app, true);
}

fn sync_adblock_to_all_tabs_inner(app: &Rc<BrowserApp>, force_cosmetic: bool) {
    let items = {
        let st = app.state.borrow();
        let enabled_global = st.storage.settings.adblock_enabled;
        let wl = st.storage.settings.adblock_whitelist.clone();
        let custom_css = st.storage.settings.adblock_custom_cosmetic.clone();
        let items: Vec<(u64, ICoreWebView2, bool, String, Vec<String>)> = st
            .tabs
            .iter()
            .filter_map(|t| {
                let wv = t.webview.clone()?;
                let host = adblock::extract_host(&t.url).unwrap_or_default();
                let en = enabled_global
                    && !t.url.is_empty()
                    && !pages::is_internal_url(&t.url)
                    && !adblock::is_host_whitelisted(&host, &wl);
                Some((t.id, wv, en, host, custom_css.clone()))
            })
            .collect();
        items
    };
    let (global_ad, ext_yt_shorts, ext_cookie) = {
        let st = app.state.borrow();
        (
            st.storage.settings.adblock_enabled,
            st.storage.settings.ext_youtube_hide_shorts,
            st.storage.settings.ext_cookie_blocker,
        )
    };
    for (id, wv, en, host, custom_css) in items {
        // Keep CDP Fetch & early document_start scripts armed on internal pages (e.g. crbrowser://newtab)
        // so navigating to external sites never races; disable on whitelisted external sites or global OFF.
        let want_armed = global_ad && (host.is_empty() || en);
        let want_spotify = en && is_spotify_host(&host);
        sync_tab_fetch_adblock(app, id, &wv, want_armed);
        sync_tab_early_scripts(app, id, &wv, want_armed, want_spotify);
        if force_cosmetic && !host.is_empty() {
            unsafe {
                if en {
                    let js = adblock::cosmetic_script_for_host(&host, &custom_css);
                    let js_w = to_wide(&js);
                    let _ = wv.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                } else {
                    let rm = w!("document.getElementById('__cbrowser_adblock_css')?.remove();if(window.__crAdObserver){window.__crAdObserver.disconnect();delete window.__crAdObserver;}");
                    let _ = wv.ExecuteScript(rm, None);
                }
                if is_youtube_host(&host) {
                    if ext_yt_shorts {
                        let js_w = to_wide(extensions::YOUTUBE_HIDE_SHORTS_JS);
                        let _ = wv.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                    } else {
                        let rm_sh = w!("document.getElementById('__cr_yt_shorts_css')?.remove();");
                        let _ = wv.ExecuteScript(rm_sh, None);
                    }
                }
                if ext_cookie {
                    let js_w = to_wide(extensions::COOKIE_BLOCKER_JS);
                    let _ = wv.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                } else {
                    let rm_ck = w!("document.getElementById('__cr_cookie_css')?.remove();window.__crCookieBlocker=false;");
                    let _ = wv.ExecuteScript(rm_ck, None);
                }
            }
        }
    }
}

fn trigger_adblock_list_update(app: &BrowserApp, show_start_toast: bool) {
    let (cache_dir, custom_domains, allowed_domains) = {
        let mut st = app.state.borrow_mut();
        if st.adblock_updating {
            if show_start_toast {
                st.set_toast("광고 필터 리스트를 이미 업데이트 중입니다", "info");
            }
            return;
        }
        st.adblock_updating = true;
        if show_start_toast {
            st.set_toast(
                "EasyList · EasyPrivacy · List-KR · Peter Lowe 광고 필터를 업데이트하는 중...",
                "info",
            );
        }
        (
            st.storage.adblock_cache_dir(),
            st.storage.settings.adblock_custom_domains.clone(),
            st.storage.settings.adblock_allowed_domains.clone(),
        )
    };
    push_ui_state(app);
    broadcast_internal_pages(app);
    adblock::spawn_filter_list_update(
        app.hwnd.get(),
        crate::window::WM_APP_ADBLOCK_UPDATED,
        cache_dir,
        custom_domains,
        allowed_domains,
    );
}

fn maybe_auto_update_adblock_lists(app: &BrowserApp) {
    let should_update = {
        let st = app.state.borrow();
        if !st.storage.settings.adblock_enabled
            || !st.storage.settings.adblock_auto_update
            || st.adblock_updating
        {
            false
        } else {
            let now = now_millis();
            let last = st.storage.settings.adblock_last_updated_ms;
            let day_ms: u64 = 24 * 60 * 60 * 1000;
            last == 0
                || now.saturating_sub(last) >= day_ms
                || adblock::needs_initial_download(&st.storage.adblock_cache_dir())
        }
    };
    if should_update {
        trigger_adblock_list_update(app, false);
    }
}

pub fn handle_adblock_update_outcome(app: &Rc<BrowserApp>, outcome: adblock::AdblockUpdateOutcome) {
    {
        let mut st = app.state.borrow_mut();
        st.adblock_updating = false;
        if outcome.ok {
            st.storage.settings.adblock_last_updated_ms = outcome.updated_ms;
            st.storage.save_settings();
            st.set_toast(&outcome.message, "success");
        } else {
            st.set_toast(&outcome.message, "warn");
        }
    }
    force_sync_adblock_to_all_tabs(app);
    push_ui_state(app);
    broadcast_internal_pages(app);
}

fn reload_adblock_engine_and_sync(app: &Rc<BrowserApp>) {
    let (custom_domains, allowed_domains) = {
        let st = app.state.borrow();
        (
            st.storage.settings.adblock_custom_domains.clone(),
            st.storage.settings.adblock_allowed_domains.clone(),
        )
    };
    let _ = adblock::update_user_domains(&custom_domains, &allowed_domains);
    force_sync_adblock_to_all_tabs(app);
}

fn start_element_picker(app: &BrowserApp, tab_id: u64) {
    let wv_opt = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id).and_then(|t| {
            if pages::is_internal_url(&t.url) || t.url.is_empty() {
                None
            } else {
                t.webview.clone()
            }
        })
    };
    if let Some(wv) = wv_opt {
        app.picker_active_tabs.borrow_mut().insert(tab_id);
        let js_w = to_wide(adblock::ELEMENT_PICKER_JS);
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
        }
        app.state
            .borrow_mut()
            .set_toast("숨길 요소를 클릭하세요 (휠/↑↓ 범위 조절 · ESC 취소)", "info");
        push_ui_state(app);
    }
}

fn apply_theme_to_all_webviews(app: &BrowserApp) {
    app.apply_window_theme();
    let ui_color = theme_bg_color(app);
    for ctrl in [
        app.chrome_ctrl.borrow().clone(),
        app.vtabs_ctrl.borrow().clone(),
        app.sidepanel_ctrl.borrow().clone(),
        app.popup_ctrl.borrow().clone(),
        app.submenu_ctrl.borrow().clone(),
    ]
    .into_iter()
    .flatten()
    {
        if let Ok(c2) = ctrl.cast::<ICoreWebView2Controller2>() {
            unsafe {
                let _ = c2.SetDefaultBackgroundColor(ui_color);
            }
        }
    }
    let sp_tab = {
        let st = app.state.borrow();
        if st.side_panel_open {
            Some(st.side_panel_tab.clone())
        } else {
            None
        }
    };
    if let Some(tab_name) = sp_tab {
        refresh_side_panel_if_open(app, &tab_name);
    }
    let tab_items: Vec<(u64, ICoreWebView2Controller, ICoreWebView2, String)> = {
        let st = app.state.borrow();
        st.tabs
            .iter()
            .filter_map(|t| {
                let c = t.controller.clone()?;
                let w = t.webview.clone()?;
                Some((t.id, c, w, t.url.clone()))
            })
            .collect()
    };
    for (tab_id, ctrl, wv, tab_url) in tab_items {
        apply_content_color_scheme(app, tab_id, &ctrl, &wv, &tab_url, false);
    }
}

fn find_embedded_browser_dll() -> Option<std::path::PathBuf> {
    let mut bases = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Ok(v) = std::env::var(var) {
            let p = std::path::PathBuf::from(v);
            bases.push(p.join("Microsoft").join("EdgeWebView").join("Application"));
            bases.push(p.join("Microsoft").join("Edge").join("Application"));
        }
    }

    for base in bases {
        let Ok(entries) = std::fs::read_dir(&base) else {
            continue;
        };
        let mut versions: Vec<(Vec<u32>, std::path::PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let parts: Vec<u32> = name.split('.').filter_map(|p| p.parse::<u32>().ok()).collect();
            if parts.len() >= 3 {
                let candidate = path
                    .join("EBWebView")
                    .join("x64")
                    .join("EmbeddedBrowserWebView.dll");
                if candidate.is_file() {
                    versions.push((parts, candidate));
                }
            }
        }
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some((_, best)) = versions.into_iter().next() {
            return Some(best);
        }
    }
    None
}

fn load_and_create_env(
    _app: &BrowserApp,
    user_data_w: &[u16],
    env_opts: &ICoreWebView2EnvironmentOptions,
    handler: &ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler,
) -> windows::core::Result<()> {
    type CreateEnvLoaderFn = unsafe extern "system" fn(
        PCWSTR,
        PCWSTR,
        *mut std::ffi::c_void,
        *mut std::ffi::c_void,
    ) -> windows::core::HRESULT;

    type CreateEnvInternalFn = unsafe extern "system" fn(
        bool,
        i32,
        PCWSTR,
        *mut std::ffi::c_void,
        *mut std::ffi::c_void,
    ) -> windows::core::HRESULT;

    // 1. If WebView2Loader.dll sits alongside the executable, use it directly
    if let Ok(exe_dir) = std::env::current_exe().and_then(|p| {
        p.parent()
            .map(|d| d.to_path_buf())
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no parent"))
    }) {
        let adjacent = exe_dir.join("WebView2Loader.dll");
        if adjacent.is_file() {
            let dll_w = to_wide(&adjacent.to_string_lossy());
            unsafe {
                if let Ok(hmod) = LoadLibraryW(PCWSTR(dll_w.as_ptr())) {
                    if let Some(proc) =
                        GetProcAddress(hmod, s!("CreateCoreWebView2EnvironmentWithOptions"))
                    {
                        let func: CreateEnvLoaderFn = std::mem::transmute(proc);
                        return func(
                            PCWSTR::null(),
                            PCWSTR(user_data_w.as_ptr()),
                            env_opts.as_raw(),
                            handler.as_raw(),
                        )
                        .ok();
                    }
                }
            }
        }
    }

    // 2. Otherwise load Microsoft's already-installed signed EmbeddedBrowserWebView.dll directly
    //    (Zero embedded DLL dropper -> clean single-file standalone executable!)
    if let Some(dll_path) = find_embedded_browser_dll() {
        let dll_w = to_wide(&dll_path.to_string_lossy());
        unsafe {
            let hmod = LoadLibraryW(PCWSTR(dll_w.as_ptr()))?;
            let proc = GetProcAddress(hmod, s!("CreateWebViewEnvironmentWithOptionsInternal"))
                .ok_or_else(windows::core::Error::from_win32)?;
            let func: CreateEnvInternalFn = std::mem::transmute(proc);
            return func(
                true,
                0,
                PCWSTR(user_data_w.as_ptr()),
                env_opts.as_raw(),
                handler.as_raw(),
            )
            .ok();
        }
    }

    Err(windows::core::Error::from_win32())
}

pub fn init_environment(app: Rc<BrowserApp>) {
    let attempt = app.env_retry_count.get();
    let base_data_dir = app
        .state
        .borrow()
        .storage
        .webview_data_dir
        .to_string_lossy()
        .to_string();

    // Attempts 0..=2 use the primary user data dir (with minimal options on attempt 2 in case an
    // older/conflicting WebView2 process holds the dir with incompatible flags).
    // Attempt 3 falls back to a clean isolated temp recovery directory so the window NEVER stalls
    // on a permanent blank gray screen.
    let (user_data_dir, use_recovery_dir) = if attempt >= 3 {
        let dir = std::env::temp_dir().join(format!(
            "CrBrowser_Recovery_{}_{}",
            std::process::id(),
            now_millis()
        ));
        let _ = std::fs::create_dir_all(&dir);
        app.state.borrow_mut().extra_incognito_dirs.push(dir.clone());
        (dir.to_string_lossy().to_string(), true)
    } else {
        (base_data_dir, false)
    };
    let user_data_w = to_wide(&user_data_dir);

    let options = CoreWebView2EnvironmentOptions::default();
    if attempt < 2 || use_recovery_dir {
        unsafe {
            options.set_additional_browser_arguments(
                "--process-per-site --force-prefers-no-reduced-motion".to_string(),
            );
            options.set_are_browser_extensions_enabled(true);
        }
    }
    let env_opts: ICoreWebView2EnvironmentOptions = options.into();

    let app_clone = Rc::clone(&app);
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |res, env_opt| {
            if app_clone.closing.get() {
                return Ok(());
            }
            if res.is_err() || env_opt.is_none() {
                let next_attempt = app_clone.env_retry_count.get().saturating_add(1);
                app_clone.env_retry_count.set(next_attempt);
                if next_attempt <= 3 {
                    let hwnd = app_clone.hwnd.get();
                    if !hwnd.0.is_null() {
                        let delay_ms = if next_attempt == 1 { 450 } else { 650 };
                        unsafe {
                            let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                                hwnd,
                                crate::window::TIMER_ENV_RETRY,
                                delay_ms,
                                None,
                            );
                        }
                    }
                } else {
                    app_clone.env_recovering.set(false);
                    let err_msg = format!(
                        "WebView2 브라우저 엔진을 초기화하지 못했습니다.\n\n\
                         다른 CrBrowser 창이나 백그라운드 WebView2 프로세스가 충돌했을 수 있습니다.\n\
                         브라우저를 닫고 다시 실행해 주세요.\n(오류 코드: {:?})",
                        res.err()
                    );
                    let w_msg = to_wide(&err_msg);
                    unsafe {
                        MessageBoxW(
                            app_clone.hwnd.get(),
                            PCWSTR(w_msg.as_ptr()),
                            w!("CrBrowser - 초기화 오류"),
                            windows::Win32::UI::WindowsAndMessaging::MB_OK | MB_ICONWARNING,
                        );
                    }
                }
                return Ok(());
            }
            if let Some(env) = env_opt {
                let was_recovering = app_clone.env_recovering.replace(false);
                app_clone.env_retry_count.set(0);
                *app_clone.env.borrow_mut() = Some(env.clone());
                init_chrome_webview(Rc::clone(&app_clone), env.clone());
                init_popup_webview(Rc::clone(&app_clone), env.clone());
                if app_clone.state.borrow().storage.settings.vertical_tabs
                    && !app_clone.state.borrow().app_mode
                {
                    ensure_vtabs_webview(&app_clone);
                }
                if app_clone.state.borrow().side_panel_open && !app_clone.state.borrow().app_mode {
                    ensure_sidepanel_webview(&app_clone);
                }
                if app_clone.state.borrow().tabs.is_empty() {
                    init_startup_tabs(Rc::clone(&app_clone));
                } else {
                    // Live recovery after BROWSER_PROCESS_EXITED: preserve all open tabs and reload visible ones!
                    let visible_ids: Vec<u64> = {
                        let st = app_clone.state.borrow();
                        [st.left_tab_id, st.right_tab_id]
                            .into_iter()
                            .flatten()
                            .collect()
                    };
                    for vid in visible_ids {
                        ensure_tab_webview(&app_clone, vid);
                    }
                    app_clone.layout_webviews();
                    app_clone.update_window_title();
                }
                if use_recovery_dir {
                    app_clone.state.borrow_mut().set_toast(
                        "기존 WebView2 세션 충돌로 안전 복구 모드로 실행되었습니다",
                        "warn",
                    );
                } else if was_recovering {
                    app_clone.state.borrow_mut().set_toast(
                        "브라우저 렌더링 엔진이 자동 복구되었습니다",
                        "success",
                    );
                }
                maybe_auto_update_adblock_lists(&app_clone);
                push_ui_state(&app_clone);
            }
            Ok(())
        },
    ));

    if load_and_create_env(&app, &user_data_w, &env_opts, &handler).is_err() {
        let res = unsafe {
            MessageBoxW(
                app.hwnd.get(),
                w!("Microsoft Edge WebView2 런타임을 찾을 수 없습니다.\nCrBrowser 실행을 위해 공식 WebView2 런타임 설치 페이지를 열까요?"),
                w!("CrBrowser - WebView2 런타임 필요"),
                MB_YESNO | MB_ICONWARNING,
            )
        };
        if res == IDYES {
            app.open_path_in_shell("https://go.microsoft.com/fwlink/p/?LinkId=2124703", false);
        }
        app.request_close();
    }
}

fn recover_from_browser_process_exit(app: &Rc<BrowserApp>) {
    if app.closing.get() || app.env_recovering.replace(true) {
        return;
    }
    app.hide_popup();
    // Drop dead controllers/webviews so fresh ones can be cleanly recreated on a new environment
    app.chrome_ctrl.borrow_mut().take();
    app.chrome_wv.borrow_mut().take();
    app.vtabs_ctrl.borrow_mut().take();
    app.vtabs_wv.borrow_mut().take();
    app.vtabs_creating.set(false);
    app.vtabs_mem_low.set(None);
    app.popup_ctrl.borrow_mut().take();
    app.popup_wv.borrow_mut().take();
    app.popup_mem_low.set(None);
    app.submenu_ctrl.borrow_mut().take();
    app.submenu_wv.borrow_mut().take();
    app.submenu_creating.set(false);
    app.submenu_ready.set(false);
    app.submenu_mem_low.set(None);
    app.pending_submenu.borrow_mut().take();
    app.sidepanel_ctrl.borrow_mut().take();
    app.sidepanel_wv.borrow_mut().take();
    app.sidepanel_creating.set(false);
    app.sidepanel_mem_low.set(None);
    app.last_chrome_bm_sig.set(0);
    app.sidepanel_ctx_sig.set(0);
    app.last_profile_dark_scheme.set(None);
    cancel_aux_idle_timer(app);
    app.env.borrow_mut().take();
    app.extensions_synced.set(false);
    {
        let mut st = app.state.borrow_mut();
        for t in &mut st.tabs {
            t.reset_webview_runtime_state();
        }
    }
    app.env_retry_count.set(0);
    let hwnd = app.hwnd.get();
    if !hwnd.0.is_null() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                hwnd,
                crate::window::TIMER_ENV_RETRY,
                350,
                None,
            );
        }
    }
}

fn attach_ui_process_failed(
    app: &Rc<BrowserApp>,
    wv: &ICoreWebView2,
    reload_html: &'static str,
    relayout: bool,
) {
    let app_c = Rc::clone(app);
    let wv_c = wv.clone();
    let mut token = EventRegistrationToken::default();
    let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
        if app_c.closing.get() {
            return Ok(());
        }
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
        if let Some(a) = args {
            unsafe {
                let _ = a.ProcessFailedKind(&mut kind);
            }
        }
        if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
            recover_from_browser_process_exit(&app_c);
        } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
            || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE
        {
            let html_w = to_wide(reload_html);
            unsafe {
                let _ = wv_c.NavigateToString(PCWSTR(html_w.as_ptr()));
            }
            if relayout {
                app_c.layout_webviews();
                push_ui_state(&app_c);
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = wv.add_ProcessFailed(&handler, &mut token);
    }
}

fn init_chrome_webview(app: Rc<BrowserApp>, env: ICoreWebView2Environment) {
    let hwnd = app.hwnd.get();
    let app_clone = Rc::clone(&app);
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |res, ctrl_opt| {
            if res.is_err() {
                return Ok(());
            }
            let Some(ctrl) = ctrl_opt else {
                return Ok(());
            };
            if app_clone.closing.get() || app_clone.chrome_ctrl.borrow().is_some() {
                close_controller_safely(&ctrl);
                return Ok(());
            }
            set_theme_bg(&app_clone, &ctrl);
            if let Ok(c4) = ctrl.cast::<ICoreWebView2Controller4>() {
                unsafe {
                    let _ = c4.SetAllowExternalDrop(false);
                }
            }
            let wv = unsafe { ctrl.CoreWebView2()? };
            unsafe {
                let mut pid = 0u32;
                if wv.BrowserProcessId(&mut pid).is_ok() && pid != 0 {
                    crate::window::watch_webview_browser_process(pid);
                }
            }

            unsafe {
                if let Ok(settings) = wv.Settings() {
                    let _ = settings.SetAreDefaultContextMenusEnabled(false);
                    let _ = settings.SetAreDevToolsEnabled(false);
                    let _ = settings.SetIsStatusBarEnabled(false);
                    let _ = settings.SetIsZoomControlEnabled(false);
                    let _ = settings.SetIsBuiltInErrorPageEnabled(false);
                }
            }

            // Handle Chrome UI messages
            let app_msg = Rc::clone(&app_clone);
            let mut token = EventRegistrationToken::default();
            let msg_handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    unsafe {
                        if args.WebMessageAsJson(&mut raw).is_ok() {
                            let json_str = take_pwstr(raw);
                            handle_chrome_message(&app_msg, &json_str);
                        }
                    }
                }
                Ok(())
            }));
            unsafe {
                let _ = wv.add_WebMessageReceived(&msg_handler, &mut token);
            }

            // Global shortcuts while focused in Chrome UI + auto-recover if shell renderer crashes
            attach_accelerator_handler(&ctrl, Rc::clone(&app_clone), true);
            attach_ui_process_failed(&app_clone, &wv, pages::CHROME_HTML, true);

            *app_clone.chrome_ctrl.borrow_mut() = Some(ctrl);
            *app_clone.chrome_wv.borrow_mut() = Some(wv.clone());

            let html_w = to_wide(pages::CHROME_HTML);
            unsafe {
                let _ = wv.NavigateToString(PCWSTR(html_w.as_ptr()));
            }
            app_clone.layout_webviews();
            push_ui_state(&app_clone);
            Ok(())
        },
    ));

    unsafe {
        let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
    }
}

fn ensure_vtabs_webview(app: &Rc<BrowserApp>) {
    if app.vtabs_ctrl.borrow().is_some() || app.vtabs_creating.get() {
        return;
    }
    let Some(env) = app.env.borrow().clone() else {
        return;
    };
    let hwnd = app.hwnd.get();
    if hwnd.0.is_null() {
        return;
    }
    app.vtabs_creating.set(true);
    let app_clone = Rc::clone(app);
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |res, ctrl_opt| {
            app_clone.vtabs_creating.set(false);
            if res.is_err() {
                return Ok(());
            }
            let Some(ctrl) = ctrl_opt else {
                return Ok(());
            };
            let want_vtabs = {
                let st = app_clone.state.borrow();
                st.storage.settings.vertical_tabs && !st.app_mode
            };
            if app_clone.closing.get() || !want_vtabs || app_clone.vtabs_ctrl.borrow().is_some() {
                close_controller_safely(&ctrl);
                return Ok(());
            }
            set_theme_bg(&app_clone, &ctrl);
            if let Ok(c4) = ctrl.cast::<ICoreWebView2Controller4>() {
                unsafe {
                    let _ = c4.SetAllowExternalDrop(false);
                }
            }
            let wv = unsafe { ctrl.CoreWebView2()? };
            unsafe {
                let mut pid = 0u32;
                if wv.BrowserProcessId(&mut pid).is_ok() && pid != 0 {
                    crate::window::watch_webview_browser_process(pid);
                }
            }
            unsafe {
                if let Ok(settings) = wv.Settings() {
                    let _ = settings.SetAreDefaultContextMenusEnabled(false);
                    let _ = settings.SetAreDevToolsEnabled(false);
                    let _ = settings.SetIsStatusBarEnabled(false);
                    let _ = settings.SetIsZoomControlEnabled(false);
                    let _ = settings.SetIsBuiltInErrorPageEnabled(false);
                }
            }
            let app_msg = Rc::clone(&app_clone);
            let mut token = EventRegistrationToken::default();
            let msg_handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    unsafe {
                        if args.WebMessageAsJson(&mut raw).is_ok() {
                            let json_str = take_pwstr(raw);
                            handle_chrome_message(&app_msg, &json_str);
                        }
                    }
                }
                Ok(())
            }));
            unsafe {
                let _ = wv.add_WebMessageReceived(&msg_handler, &mut token);
            }
            attach_accelerator_handler(&ctrl, Rc::clone(&app_clone), true);
            attach_ui_process_failed(&app_clone, &wv, pages::VTABS_HTML, true);
            *app_clone.vtabs_ctrl.borrow_mut() = Some(ctrl);
            *app_clone.vtabs_wv.borrow_mut() = Some(wv.clone());

            let html_w = to_wide(pages::VTABS_HTML);
            unsafe {
                let _ = wv.NavigateToString(PCWSTR(html_w.as_ptr()));
            }
            app_clone.layout_webviews();
            Ok(())
        },
    ));
    unsafe {
        let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
    }
}

fn ensure_sidepanel_webview(app: &Rc<BrowserApp>) {
    if app.sidepanel_ctrl.borrow().is_some() || app.sidepanel_creating.get() {
        return;
    }
    let Some(env) = app.env.borrow().clone() else {
        return;
    };
    let hwnd = app.hwnd.get();
    if hwnd.0.is_null() {
        return;
    }
    app.sidepanel_creating.set(true);
    let app_clone = Rc::clone(app);
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |res, ctrl_opt| {
            app_clone.sidepanel_creating.set(false);
            if res.is_err() {
                return Ok(());
            }
            let Some(ctrl) = ctrl_opt else {
                return Ok(());
            };
            let want_sp = {
                let st = app_clone.state.borrow();
                st.side_panel_open && !st.app_mode
            };
            if app_clone.closing.get() || !want_sp || app_clone.sidepanel_ctrl.borrow().is_some() {
                close_controller_safely(&ctrl);
                return Ok(());
            }
            set_theme_bg(&app_clone, &ctrl);
            if let Ok(c4) = ctrl.cast::<ICoreWebView2Controller4>() {
                unsafe {
                    let _ = c4.SetAllowExternalDrop(false);
                }
            }
            let wv = unsafe { ctrl.CoreWebView2()? };
            unsafe {
                let mut pid = 0u32;
                if wv.BrowserProcessId(&mut pid).is_ok() && pid != 0 {
                    crate::window::watch_webview_browser_process(pid);
                }
            }
            unsafe {
                if let Ok(settings) = wv.Settings() {
                    let _ = settings.SetAreDefaultContextMenusEnabled(false);
                    let _ = settings.SetAreDevToolsEnabled(false);
                    let _ = settings.SetIsStatusBarEnabled(false);
                    let _ = settings.SetIsZoomControlEnabled(false);
                    let _ = settings.SetIsBuiltInErrorPageEnabled(false);
                }
            }
            let app_msg = Rc::clone(&app_clone);
            let mut token = EventRegistrationToken::default();
            let msg_handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    unsafe {
                        if args.WebMessageAsJson(&mut raw).is_ok() {
                            let json_str = take_pwstr(raw);
                            handle_popup_message(&app_msg, &json_str);
                        }
                    }
                }
                Ok(())
            }));
            unsafe {
                let _ = wv.add_WebMessageReceived(&msg_handler, &mut token);
            }
            // Push initial docked side-panel state as soon as POPUP_HTML finishes loading
            if let Ok(wv2) = wv.cast::<ICoreWebView2_2>() {
                let app_nav = Rc::clone(&app_clone);
                let mut nav_tok = EventRegistrationToken::default();
                let nav_handler = DOMContentLoadedEventHandler::create(Box::new(move |_, _| {
                    app_nav.sidepanel_ctx_sig.set(0);
                    let tab = app_nav.state.borrow().side_panel_tab.clone();
                    refresh_side_panel_if_open(&app_nav, &tab);
                    Ok(())
                }));
                unsafe {
                    let _ = wv2.add_DOMContentLoaded(&nav_handler, &mut nav_tok);
                }
            }
            attach_accelerator_handler(&ctrl, Rc::clone(&app_clone), true);
            attach_ui_process_failed(&app_clone, &wv, pages::POPUP_HTML, false);
            *app_clone.sidepanel_ctrl.borrow_mut() = Some(ctrl);
            *app_clone.sidepanel_wv.borrow_mut() = Some(wv.clone());

            let html_w = to_wide(pages::POPUP_HTML);
            unsafe {
                let _ = wv.NavigateToString(PCWSTR(html_w.as_ptr()));
            }
            app_clone.layout_webviews();
            Ok(())
        },
    ));
    unsafe {
        let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
    }
}

fn init_popup_webview(app: Rc<BrowserApp>, env: ICoreWebView2Environment) {
    let popup_hwnd = app.popup_hwnd.get();
    let app_clone = Rc::clone(&app);
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |res, ctrl_opt| {
            if res.is_err() {
                return Ok(());
            }
            let Some(ctrl) = ctrl_opt else {
                return Ok(());
            };
            if app_clone.closing.get() || app_clone.popup_ctrl.borrow().is_some() {
                close_controller_safely(&ctrl);
                return Ok(());
            }
            set_theme_bg(&app_clone, &ctrl);
            if let Ok(c4) = ctrl.cast::<ICoreWebView2Controller4>() {
                unsafe {
                    let _ = c4.SetAllowExternalDrop(false);
                }
            }
            let wv = unsafe { ctrl.CoreWebView2()? };
            unsafe {
                let mut pid = 0u32;
                if wv.BrowserProcessId(&mut pid).is_ok() && pid != 0 {
                    crate::window::watch_webview_browser_process(pid);
                }
            }

            unsafe {
                let _ = ctrl.SetIsVisible(false);
                if let Ok(settings) = wv.Settings() {
                    let _ = settings.SetAreDefaultContextMenusEnabled(false);
                    let _ = settings.SetAreDevToolsEnabled(false);
                    let _ = settings.SetIsStatusBarEnabled(false);
                    let _ = settings.SetIsZoomControlEnabled(false);
                }
            }

            let app_msg = Rc::clone(&app_clone);
            let mut token = EventRegistrationToken::default();
            let msg_handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    unsafe {
                        if args.WebMessageAsJson(&mut raw).is_ok() {
                            let json_str = take_pwstr(raw);
                            handle_popup_message(&app_msg, &json_str);
                        }
                    }
                }
                Ok(())
            }));
            unsafe {
                let _ = wv.add_WebMessageReceived(&msg_handler, &mut token);
            }

            attach_accelerator_handler(&ctrl, Rc::clone(&app_clone), false);
            attach_ui_process_failed(&app_clone, &wv, pages::POPUP_HTML, false);

            *app_clone.popup_ctrl.borrow_mut() = Some(ctrl);
            *app_clone.popup_wv.borrow_mut() = Some(wv.clone());
            if app_clone.state.borrow().popup_kind == PopupKind::None {
                set_webview_memory_low(&wv, &app_clone.popup_mem_low, true);
            }

            let html_w = to_wide(pages::POPUP_HTML);
            unsafe {
                let _ = wv.NavigateToString(PCWSTR(html_w.as_ptr()));
            }
            Ok(())
        },
    ));

    unsafe {
        let _ = env.CreateCoreWebView2Controller(popup_hwnd, &handler);
    }
}

/// Lazily creates the dedicated floating hover-submenu WebView2 only when the user actually
/// hovers a submenu row in the 3-dot Main Menu (saving an entire idle WebView2 per window).
pub fn ensure_submenu_webview(app: &Rc<BrowserApp>) {
    if app.submenu_ctrl.borrow().is_some() || app.submenu_creating.get() {
        return;
    }
    let Some(env) = app.env.borrow().clone() else {
        return;
    };
    let submenu_hwnd = app.submenu_hwnd.get();
    if submenu_hwnd.0.is_null() {
        return;
    }
    app.submenu_creating.set(true);
    let app_clone = Rc::clone(app);
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |res, ctrl_opt| {
            app_clone.submenu_creating.set(false);
            if res.is_err() {
                app_clone.pending_submenu.borrow_mut().take();
                return Ok(());
            }
            let Some(ctrl) = ctrl_opt else {
                app_clone.pending_submenu.borrow_mut().take();
                return Ok(());
            };
            if app_clone.closing.get() || app_clone.submenu_ctrl.borrow().is_some() {
                close_controller_safely(&ctrl);
                return Ok(());
            }
            set_theme_bg(&app_clone, &ctrl);
            if let Ok(c4) = ctrl.cast::<ICoreWebView2Controller4>() {
                unsafe {
                    let _ = c4.SetAllowExternalDrop(false);
                }
            }
            let wv = unsafe { ctrl.CoreWebView2()? };
            unsafe {
                let mut pid = 0u32;
                if wv.BrowserProcessId(&mut pid).is_ok() && pid != 0 {
                    crate::window::watch_webview_browser_process(pid);
                }
            }

            unsafe {
                let _ = ctrl.SetIsVisible(false);
                if let Ok(settings) = wv.Settings() {
                    let _ = settings.SetAreDefaultContextMenusEnabled(false);
                    let _ = settings.SetAreDevToolsEnabled(false);
                    let _ = settings.SetIsStatusBarEnabled(false);
                    let _ = settings.SetIsZoomControlEnabled(false);
                }
            }

            let app_msg = Rc::clone(&app_clone);
            let mut token = EventRegistrationToken::default();
            let msg_handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut raw = PWSTR::null();
                    unsafe {
                        if args.WebMessageAsJson(&mut raw).is_ok() {
                            let json_str = take_pwstr(raw);
                            handle_popup_message(&app_msg, &json_str);
                        }
                    }
                }
                Ok(())
            }));
            unsafe {
                let _ = wv.add_WebMessageReceived(&msg_handler, &mut token);
            }

            // Deliver any queued hover submenu immediately once POPUP_HTML finishes loading
            if let Ok(wv2) = wv.cast::<ICoreWebView2_2>() {
                let app_nav = Rc::clone(&app_clone);
                let mut nav_tok = EventRegistrationToken::default();
                let nav_handler = DOMContentLoadedEventHandler::create(Box::new(move |_, _| {
                    if app_nav.closing.get() {
                        return Ok(());
                    }
                    app_nav.submenu_ready.set(true);
                    let pending = app_nav.pending_submenu.borrow_mut().take();
                    if let Some((w, h, row_y, json)) = pending {
                        if app_nav.state.borrow().popup_kind == PopupKind::MainMenu {
                            app_nav.show_submenu(w, h, row_y, &json);
                            return Ok(());
                        }
                    }
                    if let Some(wv_now) = app_nav.submenu_wv.borrow().clone() {
                        set_webview_memory_low(&wv_now, &app_nav.submenu_mem_low, true);
                    }
                    Ok(())
                }));
                unsafe {
                    let _ = wv2.add_DOMContentLoaded(&nav_handler, &mut nav_tok);
                }
            } else {
                app_clone.submenu_ready.set(true);
            }

            attach_accelerator_handler(&ctrl, Rc::clone(&app_clone), false);
            attach_ui_process_failed(&app_clone, &wv, pages::POPUP_HTML, false);

            app_clone.submenu_ready.set(false);
            *app_clone.submenu_ctrl.borrow_mut() = Some(ctrl);
            *app_clone.submenu_wv.borrow_mut() = Some(wv.clone());
            if app_clone.pending_submenu.borrow().is_none() {
                set_webview_memory_low(&wv, &app_clone.submenu_mem_low, true);
            }

            let html_w = to_wide(pages::POPUP_HTML);
            unsafe {
                let _ = wv.NavigateToString(PCWSTR(html_w.as_ptr()));
            }
            Ok(())
        },
    ));

    unsafe {
        let _ = env.CreateCoreWebView2Controller(submenu_hwnd, &handler);
    }
}

fn init_startup_tabs(app: Rc<BrowserApp>) {
    let initial_url = app.initial_url.borrow_mut().take();
    let app_mode = app.state.borrow().app_mode;

    if let Some(u) = initial_url {
        let resolved = {
            let st = app.state.borrow();
            pages::resolve_omnibox_input(&u, &st.storage.settings)
        };
        // When launched via an external link in normal mode, restore the previous session
        // lazily and append+focus the external URL tab instead of overwriting session.json!
        if !app_mode {
            let session = app.state.borrow().storage.load_session();
            if let Some(sess) = session.filter(|s| !s.tabs.is_empty()) {
                let visible_ids: Vec<u64> = {
                    let mut st = app.state.borrow_mut();
                    st.groups = sess.groups.clone();
                    let mut created_ids = Vec::with_capacity(sess.tabs.len() + 1);
                    for saved in &sess.tabs {
                        let normalized_url = pages::to_display_url(&saved.url);
                        let id = st.alloc_tab(normalized_url, saved.title.clone(), saved.pinned);
                        if saved.group_id.is_some() {
                            if let Some(tab) = st.tab_by_id_mut(id) {
                                tab.group_id = saved.group_id.clone();
                            }
                        }
                        created_ids.push(id);
                    }
                    st.cleanup_empty_groups();
                    let ext_id = st.alloc_tab(pages::to_display_url(&resolved), String::new(), false);
                    st.left_tab_id = Some(ext_id);
                    st.right_tab_id = None;
                    st.active_pane = ActivePane::Left;
                    st.save_session();
                    vec![ext_id]
                };
                for vid in visible_ids {
                    ensure_tab_webview(&app, vid);
                }
                app.layout_webviews();
                app.update_window_title();
                push_ui_state(&app);
                return;
            }
        }
        create_tab(&app, &resolved, "", false, true, false);
        return;
    }

    let session = app.state.borrow().storage.load_session();
    if let Some(sess) = session.filter(|s| !s.tabs.is_empty()) {
        // Allocate all restored tabs in memory first without calling create_tab(),
        // so tab #0 is never eagerly materialized when active_index > 0 and
        // session.json is never overwritten mid-restore.
        let visible_ids: Vec<u64> = {
            let mut st = app.state.borrow_mut();
            st.groups = sess.groups.clone();
            let mut created_ids = Vec::with_capacity(sess.tabs.len());
            for saved in &sess.tabs {
                let normalized_url = pages::to_display_url(&saved.url);
                let id = st.alloc_tab(normalized_url, saved.title.clone(), saved.pinned);
                if saved.group_id.is_some() {
                    if let Some(tab) = st.tab_by_id_mut(id) {
                        tab.group_id = saved.group_id.clone();
                    }
                }
                created_ids.push(id);
            }
            st.cleanup_empty_groups();
            let active_idx = sess.active_index.min(created_ids.len().saturating_sub(1));
            st.left_tab_id = created_ids.get(active_idx).copied();
            st.active_pane = ActivePane::Left;
            if let Some(ridx) = sess.split_right_index {
                if let Some(right_id) = created_ids.get(ridx).copied() {
                    if Some(right_id) != st.left_tab_id {
                        st.right_tab_id = Some(right_id);
                        if sess.split_ratio >= 0.2 && sess.split_ratio <= 0.8 {
                            st.split_ratio = sess.split_ratio;
                        }
                    }
                }
            }
            st.save_session();
            [st.left_tab_id, st.right_tab_id]
                .into_iter()
                .flatten()
                .collect()
        };
        // Only materialize WebViews for visible tabs immediately; background restored tabs stay ultra-lightweight until clicked!
        for vid in visible_ids {
            ensure_tab_webview(&app, vid);
        }
        app.layout_webviews();
        app.update_window_title();
        push_ui_state(&app);
    } else {
        let home = app.state.borrow().storage.settings.home_url.clone();
        create_tab(&app, &home, "새 탭", false, true, false);
    }
}

pub fn create_tab(
    app: &Rc<BrowserApp>,
    url: &str,
    title: &str,
    pinned: bool,
    activate: bool,
    in_right_split: bool,
) -> u64 {
    if activate || in_right_split {
        exit_html5_fullscreen_if_active(app);
    }
    let normalized_url = pages::to_display_url(url);
    let tab_id = {
        let mut st = app.state.borrow_mut();
        let id = st.alloc_tab(normalized_url, title.to_string(), pinned);
        if in_right_split {
            st.right_tab_id = Some(id);
            st.active_pane = ActivePane::Right;
        } else if activate || st.left_tab_id.is_none() {
            if st.right_tab_id.is_some() && st.active_pane == ActivePane::Right {
                st.right_tab_id = Some(id);
            } else {
                st.left_tab_id = Some(id);
                st.active_pane = ActivePane::Left;
            }
        }
        st.save_session();
        id
    };

    if activate || in_right_split || app.state.borrow().left_tab_id == Some(tab_id) {
        ensure_tab_webview(app, tab_id);
    }
    app.layout_webviews();
    app.update_window_title();
    push_ui_state(app);
    tab_id
}

pub fn ensure_tab_webview(app: &Rc<BrowserApp>, tab_id: u64) {
    ensure_tab_webview_with_popup(app, tab_id, None);
}

fn ensure_tab_webview_with_popup(
    app: &Rc<BrowserApp>,
    tab_id: u64,
    popup_link: Option<(
        ICoreWebView2NewWindowRequestedEventArgs,
        ICoreWebView2Deferral,
    )>,
) {
    let should_create = {
        let mut st = app.state.borrow_mut();
        if let Some(t) = st.tab_by_id_mut(tab_id) {
            if t.controller.is_some() || t.webview_creating {
                false
            } else {
                t.webview_creating = true;
                true
            }
        } else {
            false
        }
    };
    if !should_create {
        if let Some((_, deferral)) = popup_link {
            unsafe {
                let _ = deferral.Complete();
            }
        }
        // Resume if suspended
        resume_tab_if_suspended(app, tab_id);
        return;
    }

    let Some(env) = app.env.borrow().clone() else {
        if let Some(t) = app.state.borrow_mut().tab_by_id_mut(tab_id) {
            t.webview_creating = false;
        }
        if let Some((_, deferral)) = popup_link {
            unsafe {
                let _ = deferral.Complete();
            }
        }
        return;
    };
    let hwnd = app.hwnd.get();
    let app_clone = Rc::clone(app);
    let popup_slot = std::cell::RefCell::new(popup_link);

    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |res, ctrl_opt| {
            let popup_opt = popup_slot.borrow_mut().take();
            if res.is_err() || ctrl_opt.is_none() {
                if let Some(t) = app_clone.state.borrow_mut().tab_by_id_mut(tab_id) {
                    t.webview_creating = false;
                }
                if let Some((_, deferral)) = popup_opt {
                    unsafe {
                        let _ = deferral.Complete();
                    }
                }
                return Ok(());
            }
            let Some(ctrl) = ctrl_opt else {
                if let Some((_, deferral)) = popup_opt {
                    unsafe {
                        let _ = deferral.Complete();
                    }
                }
                return Ok(());
            };
            // Always start hidden until layout_webviews() explicitly shows the active tab(s),
            // so newly created background/cancelled controllers can never flash or stick over tabs.
            unsafe {
                let _ = ctrl.SetIsVisible(false);
            }
            // Check if window is closing or tab was closed/transferred while controller was spinning up
            if app_clone.closing.get() || app_clone.state.borrow().tab_by_id(tab_id).is_none() {
                if let Some((_, deferral)) = popup_opt {
                    unsafe {
                        let _ = deferral.Complete();
                    }
                }
                close_controller_safely(&ctrl);
                return Ok(());
            }

            set_theme_bg(&app_clone, &ctrl);
            let wv = match unsafe { ctrl.CoreWebView2() } {
                Ok(w) => w,
                Err(e) => {
                    if let Some(t) = app_clone.state.borrow_mut().tab_by_id_mut(tab_id) {
                        t.webview_creating = false;
                    }
                    if let Some((_, deferral)) = popup_opt {
                        unsafe {
                            let _ = deferral.Complete();
                        }
                    }
                    close_controller_safely(&ctrl);
                    return Err(e);
                }
            };

            let host_ref = TabHostRef::new(&app_clone, tab_id);
            let (tab_init, replaced_ctrl) = {
                let mut st = app_clone.state.borrow_mut();
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    let old_ctrl = tab.controller.replace(ctrl.clone());
                    let old_wv = tab.webview.replace(wv.clone());
                    tab.host_ref = Some(Rc::clone(&host_ref));
                    tab.webview_creating = false;
                    tab.last_active_ms = now_millis();
                    (
                        Some((tab.url.clone(), tab.muted, tab.mobile_view, tab.zoom)),
                        old_ctrl.map(|c| (c, old_wv)),
                    )
                } else {
                    (None, None)
                }
            };
            if let Some((old_ctrl, old_wv)) = replaced_ctrl {
                app_clone.defer_close_webview(old_ctrl, old_wv);
            }
            let Some((initial_url, muted, mobile, init_zoom)) = tab_init else {
                if let Some((_, deferral)) = popup_opt {
                    unsafe {
                        let _ = deferral.Complete();
                    }
                }
                close_controller_safely(&ctrl);
                return Ok(());
            };

            let is_init_internal = pages::is_internal_url(&initial_url);
            apply_content_color_scheme(&app_clone, tab_id, &ctrl, &wv, &initial_url, false);
            configure_content_webview(&app_clone, tab_id, host_ref, &ctrl, &wv, muted, mobile);
            if (init_zoom - 1.0).abs() > 0.005 {
                unsafe {
                    let _ = ctrl.SetZoomFactor(init_zoom.clamp(0.25, 3.0));
                }
            }

            if let Some((nw_args, deferral)) = popup_opt {
                // Attach new WebView directly so OAuth / payment / auth popups keep window.opener & postMessage!
                unsafe {
                    let _ = nw_args.SetNewWindow(&wv);
                    let _ = nw_args.SetHandled(true);
                    let _ = deferral.Complete();
                }
            } else if is_init_internal {
                load_internal_page(&app_clone, tab_id, &wv, &initial_url);
            } else {
                let nav_w = to_wide(&initial_url);
                unsafe {
                    let _ = wv.Navigate(PCWSTR(nav_w.as_ptr()));
                }
            }
            app_clone.layout_webviews();
            push_ui_state(&app_clone);
            Ok(())
        },
    ));

    unsafe {
        let _ = env.CreateCoreWebView2Controller(hwnd, &handler);
    }
}

fn configure_content_webview(
    app: &Rc<BrowserApp>,
    tab_id: u64,
    host: Rc<TabHostRef>,
    ctrl: &ICoreWebView2Controller,
    wv: &ICoreWebView2,
    muted: bool,
    mobile: bool,
) {
    let (autofill_en, pw_save_en) = {
        let st = app.state.borrow();
        (
            st.storage.settings.autofill_enabled && !st.storage.incognito,
            st.storage.settings.password_autosave && !st.storage.incognito,
        )
    };
    unsafe {
        if let Ok(settings) = wv.Settings() {
            let _ = settings.SetAreDefaultContextMenusEnabled(true);
            let _ = settings.SetAreDevToolsEnabled(true);
            let _ = settings.SetIsStatusBarEnabled(true);
            let _ = settings.SetIsZoomControlEnabled(true);
            let _ = settings.SetIsBuiltInErrorPageEnabled(false);
            if let Ok(s4) = settings.cast::<ICoreWebView2Settings4>() {
                let _ = s4.SetIsGeneralAutofillEnabled(autofill_en);
                let _ = s4.SetIsPasswordAutosaveEnabled(pw_save_en);
            }
            if mobile {
                if let Ok(s2) = settings.cast::<ICoreWebView2Settings2>() {
                    let ua_w = to_wide(MOBILE_USER_AGENT);
                    let _ = s2.SetUserAgent(PCWSTR(ua_w.as_ptr()));
                }
            }
        }
        if muted {
            if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
                let _ = wv8.SetIsMuted(true);
            }
        }
    }

    // Early document_start cosmetic adblock CSS (+ Spotify helper only on spotify.com tabs)
    {
        let (early_ad_on, early_sp_on) = {
            let st = app.state.borrow();
            let s = &st.storage.settings;
            let url = st.tab_by_id(tab_id).map(|t| t.url.clone()).unwrap_or_default();
            let is_int = pages::is_internal_url(&url) || url.is_empty();
            let host = adblock::extract_host(&url).unwrap_or_default();
            let ad = s.adblock_enabled
                && (is_int || !adblock::is_host_whitelisted(&host, &s.adblock_whitelist));
            let sp = s.adblock_enabled
                && !is_int
                && is_spotify_host(&host)
                && !adblock::is_host_whitelisted(&host, &s.adblock_whitelist);
            (ad, sp)
        };
        sync_tab_early_scripts(app, tab_id, wv, early_ad_on, early_sp_on);
    }

    if !app.extensions_synced.replace(true) {
        sync_browser_extensions_from_profile(app);
    }

    // 1. Native Rust Full ABP Network Blocker via CDP `Fetch.enable` + `Fetch.failRequest(BlockedByClient)`
    //    Produces genuine Chromium `net::ERR_BLOCKED_BY_CLIENT` so `fetch(no-cors)`, XHR, scripts, and images
    //    all abort cleanly at the network layer across the full 100K+ EasyList + EasyPrivacy + List-KR + HaGeZi engine.
    {
        let arm_init = {
            let st = app.state.borrow();
            let url = st
                .tab_by_id(tab_id)
                .map(|t| t.url.clone())
                .unwrap_or_default();
            let is_int = pages::is_internal_url(&url) || url.is_empty();
            let host = adblock::extract_host(&url).unwrap_or_default();
            st.storage.settings.adblock_enabled
                && (is_int || !adblock::is_host_whitelisted(&host, &st.storage.settings.adblock_whitelist))
        };

        if let Ok(recv) = unsafe { wv.GetDevToolsProtocolEventReceiver(w!("Fetch.requestPaused")) } {
            let host_c = Rc::clone(&host);
            let wv_c = wv.clone();
            let mut token = EventRegistrationToken::default();
            let handler =
                DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
                    let Some(args) = args else { return Ok(()) };
                    let mut json_raw = PWSTR::null();
                    unsafe {
                        if args.ParameterObjectAsJson(&mut json_raw).is_err() {
                            return Ok(());
                        }
                    }
                    let payload = take_pwstr(json_raw);
                    let Ok(paused) = serde_json::from_str::<CdpFetchPaused>(&payload) else {
                        // Bulletproof fallback: extract requestId via Value parser so no paused request can ever deadlock the tab
                        let rid_opt = serde_json::from_str::<serde_json::Value>(&payload)
                            .ok()
                            .and_then(|v| v["requestId"].as_str().map(str::to_string))
                            .or_else(|| {
                                payload.find("\"requestId\":\"").and_then(|idx| {
                                    let rest = &payload[idx + 13..];
                                    rest.find('"').map(|end| rest[..end].to_string())
                                })
                            });
                        if let Some(rid) = rid_opt {
                            let rid_json =
                                serde_json::to_string(&rid).unwrap_or_else(|_| "\"\"".to_string());
                            let p = format!(r#"{{"requestId":{rid_json}}}"#);
                            let pw = to_wide(&p);
                            unsafe {
                                let _ = wv_c.CallDevToolsProtocolMethod(
                                    w!("Fetch.continueRequest"),
                                    PCWSTR(pw.as_ptr()),
                                    None,
                                );
                            }
                        }
                        return Ok(());
                    };

                    let rid_json = serde_json::to_string(&paused.request_id)
                        .unwrap_or_else(|_| "\"\"".to_string());
                    let continue_req = || {
                        let p = format!(r#"{{"requestId":{rid_json}}}"#);
                        let pw = to_wide(&p);
                        unsafe {
                            let _ = wv_c.CallDevToolsProtocolMethod(
                                w!("Fetch.continueRequest"),
                                PCWSTR(pw.as_ptr()),
                                None,
                            );
                        }
                    };

                    let req_url = paused.request.url.as_str();
                    if pages::is_internal_url(req_url)
                        || !(crate::storage::is_http_or_https_url(req_url))
                    {
                        continue_req();
                        return Ok(());
                    }
                    // Never block explicit file download URLs (e.g., GitHub release assets, Google Drive export=download)
                    let url_l_dl = req_url.to_ascii_lowercase();
                    if url_l_dl.contains("response-content-disposition=attachment")
                        || url_l_dl.contains("export=download")
                        || url_l_dl.contains("download=1")
                    {
                        continue_req();
                        return Ok(());
                    }

                    // Never block top-level document navigation!
                    let res_type: u16 = match paused.resource_type.as_str() {
                        "Document" => {
                            if !is_cdp_document_subframe(&payload) {
                                continue_req();
                                return Ok(());
                            }
                            adblock::TYPE_SUBDOCUMENT
                        }
                        "Script" => adblock::TYPE_SCRIPT,
                        "Image" => adblock::TYPE_IMAGE,
                        "Stylesheet" => adblock::TYPE_STYLESHEET,
                        "XHR" | "Fetch" => adblock::TYPE_XHR,
                        "SubDocument" => adblock::TYPE_SUBDOCUMENT,
                        "Media" => adblock::TYPE_MEDIA,
                        "Font" => adblock::TYPE_FONT,
                        "Ping" | "CSPViolationReport" => adblock::TYPE_PING,
                        _ => adblock::TYPE_OTHER,
                    };

                    let (enabled, page_host) = {
                        let st = app_c.state.borrow();
                        if !st.storage.settings.adblock_enabled {
                            (false, String::new())
                        } else {
                            let tab_url = st
                                .tab_by_id(tab_id)
                                .map(|t| t.url.as_str())
                                .unwrap_or("");
                            if tab_url.is_empty() || pages::is_internal_url(tab_url) {
                                (false, String::new())
                            } else {
                                let host = adblock::extract_host(tab_url).unwrap_or_default();
                                let wl = adblock::is_host_whitelisted(
                                    &host,
                                    &st.storage.settings.adblock_whitelist,
                                );
                                (!wl, host)
                            }
                        }
                    };
                    if !enabled {
                        continue_req();
                        return Ok(());
                    }

                    let action = adblock::should_block_request(req_url, &page_host, res_type);
                    match action {
                        adblock::BlockAction::Allow => {
                            continue_req();
                            return Ok(());
                        }
                        adblock::BlockAction::SilentAudio => {
                            let range_hdr = extract_cdp_request_header_ci(&payload, "range");
                            let resp = adblock::silent_media_http_response(range_hdr.as_deref());
                            let range_header_json = match &resp.content_range {
                                Some(cr) => format!(
                                    r#",{{"name":"Content-Range","value":"{cr}"}}"#
                                ),
                                None => String::new(),
                            };
                            let fulfill_json = format!(
                                r#"{{"requestId":{rid_json},"responseCode":{},"responseHeaders":[{{"name":"Content-Type","value":"{}"}},{{"name":"Accept-Ranges","value":"bytes"}},{{"name":"Content-Length","value":"{}"}}{range_header_json},{{"name":"Access-Control-Allow-Origin","value":"*"}},{{"name":"Cache-Control","value":"no-store"}}],"body":"{}"}}"#,
                                resp.status_code,
                                resp.content_type,
                                resp.content_length,
                                resp.body_b64
                            );
                            let fulfill_w = to_wide(&fulfill_json);
                            unsafe {
                                let _ = wv_c.CallDevToolsProtocolMethod(
                                    w!("Fetch.fulfillRequest"),
                                    PCWSTR(fulfill_w.as_ptr()),
                                    None,
                                );
                            }
                        }
                        adblock::BlockAction::Block => {
                            // Genuine network-layer `net::ERR_BLOCKED_BY_CLIENT`
                            let fail_json = format!(
                                r#"{{"requestId":{rid_json},"errorReason":"BlockedByClient"}}"#
                            );
                            let fail_w = to_wide(&fail_json);
                            unsafe {
                                let _ = wv_c.CallDevToolsProtocolMethod(
                                    w!("Fetch.failRequest"),
                                    PCWSTR(fail_w.as_ptr()),
                                    None,
                                );
                            }
                        }
                    }

                    let should_push = {
                        let now = now_millis();
                        let mut st = app_c.state.borrow_mut();
                        st.storage.settings.ads_blocked_total =
                            st.storage.settings.ads_blocked_total.saturating_add(1);
                        let is_shield = matches!(st.popup_kind, PopupKind::Shield);
                        if let Some(tab) = st.tab_by_id_mut(tab_id) {
                            tab.ads_blocked = tab.ads_blocked.saturating_add(1);
                            if let Some(blocked_host) = adblock::extract_host(req_url) {
                                if !blocked_host.is_empty() && tab.blocked_domains.len() < 80 {
                                    *tab.blocked_domains.entry(blocked_host).or_insert(0) += 1;
                                }
                            }
                            if is_shield
                                || tab.ads_blocked <= 5
                                || now.saturating_sub(tab.last_adblock_ui_ms) >= 150
                            {
                                tab.last_adblock_ui_ms = now;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    };
                    if should_push {
                        push_ui_state(&app_c);
                    }
                    Ok(())
                }));
            unsafe {
                let _ = recv.add_DevToolsProtocolEventReceived(&handler, &mut token);
            }
            // Register listener BEFORE calling Fetch.enable so no early paused request is ever missed!
            sync_tab_fetch_adblock(app, tab_id, wv, arm_init);
        }
    }

    // 2. NavigationStarting
    {
        let host_c = Rc::clone(&host);
        let ctrl_c = ctrl.clone();
        let wv_c = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let Some(args) = args else { return Ok(()) };
            let mut uri_raw = PWSTR::null();
            let uri = unsafe {
                if args.Uri(&mut uri_raw).is_ok() {
                    take_pwstr(uri_raw)
                } else {
                    String::new()
                }
            };
            // HTTPS-First Mode: upgrade external http:// URLs to https:// unless host previously failed HTTPS
            let https_upgrade: Option<(String, String)> = {
                let st = app_c.state.borrow();
                if st.storage.settings.https_first && uri.starts_with("http://") {
                    let host = adblock::extract_host(&uri).unwrap_or_default().to_ascii_lowercase();
                    let host_unbracketed = host.trim_start_matches('[').trim_end_matches(']');
                    let is_rfc1918_172 = host_unbracketed
                        .strip_prefix("172.")
                        .and_then(|r| r.split('.').next())
                        .and_then(|o| o.parse::<u8>().ok())
                        .is_some_and(|n| (16..=31).contains(&n));
                    let is_local = host_unbracketed.is_empty()
                        || !host_unbracketed.contains('.') && !host_unbracketed.contains(':')
                        || host_unbracketed == "localhost"
                        || host_unbracketed == "::1"
                        || host_unbracketed.ends_with(".local")
                        || host_unbracketed.ends_with(".lan")
                        || host_unbracketed.ends_with(".home")
                        || host_unbracketed.ends_with(".localhost")
                        || host_unbracketed.starts_with("127.")
                        || host_unbracketed.starts_with("192.168.")
                        || host_unbracketed.starts_with("10.")
                        || is_rfc1918_172;
                    let already_failed = st
                        .tab_by_id(tab_id)
                        .map(|t| t.https_fallback_hosts.contains(&host))
                        .unwrap_or(false);
                    if !is_local && !already_failed {
                        Some((uri.clone(), format!("https://{}", &uri["http://".len()..])))
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some((orig_http, upgraded_https)) = https_upgrade {
                if let Some(tab) = app_c.state.borrow_mut().tab_by_id_mut(tab_id) {
                    tab.https_upgraded_from = Some(orig_http);
                }
                unsafe {
                    let _ = args.SetCancel(true);
                    let uw = to_wide(&upgraded_https);
                    let _ = wv_c.Navigate(PCWSTR(uw.as_ptr()));
                }
                return Ok(());
            }

            // ClearURLs: strip tracking query parameters (utm_*, fbclid, gclid, si, etc.) before loading
            // Guard against servers that redirect back with tracking params to prevent infinite loops!
            let (clear_urls_on, prev_cleaned) = {
                let st = app_c.state.borrow();
                (
                    st.storage.settings.ext_clear_urls,
                    st.tab_by_id(tab_id).and_then(|t| t.last_cleaned_url.clone()),
                )
            };
            if clear_urls_on {
                if let Some(cleaned) = extensions::clean_tracking_url(&uri) {
                    if cleaned != uri && prev_cleaned.as_deref() != Some(cleaned.as_str()) {
                        if let Some(tab) = app_c.state.borrow_mut().tab_by_id_mut(tab_id) {
                            tab.last_cleaned_url = Some(cleaned.clone());
                        }
                        unsafe {
                            let _ = args.SetCancel(true);
                            let cw = to_wide(&cleaned);
                            let _ = wv_c.Navigate(PCWSTR(cw.as_ptr()));
                        }
                        return Ok(());
                    }
                } else if prev_cleaned.is_some() && prev_cleaned.as_deref() != Some(uri.as_str()) {
                    if let Some(tab) = app_c.state.borrow_mut().tab_by_id_mut(tab_id) {
                        tab.last_cleaned_url = None;
                    }
                }
            }
            let is_about_blank = uri.eq_ignore_ascii_case("about:blank");
            let is_data_uri = uri.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("data:"));
            let mut restore_internal_url: Option<String> = None;
            let (next_internal, effective_url) = {
                let mut st = app_c.state.borrow_mut();
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    tab.loading = true;
                    // WebView2 NavigateToString fires NavigationStarting with either `about:blank` or
                    // `data:text/html;charset=utf-8;base64,...` depending on runtime version.
                    let is_synthetic_string_nav = is_about_blank
                        || (is_data_uri
                            && (tab.pending_internal_load
                                || tab.pending_error_html
                                || pages::is_internal_url(&tab.url)));
                    if is_synthetic_string_nav {
                        if tab.pending_error_html {
                            tab.pending_internal_load = false;
                            tab.internal_page_ready = false;
                            (Some(false), tab.url.clone())
                        } else if tab.pending_internal_load || pages::is_internal_url(&tab.url) {
                            tab.pending_internal_load = false;
                            (Some(true), tab.url.clone())
                        } else if is_about_blank {
                            if let Some(prev) = tab.last_internal_url.clone() {
                                tab.url = prev.clone();
                                tab.favicon.clear();
                                if let Some(t) = pages::internal_route_title(&prev) {
                                    tab.title = t.to_string();
                                }
                                restore_internal_url = Some(prev.clone());
                                (Some(true), prev)
                            } else {
                                (None, tab.url.clone())
                            }
                        } else {
                            (None, tab.url.clone())
                        }
                    } else if !uri.is_empty() {
                        let disp = pages::to_display_url(&uri);
                        let is_int = pages::is_internal_url(&disp);
                        tab.pending_internal_load = false;
                        tab.internal_page_ready = false;
                        tab.pending_error_html = false;
                        tab.url = disp.clone();
                        if is_int {
                            tab.favicon.clear();
                            tab.last_internal_url = Some(disp.clone());
                        } else {
                            tab.last_internal_url = None;
                        }
                        tab.ads_blocked = 0;
                        tab.blocked_domains.clear();
                        tab.last_adblock_ui_ms = 0;
                        tab.blocked_popups.clear();
                        tab.right_click_unlocked = false;
                        (Some(is_int), disp)
                    } else {
                        (None, tab.url.clone())
                    }
                } else {
                    (None, uri.clone())
                }
            };
            // Clear Element Picker session on any navigation in this tab
            app_c.picker_active_tabs.borrow_mut().remove(&tab_id);
            if let Some(prev_internal) = restore_internal_url {
                unsafe {
                    let _ = args.SetCancel(true);
                }
                apply_content_color_scheme(&app_c, tab_id, &ctrl_c, &wv_c, &prev_internal, true);
                apply_saved_site_zoom(&app_c, tab_id, &ctrl_c, &prev_internal);
                load_internal_page(&app_c, tab_id, &wv_c, &prev_internal);
                app_c.update_window_title();
                push_ui_state(&app_c);
                return Ok(());
            }
            if let Some(is_int) = next_internal {
                apply_content_color_scheme(&app_c, tab_id, &ctrl_c, &wv_c, &effective_url, false);
                let ad_en = !is_int && should_enable_adblock_for_url(&app_c, &effective_url);
                let early_ad_en = {
                    let st = app_c.state.borrow();
                    st.storage.settings.adblock_enabled && (is_int || ad_en)
                };
                let early_sp_en = ad_en
                    && adblock::extract_host(&effective_url)
                        .is_some_and(|h| is_spotify_host(&h));
                sync_tab_fetch_adblock(&app_c, tab_id, &wv_c, early_ad_en);
                sync_tab_early_scripts(&app_c, tab_id, &wv_c, early_ad_en, early_sp_en);
                apply_saved_site_zoom(&app_c, tab_id, &ctrl_c, &effective_url);
            }
            push_ui_state(&app_c);
            Ok(())
        }));
        unsafe {
            let _ = wv.add_NavigationStarting(&handler, &mut token);
        }
    }

    // 3. DOMContentLoaded -> Cosmetic adblock + Built-in extensions + UserScripts + internal page bootstrap
    if let Ok(wv2) = wv.cast::<ICoreWebView2_2>() {
        let host_c = Rc::clone(&host);
        let wv_c = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = DOMContentLoadedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let (
                is_internal,
                apply_adblock,
                page_host,
                custom_cosmetic,
                ext_yt,
                ext_yt_shorts,
                ext_cookie,
                ext_tr,
                apply_smart_dark,
                matching_scripts,
            ) = {
                let st = app_c.state.borrow();
                let url = st
                    .tab_by_id(tab_id)
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                let internal = pages::is_internal_url(&url);
                let host = adblock::extract_host(&url).unwrap_or_default();
                let s = &st.storage.settings;
                let ad = !internal
                    && s.adblock_enabled
                    && !adblock::is_host_whitelisted(&host, &s.adblock_whitelist);
                let scripts: Vec<(String, String, String)> = if internal {
                    Vec::new()
                } else {
                    st.storage
                        .userscripts
                        .iter()
                        .filter(|u| u.enabled && extensions::matches_pattern(&u.pattern, &url))
                        .map(|u| (u.id.clone(), u.kind.clone(), u.code.clone()))
                        .collect()
                };
                let on_yt = !internal && is_youtube_host(&host);
                (
                    internal,
                    ad,
                    host,
                    if ad {
                        s.adblock_custom_cosmetic.clone()
                    } else {
                        Vec::new()
                    },
                    on_yt && ad && s.ext_youtube_enhancer,
                    on_yt && s.ext_youtube_hide_shorts,
                    !internal && s.ext_cookie_blocker,
                    !internal && s.ext_inline_translate,
                    !internal && s.is_auto_dark_enabled_for_url(&url),
                    scripts,
                )
            };

            if is_internal {
                let tab_url = {
                    let mut st = app_c.state.borrow_mut();
                    if let Some(t) = st.tab_by_id_mut(tab_id) {
                        t.internal_page_ready = true;
                        t.pending_internal_load = false;
                        t.url.clone()
                    } else {
                        "crbrowser://newtab".to_string()
                    }
                };
                push_internal_page_data(&app_c, &wv_c, &tab_url);
            } else {
                unsafe {
                    if apply_adblock {
                        let cosmetic_js = adblock::cosmetic_script_for_host(&page_host, &custom_cosmetic);
                        let js_w = to_wide(&cosmetic_js);
                        let _ = wv_c.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                        if is_spotify_host(&page_host) {
                            // Idempotent fallback in case first navigation from newtab raced document_start
                            let sp_w = to_wide(adblock::spotify_adblock_early_js());
                            let _ = wv_c.ExecuteScript(PCWSTR(sp_w.as_ptr()), None);
                        }
                    } else {
                        let rm = w!("document.getElementById('__cbrowser_adblock_css')?.remove();");
                        let _ = wv_c.ExecuteScript(rm, None);
                    }
                    if ext_yt {
                        let js_w = to_wide(extensions::YOUTUBE_ENHANCER_JS);
                        let _ = wv_c.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                    }
                    if ext_yt_shorts {
                        let js_w = to_wide(extensions::YOUTUBE_HIDE_SHORTS_JS);
                        let _ = wv_c.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                    }
                    if ext_cookie {
                        let js_w = to_wide(extensions::COOKIE_BLOCKER_JS);
                        let _ = wv_c.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                    }
                    if ext_tr {
                        let js_w = to_wide(extensions::INLINE_TRANSLATE_JS);
                        let _ = wv_c.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                    }
                    if apply_smart_dark {
                        let js_w = to_wide(extensions::SMART_DARK_JS);
                        let _ = wv_c.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                    }
                    for (uid, kind, code) in matching_scripts {
                        let injected = if kind == "css" {
                            let css_json = serde_json::to_string(&code).unwrap_or_else(|_| "\"\"".into());
                            let id_json = serde_json::to_string(&format!("__cr_us_{uid}")).unwrap_or_else(|_| "\"__cr_us\"".into());
                            format!(
                                "(function(){{const id={id_json};if(document.getElementById(id))return;const s=document.createElement('style');s.id=id;s.textContent={css_json};(document.head||document.documentElement).appendChild(s);}})();"
                            )
                        } else {
                            format!("(function(){{try{{\n{code}\n}}catch(e){{console.error('[CrBrowser UserScript]',e);}}}})();")
                        };
                        let js_w = to_wide(&injected);
                        let _ = wv_c.ExecuteScript(PCWSTR(js_w.as_ptr()), None);
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = wv2.add_DOMContentLoaded(&handler, &mut token);
        }
    }

    // 4. NavigationCompleted (history recording + custom dark error page!)
    {
        let host_c = Rc::clone(&host);
        let ctrl_c = ctrl.clone();
        let wv_c = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let Some(args) = args else { return Ok(()) };
            let mut is_success = windows::Win32::Foundation::BOOL(1);
            let mut err_status = COREWEBVIEW2_WEB_ERROR_STATUS(0);
            let mut http_status: i32 = 0;
            unsafe {
                let _ = args.IsSuccess(&mut is_success);
                let _ = args.WebErrorStatus(&mut err_status);
                if let Ok(args2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                    let _ = args2.HttpStatusCode(&mut http_status);
                }
            }

            let (can_back, can_fwd, src) = unsafe {
                let mut b = windows::Win32::Foundation::BOOL(0);
                let mut f = windows::Win32::Foundation::BOOL(0);
                let _ = wv_c.CanGoBack(&mut b);
                let _ = wv_c.CanGoForward(&mut f);
                let mut s_raw = PWSTR::null();
                let s = if wv_c.Source(&mut s_raw).is_ok() {
                    take_pwstr(s_raw)
                } else {
                    String::new()
                };
                (b.as_bool(), f.as_bool(), s)
            };

            let is_about_blank = src.eq_ignore_ascii_case("about:blank");
            let is_data_uri = src.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("data:"));
            let display_url = pages::to_display_url(&src);
            let mut show_err_html = None;
            let mut https_fallback_url = None;
            let mut recorded_visit: Option<(String, String)> = None;
            let effective_tab_url: String;

            {
                let mut st = app_c.state.borrow_mut();
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    tab.loading = false;
                    tab.renderer_unresponsive = false;
                    tab.can_go_back = can_back;
                    tab.can_go_forward = can_fwd;
                    let keep_internal_url = is_about_blank
                        || (is_data_uri
                            && (tab.pending_internal_load
                                || tab.pending_error_html
                                || pages::is_internal_url(&tab.url)));
                    tab.pending_error_html = false;
                    if !keep_internal_url && !display_url.is_empty() {
                        tab.url = display_url.clone();
                    }
                    if pages::is_internal_url(&tab.url) {
                        tab.pending_internal_load = false;
                        tab.internal_page_ready = true;
                    }
                    if let Some(t) = pages::internal_route_title(&tab.url) {
                        tab.title = t.to_string();
                    }
                }
                effective_tab_url = st
                    .tab_by_id(tab_id)
                    .map(|t| t.url.clone())
                    .unwrap_or_default();

                if is_success.as_bool() {
                    if let Some(tab) = st.tab_by_id_mut(tab_id) {
                        tab.https_upgraded_from = None;
                    }
                    if !is_about_blank && !pages::is_internal_url(&effective_tab_url) {
                        let title = st
                            .tab_by_id(tab_id)
                            .map(|t| t.title.clone())
                            .unwrap_or_default();
                        if st.storage.record_visit(&display_url, &title) {
                            recorded_visit = Some((display_url.clone(), title));
                        }
                    }
                    st.save_session();
                } else if http_status >= 400 {
                    // Server returned a real HTTP 4xx/5xx HTML page (e.g. Google /sorry/index HTTP 429
                    // robot check, Cloudflare HTTP 403/503 challenge, custom 404/401/500 pages).
                    // Never overwrite the server's live page with CrBrowser's offline error page!
                    if let Some(tab) = st.tab_by_id_mut(tab_id) {
                        tab.https_upgraded_from = None;
                    }
                } else if http_status == 0
                    && err_status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED
                    && err_status != COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
                    && !is_about_blank
                    && !display_url.starts_with("data:")
                    && !display_url.is_empty()
                {
                    let is_cert_err = matches!(
                        err_status,
                        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
                            | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
                            | COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS
                            | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED
                            | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
                    );
                    if !is_cert_err {
                        if let Some(orig_http) = st
                            .tab_by_id_mut(tab_id)
                            .and_then(|t| t.https_upgraded_from.take())
                        {
                            let host = adblock::extract_host(&orig_http)
                                .unwrap_or_default()
                                .to_ascii_lowercase();
                            if !host.is_empty() {
                                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                                    tab.https_fallback_hosts.insert(host);
                                }
                            }
                            st.set_toast("HTTPS 미지원 사이트 — HTTP로 자동 전환했습니다", "info");
                            https_fallback_url = Some(orig_http);
                        } else {
                            let (code, msg) = describe_web_error(err_status);
                            show_err_html = Some(pages::error_page_html(&display_url, code, msg));
                            if let Some(tab) = st.tab_by_id_mut(tab_id) {
                                tab.pending_error_html = true;
                            }
                        }
                    } else {
                        if let Some(tab) = st.tab_by_id_mut(tab_id) {
                            tab.https_upgraded_from = None;
                        }
                        let (code, msg) = describe_web_error(err_status);
                        show_err_html = Some(pages::error_page_html(&display_url, code, msg));
                        if let Some(tab) = st.tab_by_id_mut(tab_id) {
                            tab.pending_error_html = true;
                        }
                    }
                }
            }

            if let Some(orig_http) = https_fallback_url {
                let w = to_wide(&orig_http);
                unsafe {
                    let _ = wv_c.Navigate(PCWSTR(w.as_ptr()));
                }
            } else if let Some(html) = show_err_html {
                let html_w = to_wide(&html);
                unsafe {
                    let _ = wv_c.NavigateToString(PCWSTR(html_w.as_ptr()));
                }
            }

            if let Some((v_url, v_title)) = recorded_visit {
                sync_visit_to_sibling_windows(&app_c, &v_url, &v_title);
            }

            // Re-apply CDP Auto Dark & reduced-motion overrides on cross-origin commits after renderer swap
            if is_success.as_bool() && !is_about_blank && !is_data_uri {
                apply_content_color_scheme(&app_c, tab_id, &ctrl_c, &wv_c, &effective_tab_url, true);
            }

            if pages::is_internal_url(&effective_tab_url) {
                push_internal_page_data(&app_c, &wv_c, &effective_tab_url);
            }

            app_c.update_window_title();
            push_ui_state(&app_c);
            Ok(())
        }));
        unsafe {
            let _ = wv.add_NavigationCompleted(&handler, &mut token);
        }
    }

    // 5. SourceChanged & HistoryChanged
    {
        let host_c = Rc::clone(&host);
        let wv_c = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = SourceChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let mut s_raw = PWSTR::null();
            let src = unsafe {
                if wv_c.Source(&mut s_raw).is_ok() {
                    take_pwstr(s_raw)
                } else {
                    String::new()
                }
            };
            let is_data_src = src.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("data:"));
            if !src.is_empty() && !src.eq_ignore_ascii_case("about:blank") {
                let display = pages::to_display_url(&src);
                let mut updated = false;
                {
                    let mut st = app_c.state.borrow_mut();
                    if let Some(tab) = st.tab_by_id_mut(tab_id) {
                        let ignore_synthetic_data = is_data_src
                            && (tab.pending_internal_load
                                || tab.pending_error_html
                                || pages::is_internal_url(&tab.url));
                        if !ignore_synthetic_data {
                            tab.url = display.clone();
                            if let Some(t) = pages::internal_route_title(&display) {
                                tab.title = t.to_string();
                            }
                            updated = true;
                        }
                    }
                    if updated {
                        st.save_session();
                    }
                }
                if updated {
                    if pages::is_internal_url(&display) {
                        push_internal_page_data(&app_c, &wv_c, &display);
                    }
                    app_c.update_window_title();
                    push_ui_state(&app_c);
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = wv.add_SourceChanged(&handler, &mut token);
        }
    }

    {
        let host_c = Rc::clone(&host);
        let wv_c = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = HistoryChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let (b, f) = unsafe {
                let mut cb = windows::Win32::Foundation::BOOL(0);
                let mut cf = windows::Win32::Foundation::BOOL(0);
                let _ = wv_c.CanGoBack(&mut cb);
                let _ = wv_c.CanGoForward(&mut cf);
                (cb.as_bool(), cf.as_bool())
            };
            {
                let mut st = app_c.state.borrow_mut();
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    tab.can_go_back = b;
                    tab.can_go_forward = f;
                }
            }
            push_ui_state(&app_c);
            Ok(())
        }));
        unsafe {
            let _ = wv.add_HistoryChanged(&handler, &mut token);
        }
    }

    // 6. DocumentTitleChanged
    {
        let host_c = Rc::clone(&host);
        let wv_c = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = DocumentTitleChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let mut t_raw = PWSTR::null();
            let title = unsafe {
                if wv_c.DocumentTitle(&mut t_raw).is_ok() {
                    take_pwstr(t_raw)
                } else {
                    String::new()
                }
            };
            {
                let mut st = app_c.state.borrow_mut();
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    if !title.trim().is_empty() {
                        tab.title = title.clone();
                        let u = tab.url.clone();
                        if !pages::is_internal_url(&u) {
                            if let Some(h) = st.storage.history.iter_mut().find(|h| h.url == u) {
                                h.title = title;
                            }
                        }
                    }
                }
            }
            app_c.update_window_title();
            push_ui_state(&app_c);
            Ok(())
        }));
        unsafe {
            let _ = wv.add_DocumentTitleChanged(&handler, &mut token);
        }
    }

    // 7. FaviconChanged (real site favicons on Chrome tabs!)
    if let Ok(wv15) = wv.cast::<ICoreWebView2_15>() {
        let host_c = Rc::clone(&host);
        let wv15_c = wv15.clone();
        let mut token = EventRegistrationToken::default();
        let handler = FaviconChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let mut f_raw = PWSTR::null();
            let fav = unsafe {
                if wv15_c.FaviconUri(&mut f_raw).is_ok() {
                    take_pwstr(f_raw)
                } else {
                    String::new()
                }
            };
            {
                let mut st = app_c.state.borrow_mut();
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    tab.favicon = fav;
                }
            }
            push_ui_state(&app_c);
            Ok(())
        }));
        unsafe {
            let _ = wv15.add_FaviconChanged(&handler, &mut token);
        }
    }

    // 8. Audio / Mute status changed
    if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
        let host_c = Rc::clone(&host);
        let wv8_c = wv8.clone();
        let mut token = EventRegistrationToken::default();
        let h_audio = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let mut playing = windows::Win32::Foundation::BOOL(0);
            unsafe {
                let _ = wv8_c.IsDocumentPlayingAudio(&mut playing);
            }
            if let Some(tab) = app_c.state.borrow_mut().tab_by_id_mut(tab_id) {
                tab.audible = playing.as_bool();
            }
            let minimized = unsafe {
                windows::Win32::UI::WindowsAndMessaging::IsIconic(app_c.hwnd.get()).as_bool()
            };
            sync_tabs_memory_target_level(&app_c, minimized);
            push_ui_state(&app_c);
            Ok(())
        }));
        unsafe {
            let _ = wv8.add_IsDocumentPlayingAudioChanged(&h_audio, &mut token);
        }

        let host_m = Rc::clone(&host);
        let wv8_m = wv8.clone();
        let mut token2 = EventRegistrationToken::default();
        let h_mute = IsMutedChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_m, tab_id)) = host_m.resolve() else { return Ok(()); };
            let mut muted = windows::Win32::Foundation::BOOL(0);
            unsafe {
                let _ = wv8_m.IsMuted(&mut muted);
            }
            if let Some(tab) = app_m.state.borrow_mut().tab_by_id_mut(tab_id) {
                tab.muted = muted.as_bool();
            }
            push_ui_state(&app_m);
            Ok(())
        }));
        unsafe {
            let _ = wv8.add_IsMutedChanged(&h_mute, &mut token2);
        }
    }

    // 9. GotFocus -> track active pane in Split View + hide transient popups!
    {
        let host_c = Rc::clone(&host);
        let mut token = EventRegistrationToken::default();
        let handler = FocusChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            app_c.hide_popup();
            let (pane_changed, was_suspended) = {
                let mut st = app_c.state.borrow_mut();
                let new_pane = if st.right_tab_id == Some(tab_id) {
                    ActivePane::Right
                } else if st.left_tab_id == Some(tab_id) {
                    ActivePane::Left
                } else {
                    st.active_pane
                };
                let mut susp = false;
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    tab.last_active_ms = now_millis();
                    susp = tab.suspended;
                }
                let changed = st.active_pane != new_pane;
                st.active_pane = new_pane;
                (changed, susp)
            };
            if was_suspended {
                resume_tab_if_suspended(&app_c, tab_id);
            }
            if pane_changed || was_suspended {
                app_c.layout_webviews();
                app_c.update_window_title();
                push_ui_state(&app_c);
            }
            Ok(())
        }));
        unsafe {
            let _ = ctrl.add_GotFocus(&handler, &mut token);
        }
    }

    // 10. ZoomFactorChanged (also persists Ctrl+Wheel / pinch zoom per-host!)
    {
        let host_c = Rc::clone(&host);
        let ctrl_c = ctrl.clone();
        let mut token = EventRegistrationToken::default();
        let handler = ZoomFactorChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let mut z = 1.0f64;
            unsafe {
                let _ = ctrl_c.ZoomFactor(&mut z);
            }
            let rounded = ((z.clamp(0.25, 3.0)) * 100.0).round() / 100.0;
            {
                let mut st = app_c.state.borrow_mut();
                let mut save_host: Option<String> = None;
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    let user_changed = (tab.zoom - rounded).abs() > 0.005;
                    tab.zoom = rounded;
                    if user_changed && !pages::is_internal_url(&tab.url) {
                        save_host = adblock::extract_host(&tab.url);
                    }
                }
                if let Some(host) = save_host {
                    if !st.storage.incognito {
                        if (rounded - 1.0).abs() < 0.01 {
                            st.storage.settings.site_zooms.remove(&host);
                        } else {
                            st.storage.settings.site_zooms.insert(host, rounded);
                        }
                        st.storage.save_settings();
                    }
                }
            }
            push_ui_state(&app_c);
            Ok(())
        }));
        unsafe {
            let _ = ctrl.add_ZoomFactorChanged(&handler, &mut token);
        }
    }

    // 11. HTML5 Video Fullscreen support (e.g. YouTube fullscreen; only for visible tabs!)
    {
        let host_c = Rc::clone(&host);
        let wv_c = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let (is_visible, currently_fs, was_html5_fs) = {
                let st = app_c.state.borrow();
                (
                    st.left_tab_id == Some(tab_id) || st.right_tab_id == Some(tab_id),
                    st.fullscreen,
                    st.html5_fullscreen,
                )
            };
            if !is_visible {
                return Ok(());
            }
            let mut fs = windows::Win32::Foundation::BOOL(0);
            unsafe {
                let _ = wv_c.ContainsFullScreenElement(&mut fs);
            }
            if fs.as_bool() && !currently_fs {
                app_c.state.borrow_mut().html5_fullscreen = true;
                app_c.toggle_fullscreen();
            } else if !fs.as_bool() && currently_fs && was_html5_fs {
                app_c.toggle_fullscreen();
            }
            Ok(())
        }));
        unsafe {
            let _ = wv.add_ContainsFullScreenElementChanged(&handler, &mut token);
        }
    }

    // 12. Smart Popup Blocker + New Window -> New Tab!
    {
        let host_c = Rc::clone(&host);
        let mut token = EventRegistrationToken::default();
        let handler = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let Some(args) = args else { return Ok(()) };
            let mut uri_raw = PWSTR::null();
            let mut user_init = windows::Win32::Foundation::BOOL(0);
            unsafe {
                let _ = args.Uri(&mut uri_raw);
                let _ = args.IsUserInitiated(&mut user_init);
                let _ = args.SetHandled(true);
            }
            let uri = take_pwstr(uri_raw);

            let allow = {
                let st = app_c.state.borrow();
                if user_init.as_bool() || !st.storage.settings.popup_blocker_enabled {
                    true
                } else {
                    let host = st
                        .tab_by_id(tab_id)
                        .and_then(|t| adblock::extract_host(&t.url))
                        .unwrap_or_default();
                    adblock::is_host_whitelisted(&host, &st.storage.settings.popup_whitelist)
                }
            };

            if allow {
                // Support empty-URI / about:blank popups (e.g. `window.open('', '_blank')` +
                // `document.write()` or `<form target="_blank" method="POST">` in Korean payment/auth flows!)
                let effective_uri = if uri.is_empty() {
                    "about:blank".to_string()
                } else {
                    uri.clone()
                };
                let app_redir = {
                    let st = app_c.state.borrow();
                    if st.app_mode && !uri.is_empty() && !uri.eq_ignore_ascii_case("about:blank") {
                        let cur_host = st
                            .tab_by_id(tab_id)
                            .and_then(|t| adblock::extract_host(&t.url))
                            .unwrap_or_default();
                        let next_host = adblock::extract_host(&uri).unwrap_or_default();
                        Some(cur_host.is_empty() || next_host.eq_ignore_ascii_case(&cur_host))
                    } else {
                        None
                    }
                };
                match app_redir {
                    Some(true) => navigate_tab(&app_c, tab_id, &effective_uri),
                    Some(false) => open_url_in_normal_browser(&app_c, &effective_uri),
                    None => {
                        if let Ok(deferral) = unsafe { args.GetDeferral() } {
                            let normalized_url = pages::to_display_url(&effective_uri);
                            let new_id = {
                                let mut st = app_c.state.borrow_mut();
                                let id = st.alloc_tab(normalized_url, String::new(), false);
                                if let Some(t) = st.tab_by_id_mut(id) {
                                    t.opener_tab_id = Some(tab_id);
                                }
                                if st.right_tab_id.is_some() && st.active_pane == ActivePane::Right {
                                    st.right_tab_id = Some(id);
                                } else {
                                    st.left_tab_id = Some(id);
                                    st.active_pane = ActivePane::Left;
                                }
                                st.save_session();
                                id
                            };
                            ensure_tab_webview_with_popup(
                                &app_c,
                                new_id,
                                Some((args.clone(), deferral)),
                            );
                            app_c.layout_webviews();
                            app_c.update_window_title();
                            push_ui_state(&app_c);
                        } else if !uri.is_empty() {
                            create_tab(&app_c, &uri, "", false, true, false);
                        }
                    }
                }
            } else if !uri.is_empty() {
                {
                    let mut st = app_c.state.borrow_mut();
                    if let Some(tab) = st.tab_by_id_mut(tab_id) {
                        if !tab.blocked_popups.contains(&uri) && tab.blocked_popups.len() < 20 {
                            tab.blocked_popups.push(uri);
                        }
                    }
                    st.set_toast("팝업이 차단되었습니다 (주소창 방패 아이콘에서 허용 가능)", "warn");
                }
                push_ui_state(&app_c);
            }
            Ok(())
        }));
        unsafe {
            let _ = wv.add_NewWindowRequested(&handler, &mut token);
        }
    }

            // 13. Custom Download Manager (supports custom download folder + ask-where-to-save deferral)
    if let Ok(wv4) = wv.cast::<ICoreWebView2_4>() {
        let host_c = Rc::clone(&host);
        let wv_dl = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            let Some((app_c, _tab_id)) = host_c.resolve() else { return Ok(()); };
            let Some(args) = args else { return Ok(()) };
            unsafe {
                let _ = args.SetHandled(true);
            }
            let (custom_dir, ask_loc) = {
                let st = app_c.state.borrow();
                (
                    st.storage.settings.download_dir.clone(),
                    st.storage.settings.ask_download_location,
                )
            };
            let mut path_raw = PWSTR::null();
            unsafe {
                let _ = args.ResultFilePath(&mut path_raw);
            }
            let default_full = take_pwstr(path_raw);
            let default_name = std::path::Path::new(&default_full)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "download".to_string());

            if ask_loc {
                if let Ok(deferral) = unsafe { args.GetDeferral() } {
                    app_c.post_deferred(DeferredAction::PromptDownloadSaveAs {
                        args: args.clone(),
                        deferral,
                        initial_dir: custom_dir,
                        default_name,
                    });
                    return Ok(());
                }
            } else if !custom_dir.is_empty() {
                let dir_path = std::path::Path::new(&custom_dir);
                if !dir_path.is_dir() {
                    let _ = std::fs::create_dir_all(dir_path);
                }
                if dir_path.is_dir() {
                    let target = unique_download_path(dir_path, &default_name);
                    let target_w = to_wide(&target.to_string_lossy());
                    unsafe {
                        let _ = args.SetResultFilePath(PCWSTR(target_w.as_ptr()));
                    }
                }
            }

            register_download_operation(&app_c, &args, Some(wv_dl.clone()));
            Ok(())
        }));
        unsafe {
            let _ = wv4.add_DownloadStarting(&handler, &mut token);
        }
    }

    // 13b. Strictly suppress WebView2's built-in Default Download Dialog unless the user
    //      explicitly clicked CrBrowser's "유지 확인" button for a dangerous-file prompt.
    if let Ok(wv9) = wv.cast::<ICoreWebView2_9>() {
        let host_c = Rc::clone(&host);
        let wv9_c = wv9.clone();
        let mut token = EventRegistrationToken::default();
        let handler = IsDefaultDownloadDialogOpenChangedEventHandler::create(Box::new(
            move |_, _| {
                let Some((app_c, _)) = host_c.resolve() else {
                    return Ok(());
                };
                let mut open = windows::Win32::Foundation::BOOL(0);
                if unsafe { wv9_c.IsDefaultDownloadDialogOpen(&mut open) }.is_ok() {
                    if open.as_bool() {
                        if !app_c.allow_native_dl_dialog.get() {
                            unsafe {
                                let _ = wv9_c.CloseDefaultDownloadDialog();
                            }
                        }
                    } else {
                        app_c.allow_native_dl_dialog.set(false);
                    }
                }
                Ok(())
            },
        ));
        unsafe {
            let _ = wv9.add_IsDefaultDownloadDialogOpenChanged(&handler, &mut token);
        }
    }

    // 14. Clean Chrome-style Context Menu (strips Edge clutter, eliminates duplicates,
    //     places Link/Search at natural top positions, groups CrBrowser tools in a neat submenu!)
    if let Ok(wv11) = wv.cast::<ICoreWebView2_11>() {
        let host_c = Rc::clone(&host);
        let mut token = EventRegistrationToken::default();
        let handler = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let Some(args) = args else { return Ok(()) };
            let Some(env) = app_c.env.borrow().clone() else {
                return Ok(());
            };
            let Ok(env9) = env.cast::<ICoreWebView2Environment9>() else {
                return Ok(());
            };
            let Ok(items) = (unsafe { args.MenuItems() }) else {
                return Ok(());
            };
            let Ok(target) = (unsafe { args.ContextMenuTarget() }) else {
                return Ok(());
            };

            // 1. Strip Edge-specific clutter & duplicate items so the menu stays crisp & clean
            const STRIP_NAMES: &[&str] = &[
                "share",
                "webcapture",
                "webselect",
                "readaloud",
                "searchwebfor",
                "createqrcode",
                "openlinkinnewtab",
                "openlinkinnewwindow",
                "openlinkinprivatewindow",
                "collections",
                "addtocollections",
                "minimenu",
                "sidebarsearch",
                "visualsearch",
                "magnifyimage",
                "editimage",
                "smartactions",
                "sendtodevice",
                "define",
                "more",
                "emoji",
                "writingassistance",
            ];
            unsafe {
                let mut count = 0u32;
                let _ = items.Count(&mut count);
                let mut i = count;
                while i > 0 {
                    i -= 1;
                    if let Ok(it) = items.GetValueAtIndex(i) {
                        let mut name_raw = PWSTR::null();
                        let name = if it.Name(&mut name_raw).is_ok() {
                            take_pwstr(name_raw).to_lowercase()
                        } else {
                            String::new()
                        };
                        if STRIP_NAMES.iter().any(|bad| name == *bad || name.contains(bad)) {
                            let _ = items.RemoveValueAtIndex(i);
                        }
                    }
                }
                // Collapse duplicate/leading/trailing separators
                let mut prev_sep = true;
                let mut idx = 0u32;
                loop {
                    let mut cnt = 0u32;
                    let _ = items.Count(&mut cnt);
                    if idx >= cnt {
                        break;
                    }
                    let is_sep = items
                        .GetValueAtIndex(idx)
                        .ok()
                        .and_then(|it| {
                            let mut k = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND;
                            it.Kind(&mut k).ok().map(|_| k == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)
                        })
                        .unwrap_or(false);
                    if is_sep && prev_sep {
                        let _ = items.RemoveValueAtIndex(idx);
                        continue;
                    }
                    prev_sep = is_sep;
                    idx += 1;
                }
                let mut cnt = 0u32;
                let _ = items.Count(&mut cnt);
                if cnt > 0 {
                    let last_sep = items
                        .GetValueAtIndex(cnt - 1)
                        .ok()
                        .and_then(|it| {
                            let mut k = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND;
                            it.Kind(&mut k).ok().map(|_| k == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)
                        })
                        .unwrap_or(false);
                    if last_sep {
                        let _ = items.RemoveValueAtIndex(cnt - 1);
                    }
                }
            }

            let mut has_link = windows::Win32::Foundation::BOOL(0);
            let mut has_sel = windows::Win32::Foundation::BOOL(0);
            let mut link_raw = PWSTR::null();
            let mut sel_raw = PWSTR::null();
            unsafe {
                let _ = target.HasLinkUri(&mut has_link);
                let _ = target.HasSelection(&mut has_sel);
                if has_link.as_bool() {
                    let _ = target.LinkUri(&mut link_raw);
                }
                if has_sel.as_bool() {
                    let _ = target.SelectionText(&mut sel_raw);
                }
            }
            let link_uri = take_pwstr(link_raw);
            let sel_text = take_pwstr(sel_raw);

            let make_cmd = |label: &str, cb: Box<dyn FnMut()>| {
                let lbl_w = to_wide(label);
                let item = unsafe {
                    env9.CreateContextMenuItem(
                        PCWSTR(lbl_w.as_ptr()),
                        None,
                        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
                    )
                }
                .ok()?;
                let mut cb = cb;
                let mut t = EventRegistrationToken::default();
                let h = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                    cb();
                    Ok(())
                }));
                unsafe {
                    let _ = item.add_CustomItemSelected(&h, &mut t);
                }
                Some(item)
            };

            let make_sep = || unsafe {
                env9.CreateContextMenuItem(
                    w!(""),
                    None,
                    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR,
                )
                .ok()
            };

            // 2. Insert contextual Link & Selection actions at the TOP (like Chrome)
            let mut top_idx: u32 = 0;
            let mut added_top = false;
            if has_link.as_bool() && !link_uri.is_empty() {
                let app_l1 = Rc::clone(&app_c);
                let u1 = link_uri.clone();
                if let Some(it) = make_cmd("새 탭에서 링크 열기", Box::new(move || {
                    create_tab(&app_l1, &u1, "", false, true, false);
                })) {
                    unsafe { let _ = items.InsertValueAtIndex(top_idx, &it); }
                    top_idx += 1;
                    added_top = true;
                }
                let app_l2 = Rc::clone(&app_c);
                let u2 = link_uri.clone();
                if let Some(it) = make_cmd("분할 화면에서 링크 열기", Box::new(move || {
                    create_tab(&app_l2, &u2, "", false, true, true);
                })) {
                    unsafe { let _ = items.InsertValueAtIndex(top_idx, &it); }
                    top_idx += 1;
                    added_top = true;
                }
            }

            if has_sel.as_bool() && !sel_text.trim().is_empty() {
                let app_s = Rc::clone(&app_c);
                let q = sel_text.trim().to_string();
                let preview: String = q.chars().take(18).collect();
                let ellipsis = if q.chars().count() > 18 { "…" } else { "" };
                let engine_name = app_c
                    .state
                    .borrow()
                    .storage
                    .settings
                    .search_engine_display()
                    .to_string();
                if let Some(it) = make_cmd(
                    &format!("{engine_name}에서 \"{preview}{ellipsis}\" 검색"),
                    Box::new(move || {
                        let url = app_s.state.borrow().storage.settings.search_url_for(&q);
                        create_tab(&app_s, &url, "", false, true, false);
                    }),
                ) {
                    unsafe { let _ = items.InsertValueAtIndex(top_idx, &it); }
                    top_idx += 1;
                    added_top = true;
                }
            }

            if added_top {
                if let Some(sep) = make_sep() {
                    unsafe { let _ = items.InsertValueAtIndex(top_idx, &sep); }
                }
            }

            // 3. Group all CrBrowser power tools neatly inside ONE submenu!
            if let Ok(sub) = unsafe {
                env9.CreateContextMenuItem(
                    w!("CrBrowser 도구"),
                    None,
                    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU,
                )
            } {
                if let Ok(children) = unsafe { sub.Children() } {
                    let push_sub = |label: &str, cb: Box<dyn FnMut()>| {
                        if let Some(it) = make_cmd(label, cb) {
                            unsafe {
                                let mut c = 0u32;
                                let _ = children.Count(&mut c);
                                let _ = children.InsertValueAtIndex(c, &it);
                            }
                        }
                    };
                    let app_tr = Rc::clone(&app_c);
                    push_sub("현재 페이지 한글로 번역 (새 탭)", Box::new(move || {
                        translate_tab(&app_tr, tab_id);
                    }));
                    let app_rc = Rc::clone(&app_c);
                    push_sub("우클릭 · 드래그 방지 해제", Box::new(move || {
                        unlock_right_click(&app_rc, tab_id);
                    }));
                    let app_pk = Rc::clone(&app_c);
                    push_sub("이 요소 숨기기 (광고 선택기)", Box::new(move || {
                        start_element_picker(&app_pk, tab_id);
                    }));
                    let app_pip = Rc::clone(&app_c);
                    push_sub("영상 PiP 모드 (화면 속 화면)", Box::new(move || {
                        trigger_pip(&app_pip, tab_id);
                    }));
                    let app_mob = Rc::clone(&app_c);
                    push_sub("모바일 뷰 전환 / 해제", Box::new(move || {
                        toggle_mobile_view(&app_mob, tab_id);
                    }));
                    let app_rd = Rc::clone(&app_c);
                    push_sub("읽기 모드 (Reader Mode)", Box::new(move || {
                        toggle_reader_mode(&app_rd, tab_id);
                    }));
                    let app_tr = Rc::clone(&app_c);
                    push_sub("현재 페이지 전체 번역 (토글)", Box::new(move || {
                        toggle_page_translate(&app_tr, tab_id);
                    }));
                    let app_tts = Rc::clone(&app_c);
                    push_sub("페이지 음성으로 듣기 (TTS)", Box::new(move || {
                        toggle_tts_reader(&app_tts, tab_id);
                    }));
                    let app_clip = Rc::clone(&app_c);
                    push_sub("스크랩북에 저장 (Web Clipper)", Box::new(move || {
                        start_clip_current_page(&app_clip, tab_id, String::new());
                    }));
                    if let Some(sep) = make_sep() {
                        unsafe {
                            let mut c = 0u32;
                            let _ = children.Count(&mut c);
                            let _ = children.InsertValueAtIndex(c, &sep);
                        }
                    }
                    let app_pdf = Rc::clone(&app_c);
                    push_sub("현재 페이지 PDF로 저장", Box::new(move || {
                        request_save_page_pdf(&app_pdf, tab_id);
                    }));
                    let app_sc1 = Rc::clone(&app_c);
                    push_sub("현재 화면 스크린샷 저장", Box::new(move || {
                        capture_tab_screenshot(&app_sc1, tab_id, false);
                    }));
                    let app_sc2 = Rc::clone(&app_c);
                    push_sub("전체 페이지 스크린샷 저장", Box::new(move || {
                        capture_tab_screenshot(&app_sc2, tab_id, true);
                    }));

                    unsafe {
                        let mut cnt = 0u32;
                        let _ = items.Count(&mut cnt);
                        // Insert right before "Inspect" if present, else at end
                        let insert_at = if cnt >= 1 { cnt - 1 } else { cnt };
                        if let Some(sep) = make_sep() {
                            let _ = items.InsertValueAtIndex(insert_at, &sep);
                            let _ = items.InsertValueAtIndex(insert_at + 1, &sub);
                        } else {
                            let _ = items.InsertValueAtIndex(insert_at, &sub);
                        }
                    }
                }
            }

            Ok(())
        }));
        unsafe {
            let _ = wv11.add_ContextMenuRequested(&handler, &mut token);
        }
    }

    // 15. Internal page WebMessage bridge + safe inline-translate bridge for content pages
    {
        let host_c = Rc::clone(&host);
        let mut token = EventRegistrationToken::default();
        let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let Some(args) = args else { return Ok(()) };
            let mut src_raw = PWSTR::null();
            let src = unsafe {
                if args.Source(&mut src_raw).is_ok() {
                    take_pwstr(src_raw)
                } else {
                    String::new()
                }
            };
            let mut msg_raw = PWSTR::null();
            let json_str = unsafe {
                if args.WebMessageAsJson(&mut msg_raw).is_ok() {
                    take_pwstr(msg_raw)
                } else {
                    return Ok(());
                }
            };
            if let Ok(v) = serde_json::from_str::<Value>(&json_str) {
                let tab_is_internal = app_c
                    .state
                    .borrow()
                    .tab_by_id(tab_id)
                    .map(|t| pages::is_internal_url(&t.url))
                    .unwrap_or(false);
                let token_ok = v["__cr_token"].as_str() == Some(internal_bridge_token());
                let src_is_data_html = src
                    .get(..14)
                    .is_some_and(|p| p.eq_ignore_ascii_case("data:text/html"));
                let src_ok = src.eq_ignore_ascii_case("about:blank")
                    || src_is_data_html
                    || pages::is_internal_url(&src);
                if tab_is_internal && src_ok && token_ok {
                    handle_internal_page_message(&app_c, tab_id, &json_str);
                } else {
                    match v["__cr_ext"].as_str() {
                        Some("pip_result") => {
                            let status = v["status"].as_str().unwrap_or("");
                            if status == "NO_VIDEO" {
                                app_c.state.borrow_mut().set_toast("재생 중인 영상을 찾지 못했습니다", "warn");
                            } else if status == "ENTERED" {
                                app_c.state.borrow_mut().set_toast("영상 PiP 모드가 시작되었습니다", "success");
                            } else if status == "EXITED" {
                                app_c.state.borrow_mut().set_toast("영상 PiP 모드가 종료되었습니다", "info");
                            } else if status.starts_with("ERR:") {
                                app_c.state.borrow_mut().set_toast("이 영상은 PiP 모드를 지원하지 않습니다", "warn");
                            }
                            push_ui_state(&app_c);
                        }
                        Some("find_count") => {
                            let cur = v["current"].as_u64().unwrap_or(0) as usize;
                            let tot = v["total"].as_u64().unwrap_or(0) as usize;
                            let is_focused = app_c.state.borrow().focused_tab_id() == Some(tab_id);
                            if is_focused {
                                {
                                    let mut st = app_c.state.borrow_mut();
                                    st.find_current = cur;
                                    st.find_total = tot;
                                }
                                push_ui_state(&app_c);
                            }
                        }
                        Some("inline_translate")
                            if app_c.state.borrow().storage.settings.ext_inline_translate =>
                        {
                            if let (Some(req_id), Some(text)) =
                                (v["req_id"].as_u64(), v["text"].as_str())
                            {
                                let t = text.trim();
                                if !t.is_empty() && t.chars().count() <= 600 {
                                    extensions::spawn_inline_translate(
                                        app_c.hwnd.get(),
                                        crate::window::WM_APP_TRANSLATE_RESULT,
                                        tab_id,
                                        req_id,
                                        t.to_string(),
                                    );
                                }
                            }
                        }
                        Some("page_translate_batch") => {
                            if let (Some(req_id), Some(arr)) =
                                (v["req_id"].as_u64(), v["items"].as_array())
                            {
                                let items: Vec<String> = arr
                                    .iter()
                                    .filter_map(|x| x.as_str())
                                    .take(20)
                                    .map(|s| s.chars().take(500).collect())
                                    .collect();
                                if !items.is_empty() {
                                    extensions::spawn_batch_translate(
                                        app_c.hwnd.get(),
                                        crate::window::WM_APP_TRANSLATE_BATCH_RESULT,
                                        tab_id,
                                        req_id,
                                        items,
                                    );
                                }
                            }
                        }
                        Some("toggle_tts_from_page") => {
                            toggle_tts_reader(&app_c, tab_id);
                        }
                        Some("adblock_pick_rule") => {
                            // Only accept Element Picker rules from tabs where the user explicitly started the picker
                            if !app_c.picker_active_tabs.borrow_mut().remove(&tab_id) {
                                return Ok(());
                            }
                            let trusted_host = app_c
                                .state
                                .borrow()
                                .tab_by_id(tab_id)
                                .and_then(|t| adblock::extract_host(&t.url))
                                .unwrap_or_default();
                            let host = adblock::normalize_domain(&trusted_host);
                            let sel = v["selector"].as_str().unwrap_or("").trim();
                            if !host.is_empty()
                                && host.contains('.')
                                && adblock::is_valid_standard_css_selector(sel)
                            {
                                let rule = format!("{host}##{sel}");
                                {
                                    let mut st = app_c.state.borrow_mut();
                                    if !st
                                        .storage
                                        .settings
                                        .adblock_custom_cosmetic
                                        .iter()
                                        .any(|r| r == &rule)
                                    {
                                        st.storage.settings.adblock_custom_cosmetic.push(rule);
                                        st.storage.save_settings();
                                    }
                                    st.set_toast(format!("요소 숨김 규칙 저장됨 ({host})"), "success");
                                }
                                push_ui_state(&app_c);
                                broadcast_internal_pages(&app_c);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = wv.add_WebMessageReceived(&handler, &mut token);
        }
    }

    // 15a. Site Permission Manager (Notification auto-block + per-site allow/deny rules!)
    {
        let host_c = Rc::clone(&host);
        let mut token = EventRegistrationToken::default();
        let handler = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            let Some((app_c, _tab_id)) = host_c.resolve() else { return Ok(()); };
            let Some(args) = args else { return Ok(()) };
            let mut uri_raw = PWSTR::null();
            let mut kind = COREWEBVIEW2_PERMISSION_KIND(0);
            unsafe {
                let _ = args.Uri(&mut uri_raw);
                let _ = args.PermissionKind(&mut kind);
            }
            let uri = if uri_raw.is_null() {
                String::new()
            } else {
                take_pwstr(uri_raw)
            };
            let host = adblock::extract_host(&uri).unwrap_or_default().to_ascii_lowercase();
            let perm_key = match kind {
                COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => Some("notifications"),
                COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => Some("geolocation"),
                COREWEBVIEW2_PERMISSION_KIND_CAMERA => Some("camera"),
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => Some("microphone"),
                COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => Some("clipboard"),
                _ => None,
            };
            let Some(pk) = perm_key else {
                return Ok(());
            };
            let decision: Option<&'static str> = {
                let st = app_c.state.borrow();
                let explicit = st
                    .storage
                    .settings
                    .site_permissions
                    .get(&host)
                    .and_then(|m| m.get(pk))
                    .map(|s| s.as_str());
                match explicit {
                    Some("allow") => Some("allow"),
                    Some("deny") => Some("deny"),
                    _ if pk == "notifications"
                        && st.storage.settings.block_notifications_by_default =>
                    {
                        Some("deny_auto_notif")
                    }
                    _ => None,
                }
            };
            match decision {
                Some("allow") => unsafe {
                    let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                },
                Some("deny") => unsafe {
                    let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                },
                Some("deny_auto_notif") => {
                    unsafe {
                        let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                    }
                    if !host.is_empty() {
                        app_c
                            .state
                            .borrow_mut()
                            .set_toast(format!("알림 요청 자동 차단됨 ({host})"), "info");
                        push_ui_state(&app_c);
                    }
                }
                _ => {}
            }
            Ok(())
        }));
        unsafe {
            let _ = wv.add_PermissionRequested(&handler, &mut token);
        }
    }

    // 15b. WindowCloseRequested (allows website window.close() to close unpinned tabs cleanly,
    //      but NEVER lets a site close the very last tab and terminate the whole browser window!)
    {
        let host_c = Rc::clone(&host);
        let mut token = EventRegistrationToken::default();
        let handler = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let can_close = {
                let st = app_c.state.borrow();
                let is_pinned = st.tab_by_id(tab_id).map(|t| t.pinned).unwrap_or(false);
                !is_pinned && st.tabs.len() > 1
            };
            if can_close {
                close_tab(&app_c, tab_id);
            }
            Ok(())
        }));
        unsafe {
            let _ = wv.add_WindowCloseRequested(&handler, &mut token);
        }
    }

    // 15c. ProcessFailed (distinguish browser-process exit vs renderer crash vs transient GPU/subframe exits!)
    {
        let host_c = Rc::clone(&host);
        let wv_c = wv.clone();
        let mut token = EventRegistrationToken::default();
        let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let Some((app_c, tab_id)) = host_c.resolve() else { return Ok(()); };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
            if let Some(a) = args {
                unsafe {
                    let _ = a.ProcessFailedKind(&mut kind);
                }
            }
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                recover_from_browser_process_exit(&app_c);
                return Ok(());
            }
            if kind != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                && kind != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE
            {
                // Transient GPU / Utility / Subframe process restarts automatically without wiping the page
                return Ok(());
            }
            let (failed_url, auto_recreate) = {
                let now = now_millis();
                let mut st = app_c.state.borrow_mut();
                let mut can_recreate = false;
                let url = st
                    .tab_by_id_mut(tab_id)
                    .map(|t| {
                        t.loading = false;
                        t.renderer_unresponsive = true;
                        t.pending_internal_load = false;
                        t.internal_page_ready = false;
                        if now.saturating_sub(t.last_crash_recovery_ms) >= 15_000 {
                            t.last_crash_recovery_ms = now;
                            can_recreate = true;
                        } else if !pages::is_internal_url(&t.url) {
                            t.pending_error_html = true;
                        }
                        t.url.clone()
                    })
                    .unwrap_or_default();
                if can_recreate {
                    st.set_toast("응답 없는 탭을 자동으로 복구했습니다", "warn");
                } else {
                    st.set_toast("탭 렌더링 프로세스가 예기치 않게 종료되었습니다", "warn");
                }
                (url, can_recreate)
            };
            if auto_recreate {
                recreate_tab_webview(&app_c, tab_id);
                return Ok(());
            }
            if pages::is_internal_url(&failed_url) {
                load_internal_page(&app_c, tab_id, &wv_c, &failed_url);
            } else {
                let html = pages::error_page_html(
                    &failed_url,
                    "TAB_CRASHED",
                    "이 탭의 렌더링 프로세스가 예기치 않게 종료되었습니다. 아래 버튼을 눌러 새로고침해 주세요.",
                );
                let html_w = to_wide(&html);
                unsafe {
                    let _ = wv_c.NavigateToString(PCWSTR(html_w.as_ptr()));
                }
            }
            push_ui_state(&app_c);
            Ok(())
        }));
        unsafe {
            let _ = wv.add_ProcessFailed(&handler, &mut token);
        }
    }

    // 16. Global keyboard shortcuts inside content webviews!
    attach_accelerator_handler_for_tab(ctrl, Rc::clone(&host));
}

fn attach_accelerator_handler(
    ctrl: &ICoreWebView2Controller,
    app: Rc<BrowserApp>,
    is_chrome_ui: bool,
) {
    let mut token = EventRegistrationToken::default();
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
        let mut vk: u32 = 0;
        unsafe {
            let _ = args.KeyEventKind(&mut kind);
            let _ = args.VirtualKey(&mut vk);
        }
        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
            && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
        {
            return Ok(());
        }

        let ctrl_down = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
        let shift_down = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
        let alt_down = unsafe { (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
        let mut phys = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
        let is_repeat = unsafe {
            args.PhysicalKeyStatus(&mut phys).is_ok() && phys.WasKeyDown.as_bool()
        };

        let handled = handle_shortcut(&app, vk, ctrl_down, shift_down, alt_down, is_chrome_ui, is_repeat);
        if handled {
            unsafe {
                let _ = args.SetHandled(true);
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = ctrl.add_AcceleratorKeyPressed(&handler, &mut token);
    }
}

fn attach_accelerator_handler_for_tab(ctrl: &ICoreWebView2Controller, host: Rc<TabHostRef>) {
    let mut token = EventRegistrationToken::default();
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        let Some((app, _tab_id)) = host.resolve() else {
            return Ok(());
        };
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
        let mut vk: u32 = 0;
        unsafe {
            let _ = args.KeyEventKind(&mut kind);
            let _ = args.VirtualKey(&mut vk);
        }
        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
            && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
        {
            return Ok(());
        }

        let ctrl_down = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
        let shift_down = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
        let alt_down = unsafe { (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
        let mut phys = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
        let is_repeat = unsafe {
            args.PhysicalKeyStatus(&mut phys).is_ok() && phys.WasKeyDown.as_bool()
        };

        let handled = handle_shortcut(&app, vk, ctrl_down, shift_down, alt_down, false, is_repeat);
        if handled {
            unsafe {
                let _ = args.SetHandled(true);
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = ctrl.add_AcceleratorKeyPressed(&handler, &mut token);
    }
}

fn handle_shortcut(
    app: &Rc<BrowserApp>,
    vk: u32,
    ctrl: bool,
    shift: bool,
    alt: bool,
    _is_chrome_ui: bool,
    is_repeat: bool,
) -> bool {
    const VK_TAB: u32 = 0x09;
    const VK_ESCAPE: u32 = 0x1B;
    const VK_LEFT: u32 = 0x25;
    const VK_RIGHT: u32 = 0x27;
    const VK_DELETE: u32 = 0x2E;
    const VK_F5: u32 = 0x74;
    const VK_F11: u32 = 0x7A;
    const VK_F12: u32 = 0x7B;
    const VK_OEM_PLUS: u32 = 0xBB;
    const VK_OEM_COMMA: u32 = 0xBC;
    const VK_OEM_MINUS: u32 = 0xBD;

    // Shift+Esc: Chrome-style Browser Task Manager (must precede plain Esc)
    if shift && !ctrl && !alt && vk == VK_ESCAPE {
        if !is_repeat {
            open_or_focus_internal(app, "crbrowser://tasks");
        }
        return true;
    }

    if vk == VK_ESCAPE && !shift && !ctrl && !alt {
        if app.state.borrow().popup_kind != PopupKind::None {
            app.hide_popup();
            return true;
        }
        if app.state.borrow().find_open {
            set_find_open(app, false);
            return true;
        }
        if app.state.borrow().fullscreen {
            app.toggle_fullscreen();
            return true;
        }
        return false;
    }

    if vk == VK_F11 && !ctrl && !alt {
        if !is_repeat {
            app.toggle_fullscreen();
        }
        return true;
    }
    if vk == VK_F12 && !ctrl && !alt {
        open_devtools(app);
        return true;
    }
    if vk == VK_F5 && !alt {
        if ctrl || shift {
            hard_reload_active(app);
        } else {
            reload_active(app);
        }
        return true;
    }

    // Alt shortcuts
    if alt && !ctrl && !shift {
        match vk {
            VK_LEFT => {
                go_back(app);
                return true;
            }
            VK_RIGHT => {
                go_forward(app);
                return true;
            }
            0x44 => {
                // Alt+D: focus omnibox
                focus_omnibox(app);
                return true;
            }
            0x53 => {
                // Alt+S: quick switch search engine
                cycle_search_engine(app);
                return true;
            }
            0x54 => {
                // Alt+T: toggle always on top
                app.toggle_always_on_top();
                return true;
            }
            0x4E => {
                // Alt+N: toggle side panel (notes & bookmarks)
                if !is_repeat {
                    open_side_panel(app, "notes");
                }
                return true;
            }
            _ => {}
        }
    }

    // Ctrl+Shift shortcuts
    if ctrl && shift && !alt {
        match vk {
            0x54 => {
                // Ctrl+Shift+T: reopen closed tab
                if !is_repeat {
                    reopen_closed_tab(app);
                }
                return true;
            }
            0x4E => {
                // Ctrl+Shift+N: incognito window
                if !is_repeat {
                    app.spawn_new_window(true, None);
                }
                return true;
            }
            0x42 => {
                // Ctrl+Shift+B: toggle bookmark bar
                toggle_bookmark_bar(app);
                return true;
            }
            0x4D => {
                // Ctrl+Shift+M: mute/unmute all tabs
                toggle_mute_all(app);
                return true;
            }
            0x46 => {
                // Ctrl+Shift+F: search selected text
                search_selected_text(app);
                return true;
            }
            0x53 => {
                // Ctrl+Shift+S: toggle split view
                toggle_split_view(app);
                return true;
            }
            0x4F => {
                // Ctrl+Shift+O: bookmarks manager
                open_or_focus_internal(app, "crbrowser://bookmarks");
                return true;
            }
            0x52 => {
                // Ctrl+Shift+R: true hard reload ignoring HTTP cache
                hard_reload_active(app);
                return true;
            }
            VK_TAB => {
                switch_tab_relative(app, -1);
                return true;
            }
            0x21 => {
                // Ctrl+Shift+PageUp: move active tab left/up
                let fid = app.state.borrow().focused_tab_id();
                if let Some(id) = fid {
                    if app.state.borrow_mut().move_tab_step(id, -1) {
                        app.state.borrow().save_session();
                        push_ui_state(app);
                    }
                }
                return true;
            }
            0x22 => {
                // Ctrl+Shift+PageDown: move active tab right/down
                let fid = app.state.borrow().focused_tab_id();
                if let Some(id) = fid {
                    if app.state.borrow_mut().move_tab_step(id, 1) {
                        app.state.borrow().save_session();
                        push_ui_state(app);
                    }
                }
                return true;
            }
            VK_DELETE => {
                open_or_focus_internal(app, "crbrowser://settings");
                return true;
            }
            _ => {}
        }
    }

    // Ctrl shortcuts
    if ctrl && !shift && !alt {
        match vk {
            0xBF => {
                // Ctrl+/: keyboard shortcuts cheatsheet
                if !is_repeat {
                    open_shortcuts_popup(app);
                }
                return true;
            }
            0x54 => {
                // Ctrl+T: new tab
                if !is_repeat {
                    create_tab(app, "crbrowser://newtab", "새 탭", false, true, false);
                    focus_omnibox(app);
                }
                return true;
            }
            0x57 => {
                // Ctrl+W: close active tab
                if !is_repeat {
                    let focused = app.state.borrow().focused_tab_id();
                    if let Some(id) = focused {
                        close_tab(app, id);
                    }
                }
                return true;
            }
            0x4E => {
                // Ctrl+N: new window
                if !is_repeat {
                    app.spawn_new_window(false, None);
                }
                return true;
            }
            0x4C => {
                // Ctrl+L: focus omnibox
                focus_omnibox(app);
                return true;
            }
            0x46 => {
                // Ctrl+F: find in page (let crbrowser://code handle Ctrl+F for its editor find bar!)
                let in_code = app
                    .state
                    .borrow()
                    .focused_tab()
                    .map(|t| t.url.contains("crbrowser://code"))
                    .unwrap_or(false);
                if in_code {
                    return false;
                }
                set_find_open(app, true);
                return true;
            }
            0x52 => {
                // Ctrl+R: reload
                reload_active(app);
                return true;
            }
            0x4B => {
                // Ctrl+K: unified command & tab quick palette
                if !is_repeat {
                    open_command_palette(app);
                }
                return true;
            }
            0x48 => {
                // Ctrl+H: history (let crbrowser://code handle Ctrl+H for Find & Replace!)
                let in_code = app
                    .state
                    .borrow()
                    .focused_tab()
                    .map(|t| t.url.contains("crbrowser://code"))
                    .unwrap_or(false);
                if in_code {
                    return false;
                }
                open_or_focus_internal(app, "crbrowser://history");
                return true;
            }
            0x4A => {
                // Ctrl+J: downloads
                open_or_focus_internal(app, "crbrowser://downloads");
                return true;
            }
            0x44 => {
                // Ctrl+D: toggle bookmark
                toggle_current_bookmark(app);
                return true;
            }
            0x50 => {
                // Ctrl+P: print
                print_active(app);
                return true;
            }
            0x4D => {
                // Ctrl+M: manual memory optimization
                optimize_memory_now(app);
                return true;
            }
            VK_OEM_COMMA => {
                // Ctrl+,: settings
                open_or_focus_internal(app, "crbrowser://settings");
                return true;
            }
            VK_TAB => {
                switch_tab_relative(app, 1);
                return true;
            }
            0x30 => {
                // Ctrl+0: zoom reset
                set_zoom(app, 1.0);
                return true;
            }
            VK_OEM_PLUS => {
                adjust_zoom(app, 0.1);
                return true;
            }
            VK_OEM_MINUS => {
                adjust_zoom(app, -0.1);
                return true;
            }
            0x31..=0x39 => {
                let idx = (vk - 0x31) as usize;
                let target_id = {
                    let st = app.state.borrow();
                    if idx == 8 {
                        st.tabs.last().map(|t| t.id)
                    } else {
                        st.tabs.get(idx).map(|t| t.id)
                    }
                };
                if let Some(id) = target_id {
                    activate_tab(app, id);
                }
                return true;
            }
            _ => {}
        }
    }

    false
}

/// Coalesced UI state push: sends immediately when idle (0ms latency on clicks),
/// and coalesces rapid bursts (e.g. 130 blocked ads / rapid page load events) into 24ms ticks.
pub fn push_ui_state(app: &BrowserApp) {
    let now = now_millis();
    if !app.ui_push_pending.get() && now.saturating_sub(app.ui_last_push_ms.get()) >= 24 {
        flush_ui_state_now(app);
    } else if !app.ui_push_pending.get() {
        app.ui_push_pending.set(true);
        let hwnd = app.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                    hwnd,
                    crate::window::TIMER_UI_PUSH,
                    24,
                    None,
                );
            }
        }
    }
}

pub fn flush_ui_state_now(app: &BrowserApp) {
    let chrome_opt = app.chrome_wv.borrow().clone();
    let vtabs_opt = app.vtabs_wv.borrow().clone();
    if chrome_opt.is_none() && vtabs_opt.is_none() {
        return;
    }
    app.ui_last_push_ms.set(now_millis());
    let include_bookmarks = {
        let st = app.state.borrow();
        if !st.storage.settings.show_bookmark_bar {
            app.last_chrome_bm_sig.set(0);
            false
        } else {
            let fp = crate::state::bookmarks_fingerprint(&st.storage.bookmarks);
            if app.last_chrome_bm_sig.get() != fp {
                app.last_chrome_bm_sig.set(fp);
                true
            } else {
                false
            }
        }
    };
    let chrome_snapshot = app.state.borrow().chrome_ui_snapshot(include_bookmarks);
    if let Ok(json_str) = serde_json::to_string(&json!({
        "type": "state",
        "data": chrome_snapshot,
    })) {
        let w = to_wide(&json_str);
        if let Some(wv) = chrome_opt {
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
            }
        }
        if let Some(vwv) = vtabs_opt {
            unsafe {
                let _ = vwv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
            }
        }
    }
    // Live-refresh Shield popup ONLY when it is actually open (keeps full ui_snapshot off the 24ms hot path)
    if app.state.borrow().popup_kind == PopupKind::Shield {
        if let Some(pwv) = app.popup_wv.borrow().clone() {
            let full_snapshot = app.state.borrow().ui_snapshot();
            if let Ok(s) =
                serde_json::to_string(&json!({ "kind": "shield", "state": full_snapshot }))
            {
                let pw = to_wide(&s);
                unsafe {
                    let _ = pwv.PostWebMessageAsJson(PCWSTR(pw.as_ptr()));
                }
            }
        }
    }
    // Keep docked Side Panel context live (fingerprint-deduped inside push_side_panel_context)
    if app.state.borrow().side_panel_open {
        push_side_panel_context(app);
    }
}

fn build_internal_page_data_json(app: &BrowserApp, display_url: &str) -> Option<String> {
    build_internal_page_data_json_ex(app, display_url, true)
}

fn build_internal_page_data_json_ex(
    app: &BrowserApp,
    display_url: &str,
    allow_async_mem_refresh: bool,
) -> Option<String> {
    let route = pages::internal_route_name(display_url);
    let include_workspace = route == "code";
    let include_tasks = route == "tasks";
    let task_manager = if include_tasks {
        let mem = crate::window::cached_browser_memory_mb();
        if allow_async_mem_refresh {
            crate::window::spawn_measure_browser_memory(app.hwnd.get(), false);
        }
        let st = app.state.borrow();
        let focused_id = st.focused_tab_id();
        let tab_rows: Vec<Value> = st
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": t.title,
                    "url": t.url,
                    "pinned": t.pinned,
                    "audible": t.audible,
                    "suspended": t.suspended,
                    "loaded": t.webview.is_some(),
                    "is_active": focused_id == Some(t.id) || st.left_tab_id == Some(t.id) || st.right_tab_id == Some(t.id),
                })
            })
            .collect();
        json!({
            "host_mb": mem.host_mb,
            "webview_mb": mem.webview_mb,
            "webview_procs": mem.webview_procs,
            "measuring": mem.updated_ms == 0,
            "tabs": tab_rows,
        })
    } else {
        Value::Null
    };
    let payload = {
        let st = app.state.borrow();
        let ws_files = if include_workspace {
            st.storage.list_workspace_files()
        } else {
            Vec::new()
        };
        let include_bookmarks = matches!(route.as_str(), "bookmarks" | "newtab");
        let include_history = matches!(route.as_str(), "history" | "newtab");
        let include_downloads = route == "downloads";
        let include_ext = route == "extensions";
        let recent_closed: Vec<Value> = if route == "newtab" || route == "history" {
            st.closed_tabs
                .iter()
                .enumerate()
                .rev()
                .take(15)
                .map(|(idx, c)| {
                    json!({
                        "index": idx,
                        "title": if c.title.trim().is_empty() { &c.url } else { &c.title },
                        "url": c.url,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        json!({
            "type": "page_data",
            "route": route,
            "settings": st.storage.settings,
            "bookmarks": if include_bookmarks { serde_json::to_value(&st.storage.bookmarks).unwrap_or(Value::Array(Vec::new())) } else { Value::Array(Vec::new()) },
            "history": if include_history { serde_json::to_value(&st.storage.history).unwrap_or(Value::Array(Vec::new())) } else { Value::Array(Vec::new()) },
            "recent_closed": recent_closed,
            "speed_dial": if route == "newtab" { serde_json::to_value(&st.storage.speed_dial).unwrap_or(Value::Array(Vec::new())) } else { Value::Array(Vec::new()) },
            "downloads": if include_downloads { serde_json::to_value(&st.storage.downloads).unwrap_or(Value::Array(Vec::new())) } else { Value::Array(Vec::new()) },
            "userscripts": if include_ext { serde_json::to_value(&st.storage.userscripts).unwrap_or(Value::Array(Vec::new())) } else { Value::Array(Vec::new()) },
            "browser_extensions": if include_ext { serde_json::to_value(&st.storage.browser_extensions).unwrap_or(Value::Array(Vec::new())) } else { Value::Array(Vec::new()) },
            "workspaces": if route == "newtab" || route == "settings" { serde_json::to_value(&st.storage.workspaces).unwrap_or(Value::Array(Vec::new())) } else { Value::Array(Vec::new()) },
            "workspace_files": ws_files,
            "workspace_dir": st.storage.workspace_dir().to_string_lossy().to_string(),
            "task_manager": task_manager,
            "incognito": st.storage.incognito,
            "adblock_stats": adblock::engine_stats(),
            "adblock_updating": st.adblock_updating,
            "version": crate::updater::APP_VERSION,
        })
    };
    serde_json::to_string(&payload).ok()
}

fn load_internal_page(app: &BrowserApp, tab_id: u64, wv: &ICoreWebView2, display_url: &str) {
    let route = pages::internal_route_name(display_url);
    {
        let mut st = app.state.borrow_mut();
        if let Some(t) = st.tab_by_id_mut(tab_id) {
            t.pending_internal_load = true;
            t.internal_page_ready = false;
        }
    }
    let boot_json =
        build_internal_page_data_json(app, display_url).unwrap_or_else(|| "null".to_string());
    // WebView2 NavigateToString enforces a ~2MB string limit; if boot JSON is huge, load the shell
    // cleanly with `null` and deliver full `page_data` via PostWebMessageAsJson on DOMContentLoaded.
    let mut html = pages::build_internal_page_html(&route, internal_bridge_token(), &boot_json);
    if html.len() > 1_400_000 {
        html = pages::build_internal_page_html(&route, internal_bridge_token(), "null");
    }
    let html_w = to_wide(&html);
    let nav_res = unsafe { wv.NavigateToString(PCWSTR(html_w.as_ptr())) };
    if nav_res.is_err() {
        let retry_res = if boot_json != "null" {
            let fallback_html =
                pages::build_internal_page_html(&route, internal_bridge_token(), "null");
            let fallback_w = to_wide(&fallback_html);
            unsafe { wv.NavigateToString(PCWSTR(fallback_w.as_ptr())) }
        } else {
            nav_res
        };
        if retry_res.is_err() {
            if let Some(t) = app.state.borrow_mut().tab_by_id_mut(tab_id) {
                t.pending_internal_load = false;
                t.loading = false;
            }
        }
    }
}

pub fn handle_memory_measured(app: &BrowserApp, _sample: crate::window::MemorySample) {
    let task_tabs: Vec<(ICoreWebView2, String)> = {
        let st = app.state.borrow();
        st.tabs
            .iter()
            .filter(|t| pages::is_internal_url(&t.url) && pages::internal_route_name(&t.url) == "tasks")
            .filter_map(|t| t.webview.clone().map(|wv| (wv, t.url.clone())))
            .collect()
    };
    for (wv, url) in task_tabs {
        if let Some(s) = build_internal_page_data_json_ex(app, &url, false) {
            let w = to_wide(&s);
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
            }
        }
    }
}

fn push_internal_page_data(app: &BrowserApp, wv: &ICoreWebView2, display_url: &str) {
    if let Some(s) = build_internal_page_data_json(app, display_url) {
        let w = to_wide(&s);
        unsafe {
            let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
        }
    }
}

fn broadcast_internal_pages_local(app: &BrowserApp) {
    let targets: Vec<(ICoreWebView2, String)> = {
        let st = app.state.borrow();
        st.tabs
            .iter()
            .filter(|t| pages::is_internal_url(&t.url))
            .filter_map(|t| {
                let wv = t.webview.clone()?;
                Some((wv, t.url.clone()))
            })
            .collect()
    };
    for (wv, url) in targets {
        push_internal_page_data(app, &wv, &url);
    }
}

fn broadcast_internal_pages_local_routes(app: &BrowserApp, routes: &[&str]) {
    let targets: Vec<(ICoreWebView2, String)> = {
        let st = app.state.borrow();
        st.tabs
            .iter()
            .filter(|t| {
                pages::is_internal_url(&t.url)
                    && routes.contains(&pages::internal_route_name(&t.url).as_str())
            })
            .filter_map(|t| {
                let wv = t.webview.clone()?;
                Some((wv, t.url.clone()))
            })
            .collect()
    };
    for (wv, url) in targets {
        push_internal_page_data(app, &wv, &url);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SyncScope(u16);

impl SyncScope {
    const SETTINGS: Self = Self(1 << 0);
    const BOOKMARKS: Self = Self(1 << 1);
    const HISTORY: Self = Self(1 << 2);
    const SPEED_DIAL: Self = Self(1 << 3);
    const USERSCRIPTS: Self = Self(1 << 4);
    const QUICK_NOTE: Self = Self(1 << 5);
    const SCRAPS: Self = Self(1 << 6);
    const WORKSPACES: Self = Self(1 << 7);
    const ALL: Self = Self(0x00FF);

    #[inline]
    const fn has(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[inline]
    const fn affects_internal_pages(self) -> bool {
        (self.0
            & (Self::SETTINGS.0
                | Self::BOOKMARKS.0
                | Self::HISTORY.0
                | Self::SPEED_DIAL.0
                | Self::USERSCRIPTS.0
                | Self::WORKSPACES.0))
            != 0
    }
}

/// Propagates a single visited `(url, title)` into open sibling windows of the same profile
/// in-memory (no 2,000-entry history clone, no extra disk write, and refreshes only `history`/`newtab`).
fn sync_visit_to_sibling_windows(app: &BrowserApp, url: &str, title: &str) {
    let (incog, prof) = {
        let st = app.state.borrow();
        (st.storage.incognito, st.storage.profile_id.clone())
    };
    if incog {
        return;
    }
    let siblings =
        crate::window::other_open_windows_same_profile(app.hwnd.get(), incog, &prof);
    for sib in siblings {
        let changed = sib.state.borrow_mut().storage.record_visit_in_memory(url, title);
        if changed {
            if sib.state.borrow().side_panel_open {
                push_side_panel_context(&sib);
            }
            broadcast_internal_pages_local_routes(&sib, &["history", "newtab"]);
        }
    }
}

/// Keeps other open in-process windows of the same profile synchronized with ONLY the changed
/// storage collections in `scope` (avoiding full-storage clones on quick-note/scrap edits and
/// propagating adblock/autofill/theme/layout updates to sibling windows cleanly).
fn sync_shared_profile_to_sibling_windows_scoped(app: &BrowserApp, scope: SyncScope) {
    let (incog, prof) = {
        let st = app.state.borrow();
        (st.storage.incognito, st.storage.profile_id.clone())
    };
    let siblings =
        crate::window::other_open_windows_same_profile(app.hwnd.get(), incog, &prof);
    if siblings.is_empty() {
        return;
    }
    let (settings, bookmarks, history, speed_dial, userscripts, quick_note, scraps, workspaces) = {
        let st = app.state.borrow();
        (
            scope.has(SyncScope::SETTINGS).then(|| st.storage.settings.clone()),
            scope.has(SyncScope::BOOKMARKS).then(|| st.storage.bookmarks.clone()),
            scope.has(SyncScope::HISTORY).then(|| st.storage.history.clone()),
            scope.has(SyncScope::SPEED_DIAL).then(|| st.storage.speed_dial.clone()),
            scope.has(SyncScope::USERSCRIPTS).then(|| st.storage.userscripts.clone()),
            scope.has(SyncScope::QUICK_NOTE).then(|| st.storage.quick_note.clone()),
            scope.has(SyncScope::SCRAPS).then(|| st.storage.scraps.clone()),
            scope.has(SyncScope::WORKSPACES).then(|| st.storage.workspaces.clone()),
        )
    };
    let affects_pages = scope.affects_internal_pages();
    for sib in siblings {
        let (theme_changed, layout_changed, need_vtabs, adblock_changed, autofill_changed) = {
            let mut sst = sib.state.borrow_mut();
            let mut t_chg = false;
            let mut l_chg = false;
            let mut vt = None;
            let mut ad_chg = false;
            let mut af_chg = false;
            if let Some(ref s) = settings {
                let prev = &sst.storage.settings;
                t_chg = prev.theme != s.theme
                    || prev.accent_color != s.accent_color
                    || prev.force_dark_web != s.force_dark_web
                    || prev.force_dark_sites != s.force_dark_sites
                    || prev.force_dark_excluded_sites != s.force_dark_excluded_sites;
                l_chg = prev.show_bookmark_bar != s.show_bookmark_bar
                    || prev.vertical_tabs != s.vertical_tabs
                    || prev.vertical_tabs_collapsed != s.vertical_tabs_collapsed;
                ad_chg = prev.adblock_enabled != s.adblock_enabled
                    || prev.adblock_whitelist != s.adblock_whitelist
                    || prev.adblock_custom_domains != s.adblock_custom_domains
                    || prev.adblock_allowed_domains != s.adblock_allowed_domains
                    || prev.adblock_custom_cosmetic != s.adblock_custom_cosmetic
                    || prev.ext_youtube_enhancer != s.ext_youtube_enhancer
                    || prev.ext_youtube_hide_shorts != s.ext_youtube_hide_shorts
                    || prev.ext_cookie_blocker != s.ext_cookie_blocker
                    || prev.ext_clear_urls != s.ext_clear_urls
                    || prev.ext_inline_translate != s.ext_inline_translate;
                af_chg = prev.autofill_enabled != s.autofill_enabled
                    || prev.password_autosave != s.password_autosave;
                vt = Some(s.vertical_tabs && !sst.app_mode);
                sst.storage.settings = s.clone();
            }
            if let Some(ref b) = bookmarks {
                sst.storage.bookmarks = b.clone();
            }
            if let Some(ref h) = history {
                sst.storage.history = h.clone();
            }
            if let Some(ref sd) = speed_dial {
                sst.storage.speed_dial = sd.clone();
            }
            if let Some(ref us) = userscripts {
                sst.storage.userscripts = us.clone();
            }
            if let Some(ref qn) = quick_note {
                sst.storage.quick_note = qn.clone();
            }
            if let Some(ref sc) = scraps {
                sst.storage.scraps = sc.clone();
            }
            if let Some(ref ws) = workspaces {
                sst.storage.workspaces = ws.clone();
            }
            (t_chg, l_chg, vt, ad_chg, af_chg)
        };
        if let Some(want_vt) = need_vtabs {
            if want_vt {
                ensure_vtabs_webview(&sib);
            } else {
                release_vtabs_webview(&sib);
            }
        }
        if theme_changed {
            apply_theme_to_all_webviews(&sib);
        }
        if layout_changed {
            sib.layout_webviews();
        }
        if autofill_changed {
            apply_autofill_settings_to_all_tabs(&sib);
        }
        if adblock_changed {
            force_sync_adblock_to_all_tabs(&sib);
        }
        if affects_pages {
            push_ui_state(&sib);
            broadcast_internal_pages_local(&sib);
        } else if sib.state.borrow().side_panel_open {
            push_side_panel_context(&sib);
        }
    }
}

fn broadcast_internal_pages(app: &BrowserApp) {
    broadcast_internal_pages_local(app);
    sync_shared_profile_to_sibling_windows_scoped(app, SyncScope::ALL);
}

/// Exits fullscreen automatically ONLY if fullscreen was entered via an HTML5 video element
/// (`ContainsFullScreenElement`), leaving user-initiated `F11` browser fullscreen untouched.
fn exit_html5_fullscreen_if_active(app: &BrowserApp) {
    let wvs_to_exit: Vec<ICoreWebView2> = {
        let st = app.state.borrow();
        if !st.fullscreen || !st.html5_fullscreen {
            return;
        }
        [st.left_tab_id, st.right_tab_id]
            .into_iter()
            .flatten()
            .filter_map(|id| st.tab_by_id(id).and_then(|t| t.webview.clone()))
            .collect()
    };
    for wv in wvs_to_exit {
        unsafe {
            let _ = wv.ExecuteScript(
                w!("if(document.fullscreenElement){document.exitFullscreen().catch(()=>{});}"),
                None,
            );
        }
    }
    app.toggle_fullscreen();
}

fn focus_omnibox(app: &BrowserApp) {
    let ctrl_opt = app.chrome_ctrl.borrow().clone();
    if let Some(ctrl) = ctrl_opt {
        unsafe {
            let _ = ctrl.MoveFocus(
                webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
            );
        }
    }
    let wv_opt = app.chrome_wv.borrow().clone();
    if let Some(wv) = wv_opt {
        let msg = r#"{"type":"focus_omnibox"}"#;
        let w = to_wide(msg);
        unsafe {
            let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
        }
    }
}

pub fn focus_active_content_or_chrome(app: &BrowserApp) {
    let ctrl_opt = app
        .state
        .borrow()
        .focused_tab()
        .and_then(|t| t.controller.clone())
        .or_else(|| app.chrome_ctrl.borrow().clone());
    if let Some(ctrl) = ctrl_opt {
        unsafe {
            let _ = ctrl.MoveFocus(
                webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
            );
        }
    }
}

pub fn activate_tab(app: &Rc<BrowserApp>, tab_id: u64) {
    app.hide_popup();
    let prev_focused = app.state.borrow().focused_tab_id();
    if prev_focused != Some(tab_id) {
        exit_html5_fullscreen_if_active(app);
    }
    {
        let mut st = app.state.borrow_mut();
        if st.tab_by_id(tab_id).is_none() {
            return;
        }
        if st.right_tab_id == Some(tab_id) {
            st.active_pane = ActivePane::Right;
        } else if st.left_tab_id == Some(tab_id) {
            st.active_pane = ActivePane::Left;
        } else if st.right_tab_id.is_some() && st.active_pane == ActivePane::Right {
            st.right_tab_id = Some(tab_id);
        } else {
            st.left_tab_id = Some(tab_id);
            st.active_pane = ActivePane::Left;
        }
        if let Some(t) = st.tab_by_id_mut(tab_id) {
            t.last_active_ms = now_millis();
        }
        if st.find_open && prev_focused != Some(tab_id) {
            st.find_current = 0;
            st.find_total = 0;
        }
        st.save_session();
    }
    ensure_tab_webview(app, tab_id);
    // Refresh internal page data whenever switching back to an already-loaded internal tab
    let refresh_internal = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id).and_then(|t| {
            if pages::is_internal_url(&t.url) {
                Some((t.webview.clone()?, t.url.clone()))
            } else {
                None
            }
        })
    };
    if let Some((wv, url)) = refresh_internal {
        push_internal_page_data(app, &wv, &url);
    }
    app.layout_webviews();
    app.update_window_title();
    push_ui_state(app);
    if prev_focused != Some(tab_id) {
        let rerun_find = {
            let st = app.state.borrow();
            if st.find_open && !st.find_query.is_empty() {
                Some(st.find_query.clone())
            } else {
                None
            }
        };
        if let Some(q) = rerun_find {
            run_find_in_page(app, &q, false);
        }
    }
}

pub fn close_tab(app: &Rc<BrowserApp>, tab_id: u64) {
    app.hide_popup();
    // If closing the very last tab, check user setting (close window vs reset to new tab)
    let (is_last_tab, close_window) = {
        let st = app.state.borrow();
        (
            st.tabs.len() <= 1 && st.tab_by_id(tab_id).is_some(),
            st.storage.settings.close_window_on_last_tab,
        )
    };
    if is_last_tab {
        if close_window {
            app.post_deferred(DeferredAction::CloseWindow);
            return;
        } else {
            {
                let mut st = app.state.borrow_mut();
                if let Some(tab) = st.tab_by_id(tab_id) {
                    if tab.url != "crbrowser://newtab" && !tab.url.is_empty() {
                        let closed = ClosedTab {
                            url: tab.url.clone(),
                            title: tab.title.clone(),
                            pinned: tab.pinned,
                        };
                        st.closed_tabs.push(closed);
                        if st.closed_tabs.len() > 30 {
                            st.closed_tabs.remove(0);
                        }
                    }
                }
                if let Some(tab) = st.tab_by_id_mut(tab_id) {
                    tab.pinned = false;
                }
            }
            navigate_tab(app, tab_id, "crbrowser://newtab");
            focus_omnibox(app);
            return;
        }
    }

    let exit_fs = {
        let st = app.state.borrow();
        st.fullscreen && st.focused_tab_id() == Some(tab_id)
    };
    if exit_fs {
        app.toggle_fullscreen();
    }

    let (ctrl_to_close, wv_to_close) = {
        let mut st = app.state.borrow_mut();
        let Some(idx) = st.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let tab = st.tabs.remove(idx);
        let opener_id = tab.opener_tab_id;
        if tab.url != "crbrowser://newtab"
            && !tab.url.is_empty()
            && !tab.url.eq_ignore_ascii_case("about:blank")
        {
            st.closed_tabs.push(ClosedTab {
                url: tab.url.clone(),
                title: tab.title.clone(),
                pinned: tab.pinned,
            });
            if st.closed_tabs.len() > 30 {
                st.closed_tabs.remove(0);
            }
        }

        if st.right_tab_id == Some(tab_id) {
            // If this was a popup opened from the right split tab, return to its parent tab instead of collapsing split view!
            let restored_right = opener_id.filter(|&oid| {
                Some(oid) != st.left_tab_id && st.tabs.iter().any(|t| t.id == oid)
            });
            if let Some(oid) = restored_right {
                st.right_tab_id = Some(oid);
                st.active_pane = ActivePane::Right;
            } else {
                st.right_tab_id = None;
                st.active_pane = ActivePane::Left;
            }
        }
        if st.left_tab_id == Some(tab_id) {
            // Prefer returning to the opener parent tab (e.g. after OAuth/payment popup closes),
            // otherwise pick the nearest tab that isn't currently the right split tab.
            let opener_fallback = opener_id.filter(|&oid| {
                Some(oid) != st.right_tab_id && st.tabs.iter().any(|t| t.id == oid)
            });
            let fallback = opener_fallback.or_else(|| {
                st.tabs
                    .get(idx.min(st.tabs.len() - 1))
                    .filter(|t| Some(t.id) != st.right_tab_id)
                    .or_else(|| st.tabs.iter().find(|t| Some(t.id) != st.right_tab_id))
                    .or_else(|| st.tabs.first())
                    .map(|t| t.id)
            });
            st.left_tab_id = fallback;
            if st.left_tab_id == st.right_tab_id {
                st.right_tab_id = None;
            }
            st.active_pane = ActivePane::Left;
        }
        st.cleanup_empty_groups();
        st.save_session();
        (tab.controller, tab.webview)
    };

    if let Some(ctrl) = ctrl_to_close {
        app.defer_close_webview(ctrl, wv_to_close);
    } else {
        drop(wv_to_close);
    }

    let next_focused = app.state.borrow().focused_tab_id();
    if let Some(fid) = next_focused {
        ensure_tab_webview(app, fid);
    }
    app.layout_webviews();
    app.update_window_title();
    push_ui_state(app);
    focus_active_content_or_chrome(app);
}

fn close_other_tabs(app: &Rc<BrowserApp>, keep_id: u64) {
    let ids: Vec<u64> = {
        let st = app.state.borrow();
        st.tabs
            .iter()
            .filter(|t| t.id != keep_id && !t.pinned)
            .map(|t| t.id)
            .collect()
    };
    for id in ids {
        close_tab(app, id);
    }
}

fn close_right_tabs(app: &Rc<BrowserApp>, keep_id: u64) {
    let ids: Vec<u64> = {
        let st = app.state.borrow();
        if let Some(pos) = st.tabs.iter().position(|t| t.id == keep_id) {
            st.tabs
                .iter()
                .skip(pos + 1)
                .filter(|t| !t.pinned)
                .map(|t| t.id)
                .collect()
        } else {
            Vec::new()
        }
    };
    let count = ids.len();
    for id in ids {
        close_tab(app, id);
    }
    if count > 0 {
        app.state
            .borrow_mut()
            .set_toast(format!("오른쪽 탭 {count}개를 닫았습니다"), "info");
        push_ui_state(app);
    }
}

fn suspend_other_tabs(app: &Rc<BrowserApp>, keep_id: u64) {
    let targets: Vec<(u64, ICoreWebView2)> = {
        let st = app.state.borrow();
        st.tabs
            .iter()
            .filter(|t| {
                t.id != keep_id
                    && Some(t.id) != st.left_tab_id
                    && Some(t.id) != st.right_tab_id
                    && !t.suspended
                    && !t.audible
                    && !pages::is_internal_url(&t.url)
            })
            .filter_map(|t| t.webview.clone().map(|w| (t.id, w)))
            .collect()
    };
    let count = targets.len();
    for (tid, wv) in targets {
        suspend_tab_wv(app, tid, &wv);
    }
    sync_tabs_memory_target_level(app, false);
    release_idle_aux_webviews_now(app);
    app.trim_process_memory();
    crate::window::spawn_measure_browser_memory(app.hwnd.get(), true);
    app.state.borrow_mut().set_toast(
        if count > 0 {
            format!("다른 탭 {count}개를 절전 모드로 전환했습니다")
        } else {
            "절전 전환할 백그라운드 탭이 없습니다".to_string()
        },
        "success",
    );
    push_ui_state(app);
    broadcast_internal_pages(app);
}

pub fn reopen_closed_tab(app: &Rc<BrowserApp>) {
    let closed = app.state.borrow_mut().closed_tabs.pop();
    if let Some(c) = closed {
        create_tab(app, &c.url, &c.title, c.pinned, true, false);
        broadcast_internal_pages(app);
    } else {
        app.state.borrow_mut().set_toast("다시 열 닫은 탭이 없습니다", "info");
        push_ui_state(app);
    }
}

pub fn reopen_closed_tab_at(app: &Rc<BrowserApp>, index: usize) {
    let closed = {
        let mut st = app.state.borrow_mut();
        if index < st.closed_tabs.len() {
            Some(st.closed_tabs.remove(index))
        } else {
            None
        }
    };
    if let Some(c) = closed {
        create_tab(app, &c.url, &c.title, c.pinned, true, false);
        broadcast_internal_pages(app);
    }
}

fn switch_tab_relative(app: &Rc<BrowserApp>, delta: isize) {
    let target = {
        let st = app.state.borrow();
        if st.tabs.len() <= 1 {
            return;
        }
        let cur_id = st.focused_tab_id().unwrap_or(0);
        let cur_idx = st.tabs.iter().position(|t| t.id == cur_id).unwrap_or(0) as isize;
        let len = st.tabs.len() as isize;
        let next_idx = ((cur_idx + delta) % len + len) % len;
        st.tabs.get(next_idx as usize).map(|t| t.id)
    };
    if let Some(id) = target {
        activate_tab(app, id);
    }
}

pub fn navigate_active(app: &Rc<BrowserApp>, raw_input: &str) {
    app.hide_popup();
    let display_url = {
        let st = app.state.borrow();
        pages::resolve_omnibox_input(raw_input, &st.storage.settings)
    };
    let focused = app.state.borrow().focused_tab_id();
    let tab_id = match focused {
        Some(id) => id,
        None => {
            create_tab(app, &display_url, "", false, true, false);
            return;
        }
    };
    navigate_tab(app, tab_id, &display_url);
}

pub fn navigate_tab(app: &Rc<BrowserApp>, tab_id: u64, display_url: &str) {
    let norm = pages::to_display_url(display_url);
    let is_int = pages::is_internal_url(&norm);
    let (wv_opt, ctrl_opt, reuse_internal_dom) = {
        let mut st = app.state.borrow_mut();
        if let Some(tab) = st.tab_by_id_mut(tab_id) {
            let prev_int =
                pages::is_internal_url(&tab.url) && tab.internal_page_ready && !tab.pending_internal_load;
            tab.url = norm.clone();
            if is_int {
                tab.favicon.clear();
                tab.last_internal_url = Some(norm.clone());
                if let Some(t) = pages::internal_route_title(&norm) {
                    tab.title = t.to_string();
                }
            } else {
                tab.pending_internal_load = false;
                tab.internal_page_ready = false;
            }
            (tab.webview.clone(), tab.controller.clone(), prev_int)
        } else {
            (None, None, false)
        }
    };
    resume_tab_if_suspended(app, tab_id);
    let needs_recreate = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .map(|t| t.renderer_unresponsive)
        .unwrap_or(false);
    if needs_recreate {
        recreate_tab_webview(app, tab_id);
        return;
    }
    if let Some(wv) = wv_opt {
        if is_int {
            if let Some(ctrl) = ctrl_opt {
                apply_content_color_scheme(app, tab_id, &ctrl, &wv, &norm, true);
                apply_saved_site_zoom(app, tab_id, &ctrl, &norm);
            }
            if reuse_internal_dom {
                push_internal_page_data(app, &wv, &norm);
            } else {
                load_internal_page(app, tab_id, &wv, &norm);
            }
            app.state.borrow_mut().save_session();
            app.update_window_title();
        } else {
            let w = to_wide(&norm);
            let nav_ok = unsafe { wv.Navigate(PCWSTR(w.as_ptr())).is_ok() };
            if !nav_ok {
                recreate_tab_webview(app, tab_id);
                return;
            }
        }
    } else {
        ensure_tab_webview(app, tab_id);
    }
    push_ui_state(app);
}

fn open_or_focus_internal(app: &Rc<BrowserApp>, internal_url: &str) {
    let existing = {
        let st = app.state.borrow();
        st.tabs.iter().find(|t| t.url == internal_url).map(|t| t.id)
    };
    if let Some(id) = existing {
        activate_tab(app, id);
    } else {
        create_tab(app, internal_url, "", false, true, false);
    }
}

pub fn go_back(app: &Rc<BrowserApp>) {
    let focused = app.state.borrow().focused_tab_id();
    if let Some(id) = focused {
        resume_tab_if_suspended(app, id);
    }
    let wv_opt = app.state.borrow().focused_tab().and_then(|t| t.webview.clone());
    if let Some(wv) = wv_opt {
        unsafe {
            let _ = wv.GoBack();
        }
    }
}

pub fn go_forward(app: &Rc<BrowserApp>) {
    let focused = app.state.borrow().focused_tab_id();
    if let Some(id) = focused {
        resume_tab_if_suspended(app, id);
    }
    let wv_opt = app.state.borrow().focused_tab().and_then(|t| t.webview.clone());
    if let Some(wv) = wv_opt {
        unsafe {
            let _ = wv.GoForward();
        }
    }
}

/// Opens local files dropped onto the browser window / tab bar / sidebar in new tabs.
pub fn open_dropped_files(app: &Rc<BrowserApp>, paths: Vec<std::path::PathBuf>) {
    let mut opened = 0usize;
    let total = paths.len();
    for (idx, p) in paths.into_iter().enumerate() {
        if !p.is_file() {
            continue;
        }
        if let Ok(file_url) = url::Url::from_file_path(&p) {
            let title = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let activate = idx + 1 == total;
            create_tab(app, file_url.as_str(), &title, false, activate, false);
            opened += 1;
        }
    }
    if opened > 0 {
        app.state
            .borrow_mut()
            .set_toast(format!("로컬 파일 {opened}개를 새 탭으로 열었습니다"), "info");
        push_ui_state(app);
    }
}

fn unique_download_path(dir: &std::path::Path, filename: &str) -> std::path::PathBuf {
    let candidate = dir.join(filename);
    if !candidate.exists() {
        return candidate;
    }
    let p = std::path::Path::new(filename);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = p.extension().and_then(|e| e.to_str());
    for i in 1..=999 {
        let next_name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({i}).{e}"),
            _ => format!("{stem} ({i})"),
        };
        let next_path = dir.join(&next_name);
        if !next_path.exists() {
            return next_path;
        }
    }
    candidate
}

fn close_native_download_dialog(app: &BrowserApp) {
    app.allow_native_dl_dialog.set(false);
    let wvs: Vec<ICoreWebView2> = app
        .state
        .borrow()
        .tabs
        .iter()
        .filter_map(|t| t.webview.clone())
        .collect();
    for wv in wvs {
        if let Ok(wv9) = wv.cast::<ICoreWebView2_9>() {
            unsafe {
                let mut open = windows::Win32::Foundation::BOOL(0);
                if wv9.IsDefaultDownloadDialogOpen(&mut open).is_ok() && open.as_bool() {
                    let _ = wv9.CloseDefaultDownloadDialog();
                }
            }
        }
    }
}

fn open_downloads_popup_auto(app: &BrowserApp, keep_native_confirm: bool) {
    if !keep_native_confirm {
        close_native_download_dialog(app);
    }
    let (can_show, dls, theme, accent, chrome_h) = {
        let st = app.state.borrow();
        let ok = matches!(
            st.popup_kind,
            PopupKind::None | PopupKind::Downloads | PopupKind::DownloadComplete
        );
        (
            ok,
            st.storage.downloads.iter().take(8).cloned().collect::<Vec<_>>(),
            st.storage.settings.theme.clone(),
            st.storage.settings.accent_color.clone(),
            st.chrome_height_logical(),
        )
    };
    if !can_show || dls.is_empty() {
        return;
    }
    let (cw, _) = app.client_logical_size();
    let pw = 360;
    let ph = crate::state::downloads_popup_height_logical(&dls);
    let x = (cw - pw - 12).max(12);
    let y = chrome_h + 6;
    let payload = json!({
        "kind": "downloads",
        "downloads": dls,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::Downloads, x, y, pw, ph, false, &s);
    }
}

fn open_native_download_dialog(app: &BrowserApp, dl_id: Option<&str>) {
    // Prefer a currently visible content WebView so the native Keep/Discard dialog renders on-screen,
    // falling back to the download's origin WebView or any live WebView in the profile.
    let wv_opt = {
        let st = app.state.borrow();
        st.focused_tab_id()
            .and_then(|id| st.tab_by_id(id))
            .and_then(|t| t.webview.clone())
            .or_else(|| {
                dl_id
                    .and_then(|id| st.active_downloads.get(id))
                    .and_then(|tr| tr.origin_wv.clone())
            })
    }
    .or_else(|| any_content_webview(app));
    if let Some(wv) = wv_opt {
        if let Ok(wv9) = wv.cast::<ICoreWebView2_9>() {
            app.allow_native_dl_dialog.set(true);
            unsafe {
                let _ = wv9.OpenDefaultDownloadDialog();
            }
        }
    }
}

fn sync_dl_operation_state(
    app_s: &Rc<BrowserApp>,
    id_s: &str,
    op: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation,
) {
    let mut state_val = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
    let mut rec: i64 = 0;
    let mut tot: i64 = 0;
    let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON(0);
    let mut can_resume = windows::Win32::Foundation::BOOL(0);
    let mut path_raw = PWSTR::null();
    unsafe {
        let _ = op.State(&mut state_val);
        let _ = op.BytesReceived(&mut rec);
        let _ = op.TotalBytesToReceive(&mut tot);
        let _ = op.InterruptReason(&mut reason);
        let _ = op.CanResume(&mut can_resume);
        let _ = op.ResultFilePath(&mut path_raw);
    }
    let rec_u = rec.max(0) as u64;
    let tot_u = tot.max(0) as u64;
    let op_path = take_pwstr(path_raw);
    let now = now_millis();

    let is_paused = state_val == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED
        && reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED;
    let new_state = if state_val == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
        "completed"
    } else if is_paused || state_val == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
        "in_progress"
    } else {
        "interrupted"
    };
    let is_security_block = reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_MALICIOUS
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_SECURITY_CHECK_FAILED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_BLOCKED_BY_POLICY;
    let reason_label = if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_FAILED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_DISCONNECTED
    {
        "네트워크 연결 끊김"
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_TIMEOUT {
        "네트워크 시간 초과"
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_FAILED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_FORBIDDEN
    {
        "서버 오류"
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_ACCESS_DENIED {
        "저장 폴더 권한 오류"
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_NO_SPACE {
        "디스크 공간 부족"
    } else if is_security_block {
        "보안 검사 차단"
    } else {
        "중단됨"
    };

    let mut completed_info: Option<(String, String, u64)> = None;
    let mut state_changed = false;
    let mut progress_changed = false;
    let mut should_bcast_progress = false;
    let mut open_confirm_dialog = false;
    let mut open_blocked_popup = false;
    let has_active;
    {
        let mut st = app_s.state.borrow_mut();

        // If this record was handed off to our WinHTTP direct downloader, ignore late WebView2
        // state/cancel callbacks from the superseded `ICoreWebView2DownloadOperation`.
        if st
            .storage
            .downloads
            .iter()
            .any(|d| d.id == id_s && d.direct_mode)
        {
            return;
        }

        // Update tracker speed sample, stall decay, and dangerous-file confirmation detection
        let mut computed_speed: Option<u64> = None;
        let mut mark_needs_confirm = false;
        let mut clear_needs_confirm = false;
        if let Some(tr) = st.active_downloads.get_mut(id_s) {
            if new_state == "in_progress" && !is_paused {
                if rec_u > tr.last_sample_bytes {
                    tr.last_progress_at = now;
                    let dt_ms = now.saturating_sub(tr.last_sample_at);
                    if dt_ms >= 350 {
                        let spd = rec_u
                            .saturating_sub(tr.last_sample_bytes)
                            .saturating_mul(1000)
                            / dt_ms;
                        computed_speed = Some(spd);
                        tr.last_sample_bytes = rec_u;
                        tr.last_sample_at = now;
                    }
                } else if now.saturating_sub(tr.last_progress_at) >= 1500 {
                    // Decay speed to 0 when stalled or finalizing so UI never freezes on stale MB/s
                    computed_speed = Some(0);
                    tr.last_sample_bytes = rec_u;
                    tr.last_sample_at = now;
                }

                // Chromium marks `blob:` / `.jar` / unverified executables as `DANGEROUS_FILE` and holds
                // them at exact 100% `IN_PROGRESS` with zero byte movement awaiting native "Keep" validation.
                // Never trigger when `rec_u > tot_u` (compressed/gzipped streams still actively growing!).
                if tot_u > 0 && rec_u == tot_u && now.saturating_sub(tr.last_progress_at) >= 1500 {
                    let since = *tr.full_since.get_or_insert(now);
                    if now.saturating_sub(since) >= 300 {
                        mark_needs_confirm = true;
                        if !tr.confirm_prompted {
                            tr.confirm_prompted = true;
                            open_confirm_dialog = true;
                        }
                    }
                } else if tot_u == 0 || rec_u != tot_u {
                    tr.full_since = None;
                    clear_needs_confirm = true;
                }
            } else {
                tr.full_since = None;
                clear_needs_confirm = true;
                computed_speed = Some(0);
                tr.last_sample_bytes = rec_u;
                tr.last_sample_at = now;
            }
        }

        let mut fname = String::new();
        let mut spath = String::new();
        let mut tbytes = 0u64;
        if let Some(d) = st.storage.downloads.iter_mut().find(|d| d.id == id_s) {
            let prev_state = d.state.clone();
            let prev_paused = d.paused;
            let prev_confirm = d.needs_confirm;
            let prev_sec = d.security_blocked;
            let prev_rec = d.received_bytes;
            let prev_tot = d.total_bytes;
            let prev_spd = d.speed_bps;

            if !op_path.is_empty() && d.save_path != op_path {
                d.save_path = op_path;
            }
            if new_state == "completed" {
                let final_size = std::fs::metadata(&d.save_path)
                    .ok()
                    .map(|m| m.len())
                    .filter(|&sz| sz > 0)
                    .unwrap_or_else(|| rec_u.max(tot_u).max(d.received_bytes));
                d.received_bytes = final_size;
                d.total_bytes = final_size;
            } else {
                d.received_bytes = rec_u;
                if new_state == "in_progress" && tot_u > 0 && rec_u > tot_u {
                    // Compressed/chunked response where uncompressed BytesReceived exceeds compressed Content-Length:
                    // switch to unknown-total streaming mode so progress never freezes at fake 100%.
                    d.total_bytes = 0;
                } else if tot_u > 0 {
                    d.total_bytes = tot_u;
                } else if new_state == "in_progress" && rec_u > d.total_bytes && d.total_bytes > 0 {
                    d.total_bytes = 0;
                }
            }
            if d.state != "cancelled" {
                d.state = new_state.to_string();
            }
            d.paused = is_paused && d.state == "in_progress";
            if d.state == "interrupted" {
                d.security_blocked = is_security_block;
            } else if d.state == "completed" {
                d.security_blocked = false;
            }
            if mark_needs_confirm && d.state == "in_progress" {
                d.needs_confirm = true;
            } else if clear_needs_confirm || d.state != "in_progress" {
                d.needs_confirm = false;
            }
            if d.paused || d.state != "in_progress" || d.needs_confirm {
                d.speed_bps = 0;
            } else if let Some(spd) = computed_speed {
                d.speed_bps = if spd == 0 || d.speed_bps == 0 {
                    spd
                } else {
                    (d.speed_bps * 2 + spd) / 3
                };
            }

            state_changed = d.state != prev_state
                || d.paused != prev_paused
                || d.needs_confirm != prev_confirm
                || d.security_blocked != prev_sec;
            progress_changed =
                d.received_bytes != prev_rec || d.total_bytes != prev_tot || d.speed_bps != prev_spd;
            fname = d.filename.clone();
            spath = d.save_path.clone();
            tbytes = d.total_bytes.max(d.received_bytes);
        }

        if open_confirm_dialog {
            st.set_toast(
                format!("보안 확인 대기 중: '{fname}' (다운로드 팝업에서 직접 받기 가능)"),
                "warn",
            );
        }

        if state_changed && new_state != "in_progress" {
            if new_state == "completed" || !can_resume.as_bool() {
                st.active_downloads.remove(id_s);
            }
            if new_state == "completed" {
                st.set_toast(format!("다운로드 완료: {fname}"), "success");
                if !spath.is_empty() {
                    completed_info = Some((fname, spath, tbytes));
                }
            } else {
                if is_security_block {
                    open_blocked_popup = true;
                    st.set_toast(
                        format!("Edge 보안 검사 차단: '{fname}' (다운로드 팝업에서 직접 받기 가능)"),
                        "warn",
                    );
                } else {
                    st.set_toast(
                        format!("다운로드 실패 ({reason_label}): {fname}"),
                        "warn",
                    );
                }
            }
            st.storage.save_downloads();
        } else {
            if let Some(tr) = st.active_downloads.get_mut(id_s) {
                if progress_changed {
                    tr.dirty_bcast = true;
                }
                if tr.dirty_bcast && now.saturating_sub(tr.last_bcast_at) >= 200 {
                    tr.dirty_bcast = false;
                    tr.last_bcast_at = now;
                    should_bcast_progress = true;
                }
            } else if progress_changed {
                should_bcast_progress = true;
            }
        }
        has_active = !st.active_downloads.is_empty();
    }
    if !has_active {
        let hwnd = app_s.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                    hwnd,
                    crate::window::TIMER_DL_POLL,
                );
            }
        }
    }
    if state_changed || progress_changed {
        push_ui_state(app_s);
    }
    if state_changed {
        broadcast_internal_pages(app_s);
        refresh_downloads_popup_if_open(app_s);
    } else if should_bcast_progress {
        broadcast_internal_pages_local_routes(app_s, &["downloads"]);
        refresh_downloads_popup_if_open(app_s);
    }
    if open_confirm_dialog {
        open_downloads_popup_auto(app_s, true);
    } else if open_blocked_popup {
        open_downloads_popup_auto(app_s, false);
    }
    if let Some((fname, spath, tbytes)) = completed_info {
        close_native_download_dialog(app_s);
        open_download_complete_banner(app_s, &fname, &spath, tbytes);
    }
}

pub fn poll_active_downloads(app: &Rc<BrowserApp>) {
    let entries: Vec<(
        String,
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation,
    )> = app
        .state
        .borrow()
        .active_downloads
        .iter()
        .map(|(k, v)| (k.clone(), v.op.clone()))
        .collect();
    if entries.is_empty() {
        let hwnd = app.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                    hwnd,
                    crate::window::TIMER_DL_POLL,
                );
            }
        }
        return;
    }
    if !app.allow_native_dl_dialog.get() {
        close_native_download_dialog(app);
    }
    for (id, op) in entries {
        sync_dl_operation_state(app, &id, &op);
    }
}

fn register_download_operation(
    app: &Rc<BrowserApp>,
    args: &ICoreWebView2DownloadStartingEventArgs,
    origin_wv: Option<ICoreWebView2>,
) {
    let Ok(op) = (unsafe { args.DownloadOperation() }) else {
        return;
    };
    let mut uri_raw = PWSTR::null();
    let mut path_raw = PWSTR::null();
    let mut total_bytes: i64 = 0;
    let mut init_received: i64 = 0;
    unsafe {
        let _ = op.Uri(&mut uri_raw);
        let _ = args.ResultFilePath(&mut path_raw);
        let _ = op.TotalBytesToReceive(&mut total_bytes);
        let _ = op.BytesReceived(&mut init_received);
    }
    let dl_url = take_pwstr(uri_raw);
    let save_path = take_pwstr(path_raw);
    let filename = std::path::Path::new(&save_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "알 수 없는 파일".to_string());
    let dl_id = new_id();
    let init_rec_u = init_received.max(0) as u64;
    let init_tot_u = total_bytes.max(0) as u64;
    let now = now_millis();

    {
        let mut st = app.state.borrow_mut();
        st.storage.downloads.insert(
            0,
            DownloadRecord {
                id: dl_id.clone(),
                filename: filename.clone(),
                url: dl_url,
                save_path,
                total_bytes: init_tot_u,
                received_bytes: init_rec_u,
                state: "in_progress".to_string(),
                started_at: now,
                speed_bps: 0,
                paused: false,
                needs_confirm: false,
                security_blocked: false,
                direct_mode: false,
            },
        );
        if st.storage.downloads.len() > 200 {
            st.storage.downloads.truncate(200);
        }
        st.active_downloads.insert(
            dl_id.clone(),
            ActiveDownloadTracker {
                op: op.clone(),
                origin_wv,
                last_sample_bytes: init_rec_u,
                last_sample_at: now,
                last_progress_at: now,
                last_bcast_at: 0,
                dirty_bcast: false,
                full_since: if init_tot_u > 0 && init_rec_u >= init_tot_u {
                    Some(now)
                } else {
                    None
                },
                confirm_prompted: false,
            },
        );
        st.set_toast(format!("다운로드 시작: {filename}"), "info");
        st.storage.save_downloads();
    }
    if !app.allow_native_dl_dialog.get() {
        close_native_download_dialog(app);
    }
    push_ui_state(app);
    broadcast_internal_pages(app);
    refresh_downloads_popup_if_open(app);

    // Unified progress listener (bytes + smoothed speed + live UI refresh)
    {
        let app_p = Rc::clone(app);
        let id_p = dl_id.clone();
        let mut tok_p = EventRegistrationToken::default();
        let h_bytes = BytesReceivedChangedEventHandler::create(Box::new(move |op_opt, _| {
            if let Some(op) = op_opt {
                sync_dl_operation_state(&app_p, &id_p, &op);
            }
            Ok(())
        }));
        unsafe {
            let _ = op.add_BytesReceivedChanged(&h_bytes, &mut tok_p);
        }
    }

    // Completion/cancel/error state listener
    {
        let app_s = Rc::clone(app);
        let id_s = dl_id.clone();
        let mut tok_s = EventRegistrationToken::default();
        let h_state = StateChangedEventHandler::create(Box::new(move |op_opt, _| {
            if let Some(op) = op_opt {
                sync_dl_operation_state(&app_s, &id_s, &op);
            }
            Ok(())
        }));
        unsafe {
            let _ = op.add_StateChanged(&h_state, &mut tok_s);
        }
    }
    // 500ms watchdog poll while active downloads exist (keeps speed decay, missed events, & dangerous-file confirm responsive)
    let hwnd = app.hwnd.get();
    if !hwnd.0.is_null() {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                hwnd,
                crate::window::TIMER_DL_POLL,
                500,
                None,
            );
        }
    }
    // Sync immediately in case the download already completed/interrupted before add_StateChanged attached!
    sync_dl_operation_state(app, &dl_id, &op);
}

/// Cleanly replaces a tab's WebView2 controller/renderer with a fresh one preserving its URL.
/// Used to revive frozen/unresponsive tabs where `wv.Reload()` or `NavigateToString` cannot run.
fn recreate_tab_webview(app: &Rc<BrowserApp>, tab_id: u64) {
    let old_pair = {
        let mut st = app.state.borrow_mut();
        let Some(t) = st.tab_by_id_mut(tab_id) else {
            return;
        };
        let old_ctrl = t.controller.take();
        let old_wv = t.webview.take();
        t.reset_webview_runtime_state();
        old_ctrl.map(|c| (c, old_wv))
    };
    if let Some((ctrl, wv)) = old_pair {
        app.defer_close_webview(ctrl, wv);
    }
    ensure_tab_webview(app, tab_id);
    app.layout_webviews();
    push_ui_state(app);
}

pub fn reload_active(app: &Rc<BrowserApp>) {
    let focused = app.state.borrow().focused_tab_id();
    if let Some(id) = focused {
        reload_tab_ex(app, id, false);
    }
}

fn reload_or_stop_active(app: &Rc<BrowserApp>) {
    let focused = app.state.borrow().focused_tab_id();
    if let Some(id) = focused {
        reload_tab_ex(app, id, true);
    }
}

pub fn hard_reload_active(app: &Rc<BrowserApp>) {
    let focused = app.state.borrow().focused_tab_id();
    if let Some(id) = focused {
        hard_reload_tab(app, id);
    }
}

fn hard_reload_tab(app: &Rc<BrowserApp>, tab_id: u64) {
    resume_tab_if_suspended(app, tab_id);
    let (wv_opt, tab_url, unresponsive) = {
        let mut st = app.state.borrow_mut();
        st.tab_by_id_mut(tab_id)
            .map(|t| {
                t.loading = false;
                (t.webview.clone(), t.url.clone(), t.renderer_unresponsive)
            })
            .unwrap_or((None, String::new(), false))
    };
    if unresponsive {
        recreate_tab_webview(app, tab_id);
        return;
    }
    let Some(wv) = wv_opt else {
        ensure_tab_webview(app, tab_id);
        return;
    };
    if pages::is_internal_url(&tab_url) {
        load_internal_page(app, tab_id, &wv, &tab_url);
    } else {
        reset_tab_fetch_adblock(app, tab_id, &wv);
        let ok = unsafe {
            wv.CallDevToolsProtocolMethod(
                w!("Page.reload"),
                w!(r#"{"ignoreCache":true}"#),
                None,
            )
            .is_ok()
        };
        if !ok {
            recreate_tab_webview(app, tab_id);
        }
    }
}

fn reload_tab(app: &Rc<BrowserApp>, tab_id: u64) {
    reload_tab_ex(app, tab_id, false);
}

fn reload_tab_ex(app: &Rc<BrowserApp>, tab_id: u64, allow_stop_if_loading: bool) {
    resume_tab_if_suspended(app, tab_id);
    let (wv_opt, loading, tab_url, unresponsive) = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id)
            .map(|t| {
                (
                    t.webview.clone(),
                    t.loading,
                    t.url.clone(),
                    t.renderer_unresponsive,
                )
            })
            .unwrap_or((None, false, String::new(), false))
    };
    if unresponsive {
        recreate_tab_webview(app, tab_id);
        return;
    }
    let Some(wv) = wv_opt else {
        ensure_tab_webview(app, tab_id);
        return;
    };
    if pages::is_internal_url(&tab_url) {
        load_internal_page(app, tab_id, &wv, &tab_url);
    } else if allow_stop_if_loading && loading {
        unsafe {
            let _ = wv.Stop();
        }
        // Always clear `loading` immediately on Stop so a stalled navigation can never trap Reload in a Stop loop!
        if let Some(t) = app.state.borrow_mut().tab_by_id_mut(tab_id) {
            t.loading = false;
        }
        push_ui_state(app);
    } else {
        if let Some(t) = app.state.borrow_mut().tab_by_id_mut(tab_id) {
            t.loading = false;
        }
        reset_tab_fetch_adblock(app, tab_id, &wv);
        let ok = unsafe { wv.Reload().is_ok() };
        if !ok {
            recreate_tab_webview(app, tab_id);
        }
    }
}

fn open_devtools(app: &Rc<BrowserApp>) {
    let wv_opt = app.state.borrow().focused_tab().and_then(|t| t.webview.clone());
    if let Some(wv) = wv_opt {
        unsafe {
            let mut pid = 0u32;
            if wv.BrowserProcessId(&mut pid).is_ok() && pid != 0 {
                crate::window::watch_webview_browser_process(pid);
            }
            let _ = wv.OpenDevToolsWindow();
        }
        let hwnd = app.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                    hwnd,
                    crate::window::TIMER_DEVTOOLS_BRAND,
                    280,
                    None,
                );
            }
        }
    }
}

fn print_active(app: &Rc<BrowserApp>) {
    let wv_opt = app.state.borrow().focused_tab().and_then(|t| t.webview.clone());
    if let Some(wv) = wv_opt {
        if let Ok(wv16) = wv.cast::<ICoreWebView2_16>() {
            unsafe {
                let _ = wv16.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER);
            }
        } else {
            let w = to_wide("window.print();");
            unsafe {
                let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
            }
        }
    }
}

pub fn open_external_url(app: &Rc<BrowserApp>, raw_url: &str) {
    let resolved = {
        let st = app.state.borrow();
        pages::resolve_omnibox_input(raw_url, &st.storage.settings)
    };
    create_tab(app, &resolved, "", false, true, false);
}

fn apply_saved_site_zoom(
    app: &BrowserApp,
    tab_id: u64,
    ctrl: &ICoreWebView2Controller,
    url: &str,
) {
    let target_zoom = {
        let st = app.state.borrow();
        if pages::is_internal_url(url) {
            1.0
        } else if let Some(host) = adblock::extract_host(url) {
            st.storage
                .settings
                .site_zooms
                .get(&host)
                .copied()
                .unwrap_or(1.0)
        } else {
            1.0
        }
    };
    let changed = {
        let mut st = app.state.borrow_mut();
        if let Some(tab) = st.tab_by_id_mut(tab_id) {
            if (tab.zoom - target_zoom).abs() > 0.005 {
                tab.zoom = target_zoom;
                true
            } else {
                false
            }
        } else {
            false
        }
    };
    if changed {
        unsafe {
            let _ = ctrl.SetZoomFactor(target_zoom);
        }
    }
}

fn set_zoom(app: &Rc<BrowserApp>, factor: f64) {
    let clamped = ((factor.clamp(0.25, 3.0)) * 100.0).round() / 100.0;
    let ctrl_opt = {
        let mut st = app.state.borrow_mut();
        let (ctrl, host_opt) = st
            .focused_tab_mut()
            .map(|t| {
                t.zoom = clamped;
                let h = if pages::is_internal_url(&t.url) {
                    None
                } else {
                    adblock::extract_host(&t.url)
                };
                (t.controller.clone(), h)
            })
            .unwrap_or((None, None));
        if let Some(host) = host_opt {
            if (clamped - 1.0).abs() < 0.01 {
                st.storage.settings.site_zooms.remove(&host);
            } else {
                st.storage.settings.site_zooms.insert(host, clamped);
            }
            st.storage.save_settings();
        }
        ctrl
    };
    if let Some(ctrl) = ctrl_opt {
        unsafe {
            let _ = ctrl.SetZoomFactor(clamped);
        }
    }
    push_ui_state(app);
}

fn adjust_zoom(app: &Rc<BrowserApp>, delta: f64) {
    let cur = app
        .state
        .borrow()
        .focused_tab()
        .map(|t| t.zoom)
        .unwrap_or(1.0);
    set_zoom(app, ((cur + delta) * 10.0).round() / 10.0);
}

fn toggle_tab_mute(app: &Rc<BrowserApp>, tab_id: u64) {
    let (wv_opt, new_muted) = {
        let mut st = app.state.borrow_mut();
        if let Some(tab) = st.tab_by_id_mut(tab_id) {
            tab.muted = !tab.muted;
            (tab.webview.clone(), tab.muted)
        } else {
            return;
        }
    };
    if let Some(wv) = wv_opt {
        if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
            unsafe {
                let _ = wv8.SetIsMuted(new_muted);
            }
        }
    }
    push_ui_state(app);
}

fn toggle_mute_all(app: &Rc<BrowserApp>) {
    let (new_all, wvs): (bool, Vec<ICoreWebView2>) = {
        let mut st = app.state.borrow_mut();
        st.all_muted = !st.all_muted;
        let m = st.all_muted;
        let mut list = Vec::new();
        for t in &mut st.tabs {
            t.muted = m;
            if let Some(wv) = &t.webview {
                list.push(wv.clone());
            }
        }
        st.set_toast(
            if m {
                "모든 탭 음소거됨 (Ctrl+Shift+M)"
            } else {
                "모든 탭 음소거 해제됨"
            },
            "info",
        );
        (m, list)
    };
    for wv in wvs {
        if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
            unsafe {
                let _ = wv8.SetIsMuted(new_all);
            }
        }
    }
    push_ui_state(app);
}

fn toggle_mobile_view(app: &Rc<BrowserApp>, tab_id: u64) {
    let (wv_opt, mobile) = {
        let mut st = app.state.borrow_mut();
        let res = if let Some(tab) = st.tab_by_id_mut(tab_id) {
            tab.mobile_view = !tab.mobile_view;
            Some((tab.webview.clone(), tab.mobile_view))
        } else {
            None
        };
        if let Some((_, m)) = res {
            st.set_toast(
                if m {
                    "모바일 뷰 활성화됨 (새로고침)"
                } else {
                    "데스크톱 뷰로 복원됨 (새로고침)"
                },
                "info",
            );
        }
        match res {
            Some(r) => r,
            None => return,
        }
    };
    let is_internal = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .map(|t| pages::is_internal_url(&t.url))
        .unwrap_or(false);
    if let Some(wv) = wv_opt {
        unsafe {
            if let Ok(settings) = wv.Settings() {
                if let Ok(s2) = settings.cast::<ICoreWebView2Settings2>() {
                    let ua_w = if mobile {
                        to_wide(MOBILE_USER_AGENT)
                    } else {
                        to_wide("")
                    };
                    let _ = s2.SetUserAgent(PCWSTR(ua_w.as_ptr()));
                }
            }
            if !is_internal {
                let _ = wv.Reload();
            }
        }
    }
    push_ui_state(app);
}

fn unlock_right_click(app: &Rc<BrowserApp>, tab_id: u64) {
    let wv_opt = {
        let mut st = app.state.borrow_mut();
        let wv = st.tab_by_id_mut(tab_id).and_then(|t| {
            t.right_click_unlocked = true;
            t.webview.clone()
        });
        st.set_toast("우클릭 · 드래그 방지가 해제되었습니다", "success");
        wv
    };
    if let Some(wv) = wv_opt {
        let w = to_wide(UNLOCK_RIGHT_CLICK_JS);
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
        }
    }
    push_ui_state(app);
}

fn trigger_pip(app: &Rc<BrowserApp>, tab_id: u64) {
    let wv_opt = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .and_then(|t| t.webview.clone());
    if let Some(wv) = wv_opt {
        let w = to_wide(VIDEO_PIP_JS);
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
        }
    }
}

fn translate_tab(app: &Rc<BrowserApp>, tab_id: u64) {
    let url = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .map(|t| t.url.clone())
        .unwrap_or_default();
    if url.starts_with("http://") || url.starts_with("https://") {
        let enc: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
        let tr_url = format!("https://translate.google.com/translate?sl=auto&tl=ko&u={enc}");
        create_tab(app, &tr_url, "번역 중...", false, true, false);
    } else {
        app.state.borrow_mut().set_toast("웹 페이지에서만 번역할 수 있습니다", "warn");
        push_ui_state(app);
    }
}

fn search_selected_text(app: &Rc<BrowserApp>) {
    let wv_opt = app
        .state
        .borrow()
        .focused_tab()
        .and_then(|t| t.webview.clone());
    if let Some(wv) = wv_opt {
        let app_c = Rc::clone(app);
        let cb = ExecuteScriptCompletedHandler::create(Box::new(move |_, res_json| {
            let text: String = serde_json::from_str(&res_json).unwrap_or_default();
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                let url = app_c
                    .state
                    .borrow()
                    .storage
                    .settings
                    .search_url_for(trimmed);
                create_tab(&app_c, &url, "", false, true, false);
            } else {
                app_c
                    .state
                    .borrow_mut()
                    .set_toast("먼저 페이지에서 검색할 텍스트를 드래그해 주세요", "info");
                push_ui_state(&app_c);
            }
            Ok(())
        }));
        let w = to_wide("window.getSelection().toString()");
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), &cb);
        }
    }
}

fn toggle_current_bookmark(app: &Rc<BrowserApp>) {
    open_bookmark_editor_popup(app, None);
}

fn toggle_bookmark_bar(app: &Rc<BrowserApp>) {
    {
        let mut st = app.state.borrow_mut();
        st.storage.settings.show_bookmark_bar = !st.storage.settings.show_bookmark_bar;
        st.storage.save_settings();
    }
    app.layout_webviews();
    push_ui_state(app);
    broadcast_internal_pages(app);
}

fn cycle_search_engine(app: &Rc<BrowserApp>) {
    {
        let mut st = app.state.borrow_mut();
        let next = match st.storage.settings.search_engine.as_str() {
            "google" => "naver",
            "naver" => "google",
            _ => "google",
        };
        st.storage.settings.search_engine = next.to_string();
        let label = st.storage.settings.search_engine_display();
        st.storage.save_settings();
        st.set_toast(format!("기본 검색 엔진: {label} (Alt+S)"), "info");
    }
    push_ui_state(app);
    broadcast_internal_pages(app);
}

pub fn toggle_split_view(app: &Rc<BrowserApp>) {
    let created_right = {
        let mut st = app.state.borrow_mut();
        if st.right_tab_id.is_some() {
            st.right_tab_id = None;
            st.active_pane = ActivePane::Left;
            st.set_toast("화면 분할 해제됨", "info");
            st.save_session();
            None
        } else {
            // Find another existing tab or create a new tab for the right pane
            let left_id = st.left_tab_id;
            if let Some(other) = st.tabs.iter().find(|t| Some(t.id) != left_id).map(|t| t.id) {
                st.right_tab_id = Some(other);
                st.active_pane = ActivePane::Right;
                st.set_toast("화면 분할 활성화됨 (경계선을 드래그해 크기 조절)", "success");
                st.save_session();
                Some((other, false))
            } else {
                let id = st.alloc_tab("crbrowser://newtab".into(), "새 탭".into(), false);
                st.right_tab_id = Some(id);
                st.active_pane = ActivePane::Right;
                st.set_toast("화면 분할 활성화됨", "success");
                st.save_session();
                Some((id, true))
            }
        }
    };
    if let Some((rid, _)) = created_right {
        ensure_tab_webview(app, rid);
    }
    app.layout_webviews();
    app.update_window_title();
    push_ui_state(app);
}

fn open_tab_in_split(app: &Rc<BrowserApp>, tab_id: u64) {
    {
        let mut st = app.state.borrow_mut();
        if st.left_tab_id == Some(tab_id) {
            return;
        }
        st.right_tab_id = Some(tab_id);
        st.active_pane = ActivePane::Right;
        st.save_session();
    }
    ensure_tab_webview(app, tab_id);
    // Refresh internal page data whenever switching back to an already-loaded internal tab
    let refresh_internal = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id).and_then(|t| {
            if pages::is_internal_url(&t.url) {
                Some((t.webview.clone()?, t.url.clone()))
            } else {
                None
            }
        })
    };
    if let Some((wv, url)) = refresh_internal {
        push_internal_page_data(app, &wv, &url);
    }
    app.layout_webviews();
    app.update_window_title();
    push_ui_state(app);
}

fn swap_split_panes(app: &Rc<BrowserApp>) {
    {
        let mut st = app.state.borrow_mut();
        if st.right_tab_id.is_none() {
            return;
        }
        let l = st.left_tab_id;
        st.left_tab_id = st.right_tab_id;
        st.right_tab_id = l;
        st.save_session();
    }
    app.layout_webviews();
    push_ui_state(app);
}

const CLEAR_FIND_HIGHLIGHT_JS: &str = r##"
(function(){
  try {
    if (window.CSS && CSS.highlights) {
      CSS.highlights.delete('cr-find-all');
      CSS.highlights.delete('cr-find-active');
    }
    window.__crFindState = null;
  } catch {}
})();
"##;

fn set_find_open(app: &Rc<BrowserApp>, open: bool) {
    {
        let mut st = app.state.borrow_mut();
        st.find_open = open;
        if !open {
            st.find_query.clear();
            st.find_current = 0;
            st.find_total = 0;
        }
    }
    if !open {
        let all_wvs: Vec<ICoreWebView2> = app
            .state
            .borrow()
            .tabs
            .iter()
            .filter_map(|t| t.webview.clone())
            .collect();
        let w = to_wide(CLEAR_FIND_HIGHLIGHT_JS);
        for wv in all_wvs {
            unsafe {
                let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
            }
        }
    }
    app.layout_webviews();
    push_ui_state(app);
    if open {
        let ctrl_opt = app.chrome_ctrl.borrow().clone();
        if let Some(ctrl) = ctrl_opt {
            unsafe {
                let _ = ctrl.MoveFocus(
                    webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
                );
            }
        }
        let wv_opt = app.chrome_wv.borrow().clone();
        if let Some(wv) = wv_opt {
            let w = to_wide(r#"{"type":"focus_find"}"#);
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
            }
        }
    }
}

fn run_find_in_page(app: &Rc<BrowserApp>, query: &str, backward: bool) {
    {
        let mut st = app.state.borrow_mut();
        st.find_query = query.to_string();
        if query.is_empty() {
            st.find_current = 0;
            st.find_total = 0;
        }
    }
    let wv_opt = app.state.borrow().focused_tab().and_then(|t| t.webview.clone());
    let Some(wv) = wv_opt else {
        return;
    };
    if query.is_empty() {
        let w = to_wide(CLEAR_FIND_HIGHLIGHT_JS);
        unsafe {
            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
        }
        push_ui_state(app);
        return;
    }
    let escaped = serde_json::to_string(query).unwrap_or_else(|_| "\"\"".to_string());
    // Non-destructive CSS Custom Highlight API finder (zero DOM mutation + accurate match count!)
    let js = format!(
        r##"(function(){{
  const q = {escaped};
  const back = {backward};
  const ql = q.toLowerCase();
  const report = (cur, tot) => {{
    try {{ window.chrome?.webview?.postMessage({{ __cr_ext: 'find_count', current: cur, total: tot }}); }} catch {{}}
  }};
  if (!window.CSS || !CSS.highlights || typeof Highlight === 'undefined') {{
    const ok = window.find(q, false, back, true, false, false, false);
    report(ok ? 1 : 0, ok ? 1 : 0);
    return;
  }}
  if (!document.getElementById('__cr_find_hl_style')) {{
    const st = document.createElement('style');
    st.id = '__cr_find_hl_style';
    st.textContent = '::highlight(cr-find-all){{background:#facc15;color:#111;}}::highlight(cr-find-active){{background:#f97316;color:#fff;}}';
    (document.head || document.documentElement).appendChild(st);
  }}
  let state = window.__crFindState;
  const stale = !state || state.q !== ql || !state.ranges.every(r => r.startContainer && r.startContainer.isConnected);
  if (stale) {{
    const ranges = [];
    const visCache = new WeakMap();
    const isVisibleEl = (el) => {{
      if (!el) return false;
      if (visCache.has(el)) return visCache.get(el);
      let ok = true;
      try {{
        if (el.closest('[hidden],template,script,style,noscript,textarea')) {{
          ok = false;
        }} else if (el.getClientRects().length === 0) {{
          ok = false;
        }} else {{
          const cs = getComputedStyle(el);
          if (cs.display === 'none' || cs.visibility === 'hidden' || cs.visibility === 'collapse') {{
            ok = false;
          }}
        }}
      }} catch {{}}
      visCache.set(el, ok);
      return ok;
    }};
    const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {{
      acceptNode(node) {{
        const p = node.parentElement;
        if (!p) return NodeFilter.FILTER_REJECT;
        const tag = p.tagName;
        if (tag === 'SCRIPT' || tag === 'STYLE' || tag === 'NOSCRIPT' || tag === 'TEMPLATE' || tag === 'TEXTAREA') return NodeFilter.FILTER_REJECT;
        if (!node.nodeValue || !node.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
        if (!isVisibleEl(p)) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }}
    }});
    let n;
    while ((n = walker.nextNode())) {{
      const text = n.nodeValue.toLowerCase();
      let idx = 0;
      while ((idx = text.indexOf(ql, idx)) !== -1) {{
        try {{
          const r = document.createRange();
          r.setStart(n, idx);
          r.setEnd(n, idx + ql.length);
          const rects = r.getClientRects();
          if (rects.length > 0 && (rects[0].width > 0 || rects[0].height > 0)) {{
            ranges.push(r);
            if (ranges.length >= 1500) break;
          }}
        }} catch {{}}
        idx += ql.length;
      }}
      if (ranges.length >= 1500) break;
    }}
    state = {{ q: ql, ranges, idx: -1 }};
    window.__crFindState = state;
  }}
  const tot = state.ranges.length;
  if (tot === 0) {{
    CSS.highlights.delete('cr-find-all');
    CSS.highlights.delete('cr-find-active');
    report(0, 0);
    return;
  }}
  if (state.idx < 0) {{
    state.idx = back ? tot - 1 : 0;
  }} else {{
    state.idx = (state.idx + (back ? -1 : 1) + tot) % tot;
  }}
  CSS.highlights.set('cr-find-all', new Highlight(...state.ranges));
  const act = state.ranges[state.idx];
  CSS.highlights.set('cr-find-active', new Highlight(act));
  try {{
    const rect = act.getBoundingClientRect();
    if (rect && (rect.width > 0 || rect.height > 0)) {{
      let handled = false;
      let sc = act.startContainer.parentElement;
      while (sc && sc !== document.body && sc !== document.documentElement) {{
        const cs = getComputedStyle(sc);
        if ((cs.overflowY === 'auto' || cs.overflowY === 'scroll') && sc.scrollHeight > sc.clientHeight + 2) {{
          const sr = sc.getBoundingClientRect();
          if (rect.top < sr.top + 24 || rect.bottom > sr.bottom - 24) {{
            sc.scrollTop += rect.top - sr.top - sr.height / 2 + rect.height / 2;
          }}
          handled = true;
          break;
        }}
        sc = sc.parentElement;
      }}
      if (!handled && (rect.top < 48 || rect.bottom > window.innerHeight - 48)) {{
        window.scrollBy({{ top: rect.top - window.innerHeight / 2 + rect.height / 2, left: 0, behavior: 'smooth' }});
      }}
    }} else {{
      const el = act.startContainer.parentElement;
      if (el && el.scrollIntoView) el.scrollIntoView({{ block: 'center', inline: 'nearest', behavior: 'smooth' }});
    }}
  }} catch {{}}
  report(state.idx + 1, tot);
}})();"##
    );
    let w = to_wide(&js);
    unsafe {
        let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
    }
}

fn toggle_site_adblock(app: &Rc<BrowserApp>) {
    let focused = app.state.borrow().focused_tab_id();
    let tab_id = match focused {
        Some(id) => id,
        None => return,
    };
    let host = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .and_then(|t| adblock::extract_host(&t.url))
        .unwrap_or_default();
    if host.is_empty() {
        return;
    }
    {
        let mut st = app.state.borrow_mut();
        if adblock::remove_matching_whitelist_entries(
            &host,
            &mut st.storage.settings.adblock_whitelist,
        ) {
            st.set_toast(format!("'{host}' 광고 차단 활성화됨"), "success");
        } else {
            st.storage.settings.adblock_whitelist.push(host.clone());
            st.set_toast(format!("'{host}' 광고 차단 예외(허용) 등록됨"), "info");
        }
        st.storage.save_settings();
    }
    force_sync_adblock_to_all_tabs(app);
    reload_tab(app, tab_id);
    push_ui_state(app);
    broadcast_internal_pages(app);
}

fn toggle_site_popup_whitelist(app: &Rc<BrowserApp>) {
    let host = app
        .state
        .borrow()
        .focused_tab()
        .and_then(|t| adblock::extract_host(&t.url))
        .unwrap_or_default();
    if host.is_empty() {
        app.state
            .borrow_mut()
            .set_toast("현재 페이지에는 팝업 설정을 적용할 도메인이 없습니다", "warn");
        push_ui_state(app);
        return;
    }
    {
        let mut st = app.state.borrow_mut();
        if adblock::remove_matching_whitelist_entries(
            &host,
            &mut st.storage.settings.popup_whitelist,
        ) {
            st.set_toast(format!("'{host}' 팝업 차단으로 변경됨"), "info");
        } else {
            st.storage.settings.popup_whitelist.push(host.clone());
            st.set_toast(format!("'{host}' 팝업 항상 허용으로 변경됨"), "success");
        }
        st.storage.save_settings();
    }
    push_ui_state(app);
    broadcast_internal_pages(app);
}

fn allow_and_open_blocked_popup(app: &Rc<BrowserApp>, popup_url: &str) {
    let host = app
        .state
        .borrow()
        .focused_tab()
        .and_then(|t| adblock::extract_host(&t.url))
        .unwrap_or_default();
    {
        let mut st = app.state.borrow_mut();
        if !host.is_empty()
            && !adblock::is_host_whitelisted(&host, &st.storage.settings.popup_whitelist)
        {
            st.storage.settings.popup_whitelist.push(host);
            st.storage.save_settings();
        }
        if let Some(t) = st.focused_tab_mut() {
            t.blocked_popups.retain(|u| u != popup_url);
        }
    }
    create_tab(app, popup_url, "", false, true, false);
}

pub fn suspend_idle_tabs(app: &Rc<BrowserApp>) {
    let mins = app.state.borrow().storage.settings.auto_sleep_minutes;
    if mins == 0 {
        return;
    }
    let threshold_ms = (mins as u64) * 60_000;
    let now = now_millis();
    let targets: Vec<(u64, ICoreWebView2)> = {
        let st = app.state.borrow();
        st.tabs
            .iter()
            .filter(|t| {
                Some(t.id) != st.left_tab_id
                    && Some(t.id) != st.right_tab_id
                    && !t.suspended
                    && !t.audible
                    && now.saturating_sub(t.last_active_ms) >= threshold_ms
            })
            .filter_map(|t| t.webview.clone().map(|w| (t.id, w)))
            .collect()
    };
    for (tid, wv) in targets {
        suspend_tab_wv(app, tid, &wv);
    }
}

fn optimize_memory_now(app: &Rc<BrowserApp>) {
    let targets: Vec<(u64, ICoreWebView2)> = {
        let st = app.state.borrow();
        st.tabs
            .iter()
            .filter(|t| {
                Some(t.id) != st.left_tab_id
                    && Some(t.id) != st.right_tab_id
                    && !t.suspended
                    && !t.audible
            })
            .filter_map(|t| t.webview.clone().map(|w| (t.id, w)))
            .collect()
    };
    let count = targets.len();
    for (tid, wv) in targets {
        suspend_tab_wv(app, tid, &wv);
    }
    sync_tabs_memory_target_level(app, false);
    release_idle_aux_webviews_now(app);
    app.trim_process_memory();
    crate::window::spawn_measure_browser_memory(app.hwnd.get(), true);
    app.state.borrow_mut().set_toast(
        if count > 0 {
            format!("메모리 최적화 완료 (백그라운드 탭 {count}개 절전 전환)")
        } else {
            "메모리가 최적화되었습니다".to_string()
        },
        "success",
    );
    push_ui_state(app);
    broadcast_internal_pages(app);
}

fn suspend_tab_wv(app: &Rc<BrowserApp>, tab_id: u64, wv: &ICoreWebView2) {
    if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
        // Disarm CDP Fetch before TrySuspend so an in-flight paused request cannot wedge a sleeping tab.
        sync_tab_fetch_adblock(app, tab_id, wv, false);
        let host_opt = app
            .state
            .borrow()
            .tab_by_id(tab_id)
            .and_then(|t| t.host_ref.clone());
        let app_fallback = Rc::clone(app);
        let wv_c = wv.clone();
        let wv3_c = wv3.clone();
        let h = TrySuspendCompletedHandler::create(Box::new(move |res, ok| {
            let Some((app_c, cur_tab_id)) = (match host_opt.as_ref() {
                Some(hr) => hr.resolve(),
                None => Some((Rc::clone(&app_fallback), tab_id)),
            }) else {
                return Ok(());
            };
            if res.is_ok() && ok {
                let should_resume = {
                    let mut st = app_c.state.borrow_mut();
                    let exists = st.tab_by_id(cur_tab_id).is_some();
                    let vis = st.left_tab_id == Some(cur_tab_id)
                        || st.right_tab_id == Some(cur_tab_id);
                    if exists && !vis {
                        if let Some(t) = st.tab_by_id_mut(cur_tab_id) {
                            t.suspended = true;
                        }
                        false
                    } else {
                        true
                    }
                };
                if should_resume {
                    unsafe {
                        let _ = wv3_c.Resume();
                    }
                    restore_tab_fetch_adblock(&app_c, cur_tab_id, &wv_c);
                } else {
                    push_ui_state(&app_c);
                    broadcast_internal_pages(&app_c);
                }
            } else {
                // Suspend declined (e.g. WebSocket/audio/unload handler): re-arm Fetch cleanly.
                restore_tab_fetch_adblock(&app_c, cur_tab_id, &wv_c);
            }
            Ok(())
        }));
        unsafe {
            let _ = wv3.TrySuspend(&h);
        }
    }
}

fn resume_tab_if_suspended(app: &Rc<BrowserApp>, tab_id: u64) {
    let (wv_opt, was_flagged) = {
        let mut st = app.state.borrow_mut();
        if let Some(t) = st.tab_by_id_mut(tab_id) {
            let flagged = t.suspended;
            t.suspended = false;
            (t.webview.clone(), flagged)
        } else {
            (None, false)
        }
    };
    if let Some(wv) = wv_opt {
        if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
            let mut is_wv_susp = windows::Win32::Foundation::BOOL(0);
            let live_susp = unsafe { wv3.IsSuspended(&mut is_wv_susp).is_ok() }
                && is_wv_susp.as_bool();
            if was_flagged || live_susp {
                unsafe {
                    let _ = wv3.Resume();
                }
                restore_tab_fetch_adblock(app, tab_id, &wv);
            }
        }
    }
}

fn clear_all_browsing_data(app: &Rc<BrowserApp>) {
    let wv_opt = app
        .state
        .borrow()
        .tabs
        .iter()
        .find_map(|t| t.webview.clone());
    if let Some(wv) = wv_opt {
        if let Ok(wv13) = wv.cast::<ICoreWebView2_13>() {
            if let Ok(profile) = unsafe { wv13.Profile() } {
                if let Ok(p2) = profile.cast::<ICoreWebView2Profile2>() {
                    let h = ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(())));
                    unsafe {
                        let _ = p2.ClearBrowsingDataAll(&h);
                    }
                }
            }
        }
    }
    {
        let mut st = app.state.borrow_mut();
        st.storage.history.clear();
        st.storage.downloads.retain(|d| d.state == "in_progress");
        st.storage.save_history();
        st.storage.save_downloads();
        st.set_toast("모든 브라우징 데이터(쿠키·캐시·방문기록)가 삭제되었습니다", "success");
    }
    push_ui_state(app);
    broadcast_internal_pages(app);
    refresh_downloads_popup_if_open(app);
}

fn build_omnibox_suggestions(
    app: &BrowserApp,
    query: &str,
    remote_suggestions: &[String],
) -> Value {
    let q = query.trim().to_lowercase();
    let st = app.state.borrow();
    let mut items: Vec<Value> = Vec::new();

    if !q.is_empty() {
        // 1. Instant Calculator result (e.g. `12,800 * 1.1`, `(1920 + 1080) / 2`)
        if let Some(ans) = pages::eval_math_expression(query) {
            items.push(json!({
                "kind": "calc",
                "title": format!("= {ans}"),
                "subtitle": format!("{} = {ans} (클릭하여 결과 복사)", query.trim()),
                "url": "",
                "value": ans,
            }));
        }

        // 2. Bang keyword search preview (y/n/g/gh/w/d/m) or direct URL navigation vs default search
        let trimmed = query.trim();
        let is_bang = if let Some((label, bq, burl)) = pages::resolve_bang_search(query) {
            items.push(json!({
                "kind": "bang",
                "title": format!("[{label}] '{bq}' 검색"),
                "url": burl,
                "raw": trimmed,
            }));
            true
        } else if pages::looks_like_url(trimmed) {
            let resolved = pages::resolve_omnibox_input(trimmed, &st.storage.settings);
            items.push(json!({
                "kind": "url",
                "title": trimmed,
                "subtitle": format!("{resolved} — 사이트로 이동"),
                "url": resolved,
                "raw": trimmed,
            }));
            let engine = st.storage.settings.search_engine_display();
            items.push(json!({
                "kind": "search",
                "title": format!("'{trimmed}' — {engine} 검색"),
                "url": st.storage.settings.search_url_for(trimmed),
                "raw": trimmed,
            }));
            false
        } else {
            // Default search suggestion item
            let engine = st.storage.settings.search_engine_display();
            items.push(json!({
                "kind": "search",
                "title": format!("'{trimmed}' — {engine} 검색"),
                "url": st.storage.settings.search_url_for(trimmed),
                "raw": trimmed,
            }));
            false
        };

        // Matching bookmarks (up to 3)
        let mut bm_added = 0usize;
        for b in &st.storage.bookmarks {
            if b.title.to_lowercase().contains(&q) || b.url.to_lowercase().contains(&q) {
                items.push(json!({
                    "kind": "bookmark",
                    "title": b.title,
                    "url": b.url,
                }));
                bm_added += 1;
                if bm_added >= 3 {
                    break;
                }
            }
        }

        // Matching history (up to 3)
        let mut hist_added = 0usize;
        for h in &st.storage.history {
            if items.iter().any(|it| it["url"].as_str() == Some(&h.url)) {
                continue;
            }
            if h.title.to_lowercase().contains(&q) || h.url.to_lowercase().contains(&q) {
                items.push(json!({
                    "kind": "history",
                    "title": h.title,
                    "url": h.url,
                }));
                hist_added += 1;
                if hist_added >= 3 {
                    break;
                }
            }
        }

        // Live remote search suggestions (Google/Naver)
        if !is_bang && !remote_suggestions.is_empty() {
            let engine = st.storage.settings.search_engine_display();
            for s in remote_suggestions {
                if items.len() >= 9 {
                    break;
                }
                let url = st.storage.settings.search_url_for(s);
                if items.iter().any(|it| it["url"].as_str() == Some(&url)) {
                    continue;
                }
                items.push(json!({
                    "kind": "suggest",
                    "title": s,
                    "subtitle": format!("{engine} 추천 검색어"),
                    "url": url,
                    "raw": s,
                }));
            }
        }
    }

    json!({
        "kind": "omnibox",
        "query": query,
        "items": items,
        "theme": st.storage.settings.theme,
        "accent": st.storage.settings.accent_color,
    })
}

fn handle_chrome_message(app: &Rc<BrowserApp>, json_str: &str) {
    let Ok(v) = serde_json::from_str::<Value>(json_str) else {
        return;
    };
    let msg_type = v["type"].as_str().unwrap_or("");
    match msg_type {
        "chrome_ready" => {
            app.last_chrome_bm_sig.set(0);
            push_ui_state(app);
        }
        "vtabs_ready" => {
            flush_ui_state_now(app);
        }
        "toggle_vertical_tabs" => toggle_vertical_tabs(app),
        "toggle_vertical_tabs_collapse" => toggle_vertical_tabs_collapse(app),
        "dedupe_tabs" => dedupe_tabs(app),
        "window_drag" => app.post_deferred(DeferredAction::StartWindowDrag),
        "window_minimize" => app.minimize(),
        "window_toggle_maximize" => app.toggle_maximize(),
        "window_close" => app.post_deferred(DeferredAction::CloseWindow),
        "toggle_always_on_top" => app.toggle_always_on_top(),
        "new_tab" => {
            let url = v["url"].as_str().unwrap_or("crbrowser://newtab");
            create_tab(app, url, "", false, true, false);
            if url == "crbrowser://newtab" {
                focus_omnibox(app);
            }
        }
        "activate_tab" => {
            if let Some(id) = v["id"].as_u64() {
                activate_tab(app, id);
            }
        }
        "close_tab" => {
            if let Some(id) = v["id"].as_u64() {
                close_tab(app, id);
            }
        }
        "reorder_tab" => {
            if let (Some(from), Some(to)) = (v["from"].as_u64(), v["to"].as_u64()) {
                let after = v["after"].as_bool().unwrap_or(false);
                if app.state.borrow_mut().reorder_tab_ex(from, to, after) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "reorder_group" => {
            if let (Some(gid), Some(to_idx)) = (v["group_id"].as_str(), v["to_index"].as_u64()) {
                if app.state.borrow_mut().reorder_group(gid, to_idx as usize) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "merge_preview_index" => {
            let idx = v["index"].as_u64().map(|n| n as usize);
            app.drag_insert_index.set(idx);
        }
        "move_tab_edge" => {
            if let Some(id) = v["id"].as_u64() {
                let to_end = v["to_end"].as_bool().unwrap_or(true);
                if app.state.borrow_mut().move_tab_to_edge(id, to_end) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "move_tab_step" => {
            if let Some(id) = v["id"].as_u64() {
                let delta = v["delta"].as_i64().unwrap_or(0) as isize;
                if app.state.borrow_mut().move_tab_step(id, delta) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "toggle_tab_mute" => {
            if let Some(id) = v["id"].as_u64() {
                toggle_tab_mute(app, id);
            }
        }
        "navigate" => {
            if let Some(input) = v["input"].as_str() {
                navigate_active(app, input);
            }
        }
        "back" => go_back(app),
        "forward" => go_forward(app),
        "reload" => reload_or_stop_active(app),
        "home" => {
            let home = app.state.borrow().storage.settings.home_url.clone();
            navigate_active(app, &home);
        }
        "toggle_bookmark" => toggle_current_bookmark(app),
        "open_bookmark_editor_popup" => {
            let x = v["x"].as_i64().unwrap_or(760) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            open_bookmark_editor_popup(app, Some((x, y)));
        }
        "open_bookmark_folder_popup" => {
            if let Some(folder) = v["folder"].as_str() {
                let x = v["x"].as_i64().unwrap_or(80) as i32;
                let y = v["y"].as_i64().unwrap_or(114) as i32;
                open_bookmark_folder_popup(app, folder, x, y);
            }
        }
        "open_bookmark_menu" => {
            if let Some(id) = v["id"].as_str() {
                let x = v["x"].as_i64().unwrap_or(120) as i32;
                let y = v["y"].as_i64().unwrap_or(114) as i32;
                open_bookmark_menu(app, id, x, y);
            }
        }
        "open_bookmark_folder_menu" => {
            if let Some(folder) = v["folder"].as_str() {
                let x = v["x"].as_i64().unwrap_or(120) as i32;
                let y = v["y"].as_i64().unwrap_or(114) as i32;
                open_bookmark_folder_menu(app, folder, x, y);
            }
        }
        "open_bookmark_overflow_popup" => {
            let x = v["x"].as_i64().unwrap_or(900) as i32;
            let y = v["y"].as_i64().unwrap_or(114) as i32;
            open_bookmark_overflow_popup(app, x, y);
        }
        "move_bookmark_to_folder" => {
            if let (Some(id), Some(folder)) = (v["id"].as_str(), v["folder"].as_str()) {
                if app.state.borrow_mut().storage.move_bookmark_to_folder(id, folder) {
                    app.state
                        .borrow_mut()
                        .set_toast(format!("북마크를 '{folder}' 폴더로 이동했습니다"), "success");
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "reorder_bookmark" => {
            if let (Some(from), Some(to)) = (v["from"].as_str(), v["to"].as_str()) {
                if app.state.borrow_mut().storage.reorder_bookmark(from, to) {
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "open_bookmark" => {
            if let Some(url) = v["url"].as_str() {
                let new_tab = v["new_tab"].as_bool().unwrap_or(false);
                if new_tab {
                    create_tab(app, url, "", false, true, false);
                } else {
                    navigate_active(app, url);
                }
            }
        }
        "delete_bookmark" => {
            if let Some(id) = v["id"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage.bookmarks.retain(|b| b.id != id);
                st.storage.save_bookmarks();
                st.set_toast("북마크가 삭제되었습니다", "info");
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "toggle_split" => toggle_split_view(app),
        "swap_split" => swap_split_panes(app),
        "find_query" => {
            let q = v["query"].as_str().unwrap_or("");
            let back = v["backward"].as_bool().unwrap_or(false);
            run_find_in_page(app, q, back);
        }
        "find_close" => set_find_open(app, false),
        "omnibox_input" => {
            let q = v["query"].as_str().unwrap_or("");
            let x = v["x"].as_i64().unwrap_or(140) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            let w = v["w"].as_i64().unwrap_or(520) as i32;
            let fetch_remote = v["fetch_remote"].as_bool().unwrap_or(false);
            let payload = build_omnibox_suggestions(app, q, &[]);
            let urls: Vec<String> = payload["items"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|it| it["url"].as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let count = urls.len();
            let (suggest_req, engine_name) = {
                let mut st = app.state.borrow_mut();
                st.omnibox_query = q.to_string();
                st.omnibox_anchor = (x, y, w);
                st.omnibox_suggest_seq = st.omnibox_suggest_seq.wrapping_add(1);
                let seq = st.omnibox_suggest_seq;
                let trimmed = q.trim();
                let looks_url = pages::looks_like_url(trimmed);
                let want = fetch_remote
                    && st.storage.settings.search_suggestions
                    && trimmed.len() >= 2
                    && !looks_url
                    && pages::resolve_bang_search(trimmed).is_none()
                    && pages::eval_math_expression(trimmed).is_none();
                (
                    if want { Some(seq) } else { None },
                    st.storage.settings.search_engine.clone(),
                )
            };
            if count == 0 {
                let is_omni = app.state.borrow().popup_kind == PopupKind::Omnibox;
                if is_omni {
                    app.hide_popup();
                }
            } else {
                {
                    let mut st = app.state.borrow_mut();
                    st.omnibox_urls = urls;
                    st.omnibox_selected = None;
                }
                let h = (count as i32 * 44 + 14).min(380);
                if let Ok(s) = serde_json::to_string(&payload) {
                    app.show_popup(PopupKind::Omnibox, x, y, w.max(360), h, true, &s);
                }
            }
            if let Some(seq) = suggest_req {
                extensions::spawn_search_suggest(
                    app.hwnd.get(),
                    crate::window::WM_APP_SUGGEST_RESULT,
                    seq,
                    None,
                    engine_name,
                    q.trim().to_string(),
                );
            }
        }
        "omnibox_suggest_fetch" => {
            let q = v["query"].as_str().unwrap_or("").trim();
            let req = {
                let mut st = app.state.borrow_mut();
                let looks_url = pages::looks_like_url(q);
                if st.popup_kind == PopupKind::Omnibox
                    && st.storage.settings.search_suggestions
                    && st.omnibox_query.trim() == q
                    && q.len() >= 2
                    && !looks_url
                    && pages::resolve_bang_search(q).is_none()
                    && pages::eval_math_expression(q).is_none()
                {
                    st.omnibox_suggest_seq = st.omnibox_suggest_seq.wrapping_add(1);
                    Some((st.omnibox_suggest_seq, st.storage.settings.search_engine.clone()))
                } else {
                    None
                }
            };
            if let Some((seq, engine_name)) = req {
                extensions::spawn_search_suggest(
                    app.hwnd.get(),
                    crate::window::WM_APP_SUGGEST_RESULT,
                    seq,
                    None,
                    engine_name,
                    q.to_string(),
                );
            }
        }
        "omnibox_nav" => {
            let dir = v["dir"].as_i64().unwrap_or(1);
            let sel_opt = {
                let mut st = app.state.borrow_mut();
                if st.popup_kind != PopupKind::Omnibox || st.omnibox_urls.is_empty() {
                    None
                } else {
                    let len = st.omnibox_urls.len();
                    let next = match st.omnibox_selected {
                        None => {
                            if dir >= 0 {
                                0
                            } else {
                                len - 1
                            }
                        }
                        Some(cur) => {
                            if dir >= 0 {
                                (cur + 1) % len
                            } else {
                                (cur + len - 1) % len
                            }
                        }
                    };
                    st.omnibox_selected = Some(next);
                    Some(next)
                }
            };
            if let Some(sel) = sel_opt {
                let wv_opt = app.popup_wv.borrow().clone();
                if let Some(wv) = wv_opt {
                    let msg = json!({ "kind": "omnibox_select", "index": sel }).to_string();
                    let w = to_wide(&msg);
                    unsafe {
                        let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                    }
                }
            }
        }
        "omnibox_submit" => {
            let (picked, query_snapshot) = {
                let st = app.state.borrow();
                let p = if st.popup_kind == PopupKind::Omnibox {
                    st.omnibox_selected
                        .and_then(|i| st.omnibox_urls.get(i).cloned())
                } else {
                    None
                };
                (p, st.omnibox_query.clone())
            };
            app.hide_popup();
            if let Some(url) = picked {
                if !url.is_empty() {
                    navigate_active(app, &url);
                } else if let Some(ans) = pages::eval_math_expression(&query_snapshot) {
                    // User selected the Calculator row and pressed Enter -> copy via Win32 clipboard!
                    if crate::window::copy_text_to_clipboard(&ans) {
                        app.state
                            .borrow_mut()
                            .set_toast(format!("계산 결과 '{ans}' 복사됨"), "success");
                    } else {
                        app.state
                            .borrow_mut()
                            .set_toast("클립보드 복사에 실패했습니다", "warn");
                    }
                    push_ui_state(app);
                } else if let Some(input) = v["input"].as_str() {
                    navigate_active(app, input);
                }
            } else if let Some(input) = v["input"].as_str() {
                navigate_active(app, input);
            }
        }
        "hide_omnibox_popup" => {
            let is_omni = app.state.borrow().popup_kind == PopupKind::Omnibox;
            if is_omni {
                app.hide_popup();
            }
        }
        "hide_popup" => app.hide_popup(),
        "open_in_browser" => {
            let url = app.state.borrow().focused_tab().map(|t| t.url.clone());
            if let Some(u) = url {
                open_url_in_normal_browser(app, &u);
            }
        }
        "open_app_window" => open_current_as_app_window(app),
        "create_app_shortcut" => create_current_app_shortcut(app),
        "open_main_menu" => {
            if app.state.borrow().popup_kind == PopupKind::MainMenu {
                app.hide_popup();
                return;
            }
            let x = v["x"].as_i64().unwrap_or(900) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            let snap = app.state.borrow().ui_snapshot();
            let h = if snap.app_mode {
                352
            } else if snap.can_reopen_closed {
                548
            } else {
                516
            };
            let payload = json!({ "kind": "main_menu", "state": snap, "reset": true });
            if let Ok(s) = serde_json::to_string(&payload) {
                app.show_popup(PopupKind::MainMenu, x - 284, y, 294, h, false, &s);
            }
        }
        "open_tab_menu" => {
            let Some(tab_id) = v["id"].as_u64() else {
                return;
            };
            let x = v["x"].as_i64().unwrap_or(100) as i32;
            let raw_y = v["y"].as_i64().unwrap_or(42) as i32;
            let y = if v["from_vtabs"].as_bool().unwrap_or(false) {
                app.state.borrow().chrome_height_logical() + raw_y
            } else {
                raw_y
            };
            let other_windows: Vec<_> =
                crate::window::find_other_crbrowser_windows_info(app.hwnd.get())
                    .into_iter()
                    .take(6)
                    .map(|(h, title)| {
                        json!({
                            "hwnd": h.0 as isize,
                            "title": title,
                        })
                    })
                    .collect();
            let has_other_win = !other_windows.is_empty();
            let tab_info = {
                let st = app.state.borrow();
                let pos = st.tabs.iter().position(|t| t.id == tab_id);
                let pin_count = st.tabs.iter().filter(|t| t.pinned).count();
                st.tab_by_id(tab_id).map(|t| {
                    let (sec_start, sec_end) = if t.pinned {
                        (0usize, pin_count)
                    } else {
                        (pin_count, st.tabs.len())
                    };
                    let idx = pos.unwrap_or(sec_start);
                    let can_move_left = idx > sec_start;
                    let can_move_right = idx + 1 < sec_end;
                    json!({
                        "kind": "tab_menu",
                        "tab": {
                            "id": t.id,
                            "pinned": t.pinned,
                            "group_id": t.group_id,
                            "muted": t.muted,
                            "mobile_view": t.mobile_view,
                            "right_click_unlocked": t.right_click_unlocked,
                        },
                        "groups": st.groups,
                        "can_reopen": !st.closed_tabs.is_empty(),
                        "split_active": st.right_tab_id.is_some(),
                        "has_other_window": has_other_win,
                        "other_windows": other_windows,
                        "tab_count": st.tabs.len(),
                        "can_move_left": can_move_left,
                        "can_move_right": can_move_right,
                        "is_vtabs": st.storage.settings.vertical_tabs,
                        "theme": st.storage.settings.theme,
                        "accent": st.storage.settings.accent_color,
                    })
                })
            };
            if let Some(payload) = tab_info {
                if let Ok(s) = serde_json::to_string(&payload) {
                    app.show_popup(PopupKind::TabMenu(tab_id), x, y, 268, 560, false, &s);
                }
            }
        }
        "open_shield_popup" => {
            if app.state.borrow().popup_kind == PopupKind::Shield {
                app.hide_popup();
                return;
            }
            let x = v["x"].as_i64().unwrap_or(700) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            let snap = app.state.borrow().ui_snapshot();
            let pop_count = snap
                .active
                .as_ref()
                .map(|a| a.blocked_popups.len())
                .unwrap_or(0);
            let dom_count = snap
                .active
                .as_ref()
                .map(|a| a.blocked_domains.len())
                .unwrap_or(0);
            let has_host = snap
                .active
                .as_ref()
                .map(|a| !a.host.is_empty())
                .unwrap_or(false);
            let base_h = if has_host { 324 } else { 236 };
            let extra_dom = if dom_count > 0 { 32 + dom_count.min(6) * 30 } else { 0 };
            let extra_pop = if pop_count > 0 { 28 + pop_count.min(3) * 34 } else { 0 };
            let h = ((base_h + extra_dom + extra_pop) as i32).min(560);
            let payload = json!({ "kind": "shield", "state": snap });
            if let Ok(s) = serde_json::to_string(&payload) {
                app.show_popup(PopupKind::Shield, x - 290, y, 340, h, false, &s);
            }
        }
        "open_downloads_popup" => {
            close_native_download_dialog(app);
            if app.state.borrow().popup_kind == PopupKind::Downloads {
                app.hide_popup();
                return;
            }
            let x = v["x"].as_i64().unwrap_or(800) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            let (dls, theme, accent): (Vec<DownloadRecord>, String, String) = {
                let st = app.state.borrow();
                (
                    st.storage.downloads.iter().take(8).cloned().collect(),
                    st.storage.settings.theme.clone(),
                    st.storage.settings.accent_color.clone(),
                )
            };
            let h = crate::state::downloads_popup_height_logical(&dls);
            let payload = json!({ "kind": "downloads", "downloads": dls, "theme": theme, "accent": accent });
            if let Ok(s) = serde_json::to_string(&payload) {
                app.show_popup(PopupKind::Downloads, x - 330, y, 360, h, false, &s);
            }
        }
        "open_update_popup" => {
            if app.state.borrow().popup_kind == PopupKind::Update {
                app.hide_popup();
                return;
            }
            let x = v["x"].as_i64().unwrap_or(800) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            open_update_popup(app, Some((x, y)));
        }
        "zoom_reset" => set_zoom(app, 1.0),
        "page_translate" => {
            let focused = app.state.borrow().focused_tab_id();
            if let Some(id) = focused {
                toggle_page_translate(app, id);
            }
        }
        "tts_reader" => {
            let focused = app.state.borrow().focused_tab_id();
            if let Some(id) = focused {
                toggle_tts_reader(app, id);
            }
        }
        "reader_mode" => {
            let focused = app.state.borrow().focused_tab_id();
            if let Some(id) = focused {
                toggle_reader_mode(app, id);
            }
        }
        "tab_drag_start" => {
            if let Some(id) = v["id"].as_u64() {
                app.drag_active_tab.set(Some(id));
                app.drag_dock_side.set(None);
                app.drag_single_win_offset.set(None);
            }
        }
        "tab_drag_detach_preview" => {
            if let Some(id) = v["id"].as_u64() {
                let active = v["active"].as_bool().unwrap_or(false);
                handle_tab_drag_detach_preview(app, id, active);
            }
        }
        "tab_drag_move" => {
            if let Some(id) = v["id"].as_u64() {
                handle_tab_drag_move(app, id);
            }
        }
        "tab_drag_cancel" => {
            cancel_active_tab_drag(app);
        }
        "tab_drag_end" => {
            if let Some(id) = v["id"].as_u64() {
                let dropped_inside = v["dropped_inside"].as_bool().unwrap_or(false);
                let cancelled = v["cancelled"].as_bool().unwrap_or(false);
                handle_tab_drag_end(app, id, dropped_inside, cancelled);
            }
        }
        "open_qr_popup" => {
            let x = v["x"].as_i64().unwrap_or(700) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            open_qr_popup(app, Some((x, y)));
        }
        "open_side_panel" => {
            open_side_panel(app, "notes");
        }
        "open_command_palette" => open_command_palette(app),
        "open_site_info_popup" => {
            let x = v["x"].as_i64().unwrap_or(140) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            open_site_info_popup(app, x, y);
        }
        "open_profile_popup" => {
            let x = v["x"].as_i64().unwrap_or(920) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            open_profile_popup(app, x, y);
        }
        "open_extensions_popup" => {
            let x = v["x"].as_i64().unwrap_or(840) as i32;
            let y = v["y"].as_i64().unwrap_or(82) as i32;
            open_extensions_popup(app, x, y);
        }
        "open_workspaces_popup" => {
            let x = v["x"].as_i64().unwrap_or(120) as i32;
            let y = v["y"].as_i64().unwrap_or(42) as i32;
            open_workspaces_popup(app, x, y);
        }
        "toggle_group_collapse" => {
            if let Some(gid) = v["group_id"].as_str() {
                {
                    let mut st = app.state.borrow_mut();
                    if let Some(g) = st.groups.iter_mut().find(|x| x.id == gid) {
                        g.collapsed = !g.collapsed;
                    }
                    st.save_session();
                }
                push_ui_state(app);
            }
        }
        _ => {}
    }
}

fn handle_popup_message(app: &Rc<BrowserApp>, json_str: &str) {
    let Ok(v) = serde_json::from_str::<Value>(json_str) else {
        return;
    };
    let action = v["action"].as_str().unwrap_or("");
    if action == "open_main_submenu" {
        if let Some(sub) = v["sub"].as_str() {
            let row_y = v["row_y"].as_i64().unwrap_or(0) as i32;
            let snap = app.state.borrow().ui_snapshot();
            let sub_h = match sub {
                "layout" => if snap.split_active { 314 } else { 282 },
                "page" => 602,
                "more" => 294,
                "closed" => {
                    let n = snap.recent_closed.len().clamp(1, 10) as i32;
                    (86 + n * 34).min(420)
                }
                _ => 280,
            };
            let payload = json!({
                "kind": "main_submenu",
                "sub": sub,
                "state": snap,
            });
            if let Ok(s) = serde_json::to_string(&payload) {
                app.show_submenu(278, sub_h, row_y, &s);
            }
        }
        return;
    }
    if action == "close_main_submenu" {
        app.hide_submenu();
        return;
    }
    if action == "dl_banner_hover" {
        if app.state.borrow().popup_kind == PopupKind::DownloadComplete {
            let inside = v["inside"].as_bool().unwrap_or(false);
            let hwnd = app.hwnd.get();
            if !hwnd.0.is_null() {
                unsafe {
                    if inside {
                        let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                            hwnd,
                            crate::window::TIMER_DL_BANNER,
                        );
                    } else {
                        let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                            hwnd,
                            crate::window::TIMER_DL_BANNER,
                            3500,
                            None,
                        );
                    }
                }
            }
        }
        return;
    }
    if action == "submenu_pointer" {
        let inside = v["inside"].as_bool().unwrap_or(false);
        if let Some(wv) = app.popup_wv.borrow().clone() {
            if let Ok(s) = serde_json::to_string(&json!({ "kind": "submenu_pointer", "inside": inside })) {
                let w = to_wide(&s);
                unsafe {
                    let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                }
            }
        }
        return;
    }
    let in_side_panel = app.state.borrow().popup_kind == PopupKind::SidePanel
        || app.state.borrow().side_panel_open;
    let keep_open = matches!(
        action,
        "zoom_in"
            | "zoom_out"
            | "zoom_reset"
            | "start_update"
            | "save_quick_note"
            | "copy_toast"
            | "set_site_permission"
            | "toggle_site_force_dark"
            | "toggle_https_first"
            | "toggle_block_notifications"
            | "toggle_site_adblock"
            | "toggle_site_popup"
            | "toggle_global_adblock"
            | "allow_blocked_domain"
            | "clear_site_cosmetic_rules"
            | "delete_profile"
            | "delete_scrap"
            | "download_pause"
            | "download_resume"
            | "download_cancel"
            | "ext_toggle"
            | "ext_remove"
            | "ws_save"
            | "ws_delete"
            | "close_side_panel"
            | "side_panel_tab_changed"
    ) || (in_side_panel && matches!(action, "clip_current_page" | "side_open_url"));
    if !keep_open {
        app.hide_popup();
    }

    let focused_id = app.state.borrow().focused_tab_id();
    let target_tab = v["tab_id"].as_u64().or(focused_id);

    match action {
        "close_popup" => app.hide_popup(),
        "close_side_panel" => close_side_panel(app),
        "side_panel_tab_changed" => {
            if let Some(tab) = v["tab"].as_str() {
                app.state.borrow_mut().side_panel_tab = tab.to_string();
            }
        }
        "navigate" => {
            if let Some(url) = v["url"].as_str() {
                navigate_active(app, url);
            }
        }
        "new_tab" => {
            create_tab(app, "crbrowser://newtab", "새 탭", false, true, false);
            focus_omnibox(app);
        }
        "new_window" => app.spawn_new_window(false, None),
        "new_incognito" => app.spawn_new_window(true, None),
        "reopen_closed" => reopen_closed_tab(app),
        "reopen_closed_at" => {
            if let Some(idx) = v["index"].as_u64() {
                reopen_closed_tab_at(app, idx as usize);
            }
        }
        "toggle_split" => toggle_split_view(app),
        "swap_split" => swap_split_panes(app),
        "toggle_vertical_tabs" => toggle_vertical_tabs(app),
        "dedupe_tabs" => dedupe_tabs(app),
        "open_tasks" => open_or_focus_internal(app, "crbrowser://tasks"),
        "open_shortcuts" => open_shortcuts_popup(app),
        "toggle_bookmark_bar" => toggle_bookmark_bar(app),
        "open_bookmarks" => open_or_focus_internal(app, "crbrowser://bookmarks"),
        "open_history" => open_or_focus_internal(app, "crbrowser://history"),
        "open_downloads" => open_or_focus_internal(app, "crbrowser://downloads"),
        "open_extensions" => open_or_focus_internal(app, "crbrowser://extensions"),
        "open_code" => open_or_focus_internal(app, "crbrowser://code"),
        "open_settings" => open_or_focus_internal(app, "crbrowser://settings"),
        "open_changelog" => open_or_focus_internal(app, "crbrowser://changelog"),
        "screenshot_visible" => {
            if let Some(id) = target_tab {
                capture_tab_screenshot(app, id, false);
            }
        }
        "screenshot_full" => {
            if let Some(id) = target_tab {
                capture_tab_screenshot(app, id, true);
            }
        }
        "reader_mode" => {
            if let Some(id) = target_tab {
                toggle_reader_mode(app, id);
            }
        }
        "page_translate" => {
            if let Some(id) = target_tab {
                toggle_page_translate(app, id);
            }
        }
        "tts_reader" => {
            if let Some(id) = target_tab {
                toggle_tts_reader(app, id);
            }
        }
        "save_page_pdf" => {
            if let Some(id) = target_tab {
                request_save_page_pdf(app, id);
            }
        }
        "clip_current_page" => {
            if let Some(id) = target_tab {
                let tag = v["tag"].as_str().unwrap_or("").trim().to_string();
                start_clip_current_page(app, id, tag);
            }
        }
        "delete_scrap" => {
            if let Some(sid) = v["id"].as_str() {
                {
                    let mut st = app.state.borrow_mut();
                    st.storage.scraps.retain(|s| s.id != sid);
                    st.storage.save_scraps();
                    st.set_toast("스크랩이 삭제되었습니다", "info");
                }
                push_ui_state(app);
                refresh_side_panel_if_open(app, "scraps");
                sync_shared_profile_to_sibling_windows_scoped(app, SyncScope::SCRAPS);
            }
        }
        "popup_edit_bookmark" => {
            if let Some(id) = v["id"].as_str() {
                let title = v["title"].as_str().unwrap_or("").trim().to_string();
                let url = v["url"].as_str().unwrap_or("").trim().to_string();
                let folder = v["folder"].as_str().unwrap_or("").trim().to_string();
                {
                    let mut st = app.state.borrow_mut();
                    if let Some(b) = st.storage.bookmarks.iter_mut().find(|b| b.id == id) {
                        if !title.is_empty() {
                            b.title = title;
                        }
                        if !url.is_empty() {
                            b.url = url;
                        }
                        b.folder = folder;
                    }
                    st.storage.save_bookmarks();
                    st.set_toast("북마크가 저장되었습니다", "success");
                }
                push_ui_state(app);
                broadcast_internal_pages(app);
            }
        }
        "popup_delete_bookmark" => {
            if let Some(id) = v["id"].as_str() {
                {
                    let mut st = app.state.borrow_mut();
                    st.storage.bookmarks.retain(|b| b.id != id);
                    st.storage.save_bookmarks();
                    st.set_toast("북마크가 삭제되었습니다", "info");
                }
                push_ui_state(app);
                broadcast_internal_pages(app);
            }
        }
        "popup_open_bookmark_editor_by_id" => {
            if let Some(id) = v["id"].as_str() {
                open_bookmark_editor_by_id(app, id);
            }
        }
        "open_bookmark_folder_all" => {
            if let Some(folder) = v["folder"].as_str() {
                open_all_bookmarks_in_folder(app, folder);
            }
        }
        "rename_bookmark_folder" => {
            if let (Some(old_name), Some(new_name)) =
                (v["old_name"].as_str(), v["new_name"].as_str())
            {
                let n = app
                    .state
                    .borrow_mut()
                    .storage
                    .rename_bookmark_folder(old_name, new_name);
                if n > 0 {
                    app.state.borrow_mut().set_toast(
                        format!("폴더 이름을 '{new_name}'(으)로 변경했습니다"),
                        "success",
                    );
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "delete_bookmark_folder" => {
            if let Some(folder) = v["folder"].as_str() {
                let move_to_root = v["move_to_root"].as_bool().unwrap_or(true);
                let n = app
                    .state
                    .borrow_mut()
                    .storage
                    .delete_bookmark_folder(folder, move_to_root);
                if n > 0 {
                    let msg = if move_to_root {
                        format!("'{folder}' 폴더 해제 (북마크 {n}개 최상위 이동)")
                    } else {
                        format!("'{folder}' 폴더와 북마크 {n}개를 삭제했습니다")
                    };
                    app.state.borrow_mut().set_toast(msg, "info");
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "open_qr_popup" => open_qr_popup(app, None),
        "open_side_panel" => open_side_panel(app, v["tab"].as_str().unwrap_or("notes")),
        "open_command_palette" => open_command_palette(app),
        "palette_switch_tab" => {
            if let Some(id) = v["tab_id"].as_u64() {
                activate_tab(app, id);
            }
        }
        "save_quick_note" => {
            if let Some(content) = v["content"].as_str() {
                {
                    let mut st = app.state.borrow_mut();
                    st.storage.quick_note.content = content.to_string();
                    st.storage.quick_note.updated_at = now_millis();
                    st.storage.save_quick_note();
                }
                sync_shared_profile_to_sibling_windows_scoped(app, SyncScope::QUICK_NOTE);
            }
        }
        "side_open_url" => {
            if let Some(u) = v["url"].as_str() {
                if v["new_tab"].as_bool().unwrap_or(false) {
                    create_tab(app, u, "", false, true, false);
                } else {
                    navigate_active(app, u);
                }
            }
        }
        "copy_toast" => {
            if let Some(txt) = v["text"].as_str() {
                let _ = crate::window::copy_text_to_clipboard(txt);
            }
            let msg = v["message"].as_str().unwrap_or("클립보드에 복사되었습니다");
            app.state.borrow_mut().set_toast(msg, "success");
            push_ui_state(app);
        }
        "check_update" => {
            app.state
                .borrow_mut()
                .set_toast("GitHub에서 최신 버전을 확인하는 중...", "info");
            push_ui_state(app);
            crate::updater::spawn_update_check(
                app.hwnd.get(),
                crate::window::WM_APP_UPDATE_EVENT,
                true,
                0,
            );
        }
        "start_update" => {
            let info_opt = {
                let mut st = app.state.borrow_mut();
                if st.update_downloading {
                    None
                } else if let Some(info) = st.available_update.clone() {
                    st.update_downloading = true;
                    st.update_progress_pct = 0;
                    st.update_received_bytes = 0;
                    st.update_total_bytes = 0;
                    st.update_error = None;
                    Some(info)
                } else {
                    None
                }
            };
            if let Some(info) = info_opt {
                if let Some(dl_url) = info.download_url {
                    push_ui_state(app);
                    push_update_popup_state(app);
                    crate::updater::spawn_download_installer(
                        app.hwnd.get(),
                        crate::window::WM_APP_UPDATE_EVENT,
                        dl_url,
                        info.release_page_url,
                        info.latest_version,
                    );
                } else {
                    {
                        let mut st = app.state.borrow_mut();
                        st.update_downloading = false;
                    }
                    app.hide_popup();
                    push_ui_state(app);
                    create_tab(app, &info.release_page_url, "업데이트 다운로드", false, true, false);
                }
            }
        }
        "open_update_page" => {
            let url_opt = app
                .state
                .borrow()
                .available_update
                .as_ref()
                .map(|u| u.release_page_url.clone());
            if let Some(u) = url_opt {
                create_tab(app, &u, "CrBrowser 릴리즈", false, true, false);
            }
        }
        "dismiss_update_popup" => app.hide_popup(),
        "find_in_page" => set_find_open(app, true),
        "print" => print_active(app),
        "devtools" => open_devtools(app),
        "fullscreen" => app.toggle_fullscreen(),
        "always_on_top" => app.toggle_always_on_top(),
        "zoom_in" => adjust_zoom(app, 0.1),
        "zoom_out" => adjust_zoom(app, -0.1),
        "zoom_reset" => set_zoom(app, 1.0),
        "translate" => {
            if let Some(id) = target_tab {
                translate_tab(app, id);
            }
        }
        "unlock_right_click" => {
            if let Some(id) = target_tab {
                unlock_right_click(app, id);
            }
        }
        "pip" => {
            if let Some(id) = target_tab {
                trigger_pip(app, id);
            }
        }
        "mobile_view" => {
            if let Some(id) = target_tab {
                toggle_mobile_view(app, id);
            }
        }
        "mute_tab" => {
            if let Some(id) = target_tab {
                toggle_tab_mute(app, id);
            }
        }
        "mute_all" => toggle_mute_all(app),
        "search_selection" => search_selected_text(app),
        "cycle_search_engine" => cycle_search_engine(app),
        "optimize_memory" => optimize_memory_now(app),
        "clear_browsing_data" => clear_all_browsing_data(app),
        "toggle_site_adblock" => toggle_site_adblock(app),
        "toggle_force_dark" => {
            {
                let mut st = app.state.borrow_mut();
                st.storage.settings.force_dark_web = !st.storage.settings.force_dark_web;
                let en = st.storage.settings.force_dark_web;
                st.storage.save_settings();
                st.set_toast(
                    if en {
                        "웹 페이지 스마트 다크모드 켜짐"
                    } else {
                        "웹 페이지 스마트 다크모드 꺼짐"
                    },
                    "info",
                );
            }
            apply_theme_to_all_webviews(app);
            push_ui_state(app);
            broadcast_internal_pages(app);
            refresh_site_info_popup(app);
        }
        "toggle_site_force_dark" => {
            let from_site_info = app.state.borrow().popup_kind == PopupKind::SiteInfo;
            let host = v["host"]
                .as_str()
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    app.state
                        .borrow()
                        .focused_tab()
                        .and_then(|t| {
                            if pages::is_internal_url(&t.url) {
                                None
                            } else {
                                adblock::extract_host(&t.url).map(|h| h.to_ascii_lowercase())
                            }
                        })
                })
                .unwrap_or_default();
            if !host.is_empty() {
                let res = {
                    let mut st = app.state.borrow_mut();
                    let toggled = st.storage.settings.toggle_site_force_dark(&host);
                    if let Some((ref h, enabled)) = toggled {
                        st.storage.save_settings();
                        let msg = if enabled {
                            format!("'{h}' 스마트 다크모드 켜짐")
                        } else {
                            format!("'{h}' 스마트 다크모드 꺼짐")
                        };
                        st.set_toast(msg, "info");
                    }
                    toggled
                };
                if res.is_some() {
                    apply_theme_to_all_webviews(app);
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                    if from_site_info {
                        refresh_site_info_popup(app);
                    } else {
                        app.hide_popup();
                    }
                }
            }
        }
        "toggle_global_adblock" => {
            {
                let mut st = app.state.borrow_mut();
                st.storage.settings.adblock_enabled = !st.storage.settings.adblock_enabled;
                let en = st.storage.settings.adblock_enabled;
                st.storage.save_settings();
                st.set_toast(
                    if en {
                        "광고 · 트래커 차단 켜짐"
                    } else {
                        "광고 · 트래커 차단 꺼짐"
                    },
                    "info",
                );
            }
            force_sync_adblock_to_all_tabs(app);
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "toggle_site_popup" => toggle_site_popup_whitelist(app),
        "start_element_picker" => {
            app.hide_popup();
            let id = app.state.borrow().focused_tab_id();
            if let Some(id) = id {
                start_element_picker(app, id);
            }
        }
        "allow_blocked_domain" => {
            if let Some(raw) = v["domain"].as_str() {
                let dom = adblock::normalize_domain(raw);
                if !dom.is_empty() {
                    {
                        let mut st = app.state.borrow_mut();
                        if !st
                            .storage
                            .settings
                            .adblock_allowed_domains
                            .iter()
                            .any(|d| d.eq_ignore_ascii_case(&dom))
                        {
                            st.storage.settings.adblock_allowed_domains.push(dom.clone());
                            st.storage.save_settings();
                        }
                        st.set_toast(format!("'{dom}' 차단 예외 허용됨 (새로고침 시 반영)"), "info");
                    }
                    reload_adblock_engine_and_sync(app);
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "clear_site_cosmetic_rules" => {
            let host = app
                .state
                .borrow()
                .focused_tab()
                .and_then(|t| adblock::extract_host(&t.url))
                .unwrap_or_default();
            if !host.is_empty() {
                let removed = {
                    let mut st = app.state.borrow_mut();
                    let before = st.storage.settings.adblock_custom_cosmetic.len();
                    st.storage.settings.adblock_custom_cosmetic.retain(|rule| {
                        if let Some((doms, _)) = rule.split_once("##") {
                            let matches = doms.split(',').any(|d| {
                                let dl = d.trim().to_ascii_lowercase();
                                !dl.is_empty() && (host == dl || host.ends_with(&format!(".{dl}")))
                            });
                            !matches
                        } else {
                            true
                        }
                    });
                    let removed = before.saturating_sub(st.storage.settings.adblock_custom_cosmetic.len());
                    st.storage.save_settings();
                    if removed > 0 {
                        st.set_toast(format!("'{host}' 숨김 규칙 {removed}개 초기화됨"), "info");
                    }
                    removed
                };
                if removed > 0 {
                    force_sync_adblock_to_all_tabs(app);
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "update_adblock_lists" => {
            trigger_adblock_list_update(app, true);
        }
        "pick_download_folder" => {
            app.post_deferred(DeferredAction::PickDownloadFolder);
        }
        "open_blocked_popup" => {
            if let Some(u) = v["url"].as_str() {
                allow_and_open_blocked_popup(app, u);
            }
        }
        "tab_reload" => {
            if let Some(id) = target_tab {
                reload_tab(app, id);
            }
        }
        "tab_duplicate" => {
            if let Some(id) = target_tab {
                let info = app
                    .state
                    .borrow()
                    .tab_by_id(id)
                    .map(|t| (t.url.clone(), t.title.clone()));
                if let Some((u, t)) = info {
                    create_tab(app, &u, &t, false, true, false);
                }
            }
        }
        "tab_pin" => {
            if let Some(id) = target_tab {
                if app.state.borrow_mut().toggle_pin(id) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "tab_open_split" => {
            if let Some(id) = target_tab {
                open_tab_in_split(app, id);
            }
        }
        "tab_detach_window" => {
            if let Some(id) = target_tab {
                detach_tab_to_new_window(app, id, None);
            }
        }
        "tab_move_left" => {
            if let Some(id) = target_tab {
                if app.state.borrow_mut().move_tab_step(id, -1) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "tab_move_right" => {
            if let Some(id) = target_tab {
                if app.state.borrow_mut().move_tab_step(id, 1) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "tab_move_start" => {
            if let Some(id) = target_tab {
                if app.state.borrow_mut().move_tab_to_edge(id, false) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "tab_move_end" => {
            if let Some(id) = target_tab {
                if app.state.borrow_mut().move_tab_to_edge(id, true) {
                    app.state.borrow().save_session();
                    push_ui_state(app);
                }
            }
        }
        "tab_merge_other" => {
            if let Some(id) = target_tab {
                if let Some((other_hwnd, _)) =
                    crate::window::find_other_crbrowser_windows_info(app.hwnd.get())
                        .into_iter()
                        .next()
                {
                    merge_tab_into_window(app, id, other_hwnd);
                } else {
                    app.state
                        .borrow_mut()
                        .set_toast("합칠 다른 CrBrowser 창이 열려 있지 않습니다", "info");
                    push_ui_state(app);
                }
            }
        }
        "tab_merge_to_window" => {
            if let (Some(id), Some(raw_hwnd)) = (target_tab, v["target_hwnd"].as_i64()) {
                let target = crate::window::find_other_crbrowser_windows_info(app.hwnd.get())
                    .into_iter()
                    .find(|(h, _)| (h.0 as isize) == (raw_hwnd as isize))
                    .map(|(h, _)| h);
                if let Some(other_hwnd) = target {
                    merge_tab_into_window(app, id, other_hwnd);
                } else {
                    app.state
                        .borrow_mut()
                        .set_toast("대상 창을 찾을 수 없습니다", "warn");
                    push_ui_state(app);
                }
            }
        }
        "tab_close" => {
            if let Some(id) = target_tab {
                close_tab(app, id);
            }
        }
        "tab_close_right" => {
            if let Some(id) = target_tab {
                close_right_tabs(app, id);
            }
        }
        "tab_suspend_others" => {
            if let Some(id) = target_tab {
                suspend_other_tabs(app, id);
            }
        }
        "tab_close_others" => {
            if let Some(id) = target_tab {
                close_other_tabs(app, id);
            }
        }
        "tab_create_group" => {
            if let Some(id) = target_tab {
                let name = v["name"].as_str().unwrap_or("새 그룹").trim();
                let color = v["color"].as_str().unwrap_or("#4f8cff");
                let gname = if name.is_empty() { "그룹" } else { name };
                let gid = format!("grp_{}", new_id());
                {
                    let mut st = app.state.borrow_mut();
                    st.groups.push(TabGroup {
                        id: gid.clone(),
                        name: gname.to_string(),
                        color: color.to_string(),
                        collapsed: false,
                    });
                    if let Some(idx) = st.tabs.iter().position(|t| t.id == id) {
                        let mut tab = st.tabs.remove(idx);
                        tab.pinned = false;
                        tab.group_id = Some(gid);
                        let pinned_end = st.tabs.iter().take_while(|t| t.pinned).count();
                        let insert_at = idx.max(pinned_end).min(st.tabs.len());
                        st.tabs.insert(insert_at, tab);
                    }
                    st.cleanup_empty_groups();
                    st.save_session();
                    st.set_toast(format!("'{gname}' 탭 그룹이 생성되었습니다"), "success");
                }
                push_ui_state(app);
            }
        }
        "tab_assign_group" => {
            if let (Some(id), Some(gid)) = (target_tab, v["group_id"].as_str()) {
                {
                    let mut st = app.state.borrow_mut();
                    let exists = st.groups.iter().any(|g| g.id == gid);
                    if exists {
                        if let Some(idx) = st.tabs.iter().position(|t| t.id == id) {
                            let mut tab = st.tabs.remove(idx);
                            tab.pinned = false;
                            tab.group_id = Some(gid.to_string());
                            // Keep grouped tabs contiguous by inserting right after the last tab in this group
                            let insert_at = st
                                .tabs
                                .iter()
                                .rposition(|t| t.group_id.as_deref() == Some(gid))
                                .map(|i| i + 1)
                                .unwrap_or(st.tabs.len());
                            st.tabs.insert(insert_at, tab);
                        }
                        if let Some(g) = st.groups.iter_mut().find(|g| g.id == gid) {
                            g.collapsed = false;
                        }
                        st.cleanup_empty_groups();
                        st.save_session();
                    }
                }
                push_ui_state(app);
            }
        }
        "tab_remove_group" => {
            if let Some(id) = target_tab {
                {
                    let mut st = app.state.borrow_mut();
                    if let Some(t) = st.tab_by_id_mut(id) {
                        t.group_id = None;
                    }
                    st.cleanup_empty_groups();
                    st.save_session();
                }
                push_ui_state(app);
            }
        }
        "set_site_permission" => {
            let host = v["host"].as_str().unwrap_or("").trim().to_ascii_lowercase();
            let perm = v["perm"].as_str().unwrap_or("").trim();
            let state_val = v["value"].as_str().unwrap_or("default");
            if !host.is_empty() && !perm.is_empty() {
                {
                    let mut st = app.state.borrow_mut();
                    if state_val == "default" {
                        if let Some(m) = st.storage.settings.site_permissions.get_mut(&host) {
                            m.remove(perm);
                            if m.is_empty() {
                                st.storage.settings.site_permissions.remove(&host);
                            }
                        }
                    } else {
                        st.storage
                            .settings
                            .site_permissions
                            .entry(host.clone())
                            .or_default()
                            .insert(perm.to_string(), state_val.to_string());
                    }
                    st.storage.save_settings();
                    st.set_toast("사이트 권한 설정이 저장되었습니다", "success");
                }
                push_ui_state(app);
                broadcast_internal_pages(app);
                refresh_site_info_popup(app);
            }
        }
        "clear_site_cookies" => {
            clear_current_site_cookies(app);
        }
        "toggle_https_first" => {
            {
                let mut st = app.state.borrow_mut();
                st.storage.settings.https_first = !st.storage.settings.https_first;
                let on = st.storage.settings.https_first;
                st.storage.save_settings();
                st.set_toast(
                    if on { "HTTPS 우선 모드 켜짐" } else { "HTTPS 우선 모드 꺼짐" },
                    "info",
                );
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
            refresh_site_info_popup(app);
        }
        "toggle_block_notifications" => {
            {
                let mut st = app.state.borrow_mut();
                st.storage.settings.block_notifications_by_default =
                    !st.storage.settings.block_notifications_by_default;
                let on = st.storage.settings.block_notifications_by_default;
                st.storage.save_settings();
                st.set_toast(
                    if on {
                        "사이트 알림 요청 자동 차단 켜짐"
                    } else {
                        "사이트 알림 요청 자동 차단 꺼짐"
                    },
                    "info",
                );
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
            refresh_site_info_popup(app);
        }
        "switch_profile" => {
            if let Some(pid) = v["profile_id"].as_str() {
                app.spawn_profile_window(pid, false, None);
            }
        }
        "create_profile" => {
            let name = v["name"].as_str().unwrap_or("새 프로필");
            let color = v["color"].as_str().unwrap_or("#30a46c");
            let created = app.state.borrow().storage.create_profile(name, color);
            app.state
                .borrow_mut()
                .set_toast(format!("'{}' 프로필 창을 엽니다", created.name), "success");
            push_ui_state(app);
            app.spawn_profile_window(&created.id, false, None);
        }
        "delete_profile" => {
            if let Some(pid) = v["profile_id"].as_str() {
                let ok = app.state.borrow().storage.delete_profile(pid);
                if ok {
                    app.state
                        .borrow_mut()
                        .set_toast("프로필이 삭제되었습니다", "info");
                    push_ui_state(app);
                    refresh_profile_popup(app);
                }
            }
        }
        "download_open" => {
            if let Some(p) = resolve_known_download_path(app, &v) {
                app.open_path_in_shell(&p, false);
            }
        }
        "download_reveal" => {
            if let Some(p) = resolve_known_download_path(app, &v) {
                app.open_path_in_shell(&p, true);
            }
        }
        "download_pause" => {
            if let Some(id) = v["id"].as_str() {
                pause_download(app, id);
            }
        }
        "download_resume" => {
            if let Some(id) = v["id"].as_str() {
                resume_download(app, id);
            }
        }
        "download_cancel" => {
            if let Some(id) = v["id"].as_str() {
                cancel_download(app, id);
            }
        }
        "download_confirm_dialog" => {
            let id = v["id"].as_str().map(str::to_string);
            app.hide_popup();
            open_native_download_dialog(app, id.as_deref());
        }
        "download_direct" => {
            if let Some(id) = v["id"].as_str() {
                start_direct_download_by_id(app, id);
            }
        }
        "ext_toggle" => {
            if let Some(id) = v["id"].as_str() {
                let enable = v["enable"].as_bool().unwrap_or(true);
                toggle_browser_extension(app, id, enable);
            }
        }
        "ext_remove" => {
            if let Some(id) = v["id"].as_str() {
                remove_browser_extension(app, id);
            }
        }
        "ext_open_popup" => {
            if let Some(id) = v["id"].as_str() {
                open_extension_page(app, id, true);
            }
        }
        "ext_open_options" => {
            if let Some(id) = v["id"].as_str() {
                open_extension_page(app, id, false);
            }
        }
        "ext_install_folder" => {
            app.post_deferred(DeferredAction::InstallExtensionFolder);
        }
        "open_workspaces_popup" => {
            open_workspaces_popup(app, 60, 44);
        }
        "ws_save" => {
            let name = v["name"].as_str().unwrap_or("").trim();
            let color = v["color"].as_str().unwrap_or("#4f8cff");
            save_workspace_preset(app, name, color);
        }
        "ws_load" => {
            if let Some(id) = v["id"].as_str() {
                let replace = v["replace"].as_bool().unwrap_or(true);
                load_workspace_preset(app, id, replace);
            }
        }
        "ws_delete" => {
            if let Some(id) = v["id"].as_str() {
                delete_workspace_preset(app, id);
            }
        }
        "open_app_window" => open_current_as_app_window(app),
        "create_app_shortcut" => create_current_app_shortcut(app),
        "open_in_browser" => {
            let url = app.state.borrow().focused_tab().map(|t| t.url.clone());
            if let Some(u) = url {
                open_url_in_normal_browser(app, &u);
            }
        }
        "exit" => app.post_deferred(DeferredAction::CloseWindow),
        _ => {}
    }

    let is_main_menu = app.state.borrow().popup_kind == PopupKind::MainMenu;
    if keep_open && is_main_menu {
        let wv_opt = app.popup_wv.borrow().clone();
        if let Some(wv) = wv_opt {
            let snap = app.state.borrow().ui_snapshot();
            if let Ok(s) = serde_json::to_string(&json!({ "kind": "main_menu", "state": snap })) {
                let w = to_wide(&s);
                unsafe {
                    let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                }
            }
        }
    }
}

fn start_direct_download_by_id(app: &Rc<BrowserApp>, id: &str) {
    close_native_download_dialog(app);
    let lookup = {
        let st = app.state.borrow();
        st.storage.downloads.iter().find(|d| d.id == id).map(|d| {
            (
                d.url.clone(),
                d.filename.clone(),
                d.save_path.clone(),
                st.storage.settings.download_dir.clone(),
            )
        })
    };
    let Some((url, filename, prev_save_path, custom_dir)) = lookup else {
        return;
    };
    if !updater::is_safe_direct_download_url(&url) {
        app.state.borrow_mut().set_toast(
            "이 항목(blob:/내부 URL)은 직접 받기를 지원하지 않습니다",
            "warn",
        );
        push_ui_state(app);
        return;
    }

    // Resolve safe destination directory (prefer existing record parent, then custom dir, then %USERPROFILE%\Downloads)
    let dest_dir = if !prev_save_path.is_empty() {
        std::path::Path::new(&prev_save_path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
    } else {
        None
    }
    .or_else(|| {
        if !custom_dir.is_empty() {
            Some(std::path::PathBuf::from(&custom_dir))
        } else {
            None
        }
    })
    .unwrap_or_else(|| {
        std::env::var("USERPROFILE")
            .map(|u| std::path::PathBuf::from(u).join("Downloads"))
            .unwrap_or_else(|_| std::env::temp_dir())
    });

    let safe_name = {
        let leaf = std::path::Path::new(&filename)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("download");
        let cleaned = crate::window::sanitize_dialog_default_name(leaf, "download");
        if cleaned.is_empty() {
            "download".to_string()
        } else {
            cleaned
        }
    };
    let target_path = unique_download_path(&dest_dir, &safe_name);
    let final_display_name = target_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| safe_name.clone());

    let cancel_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (old_op, old_direct) = {
        let mut st = app.state.borrow_mut();
        let old_op = st.active_downloads.remove(id).map(|t| t.op);
        let old_direct = st
            .direct_downloads
            .insert(id.to_string(), std::sync::Arc::clone(&cancel_flag));
        if let Some(d) = st.storage.downloads.iter_mut().find(|d| d.id == id) {
            d.filename = final_display_name.clone();
            d.save_path = target_path.to_string_lossy().to_string();
            d.state = "in_progress".to_string();
            d.paused = false;
            d.needs_confirm = false;
            d.security_blocked = false;
            d.direct_mode = true;
            d.received_bytes = 0;
            d.total_bytes = 0;
            d.speed_bps = 0;
            d.started_at = now_millis();
        }
        st.set_toast(format!("직접 다운로드 시작: {final_display_name}"), "info");
        st.storage.save_downloads();
        (old_op, old_direct)
    };
    if let Some(prev_flag) = old_direct {
        prev_flag.store(true, std::sync::atomic::Ordering::Release);
    }
    if let Some(op) = old_op {
        unsafe {
            let _ = op.Cancel();
        }
    }
    push_ui_state(app);
    broadcast_internal_pages(app);
    refresh_downloads_popup_if_open(app);

    let hwnd = app.hwnd.get();
    let dl_id = id.to_string();
    let wv2_opt = {
        let st = app.state.borrow();
        st.focused_tab_id()
            .and_then(|tid| st.tab_by_id(tid))
            .and_then(|t| t.webview.clone())
    }
    .or_else(|| any_content_webview(app))
    .and_then(|wv| wv.cast::<ICoreWebView2_2>().ok());

    if let Some(wv2) = wv2_opt {
        if let Ok(cm) = unsafe { wv2.CookieManager() } {
            let dl_id_c = dl_id.clone();
            let url_c = url.clone();
            let path_c = target_path.clone();
            let flag_c = std::sync::Arc::clone(&cancel_flag);
            let uri_w = to_wide(&url);
            let handler = GetCookiesCompletedHandler::create(Box::new(move |res, list_opt| {
                let mut pairs: Vec<String> = Vec::new();
                if res.is_ok() {
                    if let Some(list) = list_opt {
                        let mut count = 0u32;
                        unsafe {
                            let _ = list.Count(&mut count);
                            for i in 0..count {
                                if let Ok(cookie) = list.GetValueAtIndex(i) {
                                    let mut n_raw = PWSTR::null();
                                    let mut v_raw = PWSTR::null();
                                    let _ = cookie.Name(&mut n_raw);
                                    let _ = cookie.Value(&mut v_raw);
                                    let n = take_pwstr(n_raw);
                                    let v = take_pwstr(v_raw);
                                    if !n.is_empty() {
                                        pairs.push(format!("{n}={v}"));
                                    }
                                }
                            }
                        }
                    }
                }
                let cookie_hdr = if pairs.is_empty() {
                    None
                } else {
                    Some(pairs.join("; "))
                };
                updater::spawn_direct_download(
                    hwnd,
                    dl_id_c.clone(),
                    url_c.clone(),
                    path_c.clone(),
                    cookie_hdr,
                    std::sync::Arc::clone(&flag_c),
                );
                Ok(())
            }));
            if unsafe { cm.GetCookies(PCWSTR(uri_w.as_ptr()), &handler) }.is_ok() {
                return;
            }
        }
    }

    updater::spawn_direct_download(hwnd, dl_id, url, target_path, None, cancel_flag);
}

pub fn handle_direct_download_event(
    app: &Rc<BrowserApp>,
    ev: updater::DirectDownloadEvent,
) {
    match ev {
        updater::DirectDownloadEvent::Progress {
            id,
            received,
            total,
            speed_bps,
        } => {
            let updated = {
                let mut st = app.state.borrow_mut();
                if let Some(d) = st.storage.downloads.iter_mut().find(|d| d.id == id) {
                    if d.state == "cancelled" || !d.direct_mode {
                        false
                    } else {
                        d.received_bytes = received;
                        d.total_bytes = if total > 0 && received <= total {
                            total
                        } else {
                            0
                        };
                        d.speed_bps = if speed_bps == 0 || d.speed_bps == 0 {
                            speed_bps
                        } else {
                            (d.speed_bps * 2 + speed_bps) / 3
                        };
                        true
                    }
                } else {
                    false
                }
            };
            if updated {
                push_ui_state(app);
                broadcast_internal_pages_local_routes(app, &["downloads"]);
                refresh_downloads_popup_if_open(app);
            }
        }
        updater::DirectDownloadEvent::Finished {
            id,
            save_path,
            total_bytes,
        } => {
            let completed_info = {
                let mut st = app.state.borrow_mut();
                st.direct_downloads.remove(&id);
                let mut info = None;
                if let Some(d) = st.storage.downloads.iter_mut().find(|d| d.id == id) {
                    let fname = std::path::Path::new(&save_path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| d.filename.clone());
                    d.filename = fname.clone();
                    d.save_path = save_path.clone();
                    d.received_bytes = total_bytes;
                    d.total_bytes = total_bytes;
                    d.state = "completed".to_string();
                    d.paused = false;
                    d.needs_confirm = false;
                    d.security_blocked = false;
                    d.direct_mode = false;
                    d.speed_bps = 0;
                    st.set_toast(format!("직접 다운로드 완료: {fname}"), "success");
                    info = Some((fname, save_path, total_bytes));
                }
                st.storage.save_downloads();
                info
            };
            push_ui_state(app);
            broadcast_internal_pages(app);
            refresh_downloads_popup_if_open(app);
            if let Some((fname, spath, tbytes)) = completed_info {
                close_native_download_dialog(app);
                open_download_complete_banner(app, &fname, &spath, tbytes);
            }
        }
        updater::DirectDownloadEvent::Failed {
            id,
            message,
            cancelled,
        } => {
            {
                let mut st = app.state.borrow_mut();
                st.direct_downloads.remove(&id);
                if let Some(d) = st.storage.downloads.iter_mut().find(|d| d.id == id) {
                    let fname = d.filename.clone();
                    d.state = if cancelled {
                        "cancelled".to_string()
                    } else {
                        "interrupted".to_string()
                    };
                    d.paused = false;
                    d.needs_confirm = false;
                    d.direct_mode = false;
                    d.speed_bps = 0;
                    if !cancelled {
                        st.set_toast(format!("직접 다운로드 실패 ({message}): {fname}"), "warn");
                    }
                }
                st.storage.save_downloads();
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
            refresh_downloads_popup_if_open(app);
        }
    }
}

fn cancel_download(app: &Rc<BrowserApp>, id: &str) {
    let (op, direct_flag, has_active) = {
        let mut st = app.state.borrow_mut();
        if let Some(d) = st.storage.downloads.iter_mut().find(|d| d.id == id) {
            d.state = "cancelled".to_string();
            d.paused = false;
            d.needs_confirm = false;
            d.direct_mode = false;
            d.speed_bps = 0;
        }
        st.storage.save_downloads();
        let removed_op = st.active_downloads.remove(id).map(|t| t.op);
        let removed_direct = st.direct_downloads.remove(id);
        (removed_op, removed_direct, !st.active_downloads.is_empty())
    };
    if !has_active {
        let hwnd = app.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                    hwnd,
                    crate::window::TIMER_DL_POLL,
                );
            }
        }
    }
    if let Some(flag) = direct_flag {
        flag.store(true, std::sync::atomic::Ordering::Release);
    }
    if let Some(op) = op {
        unsafe {
            let _ = op.Cancel();
        }
    }
    push_ui_state(app);
    broadcast_internal_pages(app);
    refresh_downloads_popup_if_open(app);
}

/// Resolves a download file path strictly from CrBrowser's recorded `storage.downloads`
/// (by `id` or exact recorded `save_path`) so IPC messages cannot launch arbitrary executables.
fn resolve_known_download_path(app: &BrowserApp, v: &Value) -> Option<String> {
    let st = app.state.borrow();
    if let Some(id) = v["id"].as_str().filter(|s| !s.is_empty()) {
        if let Some(d) = st.storage.downloads.iter().find(|d| d.id == id) {
            if !d.save_path.is_empty() {
                return Some(d.save_path.clone());
            }
        }
    }
    if let Some(p) = v["path"].as_str().filter(|s| !s.is_empty()) {
        if let Some(d) = st
            .storage
            .downloads
            .iter()
            .find(|d| !d.save_path.is_empty() && d.save_path.eq_ignore_ascii_case(p))
        {
            return Some(d.save_path.clone());
        }
    }
    None
}

fn is_code_path_authorized(app: &BrowserApp, path: &std::path::Path) -> bool {
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if app.code_allowed_paths.borrow().contains(&target)
        || app.code_allowed_paths.borrow().contains(path)
    {
        return true;
    }
    for folder in app.code_allowed_folders.borrow().iter() {
        let canon_folder = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.clone());
        if target.starts_with(&canon_folder) || path.starts_with(folder) {
            return true;
        }
    }
    false
}

fn tab_webview_if_internal_route(
    app: &BrowserApp,
    tab_id: u64,
    expected_route: &str,
) -> Option<ICoreWebView2> {
    let st = app.state.borrow();
    let t = st.tab_by_id(tab_id)?;
    if pages::is_internal_url(&t.url) && pages::internal_route_name(&t.url) == expected_route {
        t.webview.clone()
    } else {
        None
    }
}

fn handle_internal_page_message(app: &Rc<BrowserApp>, tab_id: u64, json_str: &str) {
    let Ok(v) = serde_json::from_str::<Value>(json_str) else {
        return;
    };
    let action = v["action"].as_str().unwrap_or("");
    let sender_route = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .filter(|t| pages::is_internal_url(&t.url))
        .map(|t| pages::internal_route_name(&t.url))
        .unwrap_or_default();
    // Enforce route-level privilege separation: local code runner & file I/O are ONLY allowed from `crbrowser://code`
    if action.starts_with("code_") && sender_route != "code" {
        return;
    }
    match action {
        "newtab_suggest" => {
            let q = v["query"].as_str().unwrap_or("");
            let trimmed = q.trim();
            let fetch_remote = v["fetch_remote"].as_bool().unwrap_or(true);
            let (seq, wv_opt, suggest_req, engine_name) = {
                let mut st = app.state.borrow_mut();
                st.newtab_suggest_seq = st.newtab_suggest_seq.wrapping_add(1);
                let seq = st.newtab_suggest_seq;
                st.newtab_suggest_query = q.to_string();
                let wv = st.tab_by_id(tab_id).and_then(|t| t.webview.clone());
                let looks_url = pages::looks_like_url(trimmed);
                let want_remote = fetch_remote
                    && st.storage.settings.search_suggestions
                    && trimmed.len() >= 2
                    && !looks_url
                    && pages::resolve_bang_search(trimmed).is_none()
                    && pages::eval_math_expression(trimmed).is_none();
                let eng = v["engine"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| st.storage.settings.search_engine.clone());
                (seq, wv, if want_remote { Some(seq) } else { None }, eng)
            };
            if let Some(wv) = wv_opt {
                let payload = build_omnibox_suggestions(app, q, &[]);
                let msg = json!({
                    "type": "newtab_suggestions",
                    "seq": seq,
                    "query": q,
                    "items": payload["items"],
                });
                if let Ok(s) = serde_json::to_string(&msg) {
                    let w = to_wide(&s);
                    unsafe {
                        let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                    }
                }
            }
            if let Some(req_seq) = suggest_req {
                extensions::spawn_search_suggest(
                    app.hwnd.get(),
                    crate::window::WM_APP_SUGGEST_RESULT,
                    req_seq,
                    Some(tab_id),
                    engine_name,
                    trimmed.to_string(),
                );
            }
        }
        "copy_calc_result" => {
            if let Some(val) = v["value"].as_str() {
                let _ = crate::window::copy_text_to_clipboard(val);
                app.state
                    .borrow_mut()
                    .set_toast(format!("계산 결과 복사됨: {val}"), "success");
                push_ui_state(app);
            }
        }
        "request_data" => {
            let req_route = v["route"].as_str().map(|r| format!("crbrowser://{r}"));
            let target = app.state.borrow().tab_by_id(tab_id).and_then(|t| {
                let url = req_route.clone().unwrap_or_else(|| t.url.clone());
                Some((t.webview.clone()?, url))
            });
            if let Some((wv, url)) = target {
                if pages::internal_route_name(&url) == "tasks" {
                    crate::window::spawn_measure_browser_memory(app.hwnd.get(), true);
                }
                push_internal_page_data(app, &wv, &url);
            }
        }
        "navigate" => {
            if let Some(input) = v["input"].as_str() {
                let resolved = {
                    let st = app.state.borrow();
                    pages::resolve_omnibox_input(input, &st.storage.settings)
                };
                if v["new_tab"].as_bool().unwrap_or(false) {
                    create_tab(app, &resolved, "", false, true, false);
                } else {
                    navigate_tab(app, tab_id, &resolved);
                }
            }
        }
        "reopen_closed_at" => {
            if let Some(idx) = v["index"].as_u64() {
                reopen_closed_tab_at(app, idx as usize);
            }
        }
        "add_speed_dial" => {
            let title = v["title"].as_str().unwrap_or("").trim().to_string();
            let raw_url = v["url"].as_str().unwrap_or("").trim().to_string();
            let color = v["color"].as_str().unwrap_or("#4f8cff").to_string();
            if !raw_url.is_empty() {
                let url = if crate::storage::is_http_or_https_url(&raw_url)
                    || pages::is_internal_url(&raw_url)
                {
                    raw_url
                } else {
                    format!("https://{raw_url}")
                };
                let label = if title.is_empty() {
                    adblock::extract_host(&url).unwrap_or_else(|| url.clone())
                } else {
                    title
                };
                let mut st = app.state.borrow_mut();
                st.storage.speed_dial.push(SpeedDialItem {
                    id: new_id(),
                    title: label,
                    url,
                    color,
                });
                st.storage.save_speed_dial();
            }
            broadcast_internal_pages(app);
        }
        "delete_speed_dial" => {
            if let Some(id) = v["id"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage.speed_dial.retain(|s| s.id != id);
                st.storage.save_speed_dial();
            }
            broadcast_internal_pages(app);
        }
        "add_bookmark" => {
            let title = v["title"].as_str().unwrap_or("").trim().to_string();
            let raw_url = v["url"].as_str().unwrap_or("").trim().to_string();
            let folder = v["folder"].as_str().unwrap_or("").trim().to_string();
            if !raw_url.is_empty() {
                let url = if crate::storage::is_http_or_https_url(&raw_url)
                    || pages::is_internal_url(&raw_url)
                {
                    raw_url
                } else {
                    format!("https://{raw_url}")
                };
                let mut st = app.state.borrow_mut();
                st.storage.bookmarks.push(Bookmark {
                    id: new_id(),
                    title: if title.is_empty() { url.clone() } else { title },
                    url,
                    folder,
                    created_at: now_millis(),
                });
                st.storage.save_bookmarks();
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "edit_bookmark" => {
            if let Some(id) = v["id"].as_str() {
                let title = v["title"].as_str().unwrap_or("").trim().to_string();
                let url = v["url"].as_str().unwrap_or("").trim().to_string();
                let folder = v["folder"].as_str().map(|s| s.trim().to_string());
                let mut st = app.state.borrow_mut();
                if let Some(b) = st.storage.bookmarks.iter_mut().find(|b| b.id == id) {
                    if !title.is_empty() {
                        b.title = title;
                    }
                    if !url.is_empty() {
                        b.url = url;
                    }
                    if let Some(f) = folder {
                        b.folder = f;
                    }
                }
                st.storage.save_bookmarks();
                st.set_toast("북마크가 수정되었습니다", "success");
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "dedupe_bookmarks" => {
            let removed = app.state.borrow_mut().storage.dedupe_bookmarks();
            {
                let mut st = app.state.borrow_mut();
                if removed > 0 {
                    st.set_toast(format!("중복 북마크 {removed}개를 정리했습니다"), "success");
                } else {
                    st.set_toast("중복된 북마크가 없습니다", "info");
                }
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "open_bookmark_folder_all" => {
            if let Some(folder) = v["folder"].as_str() {
                open_all_bookmarks_in_folder(app, folder);
            }
        }
        "rename_bookmark_folder" => {
            if let (Some(old_name), Some(new_name)) =
                (v["old_name"].as_str(), v["new_name"].as_str())
            {
                let n = app
                    .state
                    .borrow_mut()
                    .storage
                    .rename_bookmark_folder(old_name, new_name);
                if n > 0 {
                    app.state.borrow_mut().set_toast(
                        format!("폴더 이름을 '{new_name}'(으)로 변경했습니다"),
                        "success",
                    );
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "delete_bookmark_folder" => {
            if let Some(folder) = v["folder"].as_str() {
                let move_to_root = v["move_to_root"].as_bool().unwrap_or(true);
                let n = app
                    .state
                    .borrow_mut()
                    .storage
                    .delete_bookmark_folder(folder, move_to_root);
                if n > 0 {
                    let msg = if move_to_root {
                        format!("'{folder}' 폴더 해제 (북마크 {n}개 최상위 이동)")
                    } else {
                        format!("'{folder}' 폴더와 북마크 {n}개를 삭제했습니다")
                    };
                    app.state.borrow_mut().set_toast(msg, "info");
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "delete_bookmark" => {
            if let Some(id) = v["id"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage.bookmarks.retain(|b| b.id != id);
                st.storage.save_bookmarks();
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "delete_history" => {
            if let Some(id) = v["id"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage.history.retain(|h| h.id != id);
                st.storage.save_history();
            }
            broadcast_internal_pages(app);
        }
        "clear_history" => {
            {
                let mut st = app.state.borrow_mut();
                st.storage.history.clear();
                st.storage.save_history();
                st.set_toast("방문 기록이 모두 삭제되었습니다", "success");
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "download_open" => {
            if let Some(p) = resolve_known_download_path(app, &v) {
                app.open_path_in_shell(&p, false);
            }
        }
        "download_reveal" => {
            if let Some(p) = resolve_known_download_path(app, &v) {
                app.open_path_in_shell(&p, true);
            }
        }
        "download_pause" => {
            if let Some(id) = v["id"].as_str() {
                pause_download(app, id);
            }
        }
        "download_resume" => {
            if let Some(id) = v["id"].as_str() {
                resume_download(app, id);
            }
        }
        "download_cancel" => {
            if let Some(id) = v["id"].as_str() {
                cancel_download(app, id);
            }
        }
        "download_confirm_dialog" => {
            let id = v["id"].as_str();
            open_native_download_dialog(app, id);
        }
        "download_direct" => {
            if let Some(id) = v["id"].as_str() {
                start_direct_download_by_id(app, id);
            }
        }
        "clear_downloads" => {
            {
                let mut st = app.state.borrow_mut();
                st.storage.downloads.retain(|d| d.state == "in_progress");
                st.storage.save_downloads();
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
            refresh_downloads_popup_if_open(app);
        }
        "update_settings" => {
            let (need_layout, need_vtabs, theme_changed, autofill_changed, adblock_changed) = {
                let mut st = app.state.borrow_mut();
                let prev_bm = st.storage.settings.show_bookmark_bar;
                let prev_vtabs = st.storage.settings.vertical_tabs;
                let prev_theme = st.storage.settings.theme.clone();
                let prev_accent = st.storage.settings.accent_color.clone();
                let prev_force_dark = st.storage.settings.force_dark_web;
                let prev_autofill = st.storage.settings.autofill_enabled;
                let prev_pw = st.storage.settings.password_autosave;
                let prev_ad = st.storage.settings.adblock_enabled;
                let prev_yt = st.storage.settings.ext_youtube_enhancer;
                let prev_yt_shorts = st.storage.settings.ext_youtube_hide_shorts;
                let prev_cookie = st.storage.settings.ext_cookie_blocker;
                let prev_clear = st.storage.settings.ext_clear_urls;
                let prev_tr = st.storage.settings.ext_inline_translate;
                let s = &mut st.storage.settings;
                if let Some(e) = v["search_engine"].as_str() {
                    let eng = e.trim().to_ascii_lowercase();
                    if matches!(eng.as_str(), "google" | "naver" | "bing" | "duckduckgo" | "custom") {
                        s.search_engine = eng;
                    }
                }
                if let Some(cu) = v["custom_search_url"].as_str() {
                    s.custom_search_url = crate::storage::sanitize_custom_search_url(cu);
                }
                if let Some(hu) = v["home_url"].as_str() {
                    s.home_url = crate::storage::sanitize_home_url(hu);
                }
                if let Some(b) = v["show_bookmark_bar"].as_bool() {
                    s.show_bookmark_bar = b;
                }
                if let Some(b) = v["vertical_tabs"].as_bool() {
                    s.vertical_tabs = b;
                }
                if let Some(b) = v["restore_session"].as_bool() {
                    s.restore_session = b;
                }
                if let Some(b) = v["close_window_on_last_tab"].as_bool() {
                    s.close_window_on_last_tab = b;
                }
                if let Some(b) = v["adblock_enabled"].as_bool() {
                    s.adblock_enabled = b;
                }
                if let Some(b) = v["adblock_auto_update"].as_bool() {
                    s.adblock_auto_update = b;
                }
                if let Some(b) = v["popup_blocker_enabled"].as_bool() {
                    s.popup_blocker_enabled = b;
                }
                if let Some(a) = v["accent_color"].as_str() {
                    s.accent_color = crate::storage::sanitize_hex_color(a, &s.accent_color);
                }
                if let Some(t) = v["theme"].as_str() {
                    let th = t.trim().to_ascii_lowercase();
                    if matches!(th.as_str(), "dark" | "midnight" | "light") {
                        s.theme = th;
                    }
                }
                if let Some(b) = v["force_dark_web"].as_bool() {
                    s.force_dark_web = b;
                }
                if let Some(m) = v["auto_sleep_minutes"].as_u64() {
                    s.auto_sleep_minutes = m as u32;
                }
                if let Some(b) = v["ext_youtube_enhancer"].as_bool() {
                    s.ext_youtube_enhancer = b;
                }
                if let Some(b) = v["ext_youtube_hide_shorts"].as_bool() {
                    s.ext_youtube_hide_shorts = b;
                }
                if let Some(b) = v["ext_cookie_blocker"].as_bool() {
                    s.ext_cookie_blocker = b;
                }
                if let Some(b) = v["ext_clear_urls"].as_bool() {
                    s.ext_clear_urls = b;
                }
                if let Some(b) = v["ext_inline_translate"].as_bool() {
                    s.ext_inline_translate = b;
                }
                if let Some(b) = v["block_notifications_by_default"].as_bool() {
                    s.block_notifications_by_default = b;
                }
                if let Some(b) = v["https_first"].as_bool() {
                    s.https_first = b;
                }
                if let Some(b) = v["search_suggestions"].as_bool() {
                    s.search_suggestions = b;
                }
                if let Some(b) = v["autofill_enabled"].as_bool() {
                    s.autofill_enabled = b;
                }
                if let Some(b) = v["password_autosave"].as_bool() {
                    s.password_autosave = b;
                }
                if let Some(b) = v["clear_on_exit"].as_bool() {
                    s.clear_on_exit = b;
                }
                if let Some(b) = v["confirm_close_multiple_tabs"].as_bool() {
                    s.confirm_close_multiple_tabs = b;
                }
                if let Some(d) = v["download_dir"].as_str() {
                    s.download_dir = d.trim().to_string();
                }
                if let Some(b) = v["ask_download_location"].as_bool() {
                    s.ask_download_location = b;
                }
                let bm_changed = prev_bm != s.show_bookmark_bar || prev_vtabs != s.vertical_tabs;
                let vertical_tabs_on = s.vertical_tabs;
                let th_changed = prev_theme != s.theme
                    || prev_accent != s.accent_color
                    || prev_force_dark != s.force_dark_web;
                let af_changed =
                    prev_autofill != s.autofill_enabled || prev_pw != s.password_autosave;
                let ad_changed = prev_ad != s.adblock_enabled
                    || prev_yt != s.ext_youtube_enhancer
                    || prev_yt_shorts != s.ext_youtube_hide_shorts
                    || prev_cookie != s.ext_cookie_blocker
                    || prev_clear != s.ext_clear_urls
                    || prev_tr != s.ext_inline_translate;
                let want_vtabs = vertical_tabs_on && !st.app_mode;
                st.storage.save_settings();
                st.set_toast("설정이 저장되었습니다", "success");
                (bm_changed, want_vtabs, th_changed, af_changed, ad_changed)
            };
            if need_vtabs {
                ensure_vtabs_webview(app);
            } else {
                release_vtabs_webview(app);
            }
            if need_layout {
                app.layout_webviews();
            }
            if theme_changed {
                apply_theme_to_all_webviews(app);
            }
            if autofill_changed {
                apply_autofill_settings_to_all_tabs(app);
            }
            if adblock_changed {
                force_sync_adblock_to_all_tabs(app);
            } else {
                sync_adblock_to_all_tabs(app);
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "remove_force_dark_site" => {
            if let Some(host) = v["host"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage
                    .settings
                    .force_dark_sites
                    .retain(|h| !h.eq_ignore_ascii_case(host));
                st.storage.save_settings();
            }
            apply_theme_to_all_webviews(app);
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "remove_force_dark_excluded_site" => {
            if let Some(host) = v["host"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage
                    .settings
                    .force_dark_excluded_sites
                    .retain(|h| !h.eq_ignore_ascii_case(host));
                st.storage.save_settings();
            }
            apply_theme_to_all_webviews(app);
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "remove_adblock_whitelist" => {
            if let Some(host) = v["host"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage
                    .settings
                    .adblock_whitelist
                    .retain(|h| !h.eq_ignore_ascii_case(host));
                st.storage.save_settings();
            }
            force_sync_adblock_to_all_tabs(app);
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "update_adblock_lists" => {
            trigger_adblock_list_update(app, true);
        }
        "pick_download_folder" => {
            app.post_deferred(DeferredAction::PickDownloadFolder);
        }
        "add_adblock_custom_rule" => {
            let raw = v["rule"].as_str().unwrap_or("").trim();
            if !raw.is_empty() {
                if let Some((doms_part, sel_part)) = raw.split_once("##") {
                    let sel = sel_part.trim();
                    let doms_clean: Vec<String> = doms_part
                        .split(',')
                        .map(adblock::normalize_domain)
                        .filter(|d| !d.is_empty() && d.contains('.'))
                        .collect();
                    let doms_valid = doms_part.trim().is_empty() || !doms_clean.is_empty();
                    if doms_valid && adblock::is_valid_standard_css_selector(sel) {
                        let rule = if doms_clean.is_empty() {
                            format!("##{sel}")
                        } else {
                            format!("{}##{sel}", doms_clean.join(","))
                        };
                        {
                            let mut st = app.state.borrow_mut();
                            if !st
                                .storage
                                .settings
                                .adblock_custom_cosmetic
                                .iter()
                                .any(|r| r == &rule)
                            {
                                st.storage.settings.adblock_custom_cosmetic.push(rule);
                                st.storage.save_settings();
                                st.set_toast("사용자 코스메틱 차단 규칙이 추가되었습니다", "success");
                            }
                        }
                        force_sync_adblock_to_all_tabs(app);
                    } else {
                        app.state.borrow_mut().set_toast(
                            "안전하지 않거나 잘못된 CSS 선택자 규칙입니다",
                            "warn",
                        );
                    }
                } else {
                    let dom = adblock::normalize_domain(raw);
                    if !dom.is_empty() && dom.contains('.') {
                        {
                            let mut st = app.state.borrow_mut();
                            if !st
                                .storage
                                .settings
                                .adblock_custom_domains
                                .iter()
                                .any(|d| d.eq_ignore_ascii_case(&dom))
                            {
                                st.storage.settings.adblock_custom_domains.push(dom.clone());
                                st.storage.save_settings();
                                st.set_toast(format!("사용자 차단 도메인 추가됨: {dom}"), "success");
                            }
                        }
                        reload_adblock_engine_and_sync(app);
                    } else {
                        app.state
                            .borrow_mut()
                            .set_toast("올바른 도메인(예: ads.example.com) 또는 CSS 규칙(예: site.com##.banner)을 입력하세요", "warn");
                    }
                }
                push_ui_state(app);
                broadcast_internal_pages(app);
            }
        }
        "remove_adblock_custom_domain" => {
            if let Some(dom) = v["domain"].as_str() {
                {
                    let mut st = app.state.borrow_mut();
                    st.storage
                        .settings
                        .adblock_custom_domains
                        .retain(|d| !d.eq_ignore_ascii_case(dom));
                    st.storage.save_settings();
                }
                reload_adblock_engine_and_sync(app);
                push_ui_state(app);
                broadcast_internal_pages(app);
            }
        }
        "remove_adblock_allowed_domain" => {
            if let Some(dom) = v["domain"].as_str() {
                {
                    let mut st = app.state.borrow_mut();
                    st.storage
                        .settings
                        .adblock_allowed_domains
                        .retain(|d| !d.eq_ignore_ascii_case(dom));
                    st.storage.save_settings();
                }
                reload_adblock_engine_and_sync(app);
                push_ui_state(app);
                broadcast_internal_pages(app);
            }
        }
        "remove_adblock_custom_cosmetic" => {
            if let Some(rule) = v["rule"].as_str() {
                {
                    let mut st = app.state.borrow_mut();
                    st.storage
                        .settings
                        .adblock_custom_cosmetic
                        .retain(|r| r != rule);
                    st.storage.save_settings();
                }
                force_sync_adblock_to_all_tabs(app);
                push_ui_state(app);
                broadcast_internal_pages(app);
            }
        }
        "remove_popup_whitelist" => {
            if let Some(host) = v["host"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage
                    .settings
                    .popup_whitelist
                    .retain(|h| !h.eq_ignore_ascii_case(host));
                st.storage.save_settings();
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "remove_site_permission" => {
            if let Some(host) = v["host"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage
                    .settings
                    .site_permissions
                    .remove(&host.to_ascii_lowercase());
                st.storage.save_settings();
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "clear_browsing_data" => clear_all_browsing_data(app),
        "clear_browsing_data_selective" => {
            let range = v["range"].as_str().unwrap_or("all");
            let cache = v["cache"].as_bool().unwrap_or(true);
            let cookies = v["cookies"].as_bool().unwrap_or(true);
            let history = v["history"].as_bool().unwrap_or(true);
            let downloads = v["downloads"].as_bool().unwrap_or(false);
            clear_browsing_data_selective(app, range, cache, cookies, history, downloads);
        }
        "ext_install_folder" => {
            app.post_deferred(DeferredAction::InstallExtensionFolder);
        }
        "ext_install_crx" => {
            app.post_deferred(DeferredAction::InstallExtensionCrxFile);
        }
        "ext_install_store" => {
            let input = v["input"].as_str().unwrap_or("").trim();
            if let Some(store_id) = ext_store::parse_chrome_store_id(input) {
                let ext_root = app.state.borrow().storage.extensions_dir();
                app.state
                    .borrow_mut()
                    .set_toast("Chrome 웹 스토어에서 확장을 다운로드하는 중...", "info");
                push_ui_state(app);
                ext_store::spawn_install_from_store(
                    app.hwnd.get(),
                    crate::window::WM_APP_CRX_INSTALL_RESULT,
                    store_id,
                    ext_root,
                );
            } else {
                app.state.borrow_mut().set_toast(
                    "올바른 Chrome 웹 스토어 URL 또는 32자 확장 ID를 입력해 주세요",
                    "warn",
                );
                push_ui_state(app);
            }
        }
        "ext_toggle" => {
            if let Some(id) = v["id"].as_str() {
                let enable = v["enable"].as_bool().unwrap_or(true);
                toggle_browser_extension(app, id, enable);
            }
        }
        "ext_remove" => {
            if let Some(id) = v["id"].as_str() {
                remove_browser_extension(app, id);
            }
        }
        "ext_open_popup" => {
            if let Some(id) = v["id"].as_str() {
                open_extension_page(app, id, true);
            }
        }
        "ext_open_options" => {
            if let Some(id) = v["id"].as_str() {
                open_extension_page(app, id, false);
            }
        }
        "ext_refresh" => {
            sync_browser_extensions_from_profile(app);
        }
        "optimize_memory" => optimize_memory_now(app),
        "check_update" => {
            app.state
                .borrow_mut()
                .set_toast("GitHub에서 최신 버전을 확인하는 중...", "info");
            push_ui_state(app);
            crate::updater::spawn_update_check(
                app.hwnd.get(),
                crate::window::WM_APP_UPDATE_EVENT,
                true,
                0,
            );
        }
        "save_userscript" => {
            let id = v["id"].as_str().unwrap_or("").trim().to_string();
            let name = v["name"].as_str().unwrap_or("새 스크립트").trim().to_string();
            let pattern = v["pattern"].as_str().unwrap_or("*").trim().to_string();
            let kind = match v["kind"].as_str().unwrap_or("js") {
                "css" => "css".to_string(),
                _ => "js".to_string(),
            };
            let code = v["code"].as_str().unwrap_or("").to_string();
            if !code.trim().is_empty() {
                let mut st = app.state.borrow_mut();
                if let Some(existing) = st.storage.userscripts.iter_mut().find(|u| !id.is_empty() && u.id == id) {
                    existing.name = name;
                    existing.pattern = if pattern.is_empty() { "*".into() } else { pattern };
                    existing.kind = kind;
                    existing.code = code;
                } else {
                    st.storage.userscripts.push(extensions::UserScript {
                        id: new_id(),
                        name: if name.is_empty() { "사용자 스크립트".into() } else { name },
                        pattern: if pattern.is_empty() { "*".into() } else { pattern },
                        kind,
                        code,
                        enabled: true,
                    });
                }
                st.storage.save_userscripts();
                st.set_toast("사용자 스크립트가 저장되었습니다", "success");
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "toggle_userscript" => {
            if let Some(id) = v["id"].as_str() {
                let mut st = app.state.borrow_mut();
                if let Some(u) = st.storage.userscripts.iter_mut().find(|x| x.id == id) {
                    u.enabled = !u.enabled;
                    st.storage.save_userscripts();
                }
            }
            broadcast_internal_pages(app);
        }
        "delete_userscript" => {
            if let Some(id) = v["id"].as_str() {
                let mut st = app.state.borrow_mut();
                st.storage.userscripts.retain(|x| x.id != id);
                st.storage.save_userscripts();
                st.set_toast("사용자 스크립트가 삭제되었습니다", "info");
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "workspace_save" => {
            if let (Some(name), Some(content)) = (v["name"].as_str(), v["content"].as_str()) {
                let ok = app.state.borrow().storage.save_workspace_file(name, content);
                let silent = v["silent"].as_bool().unwrap_or(false);
                if ok && !silent {
                    app.state
                        .borrow_mut()
                        .set_toast(format!("'{name}' 저장됨"), "success");
                    push_ui_state(app);
                }
                if !silent {
                    broadcast_internal_pages(app);
                }
            }
        }
        "workspace_delete" => {
            if let Some(name) = v["name"].as_str() {
                let ok = app.state.borrow().storage.delete_workspace_file(name);
                if ok {
                    app.state
                        .borrow_mut()
                        .set_toast(format!("'{name}' 삭제됨"), "info");
                    push_ui_state(app);
                    broadcast_internal_pages(app);
                }
            }
        }
        "workspace_open_folder" => {
            let dir = app
                .state
                .borrow()
                .storage
                .workspace_dir()
                .to_string_lossy()
                .to_string();
            app.open_path_in_shell(&dir, false);
        }
        "screenshot_visible" => {
            let focused = app.state.borrow().focused_tab_id();
            if let Some(id) = focused {
                capture_tab_screenshot(app, id, false);
            }
        }
        "screenshot_full" => {
            let focused = app.state.borrow().focused_tab_id();
            if let Some(id) = focused {
                capture_tab_screenshot(app, id, true);
            }
        }
        "import_chrome_bookmarks" => {
            let res = app.state.borrow_mut().storage.import_chromium_bookmarks("chrome");
            match res {
                Ok(n) => app.state.borrow_mut().set_toast(
                    format!("Chrome 북마크 {n}개를 가져왔습니다"),
                    "success",
                ),
                Err(e) => app.state.borrow_mut().set_toast(e, "warn"),
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "import_edge_bookmarks" => {
            let res = app.state.borrow_mut().storage.import_chromium_bookmarks("edge");
            match res {
                Ok(n) => app.state.borrow_mut().set_toast(
                    format!("Edge 북마크 {n}개를 가져왔습니다"),
                    "success",
                ),
                Err(e) => app.state.borrow_mut().set_toast(e, "warn"),
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "import_html_bookmarks" => {
            app.post_deferred(DeferredAction::ImportHtmlBookmarks);
        }
        "export_html_bookmarks" => {
            let res = app.state.borrow().storage.export_bookmarks_html();
            match res {
                Ok(path) => {
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("bookmarks.html")
                        .to_string();
                    let path_str = path.to_string_lossy().to_string();
                    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    {
                        let mut st = app.state.borrow_mut();
                        st.storage.downloads.insert(
                            0,
                            DownloadRecord {
                                id: new_id(),
                                filename: fname.clone(),
                                url: "bookmarks://export".to_string(),
                                save_path: path_str,
                                total_bytes: size,
                                received_bytes: size,
                                state: "completed".to_string(),
                                started_at: now_millis(),
                                speed_bps: 0,
                                paused: false,
                                needs_confirm: false,
                                security_blocked: false,
                                direct_mode: false,
                            },
                        );
                        st.storage.save_downloads();
                        st.set_toast(format!("북마크 백업 저장됨: {fname}"), "success");
                    }
                }
                Err(e) => {
                    app.state
                        .borrow_mut()
                        .set_toast(format!("북마크 백업 실패: {e}"), "warn");
                }
            }
            push_ui_state(app);
            broadcast_internal_pages(app);
        }
        "code_open_local_file" => {
            app.post_deferred(DeferredAction::CodeOpenLocalFile { tab_id });
        }
        "code_open_folder" => {
            app.post_deferred(DeferredAction::CodeOpenFolder { tab_id });
        }
        "code_run_local" => {
            let name = v["name"].as_str().unwrap_or("main.txt").to_string();
            let content = v["content"].as_str().unwrap_or("").to_string();
            let stdin_input = v["stdin"].as_str().unwrap_or("").to_string();
            let local_path = v["path"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            code_runner::spawn_run_code(
                app.hwnd.get(),
                crate::window::WM_APP_CODE_RUN_RESULT,
                tab_id,
                name,
                content,
                local_path,
                stdin_input,
            );
        }
        "code_create_local_file" => {
            let folder = v["folder"].as_str().unwrap_or("");
            let name = v["name"].as_str().unwrap_or("");
            let folder_path = std::path::PathBuf::from(folder);
            if !is_code_path_authorized(app, &folder_path) {
                app.state.borrow_mut().set_toast(
                    "허용되지 않은 폴더입니다. 먼저 '폴더 열기'로 프로젝트 폴더를 선택하세요",
                    "warn",
                );
                push_ui_state(app);
            } else {
                match code_runner::create_file_in_folder(folder, name) {
                    Ok(full_path) => {
                        let canon = std::fs::canonicalize(&full_path).unwrap_or_else(|_| full_path.clone());
                        app.code_allowed_paths.borrow_mut().insert(canon);
                        let path_str = full_path.to_string_lossy().to_string();
                        if let Some(wv) = tab_webview_if_internal_route(app, tab_id, "code") {
                            let msg = json!({
                                "type": "local_file_created",
                                "name": name.trim().replace('\\', "/"),
                                "path": path_str,
                            });
                            if let Ok(s) = serde_json::to_string(&msg) {
                                let w = to_wide(&s);
                                unsafe {
                                    let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                                }
                            }
                        }
                        app.state
                            .borrow_mut()
                            .set_toast(format!("로컬 파일 생성됨: {name}"), "success");
                        push_ui_state(app);
                    }
                    Err(e) => {
                        app.state
                            .borrow_mut()
                            .set_toast(format!("파일 생성 실패: {e}"), "warn");
                        push_ui_state(app);
                    }
                }
            }
        }
        "dedupe_tabs" => dedupe_tabs(app),
        "task_focus_tab" => {
            if let Some(tid) = v["tab_id"].as_u64() {
                activate_tab(app, tid);
            }
        }
        "task_suspend_tab" => {
            if let Some(tid) = v["tab_id"].as_u64() {
                suspend_single_tab(app, tid);
            }
        }
        "task_close_tab" => {
            if let Some(tid) = v["tab_id"].as_u64() {
                close_tab(app, tid);
                broadcast_internal_pages(app);
            }
        }
        "code_save_local_file" => {
            let content = v["content"].as_str().unwrap_or("").to_string();
            let existing_path = v["path"].as_str().unwrap_or("").trim().to_string();
            let default_name = v["name"].as_str().unwrap_or("untitled.txt").to_string();
            let save_as = v["save_as"].as_bool().unwrap_or(false);
            app.post_deferred(DeferredAction::CodeSaveLocalFile {
                tab_id,
                content,
                existing_path,
                default_name,
                save_as,
            });
        }
        _ => {}
    }
}

fn toggle_reader_mode(app: &Rc<BrowserApp>, tab_id: u64) {
    let info = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id)
            .map(|t| (t.webview.clone(), pages::is_internal_url(&t.url)))
    };
    let Some((Some(wv), is_internal)) = info else {
        return;
    };
    if is_internal {
        app.state
            .borrow_mut()
            .set_toast("웹페이지에서만 읽기 모드를 사용할 수 있습니다", "info");
        push_ui_state(app);
        return;
    }
    let w = to_wide(extensions::READER_MODE_JS);
    unsafe {
        let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
    }
}

fn open_command_palette(app: &BrowserApp) {
    if app.state.borrow().popup_kind == PopupKind::CommandPalette {
        app.hide_popup();
        return;
    }
    let payload = {
        let st = app.state.borrow();
        let snap = st.ui_snapshot();
        let hist: Vec<_> = st.storage.history.iter().take(30).cloned().collect();
        json!({
            "kind": "command_palette",
            "tabs": snap.tabs,
            "recent_closed": snap.recent_closed,
            "bookmarks": st.storage.bookmarks,
            "history": hist,
            "workspaces": st.storage.workspaces,
            "split_active": snap.split_active,
            "force_dark": st.storage.settings.force_dark_web,
            "theme": st.storage.settings.theme,
            "accent": st.storage.settings.accent_color,
        })
    };
    let (cw, ch) = app.client_logical_size();
    let pw = 540.min((cw - 32).max(320));
    let ph = 430.min((ch - 120).max(260));
    let x = ((cw - pw) / 2).max(16);
    let y = 96;
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::CommandPalette, x, y, pw, ph, false, &s);
    }
}

fn open_qr_popup(app: &BrowserApp, anchor: Option<(i32, i32)>) {
    if app.state.borrow().popup_kind == PopupKind::QrCode {
        app.hide_popup();
        return;
    }
    let (url, title, theme, accent) = {
        let st = app.state.borrow();
        let (u, t) = st
            .focused_tab()
            .map(|tab| (tab.url.clone(), tab.title.clone()))
            .unwrap_or_default();
        (
            u,
            t,
            st.storage.settings.theme.clone(),
            st.storage.settings.accent_color.clone(),
        )
    };
    if url.is_empty() || pages::is_internal_url(&url) {
        app.state
            .borrow_mut()
            .set_toast("웹페이지에서만 QR 코드를 생성할 수 있습니다", "info");
        push_ui_state(app);
        return;
    }
    let (cw, _) = app.client_logical_size();
    let pw = 290;
    let ph = 355;
    let (x, y) = match anchor {
        Some((ax, ay)) => (ax - pw + 24, ay),
        None => ((cw - pw - 18).max(16), 86),
    };
    let payload = json!({
        "kind": "qr",
        "url": url,
        "title": title,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::QrCode, x, y, pw, ph, false, &s);
    }
}

fn build_side_panel_payload(app: &BrowserApp, initial_tab: &str) -> Value {
    let st = app.state.borrow();
    let (active_url, active_title) = st
        .focused_tab()
        .map(|t| (t.url.clone(), t.title.clone()))
        .unwrap_or_default();
    let hist: Vec<_> = st.storage.history.iter().take(40).cloned().collect();
    json!({
        "kind": "side_panel",
        "docked": true,
        "tab": initial_tab,
        "note": st.storage.quick_note.content,
        "scraps": st.storage.scraps,
        "bookmarks": st.storage.bookmarks,
        "history": hist,
        "active_url": active_url,
        "active_title": active_title,
        "theme": st.storage.settings.theme,
        "accent": st.storage.settings.accent_color,
    })
}

fn side_panel_context_fingerprint(st: &crate::state::BrowserState) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(t) = st.focused_tab() {
        t.url.hash(&mut h);
        t.title.hash(&mut h);
    }
    crate::state::bookmarks_fingerprint(&st.storage.bookmarks).hash(&mut h);
    st.storage.history.len().hash(&mut h);
    if let Some(top) = st.storage.history.first() {
        top.url.hash(&mut h);
        top.visited_at.hash(&mut h);
        top.title.hash(&mut h);
    }
    st.storage.scraps.len().hash(&mut h);
    if let Some(top_s) = st.storage.scraps.first() {
        top_s.id.hash(&mut h);
    }
    st.storage.quick_note.updated_at.hash(&mut h);
    st.storage.quick_note.content.len().hash(&mut h);
    let out = h.finish();
    if out == 0 { 1 } else { out }
}

fn push_side_panel_context(app: &BrowserApp) {
    let Some(wv) = app.sidepanel_wv.borrow().clone() else {
        return;
    };
    let payload = {
        let st = app.state.borrow();
        let fp = side_panel_context_fingerprint(&st);
        if app.sidepanel_ctx_sig.get() == fp {
            return;
        }
        app.sidepanel_ctx_sig.set(fp);
        let (active_url, active_title) = st
            .focused_tab()
            .map(|t| (t.url.clone(), t.title.clone()))
            .unwrap_or_default();
        let hist: Vec<_> = st.storage.history.iter().take(40).cloned().collect();
        json!({
            "kind": "side_panel_context",
            "note": st.storage.quick_note.content,
            "scraps": st.storage.scraps,
            "bookmarks": st.storage.bookmarks,
            "history": hist,
            "active_url": active_url,
            "active_title": active_title,
        })
    };
    if let Ok(s) = serde_json::to_string(&payload) {
        let w = to_wide(&s);
        unsafe {
            let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
        }
    }
}

fn refresh_side_panel_if_open(app: &BrowserApp, tab: &str) {
    if !app.state.borrow().side_panel_open {
        return;
    }
    let effective_tab = if tab.is_empty() {
        app.state.borrow().side_panel_tab.clone()
    } else {
        app.state.borrow_mut().side_panel_tab = tab.to_string();
        tab.to_string()
    };
    app.sidepanel_ctx_sig
        .set(side_panel_context_fingerprint(&app.state.borrow()));
    let payload = build_side_panel_payload(app, &effective_tab);
    if let Ok(s) = serde_json::to_string(&payload) {
        if let Some(wv) = app.sidepanel_wv.borrow().clone() {
            let w = to_wide(&s);
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
            }
        }
    }
}

fn close_side_panel(app: &BrowserApp) {
    let was_open = {
        let mut st = app.state.borrow_mut();
        let prev = st.side_panel_open;
        st.side_panel_open = false;
        prev
    };
    if was_open {
        app.sidepanel_closed_ms.set(now_millis());
        arm_aux_idle_timer(app, 30_000);
        app.layout_webviews();
        push_ui_state(app);
    }
}

fn open_side_panel(app: &Rc<BrowserApp>, initial_tab: &str) {
    let now_open = {
        let mut st = app.state.borrow_mut();
        if st.app_mode {
            return;
        }
        st.side_panel_open = !st.side_panel_open;
        if st.side_panel_open && !initial_tab.is_empty() {
            st.side_panel_tab = initial_tab.to_string();
        }
        st.side_panel_open
    };
    if now_open {
        cancel_aux_idle_timer(app);
        app.sidepanel_closed_ms.set(0);
        app.sidepanel_ctx_sig.set(0);
        ensure_sidepanel_webview(app);
        app.layout_webviews();
        let tab = app.state.borrow().side_panel_tab.clone();
        refresh_side_panel_if_open(app, &tab);
    } else {
        app.sidepanel_closed_ms.set(now_millis());
        arm_aux_idle_timer(app, 30_000);
        app.layout_webviews();
    }
    push_ui_state(app);
}

fn build_site_info_payload(app: &BrowserApp) -> Value {
    let st = app.state.borrow();
    let (url, host, is_https, is_internal, zoom_pct) = st
        .focused_tab()
        .map(|t| {
            let h = adblock::extract_host(&t.url).unwrap_or_default().to_ascii_lowercase();
            let https = t.url.len() >= 8
                && t.url.is_char_boundary(8)
                && t.url[..8].eq_ignore_ascii_case("https://");
            (
                t.url.clone(),
                h,
                https,
                pages::is_internal_url(&t.url),
                (t.zoom * 100.0).round() as u32,
            )
        })
        .unwrap_or_else(|| (String::new(), String::new(), false, true, 100));
    let perms = st
        .storage
        .settings
        .site_permissions
        .get(&host)
        .cloned()
        .unwrap_or_default();
    let is_dark_theme = st.storage.settings.theme != "light";
    let site_auto_dark = !is_internal && st.storage.settings.is_auto_dark_enabled_for_host(&host);
    json!({
        "kind": "site_info",
        "url": url,
        "host": host,
        "is_https": is_https,
        "is_internal": is_internal,
        "zoom_percent": zoom_pct,
        "https_first": st.storage.settings.https_first,
        "block_notifications_by_default": st.storage.settings.block_notifications_by_default,
        "is_dark_theme": is_dark_theme,
        "force_dark_web": st.storage.settings.force_dark_web,
        "site_auto_dark": site_auto_dark,
        "permissions": perms,
        "theme": st.storage.settings.theme,
        "accent": st.storage.settings.accent_color,
    })
}

fn open_site_info_popup(app: &BrowserApp, x: i32, y: i32) {
    if app.state.borrow().popup_kind == PopupKind::SiteInfo {
        app.hide_popup();
        return;
    }
    let payload = build_site_info_payload(app);
    let h = if payload["is_internal"].as_bool().unwrap_or(true) {
        260
    } else {
        476
    };
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::SiteInfo, x, y, 336, h, false, &s);
    }
}

fn refresh_site_info_popup(app: &BrowserApp) {
    if app.state.borrow().popup_kind != PopupKind::SiteInfo {
        return;
    }
    let wv_opt = app.popup_wv.borrow().clone();
    if let Some(wv) = wv_opt {
        if let Ok(s) = serde_json::to_string(&build_site_info_payload(app)) {
            let w = to_wide(&s);
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
            }
        }
    }
}

fn clear_current_site_cookies(app: &Rc<BrowserApp>) {
    let target = {
        let st = app.state.borrow();
        st.focused_tab().and_then(|t| {
            if pages::is_internal_url(&t.url) || !t.url.starts_with("http") {
                return None;
            }
            let host = adblock::extract_host(&t.url)?;
            Some((t.webview.clone()?, t.url.clone(), host))
        })
    };
    let Some((wv, url, host)) = target else {
        app.state
            .borrow_mut()
            .set_toast("웹페이지에서만 사이트 쿠키를 삭제할 수 있습니다", "info");
        push_ui_state(app);
        return;
    };
    let Ok(wv2) = wv.cast::<ICoreWebView2_2>() else {
        return;
    };
    let Ok(cm) = (unsafe { wv2.CookieManager() }) else {
        return;
    };
    let app_c = Rc::clone(app);
    let cm_c = cm.clone();
    let host_c = host.clone();
    let uri_w = to_wide(&url);
    let handler = GetCookiesCompletedHandler::create(Box::new(move |res, list_opt| {
        if res.is_ok() {
            if let Some(list) = list_opt {
                let mut count = 0u32;
                unsafe {
                    let _ = list.Count(&mut count);
                    for i in 0..count {
                        if let Ok(cookie) = list.GetValueAtIndex(i) {
                            let _ = cm_c.DeleteCookie(&cookie);
                        }
                    }
                }
                app_c.state.borrow_mut().set_toast(
                    format!("{host_c} 쿠키 {count}개를 삭제했습니다"),
                    "success",
                );
                push_ui_state(&app_c);
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = cm.GetCookies(PCWSTR(uri_w.as_ptr()), &handler);
    }
}

fn build_profile_payload(app: &BrowserApp) -> Value {
    let st = app.state.borrow();
    let profiles = st.storage.list_profiles();
    json!({
        "kind": "profile",
        "current_id": st.storage.profile_id,
        "current_name": st.storage.profile_name,
        "incognito": st.storage.incognito,
        "profiles": profiles,
        "theme": st.storage.settings.theme,
        "accent": st.storage.settings.accent_color,
    })
}

fn open_profile_popup(app: &BrowserApp, x: i32, y: i32) {
    if app.state.borrow().popup_kind == PopupKind::Profile {
        app.hide_popup();
        return;
    }
    let payload = build_profile_payload(app);
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::Profile, x - 290, y, 310, 390, false, &s);
    }
}

fn refresh_profile_popup(app: &BrowserApp) {
    if app.state.borrow().popup_kind != PopupKind::Profile {
        return;
    }
    let wv_opt = app.popup_wv.borrow().clone();
    if let Some(wv) = wv_opt {
        if let Ok(s) = serde_json::to_string(&build_profile_payload(app)) {
            let w = to_wide(&s);
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
            }
        }
    }
}

fn capture_tab_screenshot(app: &Rc<BrowserApp>, tab_id: u64, full_page: bool) {
    let wv_opt = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .and_then(|t| t.webview.clone());
    let Some(wv) = wv_opt else {
        return;
    };
    app.state.borrow_mut().set_toast(
        if full_page {
            "전체 페이지 스크린샷 캡처 중..."
        } else {
            "현재 화면 스크린샷 캡처 중..."
        },
        "info",
    );
    push_ui_state(app);

    let app_c = Rc::clone(app);
    let params = if full_page {
        w!(r#"{"format":"png","captureBeyondViewport":true}"#)
    } else {
        w!(r#"{"format":"png"}"#)
    };
    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json_res| {
        if hr.is_err() {
            app_c
                .state
                .borrow_mut()
                .set_toast("스크린샷 캡처에 실패했습니다", "warn");
            push_ui_state(&app_c);
            return Ok(());
        }
        let Ok(v) = serde_json::from_str::<Value>(&json_res) else {
            return Ok(());
        };
        let Some(b64) = v["data"].as_str() else {
            return Ok(());
        };
        let bytes = extensions::decode_base64(b64);
        if bytes.is_empty() {
            return Ok(());
        }
        let dl_dir = std::env::var("USERPROFILE")
            .map(|p| std::path::PathBuf::from(p).join("Downloads"))
            .unwrap_or_else(|_| std::env::temp_dir());
        let _ = std::fs::create_dir_all(&dl_dir);
        let ts = now_millis();
        let kind_tag = if full_page { "full" } else { "screen" };
        let filename = format!("CrBrowser_{kind_tag}_{ts}.png");
        let save_path = dl_dir.join(&filename);
        let save_str = save_path.to_string_lossy().to_string();
        if std::fs::write(&save_path, &bytes).is_ok() {
            let len = bytes.len() as u64;
            {
                let mut st = app_c.state.borrow_mut();
                st.storage.downloads.insert(
                    0,
                    DownloadRecord {
                        id: new_id(),
                        filename: filename.clone(),
                        url: "screenshot://capture".to_string(),
                        save_path: save_str.clone(),
                        total_bytes: len,
                        received_bytes: len,
                        state: "completed".to_string(),
                        started_at: ts,
                        speed_bps: 0,
                        paused: false,
                        needs_confirm: false,
                        security_blocked: false,
                        direct_mode: false,
                    },
                );
                st.storage.save_downloads();
                st.set_toast(format!("스크린샷 저장 완료: {filename}"), "success");
            }
            push_ui_state(&app_c);
            broadcast_internal_pages(&app_c);
            open_download_complete_banner(&app_c, &filename, &save_str, len);
        } else {
            app_c
                .state
                .borrow_mut()
                .set_toast("스크린샷 파일 저장 실패", "warn");
            push_ui_state(&app_c);
        }
        Ok(())
    }));
    unsafe {
        let _ = wv.CallDevToolsProtocolMethod(w!("Page.captureScreenshot"), params, &handler);
    }
}

pub fn handle_translate_outcome(app: &Rc<BrowserApp>, outcome: extensions::TranslateOutcome) {
    let wv_opt = app
        .state
        .borrow()
        .tab_by_id(outcome.tab_id)
        .and_then(|t| t.webview.clone());
    let Some(wv) = wv_opt else {
        return;
    };
    let (tr_json, err_json) = match outcome.translated {
        Ok(text) => (
            serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".into()),
            "null".to_string(),
        ),
        Err(e) => (
            "null".to_string(),
            serde_json::to_string(&e).unwrap_or_else(|_| "\"오류\"".into()),
        ),
    };
    let js = format!(
        "window.__crTranslateResult && window.__crTranslateResult({}, {}, {});",
        outcome.req_id, tr_json, err_json
    );
    let w = to_wide(&js);
    unsafe {
        let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
    }
}

fn open_url_in_normal_browser(app: &BrowserApp, url: &str) {
    if url.trim().is_empty() {
        return;
    }
    let is_default = {
        let st = app.state.borrow();
        !st.storage.incognito && st.storage.profile_id == "default"
    };
    if is_default && crate::window::try_forward_to_existing_instance(Some(url)) {
        return;
    }
    app.spawn_new_window(false, Some(url));
}

fn open_current_as_app_window(app: &BrowserApp) {
    let url = app
        .state
        .borrow()
        .focused_tab()
        .map(|t| t.url.clone())
        .unwrap_or_default();
    if url.is_empty() || pages::is_internal_url(&url) {
        app.state
            .borrow_mut()
            .set_toast("웹페이지에서만 독립 앱 창으로 열 수 있습니다", "info");
        push_ui_state(app);
        return;
    }
    app.spawn_app_window(&url);
    app.state
        .borrow_mut()
        .set_toast("독립 앱 창을 열었습니다", "success");
    push_ui_state(app);
}

fn create_current_app_shortcut(app: &BrowserApp) {
    let (title, url) = app
        .state
        .borrow()
        .focused_tab()
        .map(|t| (t.title.clone(), t.url.clone()))
        .unwrap_or_default();
    if url.is_empty() || pages::is_internal_url(&url) {
        app.state
            .borrow_mut()
            .set_toast("웹페이지에서만 바탕화면 앱 바로가기를 만들 수 있습니다", "info");
        push_ui_state(app);
        return;
    }
    match app.create_desktop_app_shortcut(&title, &url) {
        Ok(name) => {
            app.state
                .borrow_mut()
                .set_toast(format!("바탕화면 바로가기 생성 완료: {name}"), "success");
        }
        Err(e) => {
            app.state
                .borrow_mut()
                .set_toast(format!("바로가기 생성 실패: {e}"), "warn");
        }
    }
    push_ui_state(app);
}

fn open_download_complete_banner(
    app: &BrowserApp,
    filename: &str,
    save_path: &str,
    total_bytes: u64,
) {
    let (can_show, theme, accent, chrome_h) = {
        let st = app.state.borrow();
        let ok = matches!(
            st.popup_kind,
            PopupKind::None | PopupKind::DownloadComplete
        );
        (
            ok,
            st.storage.settings.theme.clone(),
            st.storage.settings.accent_color.clone(),
            st.chrome_height_logical(),
        )
    };
    if !can_show || save_path.is_empty() {
        return;
    }
    let (cw, _) = app.client_logical_size();
    let pw = 336;
    let ph = 104;
    let x = (cw - pw - 12).max(12);
    let y = chrome_h + 6;
    let payload = json!({
        "kind": "download_complete",
        "filename": filename,
        "save_path": save_path,
        "total_bytes": total_bytes,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::DownloadComplete, x, y, pw, ph, true, &s);
        let hwnd = app.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
                    hwnd,
                    crate::window::TIMER_DL_BANNER,
                    6000,
                    None,
                );
            }
        }
    }
}

fn build_update_popup_payload(app: &BrowserApp) -> Option<String> {
    let st = app.state.borrow();
    let info = st.available_update.as_ref()?;
    let payload = json!({
        "kind": "update",
        "current_version": crate::updater::APP_VERSION,
        "latest_version": info.latest_version,
        "notes": info.notes,
        "has_installer": info.download_url.is_some(),
        "downloading": st.update_downloading,
        "progress_pct": st.update_progress_pct,
        "received_bytes": st.update_received_bytes,
        "total_bytes": st.update_total_bytes,
        "error": st.update_error,
        "theme": st.storage.settings.theme,
        "accent": st.storage.settings.accent_color,
    });
    serde_json::to_string(&payload).ok()
}

fn push_update_popup_state(app: &BrowserApp) {
    if app.state.borrow().popup_kind != PopupKind::Update {
        return;
    }
    let wv_opt = app.popup_wv.borrow().clone();
    if let (Some(wv), Some(payload)) = (wv_opt, build_update_popup_payload(app)) {
        let w = to_wide(&payload);
        unsafe {
            let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
        }
    }
}

fn open_update_popup(app: &BrowserApp, anchor: Option<(i32, i32)>) {
    let Some(payload) = build_update_popup_payload(app) else {
        return;
    };
    let card_w = 390;
    let card_h = 345;
    let (x, y) = match anchor {
        Some((ax, ay)) => (ax - card_w + 30, ay),
        None => {
            let mut rc = windows::Win32::Foundation::RECT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(
                    app.hwnd.get(),
                    &mut rc,
                );
            }
            let dpi = app.dpi.get().max(96) as i32;
            let client_w_logical = ((rc.right - rc.left) * 96) / dpi;
            let top_y = app.state.borrow().chrome_height_logical() + 4;
            ((client_w_logical - card_w - 14).max(16), top_y)
        }
    };
    app.show_popup(PopupKind::Update, x, y, card_w, card_h, false, &payload);
}

pub fn handle_update_outcome(app: &Rc<BrowserApp>, outcome: crate::updater::UpdateCheckOutcome) {
    use crate::updater::{UpdateCheckOutcome, APP_VERSION};

    match outcome {
        UpdateCheckOutcome::UpdateAvailable { info } => {
            {
                let mut st = app.state.borrow_mut();
                st.available_update = Some(info);
                st.update_downloading = false;
                st.update_progress_pct = 0;
                st.update_error = None;
            }
            push_ui_state(app);
            open_update_popup(app, None);
        }
        UpdateCheckOutcome::UpToDate { manual } => {
            if manual {
                app.state.borrow_mut().set_toast(
                    format!("현재 최신 버전(v{APP_VERSION})을 사용 중입니다"),
                    "success",
                );
                push_ui_state(app);
            }
        }
        UpdateCheckOutcome::Failed { manual, reason } => {
            if manual {
                app.state
                    .borrow_mut()
                    .set_toast(format!("업데이트 확인 실패 ({reason})"), "warn");
                push_ui_state(app);
            }
        }
        UpdateCheckOutcome::DownloadProgress {
            percent,
            received,
            total,
        } => {
            {
                let mut st = app.state.borrow_mut();
                st.update_progress_pct = percent;
                st.update_received_bytes = received;
                st.update_total_bytes = total;
            }
            push_update_popup_state(app);
        }
        UpdateCheckOutcome::DownloadReady { installer_path } => {
            {
                let mut st = app.state.borrow_mut();
                st.update_downloading = false;
                st.update_progress_pct = 100;
            }
            app.hide_popup();
            let path_str = installer_path.to_string_lossy().to_string();
            app.open_path_in_shell(&path_str, false);
            crate::window::request_close_all_windows();
        }
        UpdateCheckOutcome::DownloadFailed {
            reason,
            fallback_url,
        } => {
            let popup_open = {
                let mut st = app.state.borrow_mut();
                st.update_downloading = false;
                st.update_error = Some(reason.clone());
                st.set_toast(format!("업데이트 다운로드 실패 ({reason})"), "warn");
                st.popup_kind == PopupKind::Update
            };
            push_ui_state(app);
            if popup_open {
                push_update_popup_state(app);
            } else {
                create_tab(app, &fallback_url, "CrBrowser 릴리즈", false, true, false);
            }
        }
    }
}

fn describe_web_error(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> (&'static str, &'static str) {
    if status == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED {
        ("NAME_NOT_RESOLVED", "서버 IP 주소를 찾을 수 없습니다.")
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET {
        ("CONNECTION_RESET", "서버와의 연결이 재설정되었습니다.")
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT {
        ("CONNECTION_REFUSED", "서버 연결이 거부되었습니다.")
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE {
        ("SERVER_UNREACHABLE", "서버에 도달할 수 없습니다.")
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT {
        ("CONNECTION_TIMED_OUT", "응답 시간이 초과되었습니다.")
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED {
        ("INTERNET_DISCONNECTED", "인터넷에 연결되어 있지 않습니다.")
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE {
        ("INVALID_RESPONSE", "서버에서 올바르지 않은 응답을 보냈습니다.")
    } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
        || status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
        || status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
    {
        ("CERT_INVALID", "보안 인증서(HTTPS)에 문제가 있습니다.")
    } else {
        ("UNKNOWN", "오류가 발생하여 페이지를 불러올 수 없습니다.")
    }
}

/// Runs modal Win32 dialogs, window dragging, and window teardown cleanly from the top-level
/// `main_wnd_proc` message loop (never inside WebView2 COM event callbacks).
pub fn handle_deferred_action(app: &Rc<BrowserApp>, action: DeferredAction) {
    match action {
        DeferredAction::CloseWindow => {
            app.request_close();
        }
        DeferredAction::StartWindowDrag => {
            app.start_window_drag();
        }
        DeferredAction::ImportHtmlBookmarks => {
            if let Some(path) = crate::window::pick_open_file_dialog(
                app.hwnd.get(),
                "북마크 HTML 파일 가져오기",
                &[
                    ("HTML 북마크 (*.html;*.htm)", "*.html;*.htm"),
                    ("모든 파일 (*.*)", "*.*"),
                ],
            ) {
                let res = app.state.borrow_mut().storage.import_bookmarks_html(&path);
                match res {
                    Ok(n) => app.state.borrow_mut().set_toast(
                        format!("HTML에서 북마크 {n}개를 가져왔습니다"),
                        "success",
                    ),
                    Err(e) => app
                        .state
                        .borrow_mut()
                        .set_toast(format!("가져오기 실패: {e}"), "warn"),
                }
                push_ui_state(app);
                broadcast_internal_pages(app);
            }
        }
        DeferredAction::CodeOpenLocalFile { tab_id } => {
            if let Some(path) = crate::window::pick_open_file_dialog(
                app.hwnd.get(),
                "로컬 파일 열기 - CrBrowser Code",
                &[
                    (
                        "코드 · 텍스트 파일",
                        "*.html;*.htm;*.css;*.js;*.ts;*.tsx;*.jsx;*.json;*.py;*.rs;*.md;*.txt;*.xml;*.svg;*.yaml;*.yml;*.toml",
                    ),
                    ("모든 파일 (*.*)", "*.*"),
                ],
            ) {
                match std::fs::read_to_string(&path) {
                    Ok(content) => {
                        let canon = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                        app.code_allowed_paths.borrow_mut().insert(canon);
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("file.txt")
                            .to_string();
                        let path_str = path.to_string_lossy().to_string();
                        if let Some(wv) = tab_webview_if_internal_route(app, tab_id, "code") {
                            let msg = json!({
                                "type": "local_file_opened",
                                "path": path_str,
                                "name": name,
                                "content": content,
                            });
                            if let Ok(s) = serde_json::to_string(&msg) {
                                let w = to_wide(&s);
                                unsafe {
                                    let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        app.state
                            .borrow_mut()
                            .set_toast(format!("파일 열기 실패: {e}"), "warn");
                        push_ui_state(app);
                    }
                }
            }
        }
        DeferredAction::CodeOpenFolder { tab_id } => {
            if let Some(dir) =
                crate::window::pick_folder_dialog(app.hwnd.get(), "프로젝트 폴더 열기 - CrBrowser Code")
            {
                let canon_dir = std::fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
                {
                    let mut folders = app.code_allowed_folders.borrow_mut();
                    if !folders.contains(&canon_dir) {
                        folders.push(canon_dir);
                    }
                }
                let files = code_runner::scan_project_folder(&dir, 120);
                let folder_str = dir.to_string_lossy().to_string();
                let count = files.len();
                if let Some(wv) = tab_webview_if_internal_route(app, tab_id, "code") {
                    let msg = json!({
                        "type": "local_folder_opened",
                        "folder": folder_str,
                        "files": files,
                    });
                    if let Ok(s) = serde_json::to_string(&msg) {
                        let w = to_wide(&s);
                        unsafe {
                            let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                        }
                    }
                }
                app.state.borrow_mut().set_toast(
                    format!("폴더 열림: 소스 파일 {count}개 로드됨"),
                    "success",
                );
                push_ui_state(app);
            }
        }
        DeferredAction::SavePagePdf {
            tab_id,
            suggested_name,
        } => {
            if let Some(path) = crate::window::pick_save_pdf_dialog(app.hwnd.get(), &suggested_name)
            {
                save_page_pdf_to_path(app, tab_id, path);
            }
        }
        DeferredAction::InstallExtensionFolder => {
            if let Some(dir) = crate::window::pick_folder_dialog(
                app.hwnd.get(),
                "압축 해제된 Chrome / Edge 확장 폴더 선택 (manifest.json 포함)",
            ) {
                add_browser_extension_from_dir(app, dir, false);
            }
        }
        DeferredAction::InstallExtensionCrxFile => {
            if let Some(file_path) = crate::window::pick_open_file_dialog(
                app.hwnd.get(),
                "Chrome / Edge 확장 패키지 (.crx / .zip) 선택",
                &[
                    ("확장 패키지 (*.crx;*.zip)", "*.crx;*.zip"),
                    ("모든 파일 (*.*)", "*.*"),
                ],
            ) {
                match std::fs::read(&file_path) {
                    Ok(bytes) => {
                        let stem = file_path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("ext")
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                            .take(32)
                            .collect::<String>();
                        let folder_name = if stem.is_empty() {
                            format!("crx_{}", now_millis())
                        } else {
                            format!("{stem}_{}", now_millis() % 100_000)
                        };
                        let dest = app
                            .state
                            .borrow()
                            .storage
                            .extensions_dir()
                            .join(folder_name);
                        match ext_store::extract_crx_or_zip_to_dir(&bytes, &dest) {
                            Ok(ext_root) => add_browser_extension_from_dir(app, ext_root, true),
                            Err(e) => {
                                app.state
                                    .borrow_mut()
                                    .set_toast(format!("확장 압축 해제 실패: {e}"), "warn");
                                push_ui_state(app);
                            }
                        }
                    }
                    Err(e) => {
                        app.state
                            .borrow_mut()
                            .set_toast(format!("파일 읽기 실패: {e}"), "warn");
                        push_ui_state(app);
                    }
                }
            }
        }
        DeferredAction::PickDownloadFolder => {
            if let Some(dir) = crate::window::pick_folder_dialog(
                app.hwnd.get(),
                "기본 다운로드 저장 폴더 선택",
            ) {
                let path_str = dir.to_string_lossy().to_string();
                {
                    let mut st = app.state.borrow_mut();
                    st.storage.settings.download_dir = path_str.clone();
                    st.storage.save_settings();
                    st.set_toast(format!("다운로드 폴더 변경됨: {path_str}"), "success");
                }
                push_ui_state(app);
                broadcast_internal_pages(app);
            }
        }
        DeferredAction::PromptDownloadSaveAs {
            args,
            deferral,
            initial_dir,
            default_name,
        } => {
            let init_path = if initial_dir.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(&initial_dir))
            };
            let chosen = crate::window::pick_save_download_dialog(
                app.hwnd.get(),
                init_path.as_deref(),
                &default_name,
            );
            if let Some(save_path) = chosen {
                let w_path = to_wide(&save_path.to_string_lossy());
                unsafe {
                    let _ = args.SetResultFilePath(PCWSTR(w_path.as_ptr()));
                }
                register_download_operation(app, &args, None);
            } else {
                unsafe {
                    let _ = args.SetCancel(true);
                }
            }
            unsafe {
                let _ = deferral.Complete();
            }
        }
        DeferredAction::CodeSaveLocalFile {
            tab_id,
            content,
            existing_path,
            default_name,
            save_as,
        } => {
            let target_path = if !save_as && !existing_path.is_empty() {
                let candidate = std::path::PathBuf::from(&existing_path);
                if is_code_path_authorized(app, &candidate) {
                    Some(candidate)
                } else {
                    crate::window::pick_save_file_dialog(
                        app.hwnd.get(),
                        "다른 이름으로 저장 - CrBrowser Code",
                        &default_name,
                    )
                }
            } else {
                crate::window::pick_save_file_dialog(
                    app.hwnd.get(),
                    "다른 이름으로 저장 - CrBrowser Code",
                    &default_name,
                )
            };
            if let Some(path) = target_path {
                match crate::storage::write_file_atomic(&path, content.as_bytes()) {
                    Ok(()) => {
                        let canon = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                        app.code_allowed_paths.borrow_mut().insert(canon);
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(&default_name)
                            .to_string();
                        let path_str = path.to_string_lossy().to_string();
                        app.state
                            .borrow_mut()
                            .set_toast(format!("로컬 파일 저장됨: {name}"), "success");
                        push_ui_state(app);
                        if let Some(wv) = tab_webview_if_internal_route(app, tab_id, "code") {
                            let msg = json!({
                                "type": "local_file_saved",
                                "path": path_str,
                                "name": name,
                            });
                            if let Ok(s) = serde_json::to_string(&msg) {
                                let w = to_wide(&s);
                                unsafe {
                                    let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        app.state
                            .borrow_mut()
                            .set_toast(format!("파일 저장 실패: {e}"), "warn");
                        push_ui_state(app);
                    }
                }
            }
        }
    }
}

fn toggle_page_translate(app: &Rc<BrowserApp>, tab_id: u64) {
    let info = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id)
            .map(|t| (t.webview.clone(), pages::is_internal_url(&t.url)))
    };
    let Some((Some(wv), is_internal)) = info else {
        return;
    };
    if is_internal {
        app.state
            .borrow_mut()
            .set_toast("외부 웹페이지에서만 전체 번역을 사용할 수 있습니다", "info");
        push_ui_state(app);
        return;
    }
    let w = to_wide(extensions::FULL_PAGE_TRANSLATE_JS);
    unsafe {
        let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
    }
}

fn toggle_tts_reader(app: &Rc<BrowserApp>, tab_id: u64) {
    let info = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id)
            .map(|t| (t.webview.clone(), pages::is_internal_url(&t.url)))
    };
    let Some((Some(wv), is_internal)) = info else {
        return;
    };
    if is_internal {
        app.state
            .borrow_mut()
            .set_toast("웹페이지에서만 음성 읽기를 사용할 수 있습니다", "info");
        push_ui_state(app);
        return;
    }
    let w = to_wide(extensions::TTS_READER_JS);
    unsafe {
        let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
    }
}

pub fn handle_batch_translate_outcome(
    app: &Rc<BrowserApp>,
    outcome: extensions::BatchTranslateOutcome,
) {
    let wv_opt = app
        .state
        .borrow()
        .tab_by_id(outcome.tab_id)
        .and_then(|t| t.webview.clone());
    let Some(wv) = wv_opt else {
        return;
    };
    let (res_json, err_json) = match outcome.results {
        Ok(list) => (
            serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()),
            "null".to_string(),
        ),
        Err(e) => (
            "null".to_string(),
            serde_json::to_string(&e).unwrap_or_else(|_| "\"번역 실패\"".into()),
        ),
    };
    let js = format!(
        "window.__crPageTranslateBatchDone && window.__crPageTranslateBatchDone({}, {}, {});",
        outcome.req_id, res_json, err_json
    );
    let w = to_wide(&js);
    unsafe {
        let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), None);
    }
}

pub fn handle_code_run_outcome(app: &Rc<BrowserApp>, outcome: code_runner::CodeRunOutcome) {
    let Some(wv) = tab_webview_if_internal_route(app, outcome.tab_id, "code") else {
        return;
    };
    let msg = json!({
        "type": "code_run_result",
        "filename": outcome.filename,
        "runner": outcome.runner,
        "ok": outcome.ok,
        "exit_code": outcome.exit_code,
        "elapsed_ms": outcome.elapsed_ms,
        "stdout": outcome.stdout,
        "stderr": outcome.stderr,
    });
    if let Ok(s) = serde_json::to_string(&msg) {
        let w = to_wide(&s);
        unsafe {
            let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
        }
    }
}

fn request_save_page_pdf(app: &Rc<BrowserApp>, tab_id: u64) {
    let title = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "page".to_string());
    let clean: String = title
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .take(64)
        .collect();
    let suggested = format!(
        "{}.pdf",
        if clean.trim().is_empty() {
            "page"
        } else {
            clean.trim()
        }
    );
    app.post_deferred(DeferredAction::SavePagePdf {
        tab_id,
        suggested_name: suggested,
    });
}

fn save_page_pdf_to_path(app: &Rc<BrowserApp>, tab_id: u64, path: std::path::PathBuf) {
    let wv_opt = app
        .state
        .borrow()
        .tab_by_id(tab_id)
        .and_then(|t| t.webview.clone());
    let Some(wv) = wv_opt else {
        return;
    };
    let Ok(wv7) = wv.cast::<ICoreWebView2_7>() else {
        app.state
            .borrow_mut()
            .set_toast("현재 WebView2 런타임에서 PDF 저장을 지원하지 않습니다", "warn");
        push_ui_state(app);
        return;
    };
    let path_str = path.to_string_lossy().to_string();
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("page.pdf")
        .to_string();
    let path_w = to_wide(&path_str);
    let app_c = Rc::clone(app);
    let handler = PrintToPdfCompletedHandler::create(Box::new(move |hr, ok| {
        if hr.is_ok() && ok {
            let size = std::fs::metadata(&path_str).map(|m| m.len()).unwrap_or(0);
            {
                let mut st = app_c.state.borrow_mut();
                st.storage.downloads.insert(
                    0,
                    DownloadRecord {
                        id: new_id(),
                        filename: fname.clone(),
                        url: "pdf://export".to_string(),
                        save_path: path_str.clone(),
                        total_bytes: size,
                        received_bytes: size,
                        state: "completed".to_string(),
                        started_at: now_millis(),
                        speed_bps: 0,
                        paused: false,
                        needs_confirm: false,
                        security_blocked: false,
                        direct_mode: false,
                    },
                );
                st.storage.save_downloads();
                st.set_toast(format!("PDF 저장 완료: {fname}"), "success");
            }
            push_ui_state(&app_c);
            broadcast_internal_pages(&app_c);
            open_download_complete_banner(&app_c, &fname, &path_str, size);
        } else {
            app_c
                .state
                .borrow_mut()
                .set_toast("PDF 저장에 실패했습니다", "warn");
            push_ui_state(&app_c);
        }
        Ok(())
    }));
    let print_settings = app
        .env
        .borrow()
        .as_ref()
        .and_then(|env| env.cast::<ICoreWebView2Environment6>().ok())
        .and_then(|env6| unsafe { env6.CreatePrintSettings().ok() });
    if let Some(ref ps) = print_settings {
        unsafe {
            let _ = ps.SetShouldPrintBackgrounds(true);
        }
    }
    unsafe {
        let _ = wv7.PrintToPdf(
            PCWSTR(path_w.as_ptr()),
            print_settings.as_ref(),
            &handler,
        );
    }
}

fn start_clip_current_page(app: &Rc<BrowserApp>, tab_id: u64, tag: String) {
    let info = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id).map(|t| {
            (
                t.webview.clone(),
                t.url.clone(),
                t.title.clone(),
                pages::is_internal_url(&t.url),
            )
        })
    };
    let Some((wv_opt, url, title, is_internal)) = info else {
        return;
    };
    if is_internal || url.is_empty() {
        app.state
            .borrow_mut()
            .set_toast("외부 웹페이지에서만 스크랩할 수 있습니다", "info");
        push_ui_state(app);
        return;
    }
    let host = adblock::extract_host(&url).unwrap_or_default();
    let Some(wv) = wv_opt else {
        return;
    };
    let app_c = Rc::clone(app);
    let script = w!(
        "(function(){const s=(window.getSelection?window.getSelection().toString():'').trim();if(s)return s.slice(0,360);const m=document.querySelector('meta[name=\"description\"],meta[property=\"og:description\"]');if(m&&m.content&&m.content.trim())return m.content.trim().slice(0,360);const p=Array.from(document.querySelectorAll('article p, main p, p')).map(x=>(x.innerText||'').trim()).find(x=>x.length>30);return (p||'').slice(0,360);})()"
    );
    let handler = ExecuteScriptCompletedHandler::create(Box::new(move |hr, res_json| {
        let excerpt = if hr.is_ok() {
            serde_json::from_str::<String>(&res_json).unwrap_or_default()
        } else {
            String::new()
        };
        let clean_title = if title.trim().is_empty() {
            url.clone()
        } else {
            title.clone()
        };
        {
            let mut st = app_c.state.borrow_mut();
            st.storage.scraps.insert(
                0,
                ScrapItem {
                    id: new_id(),
                    title: clean_title,
                    url: url.clone(),
                    host: host.clone(),
                    excerpt: excerpt.trim().to_string(),
                    tag: tag.clone(),
                    created_at: now_millis(),
                },
            );
            if st.storage.scraps.len() > 300 {
                st.storage.scraps.truncate(300);
            }
            st.storage.save_scraps();
            st.set_toast("스크랩북에 저장되었습니다", "success");
        }
        push_ui_state(&app_c);
        refresh_side_panel_if_open(&app_c, "scraps");
        sync_shared_profile_to_sibling_windows_scoped(&app_c, SyncScope::SCRAPS);
        Ok(())
    }));
    unsafe {
        let _ = wv.ExecuteScript(script, &handler);
    }
}

pub fn set_merge_preview_at(app: &BrowserApp, active: bool, screen_pos: Option<(i32, i32)>) {
    if !active {
        app.drag_insert_index.set(None);
    }
    let client_logical = screen_pos.and_then(|(sx, sy)| {
        let hwnd = app.hwnd.get();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pt = windows::Win32::Foundation::POINT { x: sx, y: sy };
        let ok = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt).as_bool() };
        if !ok {
            return None;
        }
        let dpi = (app.dpi.get().max(96)) as f64;
        let lx = ((pt.x as f64) * 96.0 / dpi).round() as i32;
        let ly = ((pt.y as f64) * 96.0 / dpi).round() as i32;
        Some((lx, ly))
    });
    let msg = match client_logical {
        Some((x, y)) => json!({ "type": "merge_preview", "active": active, "x": x, "y": y }),
        None => json!({ "type": "merge_preview", "active": active }),
    };
    let Ok(s) = serde_json::to_string(&msg) else {
        return;
    };
    let w = to_wide(&s);
    let targets = [app.chrome_wv.borrow().clone(), app.vtabs_wv.borrow().clone()];
    for wv in targets.into_iter().flatten() {
        unsafe {
            let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
        }
    }
}

pub fn accept_merged_tab_at(
    app: &Rc<BrowserApp>,
    url: &str,
    title: &str,
    pinned: bool,
    insert_index: Option<usize>,
) {
    let hwnd = app.hwnd.get();
    unsafe {
        if windows::Win32::UI::WindowsAndMessaging::IsIconic(hwnd).as_bool() {
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::SW_RESTORE,
            );
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
    }
    let new_id = create_tab(app, url, title, pinned, true, false);
    if let Some(idx) = insert_index {
        let mut st = app.state.borrow_mut();
        if let Some(cur_pos) = st.tabs.iter().position(|t| t.id == new_id) {
            let tab = st.tabs.remove(cur_pos);
            let pinned_count = st.tabs.iter().take_while(|t| t.pinned).count();
            let clamped = if tab.pinned {
                idx.min(pinned_count)
            } else {
                idx.clamp(pinned_count, st.tabs.len())
            };
            st.tabs.insert(clamped, tab);
            st.save_session();
        }
    }
    app.drag_insert_index.set(None);
    app.state
        .borrow_mut()
        .set_toast("다른 창의 탭을 합쳤습니다", "success");
    push_ui_state(app);
}

/// Hides, collapses to 0x0, and closes a WebView2 controller so it can never remain
/// visually orphaned over any window even if COM event handlers hold references.
fn close_controller_safely(ctrl: &ICoreWebView2Controller) {
    unsafe {
        let _ = ctrl.SetIsVisible(false);
        let _ = ctrl.SetBounds(windows::Win32::Foundation::RECT::default());
        let _ = ctrl.Close();
    }
}

/// Ensures every currently visible tab pane (left + optional right split) has a live WebView.
fn ensure_visible_tabs_materialized(app: &Rc<BrowserApp>) {
    let vis: Vec<u64> = {
        let st = app.state.borrow();
        [st.left_tab_id, st.right_tab_id]
            .into_iter()
            .flatten()
            .collect()
    };
    for vid in vis {
        ensure_tab_webview(app, vid);
    }
}

/// Safely reparents a live WebView2 controller from `src_hwnd` to `dst_hwnd`.
/// Hides before `SetParentWindow`, verifies the new parent HWND, nudges bounds by 1px to force
/// Chromium/DWM surface re-attachment, notifies parent position, and redraws both windows.
fn reparent_controller_safely(
    src_hwnd: windows::Win32::Foundation::HWND,
    dst_hwnd: windows::Win32::Foundation::HWND,
    ctrl: &ICoreWebView2Controller,
    target_bounds: windows::Win32::Foundation::RECT,
) -> bool {
    if dst_hwnd.0.is_null() {
        return false;
    }
    unsafe {
        let _ = ctrl.SetIsVisible(false);
        if ctrl.SetParentWindow(dst_hwnd).is_err() {
            return false;
        }
        let mut actual_parent = windows::Win32::Foundation::HWND::default();
        if ctrl.ParentWindow(&mut actual_parent).is_ok()
            && !actual_parent.0.is_null()
            && actual_parent != dst_hwnd
        {
            return false;
        }
        if target_bounds.right > target_bounds.left && target_bounds.bottom > target_bounds.top {
            let mut nudged = target_bounds;
            nudged.right = nudged.right.saturating_add(1);
            let _ = ctrl.SetBounds(nudged);
            let _ = ctrl.SetBounds(target_bounds);
        }
        let _ = ctrl.NotifyParentWindowPositionChanged();
    }
    crate::window::force_redraw_window(src_hwnd);
    crate::window::force_redraw_window(dst_hwnd);
    true
}

fn init_window_with_existing_env(
    new_app: Rc<BrowserApp>,
    src_app: &Rc<BrowserApp>,
    env: ICoreWebView2Environment,
    transferred_tab: Tab,
) {
    *new_app.env.borrow_mut() = Some(env.clone());
    let new_id = {
        let mut st = new_app.state.borrow_mut();
        st.insert_transferred_tab(transferred_tab, Some(0))
    };
    let (ctrl_opt, wv_opt, host_opt) = {
        let st = new_app.state.borrow();
        st.tab_by_id(new_id)
            .map(|t| (t.controller.clone(), t.webview.clone(), t.host_ref.clone()))
            .unwrap_or((None, None, None))
    };
    if let Some(ctrl) = ctrl_opt {
        if reparent_controller_safely(
            src_app.hwnd.get(),
            new_app.hwnd.get(),
            &ctrl,
            new_app.content_rect(),
        ) {
            if let Some(hr) = host_opt {
                hr.rebind(&new_app, new_id);
            }
        } else {
            // Reparenting failed: detach & close the old controller on src so it can NEVER
            // stay visibly orphaned over src's tabs, then cleanly recreate the tab on new_app.
            {
                let mut st = new_app.state.borrow_mut();
                if let Some(t) = st.tab_by_id_mut(new_id) {
                    t.reset_webview_runtime_state();
                }
            }
            src_app.defer_close_webview(ctrl, wv_opt);
            ensure_tab_webview(&new_app, new_id);
        }
    } else {
        ensure_tab_webview(&new_app, new_id);
    }
    init_chrome_webview(Rc::clone(&new_app), env.clone());
    init_popup_webview(Rc::clone(&new_app), env);
    if new_app.state.borrow().storage.settings.vertical_tabs && !new_app.state.borrow().app_mode {
        ensure_vtabs_webview(&new_app);
    }
    new_app.layout_webviews();
    new_app.update_window_title();
    new_app.state.borrow().save_session();
    push_ui_state(&new_app);
}

fn transfer_live_tab_to_window(
    src: &Rc<BrowserApp>,
    tab_id: u64,
    dst: &Rc<BrowserApp>,
    insert_index: Option<usize>,
) -> bool {
    let (src_incog, src_profile) = {
        let st = src.state.borrow();
        (st.storage.incognito, st.storage.profile_id.clone())
    };
    let (dst_incog, dst_profile) = {
        let st = dst.state.borrow();
        (st.storage.incognito, st.storage.profile_id.clone())
    };
    if src_incog != dst_incog || src_profile != dst_profile {
        src.state.borrow_mut().set_toast(
            "대상 창과 프로필/모드가 달라 합칠 수 없습니다",
            "warn",
        );
        push_ui_state(src);
        return false;
    }

    let tab_opt = src.state.borrow_mut().extract_tab_for_transfer(tab_id);
    let Some(tab) = tab_opt else {
        return false;
    };
    let src_empty = src.state.borrow().tabs.is_empty();

    let new_id = dst
        .state
        .borrow_mut()
        .insert_transferred_tab(tab, insert_index);
    let (ctrl_opt, wv_opt, host_opt) = {
        let st = dst.state.borrow();
        st.tab_by_id(new_id)
            .map(|t| (t.controller.clone(), t.webview.clone(), t.host_ref.clone()))
            .unwrap_or((None, None, None))
    };
    if let Some(ctrl) = ctrl_opt {
        if reparent_controller_safely(
            src.hwnd.get(),
            dst.hwnd.get(),
            &ctrl,
            dst.content_rect(),
        ) {
            if let Some(hr) = host_opt {
                hr.rebind(dst, new_id);
            }
        } else {
            {
                let mut st = dst.state.borrow_mut();
                if let Some(t) = st.tab_by_id_mut(new_id) {
                    t.reset_webview_runtime_state();
                }
            }
            src.defer_close_webview(ctrl, wv_opt);
            ensure_tab_webview(dst, new_id);
        }
    } else {
        ensure_tab_webview(dst, new_id);
    }

    set_merge_preview_at(dst, false, None);
    let dst_hwnd = dst.hwnd.get();
    unsafe {
        if windows::Win32::UI::WindowsAndMessaging::IsIconic(dst_hwnd).as_bool() {
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                dst_hwnd,
                windows::Win32::UI::WindowsAndMessaging::SW_RESTORE,
            );
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(dst_hwnd);
    }
    dst.layout_webviews();
    dst.update_window_title();
    {
        let mut st = dst.state.borrow_mut();
        st.set_toast("다른 창의 탭을 합쳤습니다", "success");
        st.save_session();
    }
    push_ui_state(dst);

    if src_empty {
        src.post_deferred(DeferredAction::CloseWindow);
    } else {
        ensure_visible_tabs_materialized(src);
        src.layout_webviews();
        crate::window::force_redraw_window(src.hwnd.get());
        src.update_window_title();
        {
            let mut st = src.state.borrow_mut();
            st.set_toast("탭을 다른 창으로 합쳤습니다", "success");
            st.save_session();
        }
        push_ui_state(src);
    }
    true
}

fn detach_tab_to_new_window(app: &Rc<BrowserApp>, tab_id: u64, pos: Option<(i32, i32)>) {
    let (tab_count, tab_url, incognito, profile_id) = {
        let st = app.state.borrow();
        let Some(t) = st.tab_by_id(tab_id) else {
            return;
        };
        (
            st.tabs.len(),
            t.url.clone(),
            st.storage.incognito,
            st.storage.profile_id.clone(),
        )
    };
    if tab_count <= 1 {
        if let Some((px, py)) = pos {
            // Single-tab window dragged to empty space: restore if maximized, then move safely inside monitor!
            let hwnd = app.hwnd.get();
            unsafe {
                if windows::Win32::UI::WindowsAndMessaging::IsZoomed(hwnd).as_bool() {
                    let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                        hwnd,
                        windows::Win32::UI::WindowsAndMessaging::SW_RESTORE,
                    );
                }
                let mut rc = windows::Win32::Foundation::RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(520);
                let h = (rc.bottom - rc.top).max(380);
                let (ox, oy) = app.drag_single_win_offset.get().unwrap_or((160, 24));
                let mut nx = px - ox;
                let mut ny = py - oy;
                let probe = windows::Win32::Foundation::RECT {
                    left: nx,
                    top: ny,
                    right: nx + w,
                    bottom: ny + h,
                };
                let mon = windows::Win32::Graphics::Gdi::MonitorFromRect(
                    &probe,
                    windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
                );
                let mut mi = windows::Win32::Graphics::Gdi::MONITORINFO {
                    cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>()
                        as u32,
                    ..Default::default()
                };
                if windows::Win32::Graphics::Gdi::GetMonitorInfoW(mon, &mut mi).as_bool() {
                    let work = mi.rcWork;
                    nx = nx.clamp(work.left, (work.right - w).max(work.left));
                    ny = ny.clamp(work.top, (work.bottom - h).max(work.top));
                }
                let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                    hwnd,
                    windows::Win32::Foundation::HWND::default(),
                    nx,
                    ny,
                    0,
                    0,
                    windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
                );
            }
        } else {
            app.state
                .borrow_mut()
                .set_toast("탭이 1개일 때는 새 창으로 분리할 수 없습니다", "info");
            push_ui_state(app);
        }
        return;
    }

    // Phase 4: True zero-reload live in-process window creation + SetParentWindow!
    let env_opt = app.env.borrow().clone();
    if let Some(env) = env_opt {
        let new_app = BrowserApp::new(incognito, &profile_id, false, None, pos);
        if crate::window::create_windows(&new_app).is_ok() {
            let moved_opt = app.state.borrow_mut().extract_tab_for_transfer(tab_id);
            if let Some(moved_tab) = moved_opt {
                init_window_with_existing_env(Rc::clone(&new_app), app, env, moved_tab);
                ensure_visible_tabs_materialized(app);
                app.layout_webviews();
                crate::window::force_redraw_window(app.hwnd.get());
                app.update_window_title();
                {
                    let mut st = app.state.borrow_mut();
                    st.set_toast("탭을 새 창으로 분리했습니다", "info");
                    st.save_session();
                }
                push_ui_state(app);
                let nh = new_app.hwnd.get();
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(nh);
                }
                return;
            }
            new_app.finish_close();
        }
    }

    // Fallback: separate process spawn
    app.spawn_new_window_at(incognito, Some(&tab_url), pos);
    let prev_closed = app.state.borrow().closed_tabs.len();
    close_tab(app, tab_id);
    {
        let mut st = app.state.borrow_mut();
        if st.closed_tabs.len() > prev_closed {
            st.closed_tabs.pop();
        }
        st.set_toast("탭을 새 창으로 분리했습니다", "info");
    }
    push_ui_state(app);
}

fn merge_tab_into_window(
    app: &Rc<BrowserApp>,
    tab_id: u64,
    target_hwnd: windows::Win32::Foundation::HWND,
) -> bool {
    // Prefer zero-reload live in-process SetParentWindow transfer!
    if let Some(dst_app) = crate::window::find_in_process_window(target_hwnd) {
        let insert_idx = dst_app.drag_insert_index.get();
        return transfer_live_tab_to_window(app, tab_id, &dst_app, insert_idx);
    }

    // Cross-process WM_COPYDATA fallback
    let payload_opt = {
        let st = app.state.borrow();
        st.tab_by_id(tab_id).map(|t| {
            json!({
                "url": t.url,
                "title": t.title,
                "pinned": t.pinned,
                "incognito": st.storage.incognito,
                "profile_id": st.storage.profile_id,
            })
        })
    };
    let Some(payload) = payload_opt else {
        return false;
    };
    let Ok(json_str) = serde_json::to_string(&payload) else {
        return false;
    };
    if !crate::window::send_merge_tab(app.hwnd.get(), target_hwnd, &json_str) {
        app.state.borrow_mut().set_toast(
            "대상 창과 프로필/모드가 달라 합칠 수 없습니다",
            "warn",
        );
        push_ui_state(app);
        return false;
    }
    let remaining_tabs = app.state.borrow().tabs.len();
    if remaining_tabs <= 1 {
        app.post_deferred(DeferredAction::CloseWindow);
    } else {
        let prev_closed = app.state.borrow().closed_tabs.len();
        close_tab(app, tab_id);
        {
            let mut st = app.state.borrow_mut();
            if st.closed_tabs.len() > prev_closed {
                st.closed_tabs.pop();
            }
            st.set_toast("탭을 다른 창으로 합쳤습니다", "success");
        }
        push_ui_state(app);
    }
    true
}

fn detect_split_dock_zone(
    app: &BrowserApp,
    pt: windows::Win32::Foundation::POINT,
) -> Option<ActivePane> {
    if app.state.borrow().tabs.len() < 2 {
        return None;
    }
    let rc = app.content_screen_rect()?;
    if pt.x < rc.left || pt.x > rc.right || pt.y < rc.top || pt.y > rc.bottom {
        return None;
    }
    let w = (rc.right - rc.left).max(1);
    let edge = ((w as f64) * 0.18).clamp(80.0, 260.0) as i32;
    if pt.x <= rc.left + edge {
        Some(ActivePane::Left)
    } else if pt.x >= rc.right - edge {
        Some(ActivePane::Right)
    } else {
        None
    }
}

fn notify_ui_drag_force_cancel(app: &BrowserApp) {
    let msg = r#"{"type":"tab_drag_force_cancel"}"#;
    let w = to_wide(msg);
    let targets = [app.chrome_wv.borrow().clone(), app.vtabs_wv.borrow().clone()];
    for wv in targets.into_iter().flatten() {
        unsafe {
            let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
        }
    }
}

fn clear_tab_drag_visuals(app: &Rc<BrowserApp>) {
    app.stop_tab_drag_timer();
    app.hide_drag_ghost();
    app.show_dock_overlay(None);
    app.drag_active_tab.set(None);
    app.drag_single_win_offset.set(None);
    let prev_hover = app
        .merge_hover_hwnd
        .replace(windows::Win32::Foundation::HWND::default());
    if !prev_hover.0.is_null() {
        crate::window::send_merge_preview_at(app.hwnd.get(), prev_hover, false, None);
    }
}

fn cancel_active_tab_drag(app: &Rc<BrowserApp>) {
    clear_tab_drag_visuals(app);
}

fn handle_tab_drag_detach_preview(app: &Rc<BrowserApp>, tab_id: u64, active: bool) {
    if !active {
        app.hide_drag_ghost();
        app.show_dock_overlay(None);
        app.stop_tab_drag_timer();
        let prev_hover = app
            .merge_hover_hwnd
            .replace(windows::Win32::Foundation::HWND::default());
        if !prev_hover.0.is_null() {
            crate::window::send_merge_preview_at(app.hwnd.get(), prev_hover, false, None);
        }
        return;
    }
    app.drag_active_tab.set(Some(tab_id));
    if app.state.borrow().tabs.len() <= 1 && app.drag_single_win_offset.get().is_none() {
        if let Some(pt) = crate::window::cursor_screen_pos() {
            let mut rc = windows::Win32::Foundation::RECT::default();
            if unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetWindowRect(app.hwnd.get(), &mut rc)
                    .is_ok()
            } {
                app.drag_single_win_offset
                    .set(Some((pt.x - rc.left, pt.y - rc.top)));
            }
        }
    }
    app.start_tab_drag_timer();
    handle_tab_drag_move(app, tab_id);
}

fn handle_tab_drag_move(app: &Rc<BrowserApp>, tab_id: u64) {
    let Some(pt) = crate::window::cursor_screen_pos() else {
        return;
    };
    let (tab_title, tab_count) = {
        let st = app.state.borrow();
        let title = st
            .tab_by_id(tab_id)
            .map(|t| {
                if t.title.is_empty() {
                    t.url.clone()
                } else {
                    t.title.clone()
                }
            })
            .unwrap_or_else(|| "탭".to_string());
        (title, st.tabs.len())
    };

    // 1. Check sibling CrBrowser windows first (with exact cursor position for slot indicator!)
    let hover = crate::window::find_crbrowser_window_at_point(app.hwnd.get(), pt)
        .unwrap_or_default();
    let prev = app.merge_hover_hwnd.get();
    let sender = app.hwnd.get();
    if prev != hover && !prev.0.is_null() {
        crate::window::send_merge_preview_at(sender, prev, false, None);
    }
    if !hover.0.is_null() {
        crate::window::send_merge_preview_at(sender, hover, true, Some((pt.x, pt.y)));
    }
    app.merge_hover_hwnd.set(hover);

    // 2. Check Split View dock edge zone on own window (only when not hovering another window)
    let dock_side = if hover.0.is_null() {
        detect_split_dock_zone(app, pt)
    } else {
        None
    };
    app.show_dock_overlay(dock_side);

    // 3. Update Win32 floating tab preview card
    let subtitle = if !hover.0.is_null() {
        "여기에 탭 합치기"
    } else if dock_side == Some(ActivePane::Left) {
        "좌측 분할 화면에 배치"
    } else if dock_side == Some(ActivePane::Right) {
        "우측 분할 화면에 배치"
    } else if tab_count <= 1 {
        "창 위치 이동"
    } else {
        "새 창으로 분리"
    };
    app.show_drag_ghost(pt.x, pt.y, &tab_title, subtitle);
}

pub fn poll_active_tab_drag(app: &Rc<BrowserApp>) {
    let Some(tab_id) = app.drag_active_tab.get() else {
        app.stop_tab_drag_timer();
        return;
    };
    if crate::window::is_escape_pressed() {
        cancel_active_tab_drag(app);
        notify_ui_drag_force_cancel(app);
        return;
    }
    if !crate::window::is_left_mouse_down() {
        handle_tab_drag_end(app, tab_id, false, false);
        notify_ui_drag_force_cancel(app);
        return;
    }
    handle_tab_drag_move(app, tab_id);
}

fn handle_tab_drag_end(
    app: &Rc<BrowserApp>,
    tab_id: u64,
    dropped_inside: bool,
    cancelled: bool,
) {
    let is_active_drag = app.drag_active_tab.get() == Some(tab_id);
    let dock_side = app.drag_dock_side.get();
    let prev_hover = app.merge_hover_hwnd.get();
    clear_tab_drag_visuals(app);

    if cancelled || dropped_inside || !is_active_drag {
        return;
    }

    // 1. Dropped in Split View left/right dock zone on self window -> SPLIT!
    if let Some(pane) = dock_side {
        let docked = app.state.borrow_mut().dock_tab_to_split_pane(tab_id, pane);
        if docked {
            let visible_ids: Vec<u64> = {
                let st = app.state.borrow();
                [st.left_tab_id, st.right_tab_id]
                    .into_iter()
                    .flatten()
                    .collect()
            };
            for vid in visible_ids {
                ensure_tab_webview(app, vid);
            }
            app.layout_webviews();
            app.update_window_title();
            let msg = match pane {
                ActivePane::Left => "탭을 좌측 분할 화면에 배치했습니다",
                ActivePane::Right => "탭을 우측 분할 화면에 배치했습니다",
            };
            {
                let mut st = app.state.borrow_mut();
                st.set_toast(msg, "success");
                st.save_session();
            }
            push_ui_state(app);
            return;
        }
    }

    let Some(pt) = crate::window::cursor_screen_pos() else {
        return;
    };

    // 2. Dropped onto another live CrBrowser window -> LIVE MERGE at exact index!
    let target_hwnd = crate::window::find_crbrowser_window_at_point(app.hwnd.get(), pt)
        .or_else(|| if !prev_hover.0.is_null() { Some(prev_hover) } else { None });
    if let Some(other_hwnd) = target_hwnd {
        let _ = merge_tab_into_window(app, tab_id, other_hwnd);
        return;
    }

    // 3. Check whether cursor left our own tabstrip -> LIVE DETACH into new window!
    let mut rc = windows::Win32::Foundation::RECT::default();
    let self_hwnd = app.hwnd.get();
    let vtabs_w = app.scale(app.state.borrow().vertical_tabs_width_logical());
    let outside_tabstrip = if unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self_hwnd, &mut rc).is_ok()
    } {
        if vtabs_w > 0 {
            pt.x < rc.left - 8
                || pt.x > rc.left + vtabs_w + 28
                || pt.y < rc.top - 12
                || pt.y > rc.bottom + 8
        } else {
            let tabstrip_bottom = rc.top + app.scale(72);
            pt.x < rc.left - 6
                || pt.x > rc.right + 6
                || pt.y < rc.top - 12
                || pt.y > tabstrip_bottom
        }
    } else {
        true
    };

    if outside_tabstrip {
        detach_tab_to_new_window(app, tab_id, Some((pt.x, pt.y)));
    }
}

fn open_bookmark_editor_popup(app: &Rc<BrowserApp>, anchor: Option<(i32, i32)>) {
    if app.state.borrow().popup_kind == PopupKind::BookmarkEditor {
        app.hide_popup();
        return;
    }
    let ensured = {
        let mut st = app.state.borrow_mut();
        let Some((title, url)) = st
            .focused_tab()
            .map(|t| (t.title.clone(), t.url.clone()))
        else {
            return;
        };
        if pages::is_internal_url(&url) {
            st.set_toast("내부 페이지는 북마크할 수 없습니다", "info");
            None
        } else {
            let res = st.storage.ensure_bookmarked(&title, &url);
            res.map(|(bm, newly_added)| {
                let folders = st.storage.bookmark_folders();
                let theme = st.storage.settings.theme.clone();
                let accent = st.storage.settings.accent_color.clone();
                (bm, newly_added, folders, theme, accent)
            })
        }
    };
    let Some((bm, newly_added, folders, theme, accent)) = ensured else {
        push_ui_state(app);
        return;
    };
    if newly_added {
        push_ui_state(app);
        broadcast_internal_pages(app);
    }
    let (cw, _) = app.client_logical_size();
    let pw = 320;
    let ph = 310;
    let (x, y) = match anchor {
        Some((ax, ay)) => ((ax - pw + 24).max(12), ay),
        None => ((cw - pw - 28).max(12), 86),
    };
    let payload = json!({
        "kind": "bookmark_editor",
        "bookmark": bm,
        "newly_added": newly_added,
        "folders": folders,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::BookmarkEditor, x, y, pw, ph, false, &s);
    }
}

fn open_bookmark_editor_by_id(app: &BrowserApp, id: &str) {
    let info = {
        let st = app.state.borrow();
        st.storage.bookmarks.iter().find(|b| b.id == id).cloned().map(|bm| {
            (
                bm,
                st.storage.bookmark_folders(),
                st.storage.settings.theme.clone(),
                st.storage.settings.accent_color.clone(),
            )
        })
    };
    let Some((bm, folders, theme, accent)) = info else {
        return;
    };
    let (cw, _) = app.client_logical_size();
    let pw = 320;
    let ph = 310;
    let x = ((cw - pw) / 2).max(16);
    let y = 104;
    let payload = json!({
        "kind": "bookmark_editor",
        "bookmark": bm,
        "newly_added": false,
        "folders": folders,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::BookmarkEditor, x, y, pw, ph, false, &s);
    }
}

fn open_bookmark_folder_popup(app: &BrowserApp, folder: &str, x: i32, y: i32) {
    if app.state.borrow().popup_kind == PopupKind::BookmarkFolder {
        app.hide_popup();
        return;
    }
    let (items, theme, accent): (Vec<Bookmark>, String, String) = {
        let st = app.state.borrow();
        let list = st
            .storage
            .bookmarks
            .iter()
            .filter(|b| b.folder.trim() == folder.trim())
            .cloned()
            .collect();
        (
            list,
            st.storage.settings.theme.clone(),
            st.storage.settings.accent_color.clone(),
        )
    };
    let pw = 300;
    let ph = (78 + items.len() * 44).clamp(130, 420) as i32;
    let payload = json!({
        "kind": "bookmark_folder",
        "folder": folder,
        "items": items,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::BookmarkFolder, x, y, pw, ph, false, &s);
    }
}

fn open_bookmark_menu(app: &BrowserApp, id: &str, x: i32, y: i32) {
    let info = {
        let st = app.state.borrow();
        st.storage.bookmarks.iter().find(|b| b.id == id).cloned().map(|bm| {
            (
                bm,
                st.storage.settings.theme.clone(),
                st.storage.settings.accent_color.clone(),
            )
        })
    };
    let Some((bm, theme, accent)) = info else {
        return;
    };
    let payload = json!({
        "kind": "bookmark_menu",
        "bookmark": bm,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::BookmarkMenu, x, y, 220, 168, false, &s);
    }
}

fn open_all_bookmarks_in_folder(app: &Rc<BrowserApp>, folder: &str) {
    let urls: Vec<(String, String)> = {
        let st = app.state.borrow();
        st.storage
            .bookmarks
            .iter()
            .filter(|b| b.folder.trim() == folder.trim())
            .take(15)
            .map(|b| (b.url.clone(), b.title.clone()))
            .collect()
    };
    if urls.is_empty() {
        return;
    }
    let count = urls.len();
    for (idx, (u, t)) in urls.into_iter().enumerate() {
        create_tab(app, &u, &t, false, idx == 0, false);
    }
    app.state
        .borrow_mut()
        .set_toast(format!("'{folder}' 폴더의 북마크 {count}개를 열었습니다"), "info");
    push_ui_state(app);
}

fn open_bookmark_folder_menu(app: &BrowserApp, folder: &str, x: i32, y: i32) {
    let (theme, accent) = {
        let st = app.state.borrow();
        (
            st.storage.settings.theme.clone(),
            st.storage.settings.accent_color.clone(),
        )
    };
    let payload = json!({
        "kind": "bookmark_folder_menu",
        "folder": folder,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::BookmarkFolderMenu, x, y, 260, 210, false, &s);
    }
}

fn open_bookmark_overflow_popup(app: &BrowserApp, x: i32, y: i32) {
    if app.state.borrow().popup_kind == PopupKind::BookmarkOverflow {
        app.hide_popup();
        return;
    }
    let (bms, theme, accent): (Vec<Bookmark>, String, String) = {
        let st = app.state.borrow();
        (
            st.storage.bookmarks.clone(),
            st.storage.settings.theme.clone(),
            st.storage.settings.accent_color.clone(),
        )
    };
    let pw = 320;
    let ph = (78 + bms.len() * 44).clamp(140, 440) as i32;
    let payload = json!({
        "kind": "bookmark_overflow",
        "bookmarks": bms,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::BookmarkOverflow, (x - pw).max(12), y, pw, ph, false, &s);
    }
}

fn open_shortcuts_popup(app: &BrowserApp) {
    if app.state.borrow().popup_kind == PopupKind::Shortcuts {
        app.hide_popup();
        return;
    }
    let (theme, accent) = {
        let st = app.state.borrow();
        (
            st.storage.settings.theme.clone(),
            st.storage.settings.accent_color.clone(),
        )
    };
    let (cw, ch) = app.client_logical_size();
    let pw = 500.min((cw - 32).max(340));
    let ph = 520.min((ch - 100).max(320));
    let x = ((cw - pw) / 2).max(16);
    let y = 92;
    let payload = json!({
        "kind": "shortcuts",
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::Shortcuts, x, y, pw, ph, false, &s);
    }
}

fn toggle_vertical_tabs(app: &Rc<BrowserApp>) {
    let enabled = {
        let mut st = app.state.borrow_mut();
        st.storage.settings.vertical_tabs = !st.storage.settings.vertical_tabs;
        let on = st.storage.settings.vertical_tabs;
        st.storage.save_settings();
        st.set_toast(
            if on {
                "세로 탭 모드로 전환되었습니다"
            } else {
                "상단 가로 탭 모드로 복귀했습니다"
            },
            "info",
        );
        on
    };
    if enabled {
        ensure_vtabs_webview(app);
    } else {
        release_vtabs_webview(app);
    }
    app.layout_webviews();
    push_ui_state(app);
    broadcast_internal_pages(app);
}

fn toggle_vertical_tabs_collapse(app: &Rc<BrowserApp>) {
    {
        let mut st = app.state.borrow_mut();
        st.storage.settings.vertical_tabs_collapsed =
            !st.storage.settings.vertical_tabs_collapsed;
        st.storage.save_settings();
    }
    app.layout_webviews();
    push_ui_state(app);
}

fn dedupe_tabs(app: &Rc<BrowserApp>) {
    let to_close: Vec<u64> = {
        let st = app.state.borrow();
        let focused = st.focused_tab_id();
        let left_id = st.left_tab_id;
        let right_id = st.right_tab_id;
        let mut seen = std::collections::HashSet::new();
        let mut dup_ids = Vec::new();
        // Seed protected tabs first (focused, split panes, and pinned tabs) so unpinned duplicates of pinned tabs are cleaned up!
        for t in &st.tabs {
            if Some(t.id) == focused
                || Some(t.id) == left_id
                || Some(t.id) == right_id
                || t.pinned
            {
                let key = crate::storage::canonical_url_dedupe_key(&t.url);
                if !key.is_empty() && key != "crbrowser://newtab" {
                    seen.insert(key);
                }
            }
        }
        for t in &st.tabs {
            if Some(t.id) == focused
                || Some(t.id) == left_id
                || Some(t.id) == right_id
                || t.pinned
            {
                continue;
            }
            let key = crate::storage::canonical_url_dedupe_key(&t.url);
            if key.is_empty() || key == "crbrowser://newtab" {
                continue;
            }
            if !seen.insert(key) {
                dup_ids.push(t.id);
            }
        }
        dup_ids
    };
    if to_close.is_empty() {
        app.state
            .borrow_mut()
            .set_toast("중복된 탭이 없습니다", "info");
        push_ui_state(app);
        return;
    }
    let count = to_close.len();
    for id in to_close {
        close_tab(app, id);
    }
    app.state
        .borrow_mut()
        .set_toast(format!("중복 탭 {count}개를 정리했습니다"), "success");
    push_ui_state(app);
    broadcast_internal_pages(app);
}

fn suspend_single_tab(app: &Rc<BrowserApp>, tab_id: u64) {
    let (wv_opt, host_opt) = {
        let st = app.state.borrow();
        let is_visible = st.left_tab_id == Some(tab_id) || st.right_tab_id == Some(tab_id);
        if is_visible {
            (None, None)
        } else {
            st.tab_by_id(tab_id)
                .filter(|t| !t.suspended && !t.audible)
                .map(|t| (t.webview.clone(), t.host_ref.clone()))
                .unwrap_or((None, None))
        }
    };
    let Some(wv) = wv_opt else {
        return;
    };
    if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
        sync_tab_fetch_adblock(app, tab_id, &wv, false);
        let app_fallback = Rc::clone(app);
        let wv_c = wv.clone();
        let wv3_c = wv3.clone();
        let handler = TrySuspendCompletedHandler::create(Box::new(move |hr, ok| {
            let Some((app_c, cur_tab_id)) = (match host_opt.as_ref() {
                Some(hr) => hr.resolve(),
                None => Some((Rc::clone(&app_fallback), tab_id)),
            }) else {
                return Ok(());
            };
            if hr.is_ok() && ok {
                let should_resume = {
                    let mut st = app_c.state.borrow_mut();
                    let exists = st.tab_by_id(cur_tab_id).is_some();
                    let vis = st.left_tab_id == Some(cur_tab_id)
                        || st.right_tab_id == Some(cur_tab_id);
                    if exists && !vis {
                        if let Some(t) = st.tab_by_id_mut(cur_tab_id) {
                            t.suspended = true;
                        }
                        st.set_toast("탭을 절전 모드로 전환했습니다", "success");
                        false
                    } else {
                        true
                    }
                };
                if should_resume {
                    unsafe {
                        let _ = wv3_c.Resume();
                    }
                    restore_tab_fetch_adblock(&app_c, cur_tab_id, &wv_c);
                } else {
                    push_ui_state(&app_c);
                    broadcast_internal_pages(&app_c);
                }
            } else {
                restore_tab_fetch_adblock(&app_c, cur_tab_id, &wv_c);
            }
            Ok(())
        }));
        unsafe {
            let _ = wv3.TrySuspend(&handler);
        }
    }
}

fn refresh_downloads_popup_if_open(app: &BrowserApp) {
    if app.state.borrow().popup_kind != PopupKind::Downloads {
        return;
    }
    let (dls, theme, accent): (Vec<DownloadRecord>, String, String) = {
        let st = app.state.borrow();
        (
            st.storage.downloads.iter().take(8).cloned().collect(),
            st.storage.settings.theme.clone(),
            st.storage.settings.accent_color.clone(),
        )
    };
    app.resize_popup_if_needed(360, crate::state::downloads_popup_height_logical(&dls));
    let payload = json!({
        "kind": "downloads",
        "downloads": dls,
        "theme": theme,
        "accent": accent,
    });
    if let Ok(s) = serde_json::to_string(&payload) {
        if let Some(wv) = app.popup_wv.borrow().clone() {
            let w = to_wide(&s);
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
            }
        }
    }
}

fn pause_download(app: &Rc<BrowserApp>, id: &str) {
    let op_opt = app.state.borrow().active_downloads.get(id).map(|t| t.op.clone());
    if let Some(op) = op_opt {
        if unsafe { op.Pause() }.is_ok() {
            let mut st = app.state.borrow_mut();
            if let Some(d) = st.storage.downloads.iter_mut().find(|d| d.id == id) {
                d.paused = true;
                d.speed_bps = 0;
            }
            st.set_toast("다운로드를 일시정지했습니다", "info");
        }
        push_ui_state(app);
        broadcast_internal_pages(app);
        refresh_downloads_popup_if_open(app);
    }
}

fn resume_download(app: &Rc<BrowserApp>, id: &str) {
    let op_opt = app.state.borrow().active_downloads.get(id).map(|t| t.op.clone());
    if let Some(op) = op_opt {
        if unsafe { op.Resume() }.is_ok() {
            let mut st = app.state.borrow_mut();
            if let Some(d) = st.storage.downloads.iter_mut().find(|d| d.id == id) {
                d.state = "in_progress".to_string();
                d.paused = false;
            }
            if let Some(tr) = st.active_downloads.get_mut(id) {
                let now = now_millis();
                tr.last_sample_at = now;
                tr.last_progress_at = now;
            }
            st.set_toast("다운로드를 재개했습니다", "success");
        }
        push_ui_state(app);
        broadcast_internal_pages(app);
        refresh_downloads_popup_if_open(app);
    } else {
        let retry_url = app
            .state
            .borrow()
            .storage
            .downloads
            .iter()
            .find(|d| d.id == id)
            .map(|d| d.url.clone())
            .filter(|u| crate::storage::is_http_or_https_url(u));
        if let Some(url) = retry_url {
            if updater::is_safe_direct_download_url(&url) {
                start_direct_download_by_id(app, id);
            } else {
                app.hide_popup();
                create_tab(app, &url, "다운로드", false, true, false);
            }
        } else {
            app.state.borrow_mut().set_toast(
                "임시(blob:) 다운로드는 원본 페이지에서 다시 받아 주세요",
                "warn",
            );
            push_ui_state(app);
        }
    }
}

fn any_content_webview(app: &BrowserApp) -> Option<ICoreWebView2> {
    app.state
        .borrow()
        .tabs
        .iter()
        .find_map(|t| t.webview.clone())
        .or_else(|| app.chrome_wv.borrow().clone())
}

fn apply_autofill_settings_to_all_tabs(app: &BrowserApp) {
    let (autofill_en, pw_save_en, wvs): (bool, bool, Vec<ICoreWebView2>) = {
        let st = app.state.borrow();
        let list = st
            .tabs
            .iter()
            .filter_map(|t| t.webview.clone())
            .collect();
        (
            st.storage.settings.autofill_enabled && !st.storage.incognito,
            st.storage.settings.password_autosave && !st.storage.incognito,
            list,
        )
    };
    for wv in wvs {
        unsafe {
            if let Ok(settings) = wv.Settings() {
                if let Ok(s4) = settings.cast::<ICoreWebView2Settings4>() {
                    let _ = s4.SetIsGeneralAutofillEnabled(autofill_en);
                    let _ = s4.SetIsPasswordAutosaveEnabled(pw_save_en);
                }
            }
        }
    }
}

fn clear_browsing_data_selective(
    app: &Rc<BrowserApp>,
    range: &str,
    cache: bool,
    cookies: bool,
    history: bool,
    downloads: bool,
) {
    if !cache && !cookies && !history && !downloads {
        app.state
            .borrow_mut()
            .set_toast("삭제할 항목을 하나 이상 선택해 주세요", "warn");
        push_ui_state(app);
        return;
    }

    let mut bits: i32 = 0;
    if cache {
        bits |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0
            | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE.0;
    }
    if cookies {
        bits |= COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0
            | COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE.0;
    }
    if history {
        bits |= COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY.0;
    }
    if downloads {
        bits |= COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY.0;
    }

    let now_ms = now_millis();
    let window_ms: Option<u64> = match range {
        "1h" => Some(3_600_000),
        "24h" => Some(86_400_000),
        "7d" => Some(7 * 86_400_000),
        _ => None,
    };

    if bits != 0 {
        if let Some(wv) = any_content_webview(app) {
            if let Ok(wv13) = wv.cast::<ICoreWebView2_13>() {
                if let Ok(profile) = unsafe { wv13.Profile() } {
                    if let Ok(p2) = profile.cast::<ICoreWebView2Profile2>() {
                        let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(bits);
                        let h = ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(())));
                        unsafe {
                            if let Some(w_ms) = window_ms {
                                let end_sec = (now_ms as f64) / 1000.0;
                                let start_sec = (now_ms.saturating_sub(w_ms) as f64) / 1000.0;
                                let _ = p2.ClearBrowsingDataInTimeRange(kinds, start_sec, end_sec, &h);
                            } else {
                                let _ = p2.ClearBrowsingData(kinds, &h);
                            }
                        }
                    }
                }
            }
        }
    }

    let cutoff_ms = window_ms.map(|w| now_ms.saturating_sub(w)).unwrap_or(0);
    {
        let mut st = app.state.borrow_mut();
        if history {
            if cutoff_ms == 0 {
                st.storage.history.clear();
            } else {
                st.storage.history.retain(|h| h.visited_at < cutoff_ms);
            }
            st.storage.save_history();
        }
        if downloads {
            if cutoff_ms == 0 {
                st.storage.downloads.retain(|d| d.state == "in_progress");
            } else {
                st.storage
                    .downloads
                    .retain(|d| d.state == "in_progress" || d.started_at < cutoff_ms);
            }
            st.storage.save_downloads();
        }
        let range_label = match range {
            "1h" => "최근 1시간",
            "24h" => "최근 24시간",
            "7d" => "최근 7일",
            _ => "전체 기간",
        };
        let mut parts = Vec::new();
        if cache {
            parts.push("캐시");
        }
        if cookies {
            parts.push("쿠키");
        }
        if history {
            parts.push("방문 기록");
        }
        if downloads {
            parts.push("다운로드 기록");
        }
        st.set_toast(
            format!("{range_label} {} 삭제 완료", parts.join(" · ")),
            "success",
        );
    }
    push_ui_state(app);
    broadcast_internal_pages(app);
    refresh_downloads_popup_if_open(app);
}

/// Clears disk cache, cache storage, and cookies asynchronously right before process teardown.
/// Returns `true` if async clear was scheduled (and `app.finish_close()` will be invoked on completion).
pub fn clear_cache_cookies_on_exit(app: &Rc<BrowserApp>) -> bool {
    let Some(wv) = any_content_webview(app) else {
        return false;
    };
    let Ok(wv13) = wv.cast::<ICoreWebView2_13>() else {
        return false;
    };
    let Ok(profile) = (unsafe { wv13.Profile() }) else {
        return false;
    };
    let Ok(p2) = profile.cast::<ICoreWebView2Profile2>() else {
        return false;
    };
    let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(
        COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0
            | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE.0
            | COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0,
    );
    let app_c = Rc::clone(app);
    let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |_| {
        app_c.finish_close();
        Ok(())
    }));
    unsafe { p2.ClearBrowsingData(kinds, &handler).is_ok() }
}

pub fn handle_suggest_outcome(app: &Rc<BrowserApp>, outcome: extensions::SuggestOutcome) {
    if outcome.suggestions.is_empty() {
        return;
    }
    if let Some(tab_id) = outcome.target_tab_id {
        let target_opt = {
            let st = app.state.borrow();
            if st.newtab_suggest_seq == outcome.seq
                && st.newtab_suggest_query.trim() == outcome.query
            {
                let wv = st.tab_by_id(tab_id).and_then(|t| {
                    if pages::is_internal_url(&t.url)
                        && pages::internal_route_name(&t.url) == "newtab"
                    {
                        t.webview.clone()
                    } else {
                        None
                    }
                });
                wv.map(|w| (w, st.newtab_suggest_query.clone()))
            } else {
                None
            }
        };
        if let Some((wv, query)) = target_opt {
            let payload = build_omnibox_suggestions(app, &query, &outcome.suggestions);
            let msg = json!({
                "type": "newtab_suggestions",
                "seq": outcome.seq,
                "query": query,
                "items": payload["items"],
            });
            if let Ok(s) = serde_json::to_string(&msg) {
                let w = to_wide(&s);
                unsafe {
                    let _ = wv.PostWebMessageAsJson(PCWSTR(w.as_ptr()));
                }
            }
        }
        return;
    }
    let anchor_opt = {
        let st = app.state.borrow();
        if st.popup_kind == PopupKind::Omnibox
            && st.omnibox_suggest_seq == outcome.seq
            && st.omnibox_query.trim() == outcome.query
        {
            Some((st.omnibox_query.clone(), st.omnibox_anchor))
        } else {
            None
        }
    };
    let Some((query, (x, y, w))) = anchor_opt else {
        return;
    };
    let mut payload = build_omnibox_suggestions(app, &query, &outcome.suggestions);
    let urls: Vec<String> = payload["items"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|it| it["url"].as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let count = urls.len();
    if count == 0 {
        return;
    }
    let selected = {
        let mut st = app.state.borrow_mut();
        st.omnibox_urls = urls;
        if let Some(sel) = st.omnibox_selected {
            if sel >= count {
                st.omnibox_selected = None;
            }
        }
        st.omnibox_selected
    };
    if let Some(sel) = selected {
        payload["selected"] = json!(sel);
    }
    let h = (count as i32 * 44 + 14).min(420);
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::Omnibox, x, y, w.max(360), h, true, &s);
    }
}

fn add_browser_extension_from_dir(app: &Rc<BrowserApp>, dir: std::path::PathBuf, managed: bool) {
    let meta = match ext_store::read_manifest_meta(&dir) {
        Ok(m) => m,
        Err(e) => {
            app.state.borrow_mut().set_toast(e, "warn");
            push_ui_state(app);
            return;
        }
    };
    let ext_store::ManifestMeta {
        name: m_name,
        version: m_ver,
        description: m_desc,
        popup_path: m_popup,
        options_path: m_options,
    } = meta;
    let Some(wv) = any_content_webview(app) else {
        app.state
            .borrow_mut()
            .set_toast("WebView2 프로필이 아직 준비되지 않았습니다", "warn");
        push_ui_state(app);
        return;
    };
    let Ok(wv13) = wv.cast::<ICoreWebView2_13>() else {
        return;
    };
    let Ok(profile) = (unsafe { wv13.Profile() }) else {
        return;
    };
    let Ok(p7) = profile.cast::<ICoreWebView2Profile7>() else {
        app.state.borrow_mut().set_toast(
            "현재 WebView2 런타임이 외부 확장 API를 지원하지 않습니다",
            "warn",
        );
        push_ui_state(app);
        return;
    };

    let dir_str = dir.to_string_lossy().to_string();
    let dir_w = to_wide(&dir_str);
    let app_c = Rc::clone(app);
    let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, ext_opt| {
        if hr.is_err() {
            app_c.state.borrow_mut().set_toast(
                "확장 프로그램 설치에 실패했습니다 (Manifest V3 호환 및 폴더 경로를 확인하세요)",
                "warn",
            );
            push_ui_state(&app_c);
            return Ok(());
        }
        if let Some(ext) = ext_opt {
            let mut id_raw = PWSTR::null();
            let mut name_raw = PWSTR::null();
            let mut enabled = windows::Win32::Foundation::BOOL(1);
            unsafe {
                let _ = ext.Id(&mut id_raw);
                let _ = ext.Name(&mut name_raw);
                let _ = ext.IsEnabled(&mut enabled);
            }
            let id = take_pwstr(id_raw);
            let wv_name = take_pwstr(name_raw);
            let final_name = if !m_name.trim().is_empty() && !m_name.starts_with("__MSG_") {
                m_name.clone()
            } else if !wv_name.trim().is_empty() {
                wv_name
            } else {
                "확장 프로그램".to_string()
            };
            {
                let mut st = app_c.state.borrow_mut();
                st.storage.browser_extensions.retain(|e| e.id != id);
                st.storage.browser_extensions.push(BrowserExtensionMeta {
                    id,
                    name: final_name.clone(),
                    version: m_ver.clone(),
                    description: m_desc.clone(),
                    path: dir_str.clone(),
                    popup_path: m_popup.clone(),
                    options_path: m_options.clone(),
                    enabled: enabled.as_bool(),
                    managed,
                });
                st.storage.save_browser_extensions();
                st.set_toast(format!("확장 설치 완료: {final_name}"), "success");
            }
            push_ui_state(&app_c);
            broadcast_internal_pages(&app_c);
            refresh_extensions_popup_if_open(&app_c);
        }
        Ok(())
    }));

    unsafe {
        if p7.AddBrowserExtension(PCWSTR(dir_w.as_ptr()), &handler).is_err() {
            app.state
                .borrow_mut()
                .set_toast("확장 프로그램 등록 호출 실패", "warn");
            push_ui_state(app);
        }
    }
}

fn sync_browser_extensions_from_profile(app: &Rc<BrowserApp>) {
    let Some(wv) = any_content_webview(app) else {
        return;
    };
    let Ok(wv13) = wv.cast::<ICoreWebView2_13>() else {
        return;
    };
    let Ok(profile) = (unsafe { wv13.Profile() }) else {
        return;
    };
    let Ok(p7) = profile.cast::<ICoreWebView2Profile7>() else {
        return;
    };
    let app_c = Rc::clone(app);
    let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list_opt| {
        if hr.is_err() {
            return Ok(());
        }
        let Some(list) = list_opt else {
            return Ok(());
        };
        let mut count: u32 = 0;
        unsafe {
            let _ = list.Count(&mut count);
        }
        let mut live: Vec<(String, String, bool)> = Vec::new();
        for i in 0..count {
            if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                let mut id_raw = PWSTR::null();
                let mut name_raw = PWSTR::null();
                let mut enabled = windows::Win32::Foundation::BOOL(1);
                unsafe {
                    let _ = ext.Id(&mut id_raw);
                    let _ = ext.Name(&mut name_raw);
                    let _ = ext.IsEnabled(&mut enabled);
                }
                let id = take_pwstr(id_raw);
                let name = take_pwstr(name_raw);
                if !id.is_empty() {
                    live.push((id, name, enabled.as_bool()));
                }
            }
        }
        {
            let mut st = app_c.state.borrow_mut();
            let old = st.storage.browser_extensions.clone();
            let mut synced: Vec<BrowserExtensionMeta> = Vec::new();
            for (id, name, enabled) in live {
                // Skip WebView2's built-in internal Edge system extensions (PDF Viewer, Clipboard)
                if matches!(
                    id.as_str(),
                    "mhjfbmdgcfjbbpaeojofohoefgiehjai" | "dgikikfkllikcanfonkcabmbdfmgleag"
                ) || name == "Microsoft Edge PDF Viewer"
                    || name == "Microsoft Clipboard Extension"
                {
                    continue;
                }
                if let Some(mut existing) = old.iter().find(|e| e.id == id).cloned() {
                    existing.enabled = enabled;
                    if existing.name.trim().is_empty() && !name.trim().is_empty() {
                        existing.name = name;
                    }
                    synced.push(existing);
                } else {
                    synced.push(BrowserExtensionMeta {
                        id,
                        name: if name.trim().is_empty() {
                            "확장 프로그램".to_string()
                        } else {
                            name
                        },
                        version: String::new(),
                        description: String::new(),
                        path: String::new(),
                        popup_path: None,
                        options_path: None,
                        enabled,
                        managed: false,
                    });
                }
            }
            st.storage.browser_extensions = synced;
            st.storage.save_browser_extensions();
        }
        push_ui_state(&app_c);
        broadcast_internal_pages(&app_c);
        refresh_extensions_popup_if_open(&app_c);
        Ok(())
    }));
    unsafe {
        let _ = p7.GetBrowserExtensions(&handler);
    }
}

fn toggle_browser_extension(app: &Rc<BrowserApp>, ext_id: &str, enable: bool) {
    let Some(wv) = any_content_webview(app) else {
        return;
    };
    let Ok(wv13) = wv.cast::<ICoreWebView2_13>() else {
        return;
    };
    let Ok(profile) = (unsafe { wv13.Profile() }) else {
        return;
    };
    let Ok(p7) = profile.cast::<ICoreWebView2Profile7>() else {
        return;
    };
    let target_id = ext_id.to_string();
    let app_c = Rc::clone(app);
    let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list_opt| {
        if hr.is_err() {
            return Ok(());
        }
        let Some(list) = list_opt else {
            return Ok(());
        };
        let mut count: u32 = 0;
        unsafe {
            let _ = list.Count(&mut count);
        }
        for i in 0..count {
            if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                let mut id_raw = PWSTR::null();
                unsafe {
                    let _ = ext.Id(&mut id_raw);
                }
                if take_pwstr(id_raw) == target_id {
                    let app_done = Rc::clone(&app_c);
                    let id_done = target_id.clone();
                    let en_handler = BrowserExtensionEnableCompletedHandler::create(Box::new(move |eh| {
                        if eh.is_ok() {
                            let mut st = app_done.state.borrow_mut();
                            if let Some(m) = st
                                .storage
                                .browser_extensions
                                .iter_mut()
                                .find(|e| e.id == id_done)
                            {
                                m.enabled = enable;
                            }
                            st.storage.save_browser_extensions();
                            st.set_toast(
                                if enable {
                                    "확장 프로그램이 활성화되었습니다"
                                } else {
                                    "확장 프로그램이 비활성화되었습니다"
                                },
                                "info",
                            );
                            drop(st);
                            push_ui_state(&app_done);
                            broadcast_internal_pages(&app_done);
                            refresh_extensions_popup_if_open(&app_done);
                        }
                        Ok(())
                    }));
                    unsafe {
                        let _ = ext.Enable(enable, &en_handler);
                    }
                    break;
                }
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = p7.GetBrowserExtensions(&handler);
    }
}

fn remove_browser_extension(app: &Rc<BrowserApp>, ext_id: &str) {
    let Some(wv) = any_content_webview(app) else {
        return;
    };
    let Ok(wv13) = wv.cast::<ICoreWebView2_13>() else {
        return;
    };
    let Ok(profile) = (unsafe { wv13.Profile() }) else {
        return;
    };
    let Ok(p7) = profile.cast::<ICoreWebView2Profile7>() else {
        return;
    };
    let target_id = ext_id.to_string();
    let app_c = Rc::clone(app);
    let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list_opt| {
        if hr.is_err() {
            return Ok(());
        }
        let Some(list) = list_opt else {
            return Ok(());
        };
        let mut count: u32 = 0;
        unsafe {
            let _ = list.Count(&mut count);
        }
        for i in 0..count {
            if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                let mut id_raw = PWSTR::null();
                unsafe {
                    let _ = ext.Id(&mut id_raw);
                }
                if take_pwstr(id_raw) == target_id {
                    let app_done = Rc::clone(&app_c);
                    let id_done = target_id.clone();
                    let rm_handler = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |rh| {
                        if rh.is_ok() {
                            let managed_path = {
                                let mut st = app_done.state.borrow_mut();
                                let p = st
                                    .storage
                                    .browser_extensions
                                    .iter()
                                    .find(|e| e.id == id_done && e.managed)
                                    .map(|e| e.path.clone());
                                st.storage.browser_extensions.retain(|e| e.id != id_done);
                                st.storage.save_browser_extensions();
                                st.set_toast("확장 프로그램이 제거되었습니다", "info");
                                p
                            };
                            if let Some(p) = managed_path {
                                if !p.is_empty() {
                                    let ext_root = app_done.state.borrow().storage.extensions_dir();
                                    let pb = std::path::PathBuf::from(&p);
                                    if let (Ok(canon_root), Ok(canon_pb)) =
                                        (std::fs::canonicalize(&ext_root), std::fs::canonicalize(&pb))
                                    {
                                        if canon_pb != canon_root && canon_pb.starts_with(&canon_root) {
                                            let _ = std::fs::remove_dir_all(&canon_pb);
                                            // If extracted from a nested ZIP subfolder inside extensions_dir, prune the empty parent too
                                            if let Some(parent) = canon_pb.parent() {
                                                if parent != canon_root && parent.starts_with(&canon_root) {
                                                    let _ = std::fs::remove_dir(parent);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            push_ui_state(&app_done);
                            broadcast_internal_pages(&app_done);
                            refresh_extensions_popup_if_open(&app_done);
                        }
                        Ok(())
                    }));
                    unsafe {
                        let _ = ext.Remove(&rm_handler);
                    }
                    break;
                }
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = p7.GetBrowserExtensions(&handler);
    }
}

fn open_extension_page(app: &Rc<BrowserApp>, ext_id: &str, prefer_popup: bool) {
    let url_opt = {
        let st = app.state.borrow();
        st.storage
            .browser_extensions
            .iter()
            .find(|e| e.id == ext_id)
            .and_then(|e| {
                let rel = if prefer_popup {
                    e.popup_path.as_deref().or(e.options_path.as_deref())
                } else {
                    e.options_path.as_deref().or(e.popup_path.as_deref())
                };
                rel.map(|r| format!("chrome-extension://{}/{}", e.id, r.trim_start_matches('/')))
            })
    };
    if let Some(url) = url_opt {
        create_tab(app, &url, "", false, true, false);
    } else {
        app.state
            .borrow_mut()
            .set_toast("이 확장은 별도의 팝업 또는 옵션 페이지가 없습니다", "info");
        push_ui_state(app);
    }
}

pub fn handle_crx_install_outcome(app: &Rc<BrowserApp>, outcome: ext_store::CrxInstallOutcome) {
    match outcome.result {
        Ok((ext_root, _store_id)) => {
            add_browser_extension_from_dir(app, ext_root, true);
        }
        Err(e) => {
            app.state
                .borrow_mut()
                .set_toast(format!("확장 스토어 설치 실패: {e}"), "warn");
            push_ui_state(app);
        }
    }
}

fn build_extensions_popup_payload(app: &BrowserApp) -> Value {
    let st = app.state.borrow();
    json!({
        "kind": "extensions",
        "extensions": st.storage.browser_extensions,
        "theme": st.storage.settings.theme,
        "accent": st.storage.settings.accent_color,
    })
}

fn open_extensions_popup(app: &BrowserApp, x: i32, y: i32) {
    if app.state.borrow().popup_kind == PopupKind::Extensions {
        app.hide_popup();
        return;
    }
    let payload = build_extensions_popup_payload(app);
    let count = app.state.borrow().storage.browser_extensions.len();
    let h = if count == 0 {
        220
    } else {
        (135 + count * 58).min(460) as i32
    };
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::Extensions, x - 300, y, 330, h, false, &s);
    }
}

fn refresh_extensions_popup_if_open(app: &BrowserApp) {
    if app.state.borrow().popup_kind != PopupKind::Extensions {
        return;
    }
    let payload = build_extensions_popup_payload(app);
    let count = app.state.borrow().storage.browser_extensions.len();
    let h = if count == 0 {
        220
    } else {
        (135 + count * 58).min(460) as i32
    };
    let (ax, ay) = app.popup_anchor.get();
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::Extensions, ax, ay, 330, h, false, &s);
    }
}

fn build_workspaces_popup_payload(app: &BrowserApp) -> Value {
    let st = app.state.borrow();
    json!({
        "kind": "workspaces",
        "workspaces": st.storage.workspaces,
        "current_tab_count": st.tabs.len(),
        "theme": st.storage.settings.theme,
        "accent": st.storage.settings.accent_color,
    })
}

fn open_workspaces_popup(app: &BrowserApp, x: i32, y: i32) {
    if app.state.borrow().popup_kind == PopupKind::Workspaces {
        app.hide_popup();
        return;
    }
    let payload = build_workspaces_popup_payload(app);
    let count = app.state.borrow().storage.workspaces.len();
    let h = (210 + count * 56).min(480) as i32;
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::Workspaces, x, y, 330, h, false, &s);
    }
}

fn refresh_workspaces_popup_if_open(app: &BrowserApp) {
    if app.state.borrow().popup_kind != PopupKind::Workspaces {
        return;
    }
    let payload = build_workspaces_popup_payload(app);
    let count = app.state.borrow().storage.workspaces.len();
    let h = (210 + count * 56).min(480) as i32;
    let (ax, ay) = app.popup_anchor.get();
    if let Ok(s) = serde_json::to_string(&payload) {
        app.show_popup(PopupKind::Workspaces, ax, ay, 330, h, false, &s);
    }
}

fn save_workspace_preset(app: &BrowserApp, raw_name: &str, color: &str) {
    let mut st = app.state.borrow_mut();
    let tabs: Vec<SavedTab> = st
        .tabs
        .iter()
        .map(|t| SavedTab {
            url: t.url.clone(),
            title: t.title.clone(),
            pinned: t.pinned,
            group_id: None,
        })
        .collect();
    if tabs.is_empty() {
        st.set_toast("저장할 탭이 없습니다", "warn");
        drop(st);
        push_ui_state(app);
        return;
    }
    let name = if raw_name.is_empty() {
        format!("워크스페이스 {}", st.storage.workspaces.len() + 1)
    } else {
        raw_name.to_string()
    };
    let clean_color = if color.starts_with('#') && color.len() == 7 {
        color.to_string()
    } else {
        "#4f8cff".to_string()
    };
    let tab_len = tabs.len();
    st.storage.workspaces.insert(
        0,
        WorkspacePreset {
            id: new_id(),
            name: name.clone(),
            color: clean_color,
            tabs,
            created_at: now_millis(),
        },
    );
    st.storage.save_workspaces();
    st.set_toast(
        format!("워크스페이스 '{name}' 저장됨 ({tab_len}개 탭)"),
        "success",
    );
    drop(st);
    push_ui_state(app);
    broadcast_internal_pages(app);
    refresh_workspaces_popup_if_open(app);
}

fn load_workspace_preset(app: &Rc<BrowserApp>, id: &str, replace: bool) {
    let ws_opt = app
        .state
        .borrow()
        .storage
        .workspaces
        .iter()
        .find(|w| w.id == id)
        .cloned();
    let Some(ws) = ws_opt else {
        return;
    };
    if ws.tabs.is_empty() {
        return;
    }

    if replace {
        let old_ctrls: Vec<(ICoreWebView2Controller, Option<ICoreWebView2>)> = {
            let mut st = app.state.borrow_mut();
            let list = st
                .tabs
                .iter_mut()
                .filter_map(|t| t.controller.take().map(|c| (c, t.webview.take())))
                .collect();
            st.tabs.clear();
            st.groups.clear();
            st.left_tab_id = None;
            st.right_tab_id = None;
            st.active_pane = ActivePane::Left;
            list
        };
        for (ctrl, wv) in old_ctrls {
            app.defer_close_webview(ctrl, wv);
        }
    }

    let mut first_new_id: Option<u64> = None;
    for (idx, t) in ws.tabs.iter().enumerate() {
        let tid = create_tab(app, &t.url, &t.title, t.pinned, idx == 0, false);
        if first_new_id.is_none() {
            first_new_id = Some(tid);
        }
    }
    if let Some(fid) = first_new_id {
        activate_tab(app, fid);
    }
    {
        let mut st = app.state.borrow_mut();
        st.save_session();
        let mode = if replace { "전환" } else { "추가 열기" };
        st.set_toast(
            format!("워크스페이스 '{}' {mode} ({}개 탭)", ws.name, ws.tabs.len()),
            "success",
        );
    }
    app.layout_webviews();
    push_ui_state(app);
}

fn delete_workspace_preset(app: &BrowserApp, id: &str) {
    let removed = {
        let mut st = app.state.borrow_mut();
        let before = st.storage.workspaces.len();
        st.storage.workspaces.retain(|w| w.id != id);
        if st.storage.workspaces.len() < before {
            st.storage.save_workspaces();
            st.set_toast("워크스페이스가 삭제되었습니다", "info");
            true
        } else {
            false
        }
    };
    if removed {
        push_ui_state(app);
        broadcast_internal_pages(app);
        refresh_workspaces_popup_if_open(app);
    }
}

#[cfg(test)]
mod detach_repro_tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
    };

    #[test]
    #[ignore]
    fn repro_detach_crash() {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        {
            let app = BrowserApp::new(true, "default", false, Some("crbrowser://newtab".into()), None);
            crate::window::create_windows(&app).expect("create_windows");
            init_environment(Rc::clone(&app));

            let start = std::time::Instant::now();
            let mut added_second = false;
            let mut detached = false;
            let mut detach_at = None;
            let mut msg = MSG::default();
            while start.elapsed() < std::time::Duration::from_secs(6) {
                unsafe {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                if !added_second && app.env.borrow().is_some() && !app.state.borrow().tabs.is_empty() {
                    create_tab(&app, "https://example.com", "Example", false, true, false);
                    added_second = true;
                }
                if added_second && !detached {
                    let ready_id = {
                        let st = app.state.borrow();
                        if st.tabs.len() >= 2 && st.tabs[1].controller.is_some() {
                            Some(st.tabs[1].id)
                        } else {
                            None
                        }
                    };
                    if let Some(tid) = ready_id {
                        detach_tab_to_new_window(&app, tid, Some((420, 320)));
                        assert_eq!(crate::window::open_window_count(), 2, "expected 2 live windows after detach");
                        assert_eq!(app.state.borrow().tabs.len(), 1, "source window should have 1 tab left");
                        // Verify detached controller actually moved to the new window's HWND
                        for (oh, _) in crate::window::find_other_crbrowser_windows(app.hwnd.get()) {
                            if let Some(child_app) = crate::window::find_in_process_window(oh) {
                                if let Some(ctrl) = child_app
                                    .state
                                    .borrow()
                                    .tabs
                                    .first()
                                    .and_then(|t| t.controller.clone())
                                {
                                    let mut parent = windows::Win32::Foundation::HWND::default();
                                    unsafe {
                                        let _ = ctrl.ParentWindow(&mut parent);
                                    }
                                    assert_eq!(
                                        parent,
                                        child_app.hwnd.get(),
                                        "detached tab controller must belong to child window HWND"
                                    );
                                }
                            }
                        }
                        detached = true;
                        detach_at = Some(std::time::Instant::now());
                    }
                }
                if let Some(t) = detach_at {
                    if t.elapsed() > std::time::Duration::from_millis(800) {
                        // Also test live merge back from detached window into original window!
                        let others = crate::window::find_other_crbrowser_windows(app.hwnd.get());
                        for (oh, _) in others {
                            if let Some(child_app) = crate::window::find_in_process_window(oh) {
                                let child_tid = child_app.state.borrow().tabs.first().map(|t| t.id);
                                if let Some(ctid) = child_tid {
                                    assert!(transfer_live_tab_to_window(&child_app, ctid, &app, Some(0)));
                                    assert_eq!(app.state.borrow().tabs.len(), 2, "tab merged back live");
                                }
                            }
                        }
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(detached, "never reached detach state");
            app.finish_close();
            crate::window::clear_all_windows();
        }
        if com {
            unsafe { CoUninitialize(); }
        }
    }

    #[test]
    #[ignore]
    fn verify_no_reduced_motion_and_dark_scheme() {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        {
            let app = BrowserApp::new(true, "default", false, Some("crbrowser://newtab".into()), None);
            crate::window::create_windows(&app).expect("create_windows");
            init_environment(Rc::clone(&app));

            let start = std::time::Instant::now();
            let mut queried = false;
            let result_slot: Rc<std::cell::RefCell<Option<String>>> =
                Rc::new(std::cell::RefCell::new(None));
            let mut msg = MSG::default();
            while start.elapsed() < std::time::Duration::from_secs(8) {
                unsafe {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                if !queried {
                    let ready_wv = {
                        let st = app.state.borrow();
                        st.tabs
                            .first()
                            .filter(|t| t.internal_page_ready)
                            .and_then(|t| t.webview.clone())
                    };
                    if let Some(wv) = ready_wv {
                        queried = true;
                        let slot = Rc::clone(&result_slot);
                        let cb = ExecuteScriptCompletedHandler::create(Box::new(move |_, res_json| {
                            *slot.borrow_mut() = Some(res_json);
                            Ok(())
                        }));
                        let js = w!("[window.matchMedia('(prefers-reduced-motion: reduce)').matches, window.matchMedia('(prefers-reduced-motion: no-preference)').matches, window.matchMedia('(prefers-color-scheme: dark)').matches]");
                        unsafe {
                            let _ = wv.ExecuteScript(js, &cb);
                        }
                    }
                }
                if result_slot.borrow().is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let got = result_slot.borrow().clone();
            assert_eq!(
                got.as_deref(),
                Some("[false,true,true]"),
                "expected prefers-reduced-motion:no-preference & dark color scheme, got {got:?}"
            );
            app.finish_close();
            crate::window::clear_all_windows();
        }
        if com {
            unsafe { CoUninitialize(); }
        }
    }

    #[test]
    fn cdp_header_extraction_and_subframe_detection() {
        let iframe_payload = r#"{"requestId":"r1","resourceType":"Document","request":{"url":"https://ads.example/frame","headers":{"Sec-Fetch-Dest":"iframe","Range":"bytes=0-100"}}}"#;
        assert!(is_cdp_document_subframe(iframe_payload));
        assert_eq!(
            extract_cdp_request_header_ci(iframe_payload, "range").as_deref(),
            Some("bytes=0-100")
        );
        let top_doc_payload = r#"{"requestId":"r2","resourceType":"Document","request":{"url":"https://example.com/","headers":{"sec-fetch-dest":"document"}}}"#;
        assert!(!is_cdp_document_subframe(top_doc_payload));
        assert!(extract_cdp_request_header_ci(top_doc_payload, "range").is_none());
        let no_hdr_payload = r#"{"requestId":"r3","resourceType":"Script","request":{"url":"https://example.com/a.js"}}"#;
        assert!(!is_cdp_document_subframe(no_hdr_payload));
        assert!(extract_cdp_request_header_ci("not json", "range").is_none());
    }

    #[test]
    fn scoped_host_helpers_match_exact_and_subdomains_only() {
        assert!(is_youtube_host("youtube.com"));
        assert!(is_youtube_host("www.youtube.com"));
        assert!(is_youtube_host("music.youtube.com."));
        assert!(is_youtube_host("youtu.be"));
        assert!(!is_youtube_host("notyoutube.com"));
        assert!(!is_youtube_host("gemini.google.com"));

        assert!(is_spotify_host("open.spotify.com"));
        assert!(is_spotify_host("spotify.com"));
        assert!(!is_spotify_host("notspotify.com"));
        assert!(!is_spotify_host("naver.com"));
    }

    #[test]
    fn memory_target_level_protects_visible_and_audible_tabs() {
        assert!(!should_use_low_memory_target(true, false));
        assert!(!should_use_low_memory_target(true, true));
        assert!(!should_use_low_memory_target(false, true));
        assert!(should_use_low_memory_target(false, false));

        // Collapsed split pane (right_visible == false) must treat right_tab as hidden -> LOW memory
        assert!(tab_is_visible_in_layout(1, Some(1), Some(2), false, false));
        assert!(!tab_is_visible_in_layout(2, Some(1), Some(2), false, false));
        assert!(tab_is_visible_in_layout(2, Some(1), Some(2), true, false));
        assert!(!tab_is_visible_in_layout(1, Some(1), Some(2), true, true));
        assert!(!tab_is_visible_in_layout(3, Some(1), Some(2), true, false));
    }

    #[test]
    fn sync_scope_and_side_panel_fingerprint_behave_accurately() {
        assert!(!SyncScope::QUICK_NOTE.affects_internal_pages());
        assert!(!SyncScope::SCRAPS.affects_internal_pages());
        assert!(SyncScope::SETTINGS.affects_internal_pages());
        assert!(SyncScope::BOOKMARKS.affects_internal_pages());
        assert!(SyncScope::ALL.affects_internal_pages());

        let mut st = crate::state::BrowserState::new(true, "default", false);
        let fp1 = side_panel_context_fingerprint(&st);
        assert_ne!(fp1, 0);
        st.storage.quick_note.content = "hello".into();
        st.storage.quick_note.updated_at = 42;
        let fp2 = side_panel_context_fingerprint(&st);
        assert_ne!(fp2, 0);
        assert_ne!(fp1, fp2);

        assert_eq!(emulation_origin_key("crbrowser://newtab", true), "internal");
        assert_eq!(
            emulation_origin_key("https://Drive.Google.com/drive/my-drive", false),
            "https://drive.google.com"
        );
        assert_ne!(
            emulation_origin_key("https://www.google.com/", false),
            emulation_origin_key("https://drive.google.com/", false)
        );
    }

    /// Real WebView2 smoke test: opens DevTools via `OpenDevToolsWindow()` and verifies that
    /// `SetWinEventHook` + `SHGetPropertyStoreForWindow` stamps CrBrowser's AppUserModelID onto
    /// the spawned `msedgewebview2.exe` DevTools window so it groups under CrBrowser's taskbar icon.
    #[test]
    #[ignore = "requires local WebView2 runtime and Win32 message loop"]
    fn verify_devtools_window_branded_as_crbrowser() {
        use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
        use windows::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
            IsWindowVisible, PeekMessageW, PostMessageW, TranslateMessage, MSG, PM_REMOVE,
            WM_CLOSE,
        };

        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        let expected_aumid = crate::window::canonical_crbrowser_aumid();
        assert!(!expected_aumid.is_empty(), "canonical AUMID must be non-empty");
        crate::window::init_process_app_user_model_id();
        {
            let app = crate::window::BrowserApp::new(
                true,
                "default",
                false,
                Some("crbrowser://newtab".to_string()),
                Some((-3000, -3000)),
            );
            crate::window::create_windows(&app).expect("create window");
            assert_eq!(
                crate::window::read_window_app_user_model_id(app.hwnd.get()).as_deref(),
                Some(expected_aumid),
                "main CrBrowser window must explicitly carry canonical exe-path AUMID to override stale AppsFolder cache"
            );
            init_environment(Rc::clone(&app));

            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
            let mut opened = false;
            let mut browser_pid = 0u32;
            let mut found_devtools = HWND::default();
            let mut found_aumid: Option<String> = None;

            while std::time::Instant::now() < deadline {
                let mut msg = MSG::default();
                unsafe {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                if !opened {
                    let ready_wv = {
                        let st = app.state.borrow();
                        st.tabs
                            .first()
                            .filter(|t| t.internal_page_ready)
                            .and_then(|t| t.webview.clone())
                    };
                    if let Some(wv) = ready_wv {
                        unsafe {
                            let _ = wv.BrowserProcessId(&mut browser_pid);
                        }
                        opened = true;
                        open_devtools(&app);
                    }
                } else if browser_pid != 0 {
                    struct FindCtx {
                        pid: u32,
                        found: HWND,
                    }
                    unsafe extern "system" fn find_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
                        let ctx = &mut *(lparam.0 as *mut FindCtx);
                        let mut p = 0u32;
                        GetWindowThreadProcessId(hwnd, Some(&mut p));
                        if p == ctx.pid && IsWindowVisible(hwnd).as_bool() {
                            let mut buf = [0u16; 128];
                            let n = GetWindowTextW(hwnd, &mut buf) as usize;
                            let title = String::from_utf16_lossy(&buf[..n]);
                            if title.contains("DevTools") || title.contains("개발자 도구") {
                                ctx.found = hwnd;
                                return BOOL(0);
                            }
                        }
                        BOOL(1)
                    }
                    let mut ctx = FindCtx {
                        pid: browser_pid,
                        found: HWND::default(),
                    };
                    unsafe {
                        let _ = EnumWindows(Some(find_cb), LPARAM(&mut ctx as *mut FindCtx as isize));
                    }
                    if !ctx.found.0.is_null() {
                        found_devtools = ctx.found;
                        let _ = crate::window::brand_webview_windows_for_pid(browser_pid);
                        found_aumid = crate::window::read_window_app_user_model_id(found_devtools);
                        if found_aumid.as_deref() == Some(expected_aumid) {
                            break;
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            if !found_devtools.0.is_null() {
                unsafe {
                    let _ = PostMessageW(
                        found_devtools,
                        WM_CLOSE,
                        windows::Win32::Foundation::WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            app.finish_close();
            crate::window::clear_all_windows();
            assert!(
                !found_devtools.0.is_null(),
                "expected WebView2 DevTools window to appear for pid {browser_pid}"
            );
            assert_eq!(
                found_aumid.as_deref(),
                Some(expected_aumid),
                "DevTools window must carry canonical CrBrowser AppUserModelID, got {found_aumid:?}"
            );
        }
        if com {
            unsafe { CoUninitialize(); }
        }
    }

    /// Real WebView2 smoke test: verifies SMART_DARK_JS darkens a light Google-Drive-style DOM
    /// while lifting dark text & monochrome SVG icons to readable contrast, preserving colored
    /// icons & images, cleanly reverting on disable, and auto-skipping native dark pages.
    #[test]
    #[ignore = "requires local WebView2 runtime and Win32 message loop"]
    fn verify_smart_dark_preserves_contrast_and_skips_native_dark() {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
        use windows::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
        };

        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
        {
            let app = crate::window::BrowserApp::new(
                true,
                "default",
                false,
                Some("crbrowser://newtab".to_string()),
                Some((-3000, -3000)),
            );
            crate::window::create_windows(&app).expect("create window");
            init_environment(Rc::clone(&app));

            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
            let mut ran = false;
            let result_slot: Rc<std::cell::RefCell<Option<String>>> =
                Rc::new(std::cell::RefCell::new(None));

            while std::time::Instant::now() < deadline {
                let mut msg = MSG::default();
                unsafe {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                if !ran {
                    let ready_wv = {
                        let st = app.state.borrow();
                        st.tabs
                            .first()
                            .filter(|t| t.internal_page_ready)
                            .and_then(|t| t.webview.clone())
                    };
                    if let Some(wv) = ready_wv {
                        ran = true;
                        let test_script = format!(
                            r##"(() => {{
                                // 1. Build a light Google-Drive-style DOM
                                document.head.innerHTML = '';
                                document.body.innerHTML = `
                                  <div id="drv" style="background-color:#ffffff;color:#1f1f1f;padding:12px;">
                                    <span id="muted" style="color:#5f6368;">파일 목록</span>
                                    <a id="lnk" style="color:#1a73e8;">내 드라이브</a>
                                    <svg width="20" height="20"><path id="mono" fill="#444746" d="M0 0h10v10H0z"/><path id="col" fill="#4285f4" d="M0 0h10v10H0z"/></svg>
                                    <canvas id="gdoc" class="kix-canvas-tile-content" width="20" height="20"></canvas>
                                    <canvas id="game" width="20" height="20"></canvas>
                                  </div>`;
                                document.documentElement.style.backgroundColor = '#ffffff';
                                document.body.style.backgroundColor = '#ffffff';
                                {smart_dark}
                                const parse = (s) => (s.match(/[\d.]+/g) || []).map(Number);
                                const lum = (c) => (0.2126*c[0] + 0.7152*c[1] + 0.0722*c[2]) / 255;
                                const bgLum = lum(parse(getComputedStyle(document.getElementById('drv')).backgroundColor));
                                const fgLum = lum(parse(getComputedStyle(document.getElementById('drv')).color));
                                const monoLum = lum(parse(getComputedStyle(document.getElementById('mono')).fill));
                                const colFill = getComputedStyle(document.getElementById('col')).fill;
                                const gdocFilter = getComputedStyle(document.getElementById('gdoc')).filter;
                                const gameFilter = getComputedStyle(document.getElementById('game')).filter;
                                const activeFlag = document.documentElement.dataset.crSmartDark === '1';
                                // 2. Disable cleanly
                                window.__crSmartDarkDisable();
                                const revertedBg = lum(parse(getComputedStyle(document.getElementById('drv')).backgroundColor));
                                const gdocReverted = getComputedStyle(document.getElementById('gdoc')).filter === 'none';
                                // 3. Native dark page must auto-skip
                                document.documentElement.style.backgroundColor = '#0f0f0f';
                                document.body.style.backgroundColor = '#0f0f0f';
                                window.__crSmartDarkEnable();
                                const skippedNativeDark = document.documentElement.dataset.crSmartDark !== '1';
                                return {{
                                  activeFlag,
                                  bgDark: bgLum < 0.22,
                                  fgReadable: fgLum > 0.72,
                                  monoVisible: monoLum > 0.65,
                                  colorPreserved: colFill === 'rgb(66, 133, 244)',
                                  gdocInverted: gdocFilter.includes('invert(') && gdocFilter.includes('hue-rotate('),
                                  gameUntouched: gameFilter === 'none',
                                  gdocReverted,
                                  revertedLight: revertedBg > 0.95,
                                  skippedNativeDark
                                }};
                            }})()"##,
                            smart_dark = extensions::SMART_DARK_JS
                        );
                        let slot = Rc::clone(&result_slot);
                        let cb = ExecuteScriptCompletedHandler::create(Box::new(move |_, res_json| {
                            *slot.borrow_mut() = Some(res_json);
                            Ok(())
                        }));
                        let w = to_wide(&test_script);
                        unsafe {
                            let _ = wv.ExecuteScript(PCWSTR(w.as_ptr()), &cb);
                        }
                    }
                }
                if result_slot.borrow().is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            let got = result_slot.borrow().clone().unwrap_or_default();
            app.finish_close();
            crate::window::clear_all_windows();
            let v: serde_json::Value = serde_json::from_str(&got)
                .unwrap_or_else(|e| panic!("invalid smart dark test JSON ({got}): {e}"));
            assert_eq!(v["activeFlag"], true, "expected activeFlag=true: {got}");
            assert_eq!(v["bgDark"], true, "expected bgDark=true: {got}");
            assert_eq!(v["fgReadable"], true, "expected fgReadable=true: {got}");
            assert_eq!(v["monoVisible"], true, "expected monoVisible=true: {got}");
            assert_eq!(v["colorPreserved"], true, "expected colorPreserved=true: {got}");
            assert_eq!(v["gdocInverted"], true, "expected gdocInverted=true: {got}");
            assert_eq!(v["gameUntouched"], true, "expected gameUntouched=true: {got}");
            assert_eq!(v["gdocReverted"], true, "expected gdocReverted=true: {got}");
            assert_eq!(v["revertedLight"], true, "expected revertedLight=true: {got}");
            assert_eq!(v["skippedNativeDark"], true, "expected skippedNativeDark=true: {got}");
        }
        if com {
            unsafe { CoUninitialize(); }
        }
    }
}
