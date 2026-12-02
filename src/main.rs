#![windows_subsystem = "windows"]

mod adblock;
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
    let mut initial_url: Option<String> = None;

    for arg in std::env::args().skip(1) {
        if arg.eq_ignore_ascii_case("--incognito") || arg.eq_ignore_ascii_case("-incognito") {
            incognito = true;
        } else if arg.eq_ignore_ascii_case("--new-window") || arg.eq_ignore_ascii_case("-new-window") {
            force_new_window = true;
        } else if !arg.starts_with('-') && initial_url.is_none() {
            initial_url = Some(arg);
        }
    }

    // Single-instance handoff: external links (Discord/Kakao/Default Browser) open as a new tab
    // in the already-running CrBrowser window instead of spawning duplicate windows!
    if !incognito && !force_new_window {
        if window::try_forward_to_existing_instance(initial_url.as_deref()) {
            return;
        }
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let app = window::BrowserApp::new(incognito, initial_url);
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
