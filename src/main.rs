#![windows_subsystem = "windows"]

mod adblock;
mod code_runner;
mod ext_store;
mod extensions;
mod pages;
mod state;
mod storage;
mod updater;
mod webview;
mod window;

use std::rc::Rc;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

fn main() {
    let mut incognito = false;
    let mut force_new_window = false;
    let mut app_mode = false;
    let mut profile_id = "default".to_string();
    let mut initial_url: Option<String> = None;
    let mut initial_pos: Option<(i32, i32)> = None;

    let mut args_iter = std::env::args().skip(1);
    while let Some(arg) = args_iter.next() {
        if arg.eq_ignore_ascii_case("--incognito") || arg.eq_ignore_ascii_case("-incognito") {
            incognito = true;
        } else if arg.eq_ignore_ascii_case("--new-window") || arg.eq_ignore_ascii_case("-new-window") {
            force_new_window = true;
        } else if arg.eq_ignore_ascii_case("--app") {
            app_mode = true;
            if let Some(u) = args_iter.next() {
                if !u.trim().is_empty() {
                    initial_url = Some(u);
                }
            }
        } else if let Some(rest) = arg.strip_prefix("--app=") {
            app_mode = true;
            if !rest.trim().is_empty() {
                initial_url = Some(rest.to_string());
            }
        } else if arg.eq_ignore_ascii_case("--profile") {
            if let Some(p) = args_iter.next() {
                profile_id = storage::sanitize_profile_id(&p);
            }
        } else if let Some(rest) = arg.strip_prefix("--profile=") {
            profile_id = storage::sanitize_profile_id(rest);
        } else if arg.eq_ignore_ascii_case("--window-pos") {
            if let Some(val) = args_iter.next() {
                if let Some((xs, ys)) = val.split_once(',') {
                    if let (Ok(x), Ok(y)) = (xs.trim().parse::<i32>(), ys.trim().parse::<i32>()) {
                        initial_pos = Some((x, y));
                    }
                }
            }
        } else if let Some(rest) = arg.strip_prefix("--window-pos=") {
            if let Some((xs, ys)) = rest.split_once(',') {
                if let (Ok(x), Ok(y)) = (xs.trim().parse::<i32>(), ys.trim().parse::<i32>()) {
                    initial_pos = Some((x, y));
                }
            }
        } else if !arg.starts_with('-') && initial_url.is_none() {
            initial_url = Some(arg);
        }
    }

    // Single-instance handoff: external links open as a new tab in the default profile window
    if !incognito
        && !force_new_window
        && !app_mode
        && profile_id == "default"
        && window::try_forward_to_existing_instance(initial_url.as_deref())
    {
        return;
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let app = window::BrowserApp::new(incognito, &profile_id, app_mode, initial_url, initial_pos);
    if window::create_windows(&app).is_ok() {
        webview::init_environment(Rc::clone(&app));

        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    unsafe {
        CoUninitialize();
    }
}
