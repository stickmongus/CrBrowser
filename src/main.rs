#![windows_subsystem = "windows"]

mod adblock;
mod code_runner;
mod ext_store;
mod extensions;
mod pages;
mod state;
mod storage;
mod tlds;
mod updater;
mod webview;
mod window;

use std::rc::Rc;
use windows::core::w;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

fn strip_prefix_ascii_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s.is_char_boundary(prefix.len()) {
        let (head, tail) = s.split_at(prefix.len());
        if head.eq_ignore_ascii_case(prefix) {
            return Some(tail);
        }
    }
    None
}

fn parse_pos_pair(val: &str) -> Option<(i32, i32)> {
    let (xs, ys) = val.split_once(',')?;
    let x = xs.trim().parse::<i32>().ok()?;
    let y = ys.trim().parse::<i32>().ok()?;
    Some((x, y))
}

fn install_panic_log_hook() {
    std::panic::set_hook(Box::new(|info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".to_string());
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "<non-string panic payload>".to_string()
        };
        let bt = std::backtrace::Backtrace::force_capture();
        let entry = format!("PANIC at {loc}: {msg}\n{bt}\n---\n");
        let base = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("CrBrowser");
        let _ = std::fs::create_dir_all(&base);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(base.join("panic.log"))
        {
            use std::io::Write;
            let _ = f.write_all(entry.as_bytes());
        }
    }));
}

fn main() {
    install_panic_log_hook();
    let mut incognito = false;
    let mut force_new_window = false;
    let mut app_mode = false;
    let mut profile_id = "default".to_string();
    let mut initial_url: Option<String> = None;
    let mut initial_pos: Option<(i32, i32)> = None;
    let mut end_of_options = false;

    let mut args_iter = std::env::args().skip(1).peekable();
    while let Some(arg) = args_iter.next() {
        if end_of_options {
            if initial_url.is_none() && !arg.trim().is_empty() {
                initial_url = Some(arg);
            }
            continue;
        }
        if arg == "--" {
            end_of_options = true;
            continue;
        }
        if arg.eq_ignore_ascii_case("--incognito") || arg.eq_ignore_ascii_case("-incognito") {
            incognito = true;
        } else if arg.eq_ignore_ascii_case("--new-window")
            || arg.eq_ignore_ascii_case("-new-window")
        {
            force_new_window = true;
        } else if arg.eq_ignore_ascii_case("--app") {
            app_mode = true;
            if let Some(next) = args_iter.peek() {
                if !next.starts_with('-') && !next.trim().is_empty() {
                    initial_url = args_iter.next();
                }
            }
        } else if let Some(rest) = strip_prefix_ascii_ci(&arg, "--app=") {
            app_mode = true;
            if !rest.trim().is_empty() {
                initial_url = Some(rest.to_string());
            }
        } else if arg.eq_ignore_ascii_case("--profile") {
            if let Some(p) = args_iter.next() {
                profile_id = storage::sanitize_profile_id(&p);
            }
        } else if let Some(rest) = strip_prefix_ascii_ci(&arg, "--profile=") {
            profile_id = storage::sanitize_profile_id(rest);
        } else if arg.eq_ignore_ascii_case("--window-pos") {
            if let Some(val) = args_iter.next() {
                if let Some(pos) = parse_pos_pair(&val) {
                    initial_pos = Some(pos);
                }
            }
        } else if let Some(rest) = strip_prefix_ascii_ci(&arg, "--window-pos=") {
            if let Some(pos) = parse_pos_pair(rest) {
                initial_pos = Some(pos);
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

    let app_mutex = unsafe { CreateMutexW(None, false, w!("CrBrowserAppMutex")).ok() };

    let com_initialized = unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok()
    };
    window::init_process_app_user_model_id();

    // Scope BrowserApp so all COM interfaces are dropped BEFORE CoUninitialize()
    let incognito_cleanup_dir: Option<std::path::PathBuf> = {
        let app =
            window::BrowserApp::new(incognito, &profile_id, app_mode, initial_url, initial_pos);
        if window::create_windows(&app).is_ok() {
            webview::init_environment(Rc::clone(&app));

            let mut msg = MSG::default();
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        let dir = {
            let st = app.state.borrow();
            if st.storage.incognito {
                Some(st.storage.webview_data_dir.clone())
            } else {
                None
            }
        };
        drop(app);
        window::clear_all_windows();
        dir
    };

    if com_initialized {
        unsafe {
            CoUninitialize();
        }
    }

    // Retry deleting incognito WebView2 data after COM/environment handles are released
    if let Some(dir) = incognito_cleanup_dir {
        storage::cleanup_incognito_dir(&dir);
    }

    if let Some(h) = app_mutex {
        unsafe {
            let _ = CloseHandle(h);
        }
    }
}
