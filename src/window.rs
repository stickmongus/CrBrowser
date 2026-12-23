use crate::state::{ActivePane, BrowserState, PopupKind};
use crate::storage::{is_http_or_https_url, is_windows_reserved_name, WindowBounds};
use crate::webview;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Deferral,
    ICoreWebView2DownloadStartingEventArgs, ICoreWebView2Environment,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GlobalFree, BOOL, COLORREF, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAKED,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetMonitorInfoW, InvalidateRect, MonitorFromRect, MonitorFromWindow, RedrawWindow,
    RoundRect, ScreenToClient, SelectObject, SetBkMode, SetTextColor, DT_END_ELLIPSIS,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HBRUSH, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    PAINTSTRUCT, PS_SOLID, RDW_ALLCHILDREN, RDW_INVALIDATE, RDW_UPDATENOW, TRANSPARENT,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::ProcessStatus::{
    K32EmptyWorkingSet, K32EnumProcesses, K32GetProcessImageFileNameW, K32GetProcessMemoryInfo,
    PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, VK_ESCAPE, VK_LBUTTON,
};
use windows::Win32::UI::Shell::PropertiesSystem::{
    IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY,
};
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, FileOpenDialog, FOLDERID_Desktop, IFileOpenDialog,
    ILCreateFromPathW, ILFree, SHGetKnownFolderPath, SHOpenFolderAndSelectItems,
    SetCurrentProcessExplicitAppUserModelID, ShellExecuteW, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS,
    HDROP, KNOWN_FOLDER_FLAG, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, EnumWindows,
    GetAncestor, GetClassNameW, GetClientRect, GetCursorPos, GetWindowLongW, GetWindowPlacement,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsChild, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, KillTimer, LoadCursorW, LoadIconW, MessageBoxW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageTimeoutW, SendMessageW, SetCursor,
    SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowLongW, SetWindowPlacement,
    SetWindowPos, SetWindowTextW, ShowWindow, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT,
    EVENT_OBJECT_SHOW, GA_ROOT, GWL_EXSTYLE, GWL_STYLE, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT,
    HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST, HWND_TOP,
    HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_ARROW, IDC_SIZEWE, IDYES, LWA_ALPHA, MB_ICONWARNING,
    MB_YESNO, NCCALCSIZE_PARAMS, OBJID_WINDOW, SMTO_ABORTIFHUNG, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
    SW_SHOWNOACTIVATE, WINDOWPLACEMENT, WINEVENT_OUTOFCONTEXT, WM_ACTIVATE, WM_APP, WM_APPCOMMAND,
    WM_CANCELMODE, WM_CAPTURECHANGED, WM_CLOSE, WM_COPYDATA, WM_DESTROY, WM_DPICHANGED,
    WM_DROPFILES, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOVE, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_PAINT, WM_SETCURSOR, WM_SETFOCUS,
    WM_SETICON, WM_SIZE, WM_TIMER, WM_XBUTTONUP, WNDCLASSEXW, WS_CAPTION, WS_CLIPCHILDREN,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_OVERLAPPEDWINDOW, WS_POPUP,
};

const COPYDATA_OPEN_URL_MAGIC: usize = 0x4352_4252;
const COPYDATA_MERGE_TAB_MAGIC: usize = 0x4352_4D52;
const COPYDATA_MERGE_PREVIEW_MAGIC: usize = 0x4352_4D50;
const MAX_COPYDATA_BYTES: usize = 64 * 1024;

/// Copies UTF-8 text into the native Windows clipboard (works even when popups are unfocused).
pub fn copy_text_to_clipboard(text: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)).is_ok();
        if !ok {
            let _ = GlobalFree(hmem);
        }
        let _ = CloseClipboard();
        ok
    }
}

/// Verifies whether `sender_hwnd` belongs to another CrBrowser process running the same executable.
fn is_sender_same_crbrowser_exe(sender_hwnd: HWND) -> bool {
    if sender_hwnd.0.is_null() {
        return false;
    }
    unsafe {
        if !IsWindow(sender_hwnd).as_bool() {
            return false;
        }
        let mut cls = [0u16; 64];
        let clen = GetClassNameW(sender_hwnd, &mut cls);
        if clen <= 0 || String::from_utf16_lossy(&cls[..clen as usize]) != "CBrowserMainWindow" {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(sender_hwnd, Some(&mut pid));
        if pid == 0 {
            return false;
        }
        if pid == std::process::id() {
            return true;
        }
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut buf = [0u16; 512];
        let n = K32GetProcessImageFileNameW(h, &mut buf);
        let _ = CloseHandle(h);
        if n == 0 {
            return false;
        }
        let sender_img = String::from_utf16_lossy(&buf[..n as usize]).to_ascii_lowercase();
        let my_exe_name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
            .unwrap_or_else(|| "crbrowser.exe".to_string());
        sender_img.ends_with(&format!("\\{my_exe_name}"))
    }
}

#[repr(C)]
struct CopyDataStruct {
    dw_data: usize,
    cb_data: u32,
    lp_data: *const std::ffi::c_void,
}

/// If a normal, default-profile CrBrowser window is already open, forwards `url` via `WM_COPYDATA` and returns true.
pub fn try_forward_to_existing_instance(url: Option<&str>) -> bool {
    struct Ctx {
        windows: Vec<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if IsWindow(hwnd).as_bool()
            && (IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool())
        {
            let mut cls = [0u16; 64];
            let len = GetClassNameW(hwnd, &mut cls);
            if len > 0 && String::from_utf16_lossy(&cls[..len as usize]) == "CBrowserMainWindow" {
                ctx.windows.push(hwnd);
            }
        }
        BOOL(1)
    }

    let mut ctx = Ctx {
        windows: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }

    let payload = url.unwrap_or("").as_bytes();
    let cds = CopyDataStruct {
        dw_data: COPYDATA_OPEN_URL_MAGIC,
        cb_data: payload.len() as u32,
        lp_data: if payload.is_empty() {
            std::ptr::null()
        } else {
            payload.as_ptr() as *const std::ffi::c_void
        },
    };

    for existing in ctx.windows {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(existing, Some(&mut pid));
            if pid != 0 {
                let _ = AllowSetForegroundWindow(pid);
            }
            let mut result: usize = 0;
            let sent = SendMessageTimeoutW(
                existing,
                WM_COPYDATA,
                WPARAM(0),
                LPARAM(&cds as *const CopyDataStruct as isize),
                SMTO_ABORTIFHUNG,
                1500,
                Some(&mut result),
            );
            if sent.0 != 0 && result != 0 {
                return true;
            }
        }
    }
    false
}

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: *mut std::ffi::c_void,
    h_instance: *mut std::ffi::c_void,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: *const std::ffi::c_void,
    lp_template_name: *const u16,
    pv_reserved: *const std::ffi::c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
    fn GetSaveFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

pub(crate) fn sanitize_dialog_default_name(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_control()
                || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                c
            }
        })
        .take(160)
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == ' ' || c == '.');
    if trimmed.is_empty() || is_windows_reserved_name(trimmed) {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Native Windows Open File dialog (zero extra dependencies!).
pub fn pick_open_file_dialog(owner: HWND, title: &str, filter_pairs: &[(&str, &str)]) -> Option<std::path::PathBuf> {
    let mut filter: Vec<u16> = Vec::new();
    if filter_pairs.is_empty() {
        filter.extend("모든 파일 (*.*)".encode_utf16());
        filter.push(0);
        filter.extend("*.*".encode_utf16());
        filter.push(0);
    } else {
        for (desc, pat) in filter_pairs {
            filter.extend(desc.encode_utf16());
            filter.push(0);
            filter.extend(pat.encode_utf16());
            filter.push(0);
        }
    }
    filter.push(0);
    let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let mut file_buf = vec![0u16; 4096];
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: owner.0,
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title_w.as_ptr(),
        flags: 0x0008_0000 | 0x0000_1000 | 0x0000_0008, // OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: std::ptr::null(),
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..len]);
    if path.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(path))
    }
}

/// Native Windows Save File dialog.
pub fn pick_save_file_dialog(owner: HWND, title: &str, default_name: &str) -> Option<std::path::PathBuf> {
    let mut filter: Vec<u16> = Vec::new();
    for (desc, pat) in [
        ("코드 · 웹 파일 (*.html;*.css;*.js;*.ts;*.json;*.py;*.rs;*.md;*.txt)", "*.html;*.css;*.js;*.ts;*.json;*.py;*.rs;*.md;*.txt"),
        ("모든 파일 (*.*)", "*.*"),
    ] {
        filter.extend(desc.encode_utf16());
        filter.push(0);
        filter.extend(pat.encode_utf16());
        filter.push(0);
    }
    filter.push(0);
    let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let safe_default = sanitize_dialog_default_name(default_name, "untitled.txt");
    let mut file_buf = vec![0u16; 4096];
    for (i, ch) in safe_default.encode_utf16().enumerate() {
        if i + 1 < file_buf.len() {
            file_buf[i] = ch;
        }
    }
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: owner.0,
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title_w.as_ptr(),
        flags: 0x0008_0000 | 0x0000_0002 | 0x0000_0008, // OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: std::ptr::null(),
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..len]);
    if path.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(path))
    }
}

/// Native Windows Save PDF dialog.
pub fn pick_save_pdf_dialog(owner: HWND, default_name: &str) -> Option<std::path::PathBuf> {
    let mut filter: Vec<u16> = Vec::new();
    for (desc, pat) in [("PDF 문서 (*.pdf)", "*.pdf"), ("모든 파일 (*.*)", "*.*")] {
        filter.extend(desc.encode_utf16());
        filter.push(0);
        filter.extend(pat.encode_utf16());
        filter.push(0);
    }
    filter.push(0);
    let title_w: Vec<u16> = "현재 페이지 PDF로 저장"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let def_ext_w: Vec<u16> = "pdf".encode_utf16().chain(std::iter::once(0)).collect();
    let safe_default = sanitize_dialog_default_name(default_name, "page.pdf");
    let mut file_buf = vec![0u16; 4096];
    for (i, ch) in safe_default.encode_utf16().enumerate() {
        if i + 1 < file_buf.len() {
            file_buf[i] = ch;
        }
    }
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: owner.0,
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title_w.as_ptr(),
        flags: 0x0008_0000 | 0x0000_0002 | 0x0000_0008,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: def_ext_w.as_ptr(),
        l_cust_data: 0,
        lpfn_hook: std::ptr::null(),
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..len]);
    if path.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(path))
    }
}

/// Native Windows Save-As dialog for file downloads (supports initial directory & any extension).
pub fn pick_save_download_dialog(
    owner: HWND,
    initial_dir: Option<&std::path::Path>,
    default_name: &str,
) -> Option<std::path::PathBuf> {
    let mut filter: Vec<u16> = Vec::new();
    filter.extend("모든 파일 (*.*)".encode_utf16());
    filter.push(0);
    filter.extend("*.*".encode_utf16());
    filter.push(0);
    filter.push(0);
    let title_w: Vec<u16> = "다른 이름으로 저장"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let init_dir_w: Option<Vec<u16>> = initial_dir.and_then(|d| {
        if d.is_dir() {
            Some(
                d.to_string_lossy()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect(),
            )
        } else {
            None
        }
    });
    let safe_default = sanitize_dialog_default_name(default_name, "download");
    let mut file_buf = vec![0u16; 4096];
    for (i, ch) in safe_default.encode_utf16().enumerate() {
        if i + 1 < file_buf.len() {
            file_buf[i] = ch;
        }
    }
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: owner.0,
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: init_dir_w
            .as_ref()
            .map(|v| v.as_ptr())
            .unwrap_or(std::ptr::null()),
        lpstr_title: title_w.as_ptr(),
        flags: 0x0008_0000 | 0x0000_0002 | 0x0000_0008 | 0x0000_0800,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: std::ptr::null(),
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..len]);
    if path.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(path))
    }
}

/// Modern Windows Explorer Folder Picker (`IFileOpenDialog` + `FOS_PICKFOLDERS`).
pub fn pick_folder_dialog(owner: HWND, title: &str) -> Option<std::path::PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().ok()?;
        let _ = dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
        let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = dialog.SetTitle(PCWSTR(title_w.as_ptr()));
        if dialog.Show(owner).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let raw_pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path_str = raw_pwstr.to_string().ok();
        CoTaskMemFree(Some(raw_pwstr.0 as *const std::ffi::c_void));
        path_str
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
    }
}

/// Enumerates all other visible, non-minimized CrBrowser windows in Z-order (topmost first).
pub fn find_other_crbrowser_windows(self_hwnd: HWND) -> Vec<(HWND, RECT)> {
    struct Ctx {
        self_hwnd: HWND,
        out: Vec<(HWND, RECT)>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if hwnd == ctx.self_hwnd
            || !IsWindowVisible(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
        {
            return BOOL(1);
        }
        // Skip windows cloaked on other Windows Virtual Desktops
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        let mut cls = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut cls);
        if len > 0 && String::from_utf16_lossy(&cls[..len as usize]) == "CBrowserMainWindow" {
            let mut rc = RECT::default();
            if GetWindowRect(hwnd, &mut rc).is_ok() {
                ctx.out.push((hwnd, rc));
            }
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        self_hwnd,
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

pub fn find_crbrowser_window_at_point(self_hwnd: HWND, pt: POINT) -> Option<HWND> {
    for (h, rc) in find_other_crbrowser_windows(self_hwnd) {
        if pt.x >= rc.left && pt.x <= rc.right && pt.y >= rc.top && pt.y <= rc.bottom {
            return Some(h);
        }
    }
    None
}

/// Lists all other visible, non-cloaked CrBrowser windows (including minimized ones) with titles.
pub fn find_other_crbrowser_windows_info(self_hwnd: HWND) -> Vec<(HWND, String)> {
    struct Ctx {
        self_hwnd: HWND,
        out: Vec<(HWND, String)>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if hwnd == ctx.self_hwnd || !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }
        let mut cls = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut cls);
        if len > 0
            && String::from_utf16_lossy(&cls[..len as usize]) == "CBrowserMainWindow"
            && is_sender_same_crbrowser_exe(hwnd)
        {
            let mut tbuf = [0u16; 256];
            let tlen = GetWindowTextW(hwnd, &mut tbuf);
            let raw = if tlen > 0 {
                String::from_utf16_lossy(&tbuf[..tlen as usize])
            } else {
                String::new()
            };
            let clean = raw
                .strip_suffix(" - CrBrowser")
                .unwrap_or(&raw)
                .trim()
                .to_string();
            let title = if clean.is_empty() {
                "CrBrowser 창".to_string()
            } else {
                clean
            };
            ctx.out.push((hwnd, title));
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        self_hwnd,
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

pub fn cursor_screen_pos() -> Option<POINT> {
    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
        Some(pt)
    } else {
        None
    }
}

thread_local! {
    static OPEN_WINDOWS: RefCell<Vec<Rc<BrowserApp>>> = const { RefCell::new(Vec::new()) };
}

pub fn register_window(app: &Rc<BrowserApp>) {
    let hwnd = app.hwnd.get();
    OPEN_WINDOWS.with(|list| {
        let mut v = list.borrow_mut();
        if !v.iter().any(|w| w.hwnd.get() == hwnd) {
            v.push(Rc::clone(app));
        }
    });
}

pub fn unregister_window(hwnd: HWND) -> usize {
    OPEN_WINDOWS.with(|list| {
        let mut v = list.borrow_mut();
        v.retain(|w| w.hwnd.get() != hwnd);
        v.len()
    })
}

pub fn find_in_process_window(hwnd: HWND) -> Option<Rc<BrowserApp>> {
    if hwnd.0.is_null() {
        return None;
    }
    OPEN_WINDOWS.with(|list| {
        list.borrow()
            .iter()
            .find(|w| w.hwnd.get() == hwnd && !w.closing.get())
            .cloned()
    })
}

pub fn open_window_count() -> usize {
    OPEN_WINDOWS.with(|list| list.borrow().len())
}

/// Returns all other non-closing in-process windows sharing the same profile and incognito mode.
pub fn other_open_windows_same_profile(
    exclude_hwnd: HWND,
    incognito: bool,
    profile_id: &str,
) -> Vec<Rc<BrowserApp>> {
    OPEN_WINDOWS.with(|list| {
        list.borrow()
            .iter()
            .filter(|w| {
                w.hwnd.get() != exclude_hwnd
                    && !w.closing.get()
                    && {
                        let st = w.state.borrow();
                        st.storage.incognito == incognito && st.storage.profile_id == profile_id
                    }
            })
            .cloned()
            .collect()
    })
}

/// Returns true if another non-closing in-process window exists for the same profile/mode.
pub fn has_other_open_windows(exclude_hwnd: HWND, incognito: bool, profile_id: &str) -> bool {
    !other_open_windows_same_profile(exclude_hwnd, incognito, profile_id).is_empty()
}

/// Posts `DeferredAction::CloseWindow` to every open non-closing window in this process.
pub fn request_close_all_windows() {
    let windows: Vec<Rc<BrowserApp>> = OPEN_WINDOWS.with(|list| {
        list.borrow()
            .iter()
            .filter(|w| !w.closing.get())
            .cloned()
            .collect()
    });
    for w in windows {
        w.post_deferred(DeferredAction::CloseWindow);
    }
}

/// Forces an immediate Win32 + child HWND redraw so DWM never retains stale WebView2 pixels
/// after a tab controller is hidden, closed, or reparented to another window.
pub fn force_redraw_window(hwnd: HWND) {
    if !hwnd.0.is_null() {
        unsafe {
            let _ = RedrawWindow(
                hwnd,
                None,
                None,
                RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
    }
}

const PKEY_AUMID_FMTID: windows::core::GUID =
    windows::core::GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3);
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: PKEY_AUMID_FMTID,
    pid: 5,
};
const PKEY_APP_USER_MODEL_RELAUNCH_COMMAND: PROPERTYKEY = PROPERTYKEY {
    fmtid: PKEY_AUMID_FMTID,
    pid: 2,
};
const PKEY_APP_USER_MODEL_RELAUNCH_ICON_RESOURCE: PROPERTYKEY = PROPERTYKEY {
    fmtid: PKEY_AUMID_FMTID,
    pid: 3,
};
const PKEY_APP_USER_MODEL_RELAUNCH_DISPLAY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: PKEY_AUMID_FMTID,
    pid: 4,
};

thread_local! {
    static WEBVIEW_EVENT_HOOKS: RefCell<std::collections::HashMap<u32, isize>> =
        RefCell::new(std::collections::HashMap::new());
}

fn known_folder_path_str(folder_id: &windows::core::GUID) -> Option<String> {
    unsafe {
        let pwstr = SHGetKnownFolderPath(folder_id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const _));
        s
    }
}

/// Computes Windows Shell's exact system-generated AppUserModelID for an executable path
/// (KnownFolder GUID substitution for machine Program Files/System folders, otherwise the
/// executable path verbatim). Leaving CrBrowser's own process & main window on Windows'
/// native exe-path identity prevents duplicate taskbar icons with any pinned shortcut, while
/// stamping this canonical AUMID onto WebView2 DevTools windows groups them cleanly under
/// CrBrowser's single taskbar icon.
pub(crate) fn canonical_aumid_for_path(exe_path: &str, folder_map: &[(&str, &str)]) -> String {
    let cleaned = exe_path.strip_prefix(r"\\?\").unwrap_or(exe_path).trim();
    if cleaned.is_empty() {
        return String::new();
    }
    let cleaned_lower = cleaned.to_ascii_lowercase();
    for (dir, guid) in folder_map {
        let dir_trimmed = dir.trim_end_matches('\\');
        if dir_trimmed.is_empty() {
            continue;
        }
        let dir_lower = dir_trimmed.to_ascii_lowercase();
        if cleaned_lower.starts_with(&dir_lower)
            && cleaned.as_bytes().get(dir_trimmed.len()) == Some(&b'\\')
        {
            return format!("{guid}{}", &cleaned[dir_trimmed.len()..]);
        }
    }
    cleaned.to_string()
}

/// Returns Windows' canonical auto-generated AppUserModelID for the running CrBrowser executable.
pub fn canonical_crbrowser_aumid() -> &'static str {
    static CACHED: OnceLock<String> = OnceLock::new();
    CACHED
        .get_or_init(|| {
            use windows::Win32::UI::Shell::{
                FOLDERID_ProgramFilesCommonX64, FOLDERID_ProgramFilesCommonX86,
                FOLDERID_ProgramFilesX64, FOLDERID_ProgramFilesX86, FOLDERID_System,
                FOLDERID_SystemX86, FOLDERID_Windows,
            };
            let exe_str = std::env::current_exe()
                .ok()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            if exe_str.is_empty() {
                return String::new();
            }
            let candidates: [(&windows::core::GUID, &str); 7] = [
                (
                    &FOLDERID_ProgramFilesCommonX64,
                    "{6365D5A7-0F0D-45E5-87F6-0DA56B6A4F7D}",
                ),
                (
                    &FOLDERID_ProgramFilesCommonX86,
                    "{DE974D24-D9C6-4D3E-BF91-F4455120B917}",
                ),
                (
                    &FOLDERID_ProgramFilesX64,
                    "{6D809377-6AF0-444B-8957-A3773F02200E}",
                ),
                (
                    &FOLDERID_ProgramFilesX86,
                    "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
                ),
                (
                    &FOLDERID_System,
                    "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
                ),
                (
                    &FOLDERID_SystemX86,
                    "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}",
                ),
                (
                    &FOLDERID_Windows,
                    "{F38BF404-1D43-42F2-9305-67DE0B28FC23}",
                ),
            ];
            let resolved: Vec<(String, &str)> = candidates
                .iter()
                .filter_map(|(fid, guid)| known_folder_path_str(fid).map(|p| (p, *guid)))
                .collect();
            let refs: Vec<(&str, &str)> = resolved
                .iter()
                .map(|(p, g)| (p.as_str(), *g))
                .collect();
            canonical_aumid_for_path(&exe_str, &refs)
        })
        .as_str()
}

/// Explicitly registers CrBrowser's canonical Windows-generated exe-path AppUserModelID on the
/// process so Windows Taskbar matches existing pinned shortcuts (e.g.
/// `{6D809377-6AF0-444B-8957-A3773F02200E}\CrBrowser\CrBrowser.exe`) directly instead of falling
/// back to any stale `shell:AppsFolder` Start Menu cache entry from earlier versions.
pub fn init_process_app_user_model_id() {
    let aumid = canonical_crbrowser_aumid();
    if aumid.is_empty() || aumid.encode_utf16().count() > 128 {
        return;
    }
    let wide: Vec<u16> = aumid.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr()));
    }
}

/// Stamps CrBrowser's canonical exe-path AppUserModelID, relaunch metadata, and (optionally)
/// CrBrowser's HICON onto `hwnd` (both CrBrowser's own main window — overriding stale
/// `AppsFolder` cache entries — and external WebView2 DevTools windows) so all CrBrowser windows
/// and DevTools group cleanly under the single pinned taskbar icon.
pub fn apply_crbrowser_taskbar_identity(hwnd: HWND, apply_window_icon: bool) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let aumid = canonical_crbrowser_aumid();
    if aumid.is_empty() {
        return false;
    }
    let exe_str = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut stamped = false;
    unsafe {
        if let Ok(store) = SHGetPropertyStoreForWindow::<_, IPropertyStore>(hwnd) {
            let pv_id = windows::core::PROPVARIANT::from(aumid);
            if store.SetValue(&PKEY_APP_USER_MODEL_ID, &pv_id).is_ok() {
                if !exe_str.is_empty() {
                    let quoted_cmd = format!("\"{exe_str}\"");
                    let pv_cmd = windows::core::PROPVARIANT::from(quoted_cmd.as_str());
                    let _ = store.SetValue(&PKEY_APP_USER_MODEL_RELAUNCH_COMMAND, &pv_cmd);
                    let icon_res = format!("{exe_str},0");
                    let pv_ico = windows::core::PROPVARIANT::from(icon_res.as_str());
                    let _ = store.SetValue(&PKEY_APP_USER_MODEL_RELAUNCH_ICON_RESOURCE, &pv_ico);
                }
                let pv_name = windows::core::PROPVARIANT::from("CrBrowser");
                let _ = store.SetValue(&PKEY_APP_USER_MODEL_RELAUNCH_DISPLAY_NAME, &pv_name);
                stamped = store.Commit().is_ok();
            }
        }
        if apply_window_icon {
            if let Ok(hinst) = GetModuleHandleW(None) {
                #[allow(clippy::manual_dangling_ptr)]
                if let Ok(hicon) = LoadIconW(hinst, PCWSTR(1 as *const u16)) {
                    let _ = SendMessageTimeoutW(
                        hwnd,
                        WM_SETICON,
                        WPARAM(ICON_SMALL as usize),
                        LPARAM(hicon.0 as isize),
                        SMTO_ABORTIFHUNG,
                        120,
                        None,
                    );
                    let _ = SendMessageTimeoutW(
                        hwnd,
                        WM_SETICON,
                        WPARAM(ICON_BIG as usize),
                        LPARAM(hicon.0 as isize),
                        SMTO_ABORTIFHUNG,
                        120,
                        None,
                    );
                }
            }
        }
    }
    stamped
}

fn is_external_webview_top_level_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    unsafe {
        if !IsWindow(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        if GetAncestor(hwnd, GA_ROOT) != hwnd {
            return false;
        }
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
            return false;
        }
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if (style & WS_CAPTION.0) != 0 {
            return true;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut cls) as usize;
        if n > 0 {
            let name = String::from_utf16_lossy(&cls[..n]);
            if name.starts_with("Chrome_WidgetWin_") {
                return true;
            }
        }
        false
    }
}

unsafe extern "system" fn webview_win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    if event == EVENT_OBJECT_SHOW
        && id_object == OBJID_WINDOW.0
        && id_child == 0
        && is_external_webview_top_level_window(hwnd)
    {
        apply_crbrowser_taskbar_identity(hwnd, true);
    }
}

/// Enumerates visible top-level windows owned by `target_pid` (e.g. our WebView2 browser process
/// DevTools windows) and stamps CrBrowser's taskbar AppUserModelID + icon onto them.
pub fn brand_webview_windows_for_pid(target_pid: u32) -> usize {
    if target_pid == 0 {
        return 0;
    }
    struct Ctx {
        target_pid: u32,
        count: usize,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == ctx.target_pid
            && is_external_webview_top_level_window(hwnd)
            && apply_crbrowser_taskbar_identity(hwnd, true)
        {
            ctx.count += 1;
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        target_pid,
        count: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.count
}

/// Watches `browser_pid` (our WebView2 `BrowserProcessId`) with a lightweight out-of-context
/// `SetWinEventHook(EVENT_OBJECT_SHOW)` so any DevTools or WebView2 native window immediately
/// inherits CrBrowser's taskbar grouping and icon (zero polling, zero DLL injection).
pub fn watch_webview_browser_process(browser_pid: u32) {
    if browser_pid == 0 {
        return;
    }
    let newly_added = WEBVIEW_EVENT_HOOKS.with(|hooks| {
        let mut map = hooks.borrow_mut();
        if map.contains_key(&browser_pid) {
            return false;
        }
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_SHOW,
                None,
                Some(webview_win_event_proc),
                browser_pid,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if !hook.is_invalid() {
            map.insert(browser_pid, hook.0 as isize);
            true
        } else {
            false
        }
    });
    if newly_added {
        let _ = brand_webview_windows_for_pid(browser_pid);
    }
}

pub fn brand_all_watched_webview_windows() -> usize {
    let pids: Vec<u32> = WEBVIEW_EVENT_HOOKS.with(|hooks| hooks.borrow().keys().copied().collect());
    let mut total = 0;
    for pid in pids {
        total += brand_webview_windows_for_pid(pid);
    }
    total
}

pub fn unhook_all_webview_event_hooks() {
    WEBVIEW_EVENT_HOOKS.with(|hooks| {
        for (_, raw) in hooks.borrow_mut().drain() {
            if raw != 0 {
                unsafe {
                    let _ = UnhookWinEvent(HWINEVENTHOOK(raw as *mut std::ffi::c_void));
                }
            }
        }
    });
}

#[cfg(test)]
pub fn read_window_app_user_model_id(hwnd: HWND) -> Option<String> {
    if hwnd.0.is_null() {
        return None;
    }
    unsafe {
        let store = SHGetPropertyStoreForWindow::<_, IPropertyStore>(hwnd).ok()?;
        let pv = store.GetValue(&PKEY_APP_USER_MODEL_ID).ok()?;
        let s = pv.to_string();
        if s.is_empty() { None } else { Some(s) }
    }
}

pub fn clear_all_windows() {
    unhook_all_webview_event_hooks();
    OPEN_WINDOWS.with(|list| {
        list.borrow_mut().clear();
    });
}

pub fn is_left_mouse_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

pub fn is_escape_pressed() -> bool {
    unsafe { (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0 }
}

pub fn send_merge_preview_at(sender: HWND, target: HWND, active: bool, screen_pos: Option<(i32, i32)>) {
    if target.0.is_null() {
        return;
    }
    if let Some(target_app) = find_in_process_window(target) {
        webview::set_merge_preview_at(&target_app, active, screen_pos);
        return;
    }
    unsafe {
        if !IsWindow(target).as_bool() {
            return;
        }
        let json = match screen_pos {
            Some((sx, sy)) => format!(r#"{{"active":{},"sx":{sx},"sy":{sy}}}"#, active),
            None => format!(r#"{{"active":{}}}"#, active),
        };
        let bytes = json.as_bytes();
        let cds = CopyDataStruct {
            dw_data: COPYDATA_MERGE_PREVIEW_MAGIC,
            cb_data: bytes.len() as u32,
            lp_data: bytes.as_ptr() as *const std::ffi::c_void,
        };
        let mut result: usize = 0;
        let _ = SendMessageTimeoutW(
            target,
            WM_COPYDATA,
            WPARAM(sender.0 as usize),
            LPARAM(&cds as *const CopyDataStruct as isize),
            SMTO_ABORTIFHUNG,
            120,
            Some(&mut result),
        );
    }
}

pub fn send_merge_tab(sender: HWND, target: HWND, payload_json: &str) -> bool {
    if target.0.is_null() {
        return false;
    }
    unsafe {
        if !IsWindow(target).as_bool() || !IsWindowVisible(target).as_bool() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(target, Some(&mut pid));
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
        let bytes = payload_json.as_bytes();
        let cds = CopyDataStruct {
            dw_data: COPYDATA_MERGE_TAB_MAGIC,
            cb_data: bytes.len() as u32,
            lp_data: bytes.as_ptr() as *const std::ffi::c_void,
        };
        let mut result: usize = 0;
        let sent = SendMessageTimeoutW(
            target,
            WM_COPYDATA,
            WPARAM(sender.0 as usize),
            LPARAM(&cds as *const CopyDataStruct as isize),
            SMTO_ABORTIFHUNG,
            1500,
            Some(&mut result),
        );
        sent.0 != 0 && result != 0
    }
}

const TIMER_SLEEP_CHECK: usize = 1001;
pub const TIMER_UI_PUSH: usize = 1002;
pub const TIMER_CLOSE_FINISH: usize = 1003;
pub const TIMER_DL_BANNER: usize = 1004;
pub const TIMER_ENV_RETRY: usize = 1005;
pub const TIMER_DL_POLL: usize = 1006;
pub const TIMER_TAB_DRAG: usize = 1007;
pub const TIMER_AUX_IDLE: usize = 1008;
pub const TIMER_DEVTOOLS_BRAND: usize = 1009;
pub const WM_APP_FLUSH_CLOSED: u32 = WM_APP + 1;
pub const WM_APP_ASYNC_EVENT: u32 = WM_APP + 2;
pub const WM_APP_DEFERRED_ACTION: u32 = WM_APP + 4;
// Retained as constants for existing caller signatures (all routed safely via WM_APP_ASYNC_EVENT)
pub const WM_APP_UPDATE_EVENT: u32 = WM_APP_ASYNC_EVENT;
pub const WM_APP_TRANSLATE_RESULT: u32 = WM_APP_ASYNC_EVENT;
pub const WM_APP_TRANSLATE_BATCH_RESULT: u32 = WM_APP_ASYNC_EVENT;
pub const WM_APP_CODE_RUN_RESULT: u32 = WM_APP_ASYNC_EVENT;
pub const WM_APP_SUGGEST_RESULT: u32 = WM_APP_ASYNC_EVENT;
pub const WM_APP_CRX_INSTALL_RESULT: u32 = WM_APP_ASYNC_EVENT;
pub const WM_APP_ADBLOCK_UPDATED: u32 = WM_APP_ASYNC_EVENT;
const SPLIT_DIVIDER_LOGICAL: i32 = 6;
const RESIZE_BORDER_LOGICAL: i32 = 5;

/// Safe in-process async event channel — replaces raw heap pointers in `LPARAM` so external
/// processes cannot trigger arbitrary pointer frees via `PostMessageW`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MemorySample {
    pub host_mb: f64,
    pub webview_mb: f64,
    pub webview_procs: usize,
    pub updated_ms: u64,
}

pub enum AppAsyncEvent {
    Update(crate::updater::UpdateCheckOutcome),
    Translate(crate::extensions::TranslateOutcome),
    TranslateBatch(crate::extensions::BatchTranslateOutcome),
    CodeRun(crate::code_runner::CodeRunOutcome),
    Suggest(crate::extensions::SuggestOutcome),
    CrxInstall(crate::ext_store::CrxInstallOutcome),
    AdblockUpdated(crate::adblock::AdblockUpdateOutcome),
    DirectDownload(crate::updater::DirectDownloadEvent),
    MemoryMeasured(MemorySample),
}

fn async_event_queue() -> &'static Mutex<VecDeque<(isize, AppAsyncEvent)>> {
    static Q: OnceLock<Mutex<VecDeque<(isize, AppAsyncEvent)>>> = OnceLock::new();
    Q.get_or_init(|| Mutex::new(VecDeque::new()))
}

pub fn post_async_event(hwnd: HWND, event: AppAsyncEvent) {
    if hwnd.0.is_null() {
        return;
    }
    let key = hwnd.0 as isize;
    if let Ok(mut q) = async_event_queue().lock() {
        if q.len() < 4096 {
            q.push_back((key, event));
        } else {
            return;
        }
    }
    unsafe {
        if PostMessageW(hwnd, WM_APP_ASYNC_EVENT, WPARAM(0), LPARAM(0)).is_err() {
            if let Ok(mut q) = async_event_queue().lock() {
                q.retain(|(k, _)| *k != key);
            }
        }
    }
}

fn drain_async_events_for_hwnd(hwnd: HWND) -> Vec<AppAsyncEvent> {
    let key = hwnd.0 as isize;
    let mut out = Vec::new();
    if let Ok(mut q) = async_event_queue().lock() {
        let mut keep = VecDeque::with_capacity(q.len());
        while let Some((k, ev)) = q.pop_front() {
            if k == key {
                out.push(ev);
            } else {
                keep.push_back((k, ev));
            }
        }
        *q = keep;
    }
    out
}

fn clear_async_events_for_hwnd(hwnd: HWND) {
    let _ = drain_async_events_for_hwnd(hwnd);
}

/// Actions that enter a Win32 modal loop (file dialogs, MessageBox, HTCAPTION drag) or destroy
/// the main window MUST be deferred out of WebView2 COM callbacks (`WebMessageReceived`,
/// `AcceleratorKeyPressed`, etc.) via `PostMessageW` to prevent COM re-entrancy deadlocks and
/// 0-window zombie processes.
pub enum DeferredAction {
    CloseWindow,
    StartWindowDrag,
    ImportHtmlBookmarks,
    CodeOpenLocalFile {
        tab_id: u64,
    },
    CodeOpenFolder {
        tab_id: u64,
    },
    CodeSaveLocalFile {
        tab_id: u64,
        content: String,
        existing_path: String,
        default_name: String,
        save_as: bool,
    },
    SavePagePdf {
        tab_id: u64,
        suggested_name: String,
    },
    InstallExtensionFolder,
    InstallExtensionCrxFile,
    PickDownloadFolder,
    PromptDownloadSaveAs {
        args: ICoreWebView2DownloadStartingEventArgs,
        deferral: ICoreWebView2Deferral,
        initial_dir: String,
        default_name: String,
    },
}

#[derive(Clone)]
pub struct SavedPlacement {
    pub style: i32,
    pub placement: WINDOWPLACEMENT,
}

pub struct BrowserApp {
    pub hwnd: Cell<HWND>,
    pub popup_hwnd: Cell<HWND>,
    pub submenu_hwnd: Cell<HWND>,
    pub dpi: Cell<u32>,
    pub initial_url: RefCell<Option<String>>,
    pub initial_pos: Cell<Option<(i32, i32)>>,
    pub merge_hover_hwnd: Cell<HWND>,
    pub drag_ghost_hwnd: Cell<HWND>,
    pub dock_overlay_hwnd: Cell<HWND>,
    pub drag_ghost_text: RefCell<(String, String)>,
    pub drag_active_tab: Cell<Option<u64>>,
    pub drag_dock_side: Cell<Option<ActivePane>>,
    pub drag_insert_index: Cell<Option<usize>>,
    pub drag_single_win_offset: Cell<Option<(i32, i32)>>,
    pub env: RefCell<Option<ICoreWebView2Environment>>,
    pub chrome_ctrl: RefCell<Option<ICoreWebView2Controller>>,
    pub chrome_wv: RefCell<Option<ICoreWebView2>>,
    pub vtabs_ctrl: RefCell<Option<ICoreWebView2Controller>>,
    pub vtabs_wv: RefCell<Option<ICoreWebView2>>,
    pub vtabs_creating: Cell<bool>,
    pub sidepanel_ctrl: RefCell<Option<ICoreWebView2Controller>>,
    pub sidepanel_wv: RefCell<Option<ICoreWebView2>>,
    pub sidepanel_creating: Cell<bool>,
    pub sidepanel_closed_ms: Cell<u64>,
    pub popup_ctrl: RefCell<Option<ICoreWebView2Controller>>,
    pub popup_wv: RefCell<Option<ICoreWebView2>>,
    pub submenu_ctrl: RefCell<Option<ICoreWebView2Controller>>,
    pub submenu_wv: RefCell<Option<ICoreWebView2>>,
    pub submenu_creating: Cell<bool>,
    pub submenu_ready: Cell<bool>,
    pub pending_submenu: RefCell<Option<(i32, i32, i32, String)>>,
    pub popup_mem_low: Cell<Option<bool>>,
    pub submenu_mem_low: Cell<Option<bool>>,
    pub sidepanel_mem_low: Cell<Option<bool>>,
    pub vtabs_mem_low: Cell<Option<bool>>,
    pub state: RefCell<BrowserState>,
    pub dragging_split: Cell<bool>,
    pub saved_placement: RefCell<Option<SavedPlacement>>,
    pub popup_no_activate: Cell<bool>,
    pub popup_anchor: Cell<(i32, i32)>,
    pub popup_screen_rect: Cell<(i32, i32, i32, i32)>,
    pub pending_close: RefCell<Vec<(ICoreWebView2Controller, Option<ICoreWebView2>)>>,
    pub pending_deferred: RefCell<VecDeque<DeferredAction>>,
    pub ui_push_pending: Cell<bool>,
    pub ui_last_push_ms: Cell<u64>,
    pub last_chrome_bm_sig: Cell<u64>,
    pub sidepanel_ctx_sig: Cell<u64>,
    pub last_profile_dark_scheme: Cell<Option<bool>>,
    pub allow_native_dl_dialog: Cell<bool>,
    pub confirming_close: Cell<bool>,
    pub closing: Cell<bool>,
    pub close_finished: Cell<bool>,
    pub extensions_synced: Cell<bool>,
    pub env_retry_count: Cell<u8>,
    pub env_recovering: Cell<bool>,
    pub picker_active_tabs: RefCell<std::collections::HashSet<u64>>,
    pub code_allowed_paths: RefCell<std::collections::HashSet<std::path::PathBuf>>,
    pub code_allowed_folders: RefCell<Vec<std::path::PathBuf>>,
}

impl BrowserApp {
    pub fn new(
        incognito: bool,
        profile_id: &str,
        app_mode: bool,
        initial_url: Option<String>,
        initial_pos: Option<(i32, i32)>,
    ) -> Rc<Self> {
        Rc::new(Self {
            hwnd: Cell::new(HWND::default()),
            popup_hwnd: Cell::new(HWND::default()),
            submenu_hwnd: Cell::new(HWND::default()),
            dpi: Cell::new(96),
            initial_url: RefCell::new(initial_url),
            initial_pos: Cell::new(initial_pos),
            merge_hover_hwnd: Cell::new(HWND::default()),
            drag_ghost_hwnd: Cell::new(HWND::default()),
            dock_overlay_hwnd: Cell::new(HWND::default()),
            drag_ghost_text: RefCell::new((String::new(), String::new())),
            drag_active_tab: Cell::new(None),
            drag_dock_side: Cell::new(None),
            drag_insert_index: Cell::new(None),
            drag_single_win_offset: Cell::new(None),
            env: RefCell::new(None),
            chrome_ctrl: RefCell::new(None),
            chrome_wv: RefCell::new(None),
            vtabs_ctrl: RefCell::new(None),
            vtabs_wv: RefCell::new(None),
            vtabs_creating: Cell::new(false),
            sidepanel_ctrl: RefCell::new(None),
            sidepanel_wv: RefCell::new(None),
            sidepanel_creating: Cell::new(false),
            sidepanel_closed_ms: Cell::new(0),
            popup_ctrl: RefCell::new(None),
            popup_wv: RefCell::new(None),
            submenu_ctrl: RefCell::new(None),
            submenu_wv: RefCell::new(None),
            submenu_creating: Cell::new(false),
            submenu_ready: Cell::new(false),
            pending_submenu: RefCell::new(None),
            popup_mem_low: Cell::new(None),
            submenu_mem_low: Cell::new(None),
            sidepanel_mem_low: Cell::new(None),
            vtabs_mem_low: Cell::new(None),
            state: RefCell::new(BrowserState::new(incognito, profile_id, app_mode)),
            dragging_split: Cell::new(false),
            saved_placement: RefCell::new(None),
            popup_no_activate: Cell::new(false),
            popup_anchor: Cell::new((0, 0)),
            popup_screen_rect: Cell::new((0, 0, 0, 0)),
            pending_close: RefCell::new(Vec::new()),
            pending_deferred: RefCell::new(VecDeque::new()),
            ui_push_pending: Cell::new(false),
            ui_last_push_ms: Cell::new(0),
            last_chrome_bm_sig: Cell::new(0),
            sidepanel_ctx_sig: Cell::new(0),
            last_profile_dark_scheme: Cell::new(None),
            allow_native_dl_dialog: Cell::new(false),
            confirming_close: Cell::new(false),
            closing: Cell::new(false),
            close_finished: Cell::new(false),
            extensions_synced: Cell::new(false),
            env_retry_count: Cell::new(0),
            env_recovering: Cell::new(false),
            picker_active_tabs: RefCell::new(std::collections::HashSet::new()),
            code_allowed_paths: RefCell::new(std::collections::HashSet::new()),
            code_allowed_folders: RefCell::new(Vec::new()),
        })
    }

    pub fn post_deferred(&self, action: DeferredAction) {
        let hwnd = self.hwnd.get();
        if hwnd.0.is_null() {
            // Ensure download deferrals are completed cleanly if window is already gone
            if let DeferredAction::PromptDownloadSaveAs { deferral, .. } = action {
                unsafe {
                    let _ = deferral.Complete();
                }
            }
            return;
        }
        self.pending_deferred.borrow_mut().push_back(action);
        let ok = unsafe { PostMessageW(hwnd, WM_APP_DEFERRED_ACTION, WPARAM(0), LPARAM(0)).is_ok() };
        if !ok {
            if let Some(DeferredAction::PromptDownloadSaveAs { deferral, .. }) =
                self.pending_deferred.borrow_mut().pop_back()
            {
                unsafe {
                    let _ = deferral.Complete();
                }
            }
        }
    }

    pub fn defer_close_webview(
        &self,
        ctrl: ICoreWebView2Controller,
        wv: Option<ICoreWebView2>,
    ) {
        unsafe {
            let _ = ctrl.SetIsVisible(false);
            let _ = ctrl.SetBounds(RECT::default());
        }
        self.pending_close.borrow_mut().push((ctrl, wv));
        let hwnd = self.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(hwnd, WM_APP_FLUSH_CLOSED, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn flush_closed_webviews(&self) {
        let items: Vec<_> = self.pending_close.borrow_mut().drain(..).collect();
        for (ctrl, wv) in items {
            unsafe {
                let _ = ctrl.Close();
            }
            drop(wv);
            drop(ctrl);
        }
    }

    pub fn scale(&self, logical: i32) -> i32 {
        ((logical as f64) * (self.dpi.get() as f64) / 96.0).round() as i32
    }

    pub fn chrome_top_inset(&self) -> i32 {
        let st = self.state.borrow();
        if st.fullscreen || st.maximized {
            0
        } else {
            // 4px top frame margin so native Windows top-edge resize works seamlessly
            self.scale(4)
        }
    }

    pub fn border_inset(&self) -> i32 {
        let st = self.state.borrow();
        if st.fullscreen || st.maximized {
            0
        } else {
            // 4px left/right/bottom frame margin so WebView2 never swallows border resize grabs
            self.scale(4)
        }
    }

    pub fn side_panel_rect(&self) -> Option<RECT> {
        let hwnd = self.hwnd.get();
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let top_inset = self.chrome_top_inset();
        let side_inset = self.border_inset();
        let (chrome_h_l, vtabs_w_l, sp_w_l) = {
            let st = self.state.borrow();
            (
                st.chrome_height_logical(),
                st.vertical_tabs_width_logical(),
                st.side_panel_width_logical(),
            )
        };
        if sp_w_l <= 0 {
            return None;
        }
        let chrome_h = self.scale(chrome_h_l);
        let vtabs_w = self.scale(vtabs_w_l);
        let avail_w = (rc.right - side_inset) - (side_inset + vtabs_w);
        let min_content_w = self.scale(240);
        if avail_w <= min_content_w + self.scale(180) {
            // Narrow window: cap side panel to ~42% of available width
            let sp_w = ((avail_w as f32) * 0.42).round() as i32;
            if sp_w < self.scale(180) {
                return None;
            }
            let right = (rc.right - side_inset).max(side_inset);
            let left = (right - sp_w).max(side_inset + vtabs_w);
            return Some(RECT {
                left,
                top: top_inset + chrome_h,
                right,
                bottom: (rc.bottom - side_inset).max(top_inset + chrome_h),
            });
        }
        let sp_w = self.scale(sp_w_l).min(avail_w - min_content_w);
        let right = (rc.right - side_inset).max(side_inset);
        let left = (right - sp_w).max(side_inset + vtabs_w);
        Some(RECT {
            left,
            top: top_inset + chrome_h,
            right,
            bottom: (rc.bottom - side_inset).max(top_inset + chrome_h),
        })
    }

    pub fn content_rect(&self) -> RECT {
        let hwnd = self.hwnd.get();
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let top_inset = self.chrome_top_inset();
        let side_inset = self.border_inset();
        let (chrome_h_l, vtabs_w_l) = {
            let st = self.state.borrow();
            (st.chrome_height_logical(), st.vertical_tabs_width_logical())
        };
        let chrome_h = self.scale(chrome_h_l);
        let vtabs_w = self.scale(vtabs_w_l);
        let right_edge = match self.side_panel_rect() {
            Some(sp) => sp.left,
            None => (rc.right - side_inset).max(side_inset),
        };
        let left_edge = (side_inset + vtabs_w).min(right_edge);
        RECT {
            left: left_edge,
            top: top_inset + chrome_h,
            right: right_edge,
            bottom: (rc.bottom - side_inset).max(top_inset + chrome_h),
        }
    }

    pub fn split_divider_rect(&self) -> Option<RECT> {
        let (split_active, ratio) = {
            let st = self.state.borrow();
            (st.right_tab_id.is_some(), st.split_ratio)
        };
        if !split_active {
            return None;
        }
        let cr = self.content_rect();
        let w = (cr.right - cr.left).max(1);
        let div_w = self.scale(SPLIT_DIVIDER_LOGICAL).max(4);
        let center_x = cr.left + ((w as f32) * ratio).round() as i32;
        let max_left = (cr.right - div_w).max(cr.left);
        let left = if w >= 160 + div_w {
            let min_x = cr.left + 80;
            let max_x = (cr.right - 80 - div_w).max(min_x);
            (center_x - div_w / 2).clamp(min_x, max_x)
        } else {
            (center_x - div_w / 2).clamp(cr.left, max_left)
        };
        Some(RECT {
            left,
            top: cr.top,
            right: left + div_w,
            bottom: cr.bottom,
        })
    }

    pub fn layout_webviews(&self) {
        let hwnd = self.hwnd.get();
        if hwnd.0.is_null() {
            return;
        }
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut rc);
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w <= 0 || h <= 0 {
            // Even while minimized, ensure inactive tab controllers stay hidden so newly
            // created background controllers cannot leak visibility on restore.
            let inactive_ctrls: Vec<ICoreWebView2Controller> = {
                let st = self.state.borrow();
                st.tabs
                    .iter()
                    .filter(|t| Some(t.id) != st.left_tab_id && Some(t.id) != st.right_tab_id)
                    .filter_map(|t| t.controller.clone())
                    .collect()
            };
            for ctrl in inactive_ctrls {
                unsafe {
                    let _ = ctrl.SetIsVisible(false);
                }
            }
            crate::webview::sync_tabs_memory_target_level(self, true);
            crate::webview::sync_aux_memory_target_level(self, true);
            return;
        }

        let top_inset = self.chrome_top_inset();
        let side_inset = self.border_inset();
        let chrome_h = self.scale(self.state.borrow().chrome_height_logical());

        // Layout Chrome Shell WebView
        let chrome_ctrl_opt = self.chrome_ctrl.borrow().clone();
        if let Some(ctrl) = chrome_ctrl_opt {
            let visible = chrome_h > 0;
            let bounds = RECT {
                left: side_inset,
                top: top_inset,
                right: (w - side_inset).max(side_inset),
                bottom: top_inset + chrome_h,
            };
            unsafe {
                let _ = ctrl.SetIsVisible(visible);
                if visible {
                    let _ = ctrl.SetBounds(bounds);
                }
            }
        }

        // Layout Left Vertical Tabs Sidebar WebView (when enabled)
        let vtabs_w = self.scale(self.state.borrow().vertical_tabs_width_logical());
        let vtabs_ctrl_opt = self.vtabs_ctrl.borrow().clone();
        if let Some(ctrl) = vtabs_ctrl_opt {
            let visible = vtabs_w > 0;
            let bounds = RECT {
                left: side_inset,
                top: top_inset + chrome_h,
                right: (side_inset + vtabs_w).min((w - side_inset).max(side_inset)),
                bottom: (h - side_inset).max(top_inset + chrome_h),
            };
            unsafe {
                let _ = ctrl.SetIsVisible(visible);
                if visible {
                    let _ = ctrl.SetBounds(bounds);
                }
            }
        }

        // Layout Right Docked Side Panel WebView (when open)
        let sp_rect = self.side_panel_rect();
        let sp_ctrl_opt = self.sidepanel_ctrl.borrow().clone();
        if let Some(ctrl) = sp_ctrl_opt {
            unsafe {
                if let Some(bounds) = sp_rect {
                    let _ = ctrl.SetBounds(bounds);
                    let _ = ctrl.SetIsVisible(true);
                } else {
                    let _ = ctrl.SetIsVisible(false);
                }
            }
        }

        // Layout Content WebViews (single or split view)
        let cr = self.content_rect();
        let div_rect = self.split_divider_rect();

        let (left_id, right_id, tab_ctrls): (
            Option<u64>,
            Option<u64>,
            Vec<(u64, ICoreWebView2Controller)>,
        ) = {
            let st = self.state.borrow();
            let list = st
                .tabs
                .iter()
                .filter_map(|t| t.controller.clone().map(|c| (t.id, c)))
                .collect();
            (st.left_tab_id, st.right_tab_id, list)
        };

        // Reserve 2px top accent strip above split panes so active pane indicator is clearly visible
        let split_top_pad = if div_rect.is_some() { self.scale(2).max(2) } else { 0 };
        let pane_top = (cr.top + split_top_pad).min(cr.bottom);

        let left_bounds = if let Some(div) = div_rect {
            RECT {
                left: cr.left,
                top: pane_top,
                right: div.left.max(cr.left),
                bottom: cr.bottom,
            }
        } else {
            cr
        };

        let right_bounds = div_rect.map(|div| RECT {
            left: div.right.min(cr.right),
            top: pane_top,
            right: cr.right,
            bottom: cr.bottom,
        });

        // Pass 1: Always hide every non-visible tab controller FIRST so no background or
        // collapsed split-pane WebView can remain visible or Z-ordered over active tabs.
        for (tab_id, ctrl) in &tab_ctrls {
            let is_left = Some(*tab_id) == left_id;
            let is_right = Some(*tab_id) == right_id && right_bounds.is_some();
            if !is_left && !is_right {
                unsafe {
                    let _ = ctrl.SetIsVisible(false);
                }
            }
        }

        // Pass 2: Size and show only the active left (and optional right split) controller(s).
        for (tab_id, ctrl) in &tab_ctrls {
            unsafe {
                if Some(*tab_id) == left_id {
                    let _ = ctrl.SetBounds(left_bounds);
                    let _ = ctrl.SetIsVisible(true);
                } else if Some(*tab_id) == right_id {
                    if let Some(rb) = right_bounds {
                        let _ = ctrl.SetBounds(rb);
                        let _ = ctrl.SetIsVisible(true);
                    }
                }
            }
        }

        crate::webview::sync_tabs_memory_target_level(self, false);
        crate::webview::sync_aux_memory_target_level(self, false);

        unsafe {
            let _ = InvalidateRect(hwnd, None, false);
        }
    }

    pub fn update_window_title(&self) {
        let title = {
            let st = self.state.borrow();
            let prefix = if st.always_on_top { "[항상 위] " } else { "" };
            let prof = if !st.storage.incognito && st.storage.profile_id != "default" {
                format!(" [{}]", st.storage.profile_name)
            } else {
                String::new()
            };
            let suffix = if st.storage.incognito {
                " - CrBrowser (시크릿)".to_string()
            } else {
                format!(" - CrBrowser{prof}")
            };
            match st.focused_tab() {
                Some(t) if !t.title.is_empty() => format!("{prefix}{}{suffix}", t.title),
                _ => format!(
                    "{prefix}CrBrowser{}{prof}",
                    if st.storage.incognito { " (시크릿)" } else { "" }
                ),
            }
        };
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = SetWindowTextW(self.hwnd.get(), PCWSTR(wide.as_ptr()));
        }
    }

    pub fn start_window_drag(&self) {
        self.hide_popup();
        unsafe {
            let _ = ReleaseCapture();
            SendMessageW(
                self.hwnd.get(),
                WM_NCLBUTTONDOWN,
                WPARAM(2), // HTCAPTION
                LPARAM(0),
            );
        }
    }

    pub fn minimize(&self) {
        self.hide_popup();
        unsafe {
            let _ = ShowWindow(self.hwnd.get(), SW_MINIMIZE);
        }
    }

    pub fn toggle_maximize(&self) {
        self.hide_popup();
        let hwnd = self.hwnd.get();
        unsafe {
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            }
        }
    }

    pub fn toggle_always_on_top(&self) {
        let on_top = {
            let mut st = self.state.borrow_mut();
            st.always_on_top = !st.always_on_top;
            let msg = if st.always_on_top {
                "창 항상 위 켜짐 (Alt+T)"
            } else {
                "창 항상 위 꺼짐"
            };
            st.set_toast(msg, "info");
            st.always_on_top
        };
        unsafe {
            let _ = SetWindowPos(
                self.hwnd.get(),
                if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST },
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        self.update_window_title();
        webview::push_ui_state(self);
    }

    pub fn toggle_fullscreen(&self) {
        self.hide_popup();
        let hwnd = self.hwnd.get();
        let enter_fs = {
            let mut st = self.state.borrow_mut();
            st.fullscreen = !st.fullscreen;
            if !st.fullscreen {
                st.html5_fullscreen = false;
                st.set_toast("전체 화면 종료됨", "info");
            }
            st.fullscreen
        };

        unsafe {
            if enter_fs {
                let style = GetWindowLongW(hwnd, GWL_STYLE);
                let mut wp = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let _ = GetWindowPlacement(hwnd, &mut wp);
                *self.saved_placement.borrow_mut() = Some(SavedPlacement {
                    style,
                    placement: wp,
                });

                let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let _ = GetMonitorInfoW(mon, &mut mi);
                let r = mi.rcMonitor;

                let strip_mask = (WS_OVERLAPPEDWINDOW.0
                    | windows::Win32::UI::WindowsAndMessaging::WS_MAXIMIZE.0) as i32;
                SetWindowLongW(hwnd, GWL_STYLE, style & !strip_mask);
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_FRAMECHANGED,
                );
            } else {
                let saved_opt = self.saved_placement.borrow_mut().take();
                if let Some(saved) = saved_opt {
                    SetWindowLongW(hwnd, GWL_STYLE, saved.style);
                    let _ = SetWindowPlacement(hwnd, &saved.placement);
                    let _ = SetWindowPos(
                        hwnd,
                        HWND::default(),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                    );
                }
                self.state.borrow_mut().maximized = IsZoomed(hwnd).as_bool();
            }
        }
        self.layout_webviews();
        webview::push_ui_state(self);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show_popup(
        &self,
        kind: PopupKind,
        logical_x: i32,
        logical_y: i32,
        logical_w: i32,
        logical_h: i32,
        no_activate: bool,
        payload_json: &str,
    ) {
        let popup_hwnd = self.popup_hwnd.get();
        if popup_hwnd.0.is_null() {
            return;
        }
        let main_hwnd = self.hwnd.get();

        // Convert client-relative logical coords to screen physical coords
        let mut client_origin = POINT { x: 0, y: 0 };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(main_hwnd, &mut client_origin);
        }

        let top_inset = self.chrome_top_inset();
        let side_inset = self.border_inset();
        let px = client_origin.x + side_inset + self.scale(logical_x);
        let py = client_origin.y + top_inset + self.scale(logical_y);
        let pw = self.scale(logical_w).max(120);
        let ph = self.scale(logical_h).max(40);

        // Clamp within current monitor work area so popup never clips off-screen
        let mon = unsafe { MonitorFromWindow(main_hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let _ = GetMonitorInfoW(mon, &mut mi);
        }
        let work = mi.rcWork;
        let pw = pw.min((work.right - work.left - 16).max(160));
        let ph = ph.min((work.bottom - work.top - 16).max(120));
        let final_x = px.clamp(work.left + 4, (work.right - pw - 4).max(work.left + 4));
        let final_y = py.clamp(work.top + 4, (work.bottom - ph - 4).max(work.top + 4));

        self.hide_submenu();
        self.state.borrow_mut().popup_kind = kind;
        self.popup_no_activate.set(no_activate);
        self.popup_anchor.set((logical_x, logical_y));
        self.popup_screen_rect
            .set((final_x, final_y, final_x + pw, final_y + ph));

        let popup_wv_opt = self.popup_wv.borrow().clone();
        if let Some(wv) = popup_wv_opt {
            crate::webview::set_webview_memory_low(&wv, &self.popup_mem_low, false);
            let wide: Vec<u16> = payload_json
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(wide.as_ptr()));
            }
        }

        let popup_ctrl_opt = self.popup_ctrl.borrow().clone();
        if let Some(ctrl) = popup_ctrl_opt.as_ref() {
            unsafe {
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: pw,
                    bottom: ph,
                });
                let _ = ctrl.SetIsVisible(true);
            }
        }

        unsafe {
            let flags = if no_activate {
                SWP_NOACTIVATE
            } else {
                windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(0)
            };
            let _ = SetWindowPos(popup_hwnd, HWND_TOP, final_x, final_y, pw, ph, flags);
            let _ = ShowWindow(
                popup_hwnd,
                if no_activate { SW_SHOWNOACTIVATE } else { SW_SHOW },
            );
        }
        if let Some(ctrl) = popup_ctrl_opt {
            unsafe {
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
        }
    }

    /// Smoothly resizes the currently open floating popup without stealing focus or re-showing
    /// when its content height changes (e.g. download cards added/completed).
    pub fn resize_popup_if_needed(&self, logical_w: i32, logical_h: i32) {
        let popup_hwnd = self.popup_hwnd.get();
        if popup_hwnd.0.is_null() {
            return;
        }
        let (cur_l, cur_t, cur_r, cur_b) = self.popup_screen_rect.get();
        if cur_r <= cur_l {
            return;
        }
        let main_hwnd = self.hwnd.get();
        let mon = unsafe { MonitorFromWindow(main_hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let _ = GetMonitorInfoW(mon, &mut mi);
        }
        let work = mi.rcWork;
        let pw = self
            .scale(logical_w)
            .max(120)
            .min((work.right - work.left - 16).max(160));
        let ph = self
            .scale(logical_h)
            .max(40)
            .min((work.bottom - work.top - 16).max(120));
        let final_x = cur_l.clamp(work.left + 4, (work.right - pw - 4).max(work.left + 4));
        let final_y = cur_t.clamp(work.top + 4, (work.bottom - ph - 4).max(work.top + 4));
        if final_x == cur_l && final_y == cur_t && (cur_r - cur_l) == pw && (cur_b - cur_t) == ph {
            return;
        }
        self.popup_screen_rect
            .set((final_x, final_y, final_x + pw, final_y + ph));
        if let Some(ctrl) = self.popup_ctrl.borrow().clone() {
            unsafe {
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: pw,
                    bottom: ph,
                });
            }
        }
        unsafe {
            let _ = SetWindowPos(
                popup_hwnd,
                HWND_TOP,
                final_x,
                final_y,
                pw,
                ph,
                SWP_NOACTIVATE,
            );
        }
        if let Some(ctrl) = self.popup_ctrl.borrow().clone() {
            unsafe {
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
        }
    }

    /// Shows the dedicated floating hover submenu window right next to the 3-dot Main Menu
    /// without moving or resizing `popup_hwnd` (zero flicker, zero cursor coordinate shift).
    /// Lazily initializes `submenu_wv` on first hover and flushes the queued payload on DOMContentLoaded.
    pub fn show_submenu(
        self: &Rc<Self>,
        logical_w: i32,
        logical_h: i32,
        row_offset_y: i32,
        payload_json: &str,
    ) {
        if self.state.borrow().popup_kind != PopupKind::MainMenu {
            return;
        }
        let submenu_hwnd = self.submenu_hwnd.get();
        if submenu_hwnd.0.is_null() {
            return;
        }
        let sub_wv_opt = self.submenu_wv.borrow().clone();
        if sub_wv_opt.is_none() || !self.submenu_ready.get() {
            *self.pending_submenu.borrow_mut() =
                Some((logical_w, logical_h, row_offset_y, payload_json.to_string()));
            crate::webview::ensure_submenu_webview(self);
            return;
        }
        self.pending_submenu.borrow_mut().take();
        let (pop_l, pop_t, pop_r, pop_b) = self.popup_screen_rect.get();
        if pop_r <= pop_l {
            return;
        }

        let main_hwnd = self.hwnd.get();
        let mon = unsafe { MonitorFromWindow(main_hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let _ = GetMonitorInfoW(mon, &mut mi);
        }
        let work = mi.rcWork;
        let max_w = (work.right - work.left - 16).max(160);
        let max_h = (work.bottom - work.top - 16).max(120);

        let sw = self.scale(logical_w).max(160).min(max_w);
        let sh = self.scale(logical_h).max(60).min(max_h);
        let gap = self.scale(4);

        // Prefer opening to the left of the 3-dot menu; flip right only if monitor left edge blocks it
        let left_x = pop_l - sw - gap;
        let final_x = if left_x >= work.left + 4 {
            left_x
        } else {
            (pop_r + gap).clamp(work.left + 4, (work.right - sw - 4).max(work.left + 4))
        };

        // Align neatly beside the hovered row while guaranteeing the card never clips off-screen
        let desired_y = pop_t + self.scale(row_offset_y) - self.scale(34);
        let work_max_y = (work.bottom - sh - 4).max(work.top + 4);
        let min_y = pop_t.max(work.top + 4).min(work_max_y);
        let max_y = (pop_b - sh).min(work_max_y).max(min_y);
        let final_y = desired_y.clamp(min_y, max_y);

        if let Some(wv) = sub_wv_opt {
            crate::webview::set_webview_memory_low(&wv, &self.submenu_mem_low, false);
            let wide: Vec<u16> = payload_json
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(wide.as_ptr()));
            }
        }

        let sub_ctrl_opt = self.submenu_ctrl.borrow().clone();
        if let Some(ctrl) = sub_ctrl_opt.as_ref() {
            unsafe {
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: sw,
                    bottom: sh,
                });
                let _ = ctrl.SetIsVisible(true);
            }
        }

        unsafe {
            let _ = SetWindowPos(
                submenu_hwnd,
                HWND_TOP,
                final_x,
                final_y,
                sw,
                sh,
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(submenu_hwnd, SW_SHOWNOACTIVATE);
        }
        if let Some(ctrl) = sub_ctrl_opt {
            unsafe {
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
        }
    }

    pub fn hide_submenu(&self) {
        self.pending_submenu.borrow_mut().take();
        let submenu_hwnd = self.submenu_hwnd.get();
        if !submenu_hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(submenu_hwnd, SW_HIDE);
            }
        }
        let sub_ctrl_opt = self.submenu_ctrl.borrow().clone();
        if let Some(ctrl) = sub_ctrl_opt {
            unsafe {
                let _ = ctrl.SetIsVisible(false);
            }
        }
        if let Some(wv) = self.submenu_wv.borrow().clone() {
            crate::webview::set_webview_memory_low(&wv, &self.submenu_mem_low, true);
        }
    }

    pub fn hide_popup(&self) {
        self.hide_submenu();
        let main_hwnd = self.hwnd.get();
        if !main_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(main_hwnd, TIMER_DL_BANNER);
            }
        }
        let had = {
            let mut st = self.state.borrow_mut();
            let prev = st.popup_kind != PopupKind::None;
            st.popup_kind = PopupKind::None;
            st.omnibox_urls.clear();
            st.omnibox_selected = None;
            prev
        };
        if !had {
            return;
        }
        let popup_hwnd = self.popup_hwnd.get();
        if !popup_hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(popup_hwnd, SW_HIDE);
            }
        }
        let popup_ctrl_opt = self.popup_ctrl.borrow().clone();
        if let Some(ctrl) = popup_ctrl_opt {
            unsafe {
                let _ = ctrl.SetIsVisible(false);
            }
        }
        if let Some(wv) = self.popup_wv.borrow().clone() {
            crate::webview::set_webview_memory_low(&wv, &self.popup_mem_low, true);
        }
    }

    pub fn theme_colors(&self) -> (COLORREF, COLORREF, COLORREF, bool) {
        let (theme, accent_hex) = {
            let st = self.state.borrow();
            (
                st.storage.settings.theme.clone(),
                st.storage.settings.accent_color.clone(),
            )
        };
        let accent = parse_hex_colorref(&accent_hex).unwrap_or(COLORREF(0x00FF8C4F));
        match theme.as_str() {
            "light" => (
                COLORREF(0x00F9F4F1), // #f1f4f9 (BGR)
                COLORREF(0x00E5DAD4), // #d4dae5 (BGR)
                accent,
                false,
            ),
            "midnight" => (
                COLORREF(0x00140F0D), // #0d0f14 (BGR)
                COLORREF(0x002B221D), // #1d222b (BGR)
                accent,
                true,
            ),
            _ => (
                COLORREF(0x001E1918), // #18191e (BGR)
                COLORREF(0x00332D2B), // #2b2d33 (BGR)
                accent,
                true,
            ),
        }
    }

    pub fn apply_window_theme(&self) {
        let (_, _, _, is_dark) = self.theme_colors();
        let dark = BOOL(if is_dark { 1 } else { 0 });
        for h in [self.hwnd.get(), self.popup_hwnd.get(), self.submenu_hwnd.get()] {
            if !h.0.is_null() {
                unsafe {
                    let _ = DwmSetWindowAttribute(
                        h,
                        DWMWA_USE_IMMERSIVE_DARK_MODE,
                        &dark as *const _ as *const _,
                        std::mem::size_of::<BOOL>() as u32,
                    );
                    let _ = InvalidateRect(h, None, false);
                }
            }
        }
    }

    pub fn save_window_bounds(&self) {
        if self.state.borrow().app_mode {
            return;
        }
        let hwnd = self.hwnd.get();
        if hwnd.0.is_null() {
            return;
        }
        let is_fs = self.state.borrow().fullscreen;
        if is_fs {
            self.state.borrow().storage.save_settings();
            return;
        }
        unsafe {
            let maximized = IsZoomed(hwnd).as_bool();
            let rect_opt = if !maximized && !IsIconic(hwnd).as_bool() {
                let mut r = RECT::default();
                if GetWindowRect(hwnd, &mut r).is_ok() {
                    Some(r)
                } else {
                    None
                }
            } else {
                let mut wp = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                if GetWindowPlacement(hwnd, &mut wp).is_ok() {
                    // Convert workspace coordinates from rcNormalPosition back to screen coordinates
                    let mut r = wp.rcNormalPosition;
                    let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(mon, &mut mi).as_bool() {
                        let dx = mi.rcWork.left - mi.rcMonitor.left;
                        let dy = mi.rcWork.top - mi.rcMonitor.top;
                        r.left += dx;
                        r.right += dx;
                        r.top += dy;
                        r.bottom += dy;
                    }
                    Some(r)
                } else {
                    None
                }
            };
            if let Some(r) = rect_opt {
                let w = (r.right - r.left).max(520);
                let h = (r.bottom - r.top).max(380);
                let bounds = WindowBounds {
                    x: r.left,
                    y: r.top,
                    width: w,
                    height: h,
                    maximized,
                };
                let mut st = self.state.borrow_mut();
                st.storage.settings.window_bounds = Some(bounds);
                st.storage.save_settings();
            }
        }
    }

    pub fn client_logical_size(&self) -> (i32, i32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd.get(), &mut rc);
        }
        let dpi = self.dpi.get().max(96) as i32;
        let w = ((rc.right - rc.left) * 96) / dpi;
        let h = ((rc.bottom - rc.top) * 96) / dpi;
        (w.max(320), h.max(240))
    }

    pub fn spawn_new_window(&self, incognito: bool, url: Option<&str>) {
        self.spawn_new_window_at(incognito, url, None);
    }

    pub fn spawn_new_window_at(
        &self,
        incognito: bool,
        url: Option<&str>,
        pos: Option<(i32, i32)>,
    ) {
        let prof = self.state.borrow().storage.profile_id.clone();
        self.spawn_profile_window_at(&prof, incognito, url, pos);
    }

    pub fn spawn_profile_window(&self, profile_id: &str, incognito: bool, url: Option<&str>) {
        self.spawn_profile_window_at(profile_id, incognito, url, None);
    }

    pub fn spawn_profile_window_at(
        &self,
        profile_id: &str,
        incognito: bool,
        url: Option<&str>,
        pos: Option<(i32, i32)>,
    ) {
        if let Ok(exe) = std::env::current_exe() {
            let mut cmd = std::process::Command::new(exe);
            if incognito {
                cmd.arg("--incognito");
            } else {
                cmd.arg("--new-window");
            }
            if !profile_id.is_empty() && profile_id != "default" {
                cmd.arg("--profile").arg(profile_id);
            }
            if let Some((x, y)) = pos {
                cmd.arg("--window-pos").arg(format!("{x},{y}"));
            }
            if let Some(u) = url {
                if !u.is_empty() {
                    cmd.arg("--").arg(u);
                }
            }
            let _ = cmd.spawn();
        }
    }

    pub fn spawn_app_window(&self, url: &str) {
        if url.trim().is_empty() {
            return;
        }
        if let Ok(exe) = std::env::current_exe() {
            let prof = self.state.borrow().storage.profile_id.clone();
            let mut cmd = std::process::Command::new(exe);
            if !prof.is_empty() && prof != "default" {
                cmd.arg("--profile").arg(&prof);
            }
            cmd.arg(format!("--app={}", url.trim()));
            let _ = cmd.spawn();
        }
    }

    pub fn create_desktop_app_shortcut(&self, title: &str, url: &str) -> Result<String, String> {
        use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows_core::Interface;

        let trimmed_url = url.trim();
        if !is_http_or_https_url(trimmed_url) {
            return Err("HTTP 또는 HTTPS 웹 페이지만 앱 바로가기로 만들 수 있습니다".to_string());
        }

        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.to_string_lossy().to_string();

        // Use SHGetKnownFolderPath so OneDrive/redirected Desktop folders work properly
        let desktop: std::path::PathBuf = unsafe {
            SHGetKnownFolderPath(&FOLDERID_Desktop, KNOWN_FOLDER_FLAG(0), None)
                .ok()
                .and_then(|pwstr| {
                    let s = pwstr.to_string().ok();
                    CoTaskMemFree(Some(pwstr.0 as *const std::ffi::c_void));
                    s.filter(|p| !p.is_empty()).map(std::path::PathBuf::from)
                })
        }
        .or_else(|| {
            std::env::var("USERPROFILE")
                .ok()
                .map(|p| std::path::PathBuf::from(p).join("Desktop"))
        })
        .ok_or_else(|| "바탕화면 경로를 찾을 수 없습니다".to_string())?;
        let _ = std::fs::create_dir_all(&desktop);

        let raw_name = if title.trim().is_empty() {
            crate::adblock::extract_host(trimmed_url).unwrap_or_else(|| "CrBrowser App".to_string())
        } else {
            title.trim().to_string()
        };
        let sanitized: String = raw_name
            .chars()
            .filter(|c| {
                !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()
            })
            .take(56)
            .collect::<String>()
            .trim_matches(|c| c == ' ' || c == '.')
            .to_string();
        let safe_name = if sanitized.is_empty() || is_windows_reserved_name(&sanitized) {
            "CrBrowser App".to_string()
        } else {
            sanitized
        };
        let lnk_path = desktop.join(format!("{safe_name}.lnk"));

        let prof = crate::storage::sanitize_profile_id(&self.state.borrow().storage.profile_id);
        let escaped_url: String = trimmed_url
            .chars()
            .filter(|c| !matches!(c, '"' | '\r' | '\n' | '\0'))
            .collect::<String>()
            .trim_end_matches('\\')
            .to_string();
        let args = if !prof.is_empty() && prof != "default" {
            format!("--profile \"{prof}\" --app=\"{escaped_url}\"")
        } else {
            format!("--app=\"{escaped_url}\"")
        };

        let exe_w: Vec<u16> = exe_str.encode_utf16().chain(std::iter::once(0)).collect();
        let args_w: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
        let desc_w: Vec<u16> = format!("{safe_name} (CrBrowser 앱)")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let lnk_w: Vec<u16> = lnk_path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("IShellLink 생성 실패: {e}"))?;
            link.SetPath(PCWSTR(exe_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetArguments(PCWSTR(args_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetDescription(PCWSTR(desc_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetIconLocation(PCWSTR(exe_w.as_ptr()), 0)
                .map_err(|e| e.to_string())?;
            let pf: IPersistFile = link.cast().map_err(|e| e.to_string())?;
            pf.Save(PCWSTR(lnk_w.as_ptr()), true)
                .map_err(|e| format!("바로가기 저장 실패: {e}"))?;
        }
        Ok(format!("{safe_name}.lnk"))
    }

    pub fn open_path_in_shell(&self, path: &str, reveal_folder: bool) -> bool {
        if path.is_empty() || path.contains('\0') {
            return false;
        }
        if reveal_folder {
            // PIDL-based SHOpenFolderAndSelectItems avoids explorer.exe command-line injection
            let p_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let pidl = ILCreateFromPathW(PCWSTR(p_w.as_ptr()));
                if !pidl.is_null() {
                    let ok = SHOpenFolderAndSelectItems(pidl, None, 0).is_ok();
                    ILFree(Some(pidl));
                    if ok {
                        return true;
                    }
                }
            }
            // Fallback: open parent directory safely without interpolating quotes into explorer.exe
            if let Some(parent) = std::path::Path::new(path).parent() {
                if parent.is_dir() {
                    let par_w: Vec<u16> = parent
                        .to_string_lossy()
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    let h = unsafe {
                        ShellExecuteW(
                            self.hwnd.get(),
                            w!("open"),
                            PCWSTR(par_w.as_ptr()),
                            PCWSTR::null(),
                            PCWSTR::null(),
                            SW_SHOW,
                        )
                    };
                    return (h.0 as isize) > 32;
                }
            }
            false
        } else {
            let p_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let h = unsafe {
                ShellExecuteW(
                    self.hwnd.get(),
                    w!("open"),
                    PCWSTR(p_w.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOW,
                )
            };
            (h.0 as isize) > 32
        }
    }

    pub fn trim_process_memory(&self) {
        unsafe {
            let _ = K32EmptyWorkingSet(GetCurrentProcess());
        }
    }

    pub fn start_tab_drag_timer(&self) {
        let hwnd = self.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = SetTimer(hwnd, TIMER_TAB_DRAG, 16, None);
            }
        }
    }

    pub fn stop_tab_drag_timer(&self) {
        let hwnd = self.hwnd.get();
        if !hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(hwnd, TIMER_TAB_DRAG);
            }
        }
    }

    /// Returns the screen-space bounding rectangle of this window's content area
    /// (below chrome topbar and to the right of any vertical tab sidebar).
    pub fn content_screen_rect(&self) -> Option<RECT> {
        let hwnd = self.hwnd.get();
        if hwnd.0.is_null() {
            return None;
        }
        let mut wr = RECT::default();
        let mut cr = RECT::default();
        unsafe {
            if GetWindowRect(hwnd, &mut wr).is_err() || GetClientRect(hwnd, &mut cr).is_err() {
                return None;
            }
        }
        let (top_px, left_px) = {
            let st = self.state.borrow();
            (
                self.scale(st.chrome_height_logical()),
                self.scale(st.vertical_tabs_width_logical()),
            )
        };
        // Map client (left_px, top_px) to screen coordinates cleanly
        let mut origin = POINT {
            x: left_px,
            y: top_px,
        };
        let mut br = POINT {
            x: cr.right,
            y: cr.bottom,
        };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut origin);
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut br);
        }
        if br.x <= origin.x || br.y <= origin.y {
            return None;
        }
        Some(RECT {
            left: origin.x,
            top: origin.y,
            right: br.x,
            bottom: br.y,
        })
    }

    pub fn show_drag_ghost(self: &Rc<Self>, screen_x: i32, screen_y: i32, title: &str, subtitle: &str) {
        let changed = {
            let mut txt = self.drag_ghost_text.borrow_mut();
            if txt.0 != title || txt.1 != subtitle {
                txt.0 = title.to_string();
                txt.1 = subtitle.to_string();
                true
            } else {
                false
            }
        };
        let w = self.scale(252);
        let h = self.scale(56);
        let x = screen_x + self.scale(14);
        let y = screen_y + self.scale(14);

        let mut ghwnd = self.drag_ghost_hwnd.get();
        if ghwnd.0.is_null() || !unsafe { IsWindow(ghwnd).as_bool() } {
            let Ok(hinstance) = (unsafe { GetModuleHandleW(None) }) else {
                return;
            };
            let raw_ptr = Rc::into_raw(Rc::clone(self));
            let created = unsafe {
                CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOPMOST
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOOLWINDOW,
                    w!("CBrowserDragGhost"),
                    w!(""),
                    WS_POPUP,
                    x,
                    y,
                    w,
                    h,
                    self.hwnd.get(),
                    None,
                    hinstance,
                    Some(raw_ptr as *const std::ffi::c_void),
                )
            };
            match created {
                Ok(h) => {
                    unsafe {
                        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 236, LWA_ALPHA);
                        let corner = DWMWCP_ROUND;
                        let _ = DwmSetWindowAttribute(
                            h,
                            DWMWA_WINDOW_CORNER_PREFERENCE,
                            &corner as *const _ as *const std::ffi::c_void,
                            std::mem::size_of_val(&corner) as u32,
                        );
                    }
                    self.drag_ghost_hwnd.set(h);
                    ghwnd = h;
                }
                Err(_) => {
                    unsafe {
                        drop(Rc::from_raw(raw_ptr));
                    }
                    return;
                }
            }
        }
        unsafe {
            let _ = SetWindowPos(
                ghwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE,
            );
            if !IsWindowVisible(ghwnd).as_bool() {
                let _ = ShowWindow(ghwnd, SW_SHOWNOACTIVATE);
                let _ = InvalidateRect(ghwnd, None, true);
            } else if changed {
                let _ = InvalidateRect(ghwnd, None, true);
            }
        }
    }

    pub fn hide_drag_ghost(&self) {
        let ghwnd = self.drag_ghost_hwnd.get();
        if !ghwnd.0.is_null() && unsafe { IsWindow(ghwnd).as_bool() } {
            unsafe {
                let _ = ShowWindow(ghwnd, SW_HIDE);
            }
        }
    }

    pub fn show_dock_overlay(self: &Rc<Self>, side: Option<ActivePane>) {
        let prev = self.drag_dock_side.get();
        self.drag_dock_side.set(side);
        let Some(pane) = side else {
            let dhwnd = self.dock_overlay_hwnd.get();
            if !dhwnd.0.is_null() && unsafe { IsWindow(dhwnd).as_bool() } {
                unsafe {
                    let _ = ShowWindow(dhwnd, SW_HIDE);
                }
            }
            return;
        };
        let Some(rc) = self.content_screen_rect() else {
            return;
        };
        let pad = self.scale(8);
        let total_w = (rc.right - rc.left).max(120);
        let half_w = total_w / 2;
        let (x, w) = match pane {
            ActivePane::Left => (rc.left + pad, (half_w - pad * 2).max(60)),
            ActivePane::Right => (rc.left + half_w + pad, (total_w - half_w - pad * 2).max(60)),
        };
        let y = rc.top + pad;
        let h = (rc.bottom - rc.top - pad * 2).max(60);

        let mut dhwnd = self.dock_overlay_hwnd.get();
        if dhwnd.0.is_null() || !unsafe { IsWindow(dhwnd).as_bool() } {
            let Ok(hinstance) = (unsafe { GetModuleHandleW(None) }) else {
                return;
            };
            let raw_ptr = Rc::into_raw(Rc::clone(self));
            let created = unsafe {
                CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOPMOST
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOOLWINDOW,
                    w!("CBrowserDockOverlay"),
                    w!(""),
                    WS_POPUP,
                    x,
                    y,
                    w,
                    h,
                    self.hwnd.get(),
                    None,
                    hinstance,
                    Some(raw_ptr as *const std::ffi::c_void),
                )
            };
            match created {
                Ok(h) => {
                    unsafe {
                        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 108, LWA_ALPHA);
                        let corner = DWMWCP_ROUND;
                        let _ = DwmSetWindowAttribute(
                            h,
                            DWMWA_WINDOW_CORNER_PREFERENCE,
                            &corner as *const _ as *const std::ffi::c_void,
                            std::mem::size_of_val(&corner) as u32,
                        );
                    }
                    self.dock_overlay_hwnd.set(h);
                    dhwnd = h;
                }
                Err(_) => {
                    unsafe {
                        drop(Rc::from_raw(raw_ptr));
                    }
                    return;
                }
            }
        }
        unsafe {
            let _ = SetWindowPos(dhwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
            if !IsWindowVisible(dhwnd).as_bool() || prev != side {
                let _ = ShowWindow(dhwnd, SW_SHOWNOACTIVATE);
                let _ = InvalidateRect(dhwnd, None, true);
            }
        }
    }

    pub fn destroy_drag_overlays(&self) {
        let ghwnd = self.drag_ghost_hwnd.replace(HWND::default());
        if !ghwnd.0.is_null() && unsafe { IsWindow(ghwnd).as_bool() } {
            unsafe {
                let _ = DestroyWindow(ghwnd);
            }
        }
        let dhwnd = self.dock_overlay_hwnd.replace(HWND::default());
        if !dhwnd.0.is_null() && unsafe { IsWindow(dhwnd).as_bool() } {
            unsafe {
                let _ = DestroyWindow(dhwnd);
            }
        }
        self.drag_dock_side.set(None);
        self.drag_active_tab.set(None);
        self.drag_insert_index.set(None);
        self.drag_single_win_offset.set(None);
    }

    pub fn request_close(self: &Rc<Self>) {
        if self.closing.get() || self.confirming_close.get() {
            return;
        }
        let (in_progress, tab_count, confirm_multi, clear_on_exit, incognito, profile_id) = {
            let st = self.state.borrow();
            (
                st.in_progress_downloads_count(),
                st.tabs.len(),
                st.storage.settings.confirm_close_multiple_tabs,
                st.storage.settings.clear_on_exit && !st.storage.incognito,
                st.storage.incognito,
                st.storage.profile_id.clone(),
            )
        };
        if in_progress > 0 {
            self.confirming_close.set(true);
            let res = unsafe {
                MessageBoxW(
                    self.hwnd.get(),
                    w!("진행 중인 다운로드가 있습니다. 브라우저를 종료하시겠습니까?\n종료 시 다운로드가 취소됩니다."),
                    w!("다운로드 진행 중 - CrBrowser"),
                    MB_YESNO | MB_ICONWARNING,
                )
            };
            self.confirming_close.set(false);
            if res != IDYES {
                return;
            }
        } else if confirm_multi && tab_count >= 2 {
            self.confirming_close.set(true);
            let msg = format!(
                "현재 {tab_count}개의 탭이 열려 있습니다.\n모든 탭을 닫고 CrBrowser를 종료하시겠습니까?"
            );
            let msg_w: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
            let res = unsafe {
                MessageBoxW(
                    self.hwnd.get(),
                    PCWSTR(msg_w.as_ptr()),
                    w!("여러 탭 닫기 확인 - CrBrowser"),
                    MB_YESNO | MB_ICONWARNING,
                )
            };
            self.confirming_close.set(false);
            if res != IDYES {
                return;
            }
        }
        self.closing.set(true);
        let has_other_same_profile =
            has_other_open_windows(self.hwnd.get(), incognito, &profile_id);
        // Save bounds & session while the window is still placed, then hide immediately (<1ms!)
        // so closing feels instantaneous even with many tabs open.
        // Skip overwriting session.json when another window of the same profile is still open.
        self.save_window_bounds();
        if !has_other_same_profile {
            self.state.borrow().save_session();
        }
        self.hide_popup();
        self.stop_tab_drag_timer();

        let popup_hwnd = self.popup_hwnd.get();
        let submenu_hwnd = self.submenu_hwnd.get();
        let main_hwnd = self.hwnd.get();
        unsafe {
            if !submenu_hwnd.0.is_null() {
                let _ = ShowWindow(submenu_hwnd, SW_HIDE);
            }
            if !popup_hwnd.0.is_null() {
                let _ = ShowWindow(popup_hwnd, SW_HIDE);
            }
            if !main_hwnd.0.is_null() {
                let _ = KillTimer(main_hwnd, TIMER_SLEEP_CHECK);
                let _ = KillTimer(main_hwnd, TIMER_UI_PUSH);
                let _ = KillTimer(main_hwnd, TIMER_DL_BANNER);
                let _ = KillTimer(main_hwnd, TIMER_ENV_RETRY);
                let _ = KillTimer(main_hwnd, TIMER_DL_POLL);
                let _ = KillTimer(main_hwnd, TIMER_AUX_IDLE);
                let _ = KillTimer(main_hwnd, TIMER_DEVTOOLS_BRAND);
                let _ = ShowWindow(main_hwnd, SW_HIDE);
            }
        }

        // Persist queued JSON writes before tearing down WebView2 controllers
        crate::storage::flush_disk_writes();

        // If clear-on-exit is enabled and this is the last window for this profile,
        // kick off async cache+cookie clear with a 1200ms safety timer (never wipe cookies
        // while another window in the same profile is still open!).
        if clear_on_exit
            && !has_other_same_profile
            && !main_hwnd.0.is_null()
            && webview::clear_cache_cookies_on_exit(self)
        {
            unsafe {
                let _ = SetTimer(main_hwnd, TIMER_CLOSE_FINISH, 1200, None);
            }
            return;
        }

        self.finish_close();
    }

    pub fn finish_close(&self) {
        if self.close_finished.replace(true) {
            return;
        }
        let popup_hwnd = self.popup_hwnd.get();
        let submenu_hwnd = self.submenu_hwnd.get();
        let main_hwnd = self.hwnd.get();
        self.stop_tab_drag_timer();
        self.destroy_drag_overlays();
        if !main_hwnd.0.is_null() {
            unsafe {
                let _ = KillTimer(main_hwnd, TIMER_CLOSE_FINISH);
                let _ = KillTimer(main_hwnd, TIMER_AUX_IDLE);
                let _ = KillTimer(main_hwnd, TIMER_DEVTOOLS_BRAND);
            }
        }

        // Drain any queued deferred actions (completing COM download deferrals cleanly)
        let pending_actions: Vec<DeferredAction> =
            self.pending_deferred.borrow_mut().drain(..).collect();
        for act in pending_actions {
            if let DeferredAction::PromptDownloadSaveAs { deferral, .. } = act {
                unsafe {
                    let _ = deferral.Complete();
                }
            }
        }
        clear_async_events_for_hwnd(main_hwnd);

        // Explicitly close and release all WebView2 controllers BEFORE DestroyWindow.
        // Bind taken controllers in separate `let` statements so RefMut drops BEFORE COM Close()!
        self.flush_closed_webviews();
        let tab_ctrls: Vec<(ICoreWebView2Controller, Option<ICoreWebView2>)> = {
            let mut st = self.state.borrow_mut();
            st.tabs
                .iter_mut()
                .filter_map(|t| t.controller.take().map(|c| (c, t.webview.take())))
                .collect()
        };
        for (ctrl, wv) in tab_ctrls {
            unsafe {
                let _ = ctrl.SetIsVisible(false);
                let _ = ctrl.Close();
            }
            drop(wv);
            drop(ctrl);
        }
        let sub_ctrl = self.submenu_ctrl.borrow_mut().take();
        let sub_wv = self.submenu_wv.borrow_mut().take();
        if let Some(ctrl) = sub_ctrl {
            unsafe {
                let _ = ctrl.Close();
            }
            drop(sub_wv);
            drop(ctrl);
        }
        let pop_ctrl = self.popup_ctrl.borrow_mut().take();
        let pop_wv = self.popup_wv.borrow_mut().take();
        if let Some(ctrl) = pop_ctrl {
            unsafe {
                let _ = ctrl.Close();
            }
            drop(pop_wv);
            drop(ctrl);
        }
        let vt_ctrl = self.vtabs_ctrl.borrow_mut().take();
        let vt_wv = self.vtabs_wv.borrow_mut().take();
        if let Some(ctrl) = vt_ctrl {
            unsafe {
                let _ = ctrl.Close();
            }
            drop(vt_wv);
            drop(ctrl);
        }
        let ch_ctrl = self.chrome_ctrl.borrow_mut().take();
        let ch_wv = self.chrome_wv.borrow_mut().take();
        if let Some(ctrl) = ch_ctrl {
            unsafe {
                let _ = ctrl.Close();
            }
            drop(ch_wv);
            drop(ctrl);
        }
        let sp_wv = self.sidepanel_wv.borrow_mut().take();
        let sp_ctrl = self.sidepanel_ctrl.borrow_mut().take();
        if let Some(ctrl) = sp_ctrl {
            unsafe {
                let _ = ctrl.Close();
            }
            drop(sp_wv);
            drop(ctrl);
        }
        let env = self.env.borrow_mut().take();
        drop(env);

        unsafe {
            if !submenu_hwnd.0.is_null() {
                let _ = DestroyWindow(submenu_hwnd);
                self.submenu_hwnd.set(HWND::default());
            }
            if !popup_hwnd.0.is_null() {
                let _ = DestroyWindow(popup_hwnd);
                self.popup_hwnd.set(HWND::default());
            }
            if !main_hwnd.0.is_null() {
                let _ = DestroyWindow(main_hwnd);
                self.hwnd.set(HWND::default());
            }
        }
    }
}

static LAST_MEM_SAMPLE: OnceLock<Mutex<MemorySample>> = OnceLock::new();
static MEM_MEASURE_INFLIGHT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn cached_browser_memory_mb() -> MemorySample {
    LAST_MEM_SAMPLE
        .get_or_init(|| Mutex::new(MemorySample::default()))
        .lock()
        .map(|g| *g)
        .unwrap_or_default()
}

/// Measures CrBrowser + WebView2 process RAM on a background thread (never blocking the Win32 UI thread)
/// and posts `AppAsyncEvent::MemoryMeasured` back to `hwnd`.
pub fn spawn_measure_browser_memory(hwnd: HWND, force: bool) {
    if hwnd.0.is_null() {
        return;
    }
    let now = crate::storage::now_millis();
    if !force {
        let prev = cached_browser_memory_mb();
        if prev.updated_ms > 0 && now.saturating_sub(prev.updated_ms) < 2_000 {
            return;
        }
    }
    if MEM_MEASURE_INFLIGHT
        .compare_exchange(
            false,
            true,
            std::sync::atomic::Ordering::AcqRel,
            std::sync::atomic::Ordering::Acquire,
        )
        .is_err()
    {
        return;
    }
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                MEM_MEASURE_INFLIGHT.store(false, std::sync::atomic::Ordering::Release);
            }
        }
        let _guard = Guard;
        let (host_mb, webview_mb, webview_procs) = measure_browser_memory_mb();
        let sample = MemorySample {
            host_mb,
            webview_mb,
            webview_procs,
            updated_ms: crate::storage::now_millis(),
        };
        if let Ok(mut g) = LAST_MEM_SAMPLE
            .get_or_init(|| Mutex::new(MemorySample::default()))
            .lock()
        {
            *g = sample;
        }
        post_async_event(
            HWND(hwnd_raw as *mut std::ffi::c_void),
            AppAsyncEvent::MemoryMeasured(sample),
        );
    });
}

/// Returns `(crbrowser_host_mb, webview2_total_mb, webview2_process_count)`.
pub fn measure_browser_memory_mb() -> (f64, f64, usize) {
    let mut host_bytes: usize = 0;
    let mut wv_bytes: usize = 0;
    let mut wv_count: usize = 0;
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb).as_bool() {
            host_bytes = pmc.WorkingSetSize;
        }
        let mut pids = vec![0u32; 4096];
        let mut needed: u32 = 0;
        if K32EnumProcesses(
            pids.as_mut_ptr(),
            (pids.len() * std::mem::size_of::<u32>()) as u32,
            &mut needed,
        )
        .as_bool()
        {
            let count = (needed as usize) / std::mem::size_of::<u32>();
            let mut img = [0u16; 512];
            for &pid in &pids[..count.min(pids.len())] {
                if pid == 0 {
                    continue;
                }
                if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                    let n = K32GetProcessImageFileNameW(h, &mut img);
                    if n > 0 {
                        let path = String::from_utf16_lossy(&img[..n as usize]);
                        if path.to_ascii_lowercase().ends_with("msedgewebview2.exe") {
                            let mut p2 = PROCESS_MEMORY_COUNTERS {
                                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                                ..Default::default()
                            };
                            if K32GetProcessMemoryInfo(h, &mut p2, p2.cb).as_bool() {
                                wv_bytes = wv_bytes.saturating_add(p2.WorkingSetSize);
                                wv_count += 1;
                            }
                        }
                    }
                    let _ = CloseHandle(h);
                }
            }
        }
    }
    (
        (host_bytes as f64) / (1024.0 * 1024.0),
        (wv_bytes as f64) / (1024.0 * 1024.0),
        wv_count,
    )
}

fn parse_hex_colorref(hex: &str) -> Option<COLORREF> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let r = u32::from_str_radix(&s[0..2], 16).ok()?;
    let g = u32::from_str_radix(&s[2..4], 16).ok()?;
    let b = u32::from_str_radix(&s[4..6], 16).ok()?;
    Some(COLORREF((b << 16) | (g << 8) | r))
}

pub fn create_windows(app: &Rc<BrowserApp>) -> windows::core::Result<(HWND, HWND)> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        // Win32 MAKEINTRESOURCEW(1): integer resource ID for ICON 1 in assets/app.rc
        #[allow(clippy::manual_dangling_ptr)]
        let hicon = LoadIconW(hinstance, PCWSTR(1 as *const u16)).unwrap_or_default();

        // Use null hbrBackground (WM_ERASEBKGND returns 1 & WM_PAINT fills) to avoid leaking/sharing GDI brushes
        let main_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(main_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: hicon,
            hIconSm: hicon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszClassName: w!("CBrowserMainWindow"),
            ..Default::default()
        };
        let _ = RegisterClassExW(&main_class);

        let popup_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(popup_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszClassName: w!("CBrowserPopupWindow"),
            ..Default::default()
        };
        let _ = RegisterClassExW(&popup_class);

        let submenu_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(submenu_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszClassName: w!("CBrowserSubmenuWindow"),
            ..Default::default()
        };
        let _ = RegisterClassExW(&submenu_class);

        let title = if app.state.borrow().storage.incognito {
            w!("CrBrowser (시크릿)")
        } else {
            w!("CrBrowser")
        };

        let (init_x, init_y, init_w, init_h, start_max) = {
            if app.state.borrow().app_mode {
                (CW_USEDEFAULT, CW_USEDEFAULT, 1120, 760, false)
            } else if let Some((px, py)) = app.initial_pos.get() {
                let w = 1180;
                let h = 800;
                let desired_x = px - 160;
                let desired_y = py - 24;
                let rect = RECT {
                    left: desired_x,
                    top: desired_y,
                    right: desired_x + w,
                    bottom: desired_y + h,
                };
                let mon = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    let work = mi.rcWork;
                    let cw = w.min((work.right - work.left).max(520));
                    let ch = h.min((work.bottom - work.top).max(380));
                    let cx = desired_x.clamp(work.left, (work.right - cw).max(work.left));
                    let cy = desired_y.clamp(work.top, (work.bottom - ch).max(work.top));
                    (cx, cy, cw, ch, false)
                } else {
                    (desired_x, desired_y, w, h, false)
                }
            } else {
                let saved = app.state.borrow().storage.settings.window_bounds.clone();
                if let Some(b) = saved {
                    let w = b.width.clamp(520, 7680);
                    let h = b.height.clamp(380, 4320);
                    let rect = RECT {
                        left: b.x,
                        top: b.y,
                        right: b.x + w,
                        bottom: b.y + h,
                    };
                    let mon = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(mon, &mut mi).as_bool() {
                        let work = mi.rcWork;
                        let cw = w.min((work.right - work.left).max(520));
                        let ch = h.min((work.bottom - work.top).max(380));
                        let cx = b.x.clamp(work.left, (work.right - cw).max(work.left));
                        let cy = b.y.clamp(work.top, (work.bottom - ch).max(work.top));
                        (cx, cy, cw, ch, b.maximized)
                    } else {
                        (CW_USEDEFAULT, CW_USEDEFAULT, 1320, 840, b.maximized)
                    }
                } else {
                    (CW_USEDEFAULT, CW_USEDEFAULT, 1320, 840, false)
                }
            }
        };

        let raw_ptr = Rc::into_raw(Rc::clone(app)) as *const std::ffi::c_void;
        let hwnd = match CreateWindowExW(
            WS_EX_APPWINDOW,
            w!("CBrowserMainWindow"),
            title,
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            init_x,
            init_y,
            init_w,
            init_h,
            None,
            None,
            hinstance,
            Some(raw_ptr),
        ) {
            Ok(h) => h,
            Err(e) => {
                drop(Rc::from_raw(raw_ptr as *const BrowserApp));
                return Err(e);
            }
        };

        app.hwnd.set(hwnd);
        DragAcceptFiles(hwnd, true);
        let dpi = GetDpiForWindow(hwnd);
        app.dpi.set(if dpi > 0 { dpi } else { 96 });

        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 1,
            cyBottomHeight: 0,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        apply_crbrowser_taskbar_identity(hwnd, false);

        // Owned floating popup window (for Omnibox suggestions, menus, popovers)
        let popup_ptr = Rc::into_raw(Rc::clone(app)) as *const std::ffi::c_void;
        let popup_hwnd = match CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("CBrowserPopupWindow"),
            w!(""),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            320,
            240,
            hwnd,
            None,
            hinstance,
            Some(popup_ptr),
        ) {
            Ok(h) => h,
            Err(e) => {
                drop(Rc::from_raw(popup_ptr as *const BrowserApp));
                let _ = DestroyWindow(hwnd);
                return Err(e);
            }
        };
        app.popup_hwnd.set(popup_hwnd);

        // Dedicated floating submenu window for 3-dot hover flyouts
        let submenu_ptr = Rc::into_raw(Rc::clone(app)) as *const std::ffi::c_void;
        let submenu_hwnd = match CreateWindowExW(
            WS_EX_TOOLWINDOW | windows::Win32::UI::WindowsAndMessaging::WS_EX_NOACTIVATE,
            w!("CBrowserSubmenuWindow"),
            w!(""),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            278,
            320,
            hwnd,
            None,
            hinstance,
            Some(submenu_ptr),
        ) {
            Ok(h) => h,
            Err(e) => {
                drop(Rc::from_raw(submenu_ptr as *const BrowserApp));
                let _ = DestroyWindow(popup_hwnd);
                let _ = DestroyWindow(hwnd);
                return Err(e);
            }
        };
        app.submenu_hwnd.set(submenu_hwnd);

        app.apply_window_theme();
        let corner = DWMWCP_ROUND;
        for h in [popup_hwnd, submenu_hwnd] {
            let _ = DwmSetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of_val(&corner) as u32,
            );
        }

        let ghost_wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(drag_ghost_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszClassName: w!("CBrowserDragGhost"),
            ..Default::default()
        };
        let _ = RegisterClassExW(&ghost_wc);

        let dock_wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(dock_overlay_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszClassName: w!("CBrowserDockOverlay"),
            ..Default::default()
        };
        let _ = RegisterClassExW(&dock_wc);

        let _ = SetTimer(hwnd, TIMER_SLEEP_CHECK, 60_000, None);

        register_window(app);

        // Background GitHub Releases update check only on the first window
        if open_window_count() == 1 {
            crate::updater::spawn_update_check(hwnd, WM_APP_UPDATE_EVENT, false, 2500);
        }

        // Show immediately so perceived launch delay is virtually zero!
        let _ = ShowWindow(hwnd, if start_max { SW_MAXIMIZE } else { SW_SHOW });
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );

        Ok((hwnd, popup_hwnd))
    }
}

unsafe fn get_app(hwnd: HWND) -> Option<Rc<BrowserApp>> {
    let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
        hwnd,
        windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
    ) as *const BrowserApp;
    if ptr.is_null() {
        None
    } else {
        Rc::increment_strong_count(ptr);
        Some(Rc::from_raw(ptr))
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_NCCREATE {
        if lparam.0 != 0 {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let existing = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            );
            if existing == 0 && !cs.lpCreateParams.is_null() {
                windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    cs.lpCreateParams as isize,
                );
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let Some(app) = get_app(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 != 0 && lparam.0 != 0 {
                let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                let is_fs = app.state.borrow().fullscreen;
                if !is_fs && IsZoomed(hwnd).as_bool() {
                    // Use MonitorFromRect(&params.rgrc[0]) so cross-monitor maximize picks the target monitor
                    let mon = MonitorFromRect(&params.rgrc[0], MONITOR_DEFAULTTONEAREST);
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(mon, &mut mi).as_bool() {
                        params.rgrc[0] = mi.rcWork;
                    }
                }
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        WM_NCHITTEST => {
            let is_fs = app.state.borrow().fullscreen;
            let is_max = IsZoomed(hwnd).as_bool();
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;

            if !is_fs && !is_max {
                let mut rc = RECT::default();
                let _ = GetWindowRect(hwnd, &mut rc);
                let b = app.scale(RESIZE_BORDER_LOGICAL).max(4);
                let left = x < rc.left + b;
                let right = x >= rc.right - b;
                let top = y < rc.top + b;
                let bottom = y >= rc.bottom - b;

                if top && left {
                    return LRESULT(HTTOPLEFT as isize);
                }
                if top && right {
                    return LRESULT(HTTOPRIGHT as isize);
                }
                if bottom && left {
                    return LRESULT(HTBOTTOMLEFT as isize);
                }
                if bottom && right {
                    return LRESULT(HTBOTTOMRIGHT as isize);
                }
                if left {
                    return LRESULT(HTLEFT as isize);
                }
                if right {
                    return LRESULT(HTRIGHT as isize);
                }
                if top {
                    return LRESULT(HTTOP as isize);
                }
                if bottom {
                    return LRESULT(HTBOTTOM as isize);
                }
            }

            // Check if cursor is over Split View divider
            if let Some(div) = app.split_divider_rect() {
                let mut pt = POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut pt);
                if pt.x >= div.left - 2
                    && pt.x <= div.right + 2
                    && pt.y >= div.top
                    && pt.y <= div.bottom
                {
                    return LRESULT(HTCLIENT as isize);
                }
            }

            LRESULT(HTCLIENT as isize)
        }

        WM_SETCURSOR => {
            let hit = (lparam.0 & 0xFFFF) as u32;
            if hit == HTCLIENT || app.dragging_split.get() {
                if let Some(div) = app.split_divider_rect() {
                    let mut pt = POINT::default();
                    let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
                    let _ = ScreenToClient(hwnd, &mut pt);
                    if app.dragging_split.get()
                        || (pt.x >= div.left - 2
                            && pt.x <= div.right + 2
                            && pt.y >= div.top
                            && pt.y <= div.bottom)
                    {
                        if let Ok(cur) = LoadCursorW(None, IDC_SIZEWE) {
                            SetCursor(cur);
                            return LRESULT(1);
                        }
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        WM_LBUTTONDOWN => {
            if let Some(div) = app.split_divider_rect() {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                if x >= div.left - 3 && x <= div.right + 3 && y >= div.top && y <= div.bottom {
                    app.dragging_split.set(true);
                    SetCapture(hwnd);
                    return LRESULT(0);
                }
            }
            app.hide_popup();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        WM_MOUSEMOVE => {
            if app.dragging_split.get() {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let cr = app.content_rect();
                let w = (cr.right - cr.left).max(1) as f32;
                let ratio = ((x - cr.left) as f32 / w).clamp(0.2, 0.8);
                app.state.borrow_mut().split_ratio = ratio;
                app.layout_webviews();
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        WM_LBUTTONUP => {
            if app.dragging_split.get() {
                app.dragging_split.set(false);
                let _ = ReleaseCapture();
                app.state.borrow().save_session();
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        WM_CAPTURECHANGED | WM_CANCELMODE => {
            if app.dragging_split.replace(false) {
                app.state.borrow().save_session();
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        WM_XBUTTONUP => {
            let xbtn = (wparam.0 >> 16) & 0xFFFF;
            if xbtn == 1 {
                webview::go_back(&app);
                return LRESULT(1);
            } else if xbtn == 2 {
                webview::go_forward(&app);
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        WM_APPCOMMAND => {
            let cmd = ((lparam.0 as usize) >> 16) & 0x0FFF;
            match cmd {
                1 => {
                    // APPCOMMAND_BROWSER_BACKWARD
                    webview::go_back(&app);
                    LRESULT(1)
                }
                2 => {
                    // APPCOMMAND_BROWSER_FORWARD
                    webview::go_forward(&app);
                    LRESULT(1)
                }
                3 => {
                    // APPCOMMAND_BROWSER_REFRESH
                    webview::reload_active(&app);
                    LRESULT(1)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }

        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut std::ffi::c_void);
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            let mut paths = Vec::new();
            for i in 0..count.min(16) {
                let needed = DragQueryFileW(hdrop, i, None);
                if needed > 0 {
                    let mut buf = vec![0u16; needed as usize + 1];
                    let got = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if got > 0 {
                        let s = String::from_utf16_lossy(&buf[..got as usize]);
                        if !s.is_empty() {
                            paths.push(std::path::PathBuf::from(s));
                        }
                    }
                }
            }
            DragFinish(hdrop);
            if !paths.is_empty() && !app.closing.get() {
                webview::open_dropped_files(&app, paths);
            }
            LRESULT(0)
        }

        WM_GETMINMAXINFO => {
            if lparam.0 != 0 {
                let mmi =
                    &mut *(lparam.0 as *mut windows::Win32::UI::WindowsAndMessaging::MINMAXINFO);
                mmi.ptMinTrackSize.x = app.scale(520);
                mmi.ptMinTrackSize.y = app.scale(380);
            }
            LRESULT(0)
        }

        WM_SIZE => {
            let zoomed = IsZoomed(hwnd).as_bool();
            let changed = {
                let mut st = app.state.borrow_mut();
                let prev = st.maximized;
                st.maximized = zoomed;
                prev != zoomed
            };
            app.hide_popup();
            app.layout_webviews();
            if changed {
                webview::push_ui_state(&app);
            }
            LRESULT(0)
        }

        WM_MOVE => {
            app.hide_popup();
            let chrome_c = app.chrome_ctrl.borrow().clone();
            if let Some(ctrl) = chrome_c {
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
            let vtabs_c = app.vtabs_ctrl.borrow().clone();
            if let Some(ctrl) = vtabs_c {
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
            let sp_c = app.sidepanel_ctrl.borrow().clone();
            if let Some(ctrl) = sp_c {
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
            let vis_ctrls: Vec<ICoreWebView2Controller> = {
                let st = app.state.borrow();
                [st.left_tab_id, st.right_tab_id]
                    .into_iter()
                    .flatten()
                    .filter_map(|id| st.tab_by_id(id).and_then(|t| t.controller.clone()))
                    .collect()
            };
            for ctrl in vis_ctrls {
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
            LRESULT(0)
        }

        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            if new_dpi > 0 {
                app.dpi.set(new_dpi);
            }
            if lparam.0 != 0 {
                let suggested = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            app.layout_webviews();
            LRESULT(0)
        }

        WM_ERASEBKGND => LRESULT(1),

        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let (bg_col, div_col, acc_col, _) = app.theme_colors();
            let bg = CreateSolidBrush(bg_col);
            let _ = FillRect(hdc, &ps.rcPaint, bg);
            let _ = DeleteObject(bg);

            // Paint a crisp 1px outer frame border when restored (frames the 4px resize inset cleanly)
            if app.border_inset() > 0 {
                let mut wrc = RECT::default();
                let _ = GetClientRect(hwnd, &mut wrc);
                let border_brush = CreateSolidBrush(div_col);
                let _ = FillRect(hdc, &RECT { left: 0, top: 0, right: wrc.right, bottom: 1 }, border_brush);
                let _ = FillRect(hdc, &RECT { left: 0, top: wrc.bottom - 1, right: wrc.right, bottom: wrc.bottom }, border_brush);
                let _ = FillRect(hdc, &RECT { left: 0, top: 0, right: 1, bottom: wrc.bottom }, border_brush);
                let _ = FillRect(hdc, &RECT { left: wrc.right - 1, top: 0, right: wrc.right, bottom: wrc.bottom }, border_brush);
                let _ = DeleteObject(border_brush);
            }

            // Paint Split View divider and visible 2px active-pane top indicator
            if let Some(div) = app.split_divider_rect() {
                let div_brush = CreateSolidBrush(div_col);
                let _ = FillRect(hdc, &div, div_brush);
                let _ = DeleteObject(div_brush);

                // Center grip pill on the divider
                let mid_y = (div.top + div.bottom) / 2;
                let pill = RECT {
                    left: div.left + 1,
                    top: (mid_y - 24).max(div.top),
                    right: (div.right - 1).max(div.left + 2),
                    bottom: (mid_y + 24).min(div.bottom),
                };
                let accent = CreateSolidBrush(acc_col);
                let _ = FillRect(hdc, &pill, accent);

                // Visible 2px top accent bar over the active split pane (content panes start at cr.top + bar_h)
                let cr = app.content_rect();
                let bar_h = app.scale(2).max(2);
                let active_pane = app.state.borrow().active_pane;
                let bar = match active_pane {
                    ActivePane::Left => RECT {
                        left: cr.left,
                        top: cr.top,
                        right: div.left,
                        bottom: (cr.top + bar_h).min(cr.bottom),
                    },
                    ActivePane::Right => RECT {
                        left: div.right,
                        top: cr.top,
                        right: cr.right,
                        bottom: (cr.top + bar_h).min(cr.bottom),
                    },
                };
                let _ = FillRect(hdc, &bar, accent);
                let _ = DeleteObject(accent);
            }

            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }

        WM_COPYDATA => {
            if app.closing.get() {
                return LRESULT(0);
            }
            let cds_ptr = lparam.0 as *const CopyDataStruct;
            if !cds_ptr.is_null() {
                let cds = &*cds_ptr;
                if (cds.cb_data as usize) > MAX_COPYDATA_BYTES {
                    return LRESULT(0);
                }
                if cds.dw_data == COPYDATA_OPEN_URL_MAGIC {
                    // Never hijack normal external links into Incognito, App Mode, or secondary-profile windows
                    let accept_default = {
                        let st = app.state.borrow();
                        !st.storage.incognito && !st.app_mode && st.storage.profile_id == "default"
                    };
                    if !accept_default {
                        return LRESULT(0);
                    }
                    if IsIconic(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(hwnd);
                    if cds.cb_data > 0 && !cds.lp_data.is_null() {
                        let slice = std::slice::from_raw_parts(
                            cds.lp_data as *const u8,
                            cds.cb_data as usize,
                        );
                        if let Ok(url) = std::str::from_utf8(slice) {
                            let trimmed = url.trim();
                            if !trimmed.is_empty() {
                                webview::open_external_url(&app, trimmed);
                            }
                        }
                    }
                    return LRESULT(1);
                } else if cds.dw_data == COPYDATA_MERGE_PREVIEW_MAGIC {
                    let sender = HWND(wparam.0 as *mut std::ffi::c_void);
                    if !is_sender_same_crbrowser_exe(sender) {
                        return LRESULT(0);
                    }
                    let mut active = false;
                    let mut screen_pos: Option<(i32, i32)> = None;
                    if cds.cb_data > 0 && !cds.lp_data.is_null() {
                        if cds.cb_data == 1 {
                            active = *(cds.lp_data as *const u8) != 0;
                        } else {
                            let slice = std::slice::from_raw_parts(
                                cds.lp_data as *const u8,
                                cds.cb_data as usize,
                            );
                            if let Ok(s) = std::str::from_utf8(slice) {
                                if let Ok(v) = serde_json::from_str::<serde_json::Value>(s) {
                                    active = v["active"].as_bool().unwrap_or(false);
                                    if let (Some(sx), Some(sy)) =
                                        (v["sx"].as_i64(), v["sy"].as_i64())
                                    {
                                        screen_pos = Some((sx as i32, sy as i32));
                                    }
                                }
                            }
                        }
                    }
                    webview::set_merge_preview_at(&app, active, screen_pos);
                    return LRESULT(1);
                } else if cds.dw_data == COPYDATA_MERGE_TAB_MAGIC
                    && cds.cb_data > 0
                    && !cds.lp_data.is_null()
                {
                    let sender = HWND(wparam.0 as *mut std::ffi::c_void);
                    if !is_sender_same_crbrowser_exe(sender) {
                        return LRESULT(0);
                    }
                    let slice = std::slice::from_raw_parts(
                        cds.lp_data as *const u8,
                        cds.cb_data as usize,
                    );
                    if let Ok(json_str) = std::str::from_utf8(slice) {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(json_str) {
                            let src_incog = v["incognito"].as_bool().unwrap_or(false);
                            let src_profile = v["profile_id"].as_str().unwrap_or("default");
                            let (my_incog, my_profile) = {
                                let st = app.state.borrow();
                                (st.storage.incognito, st.storage.profile_id.clone())
                            };
                            if src_incog == my_incog && src_profile == my_profile {
                                webview::set_merge_preview_at(&app, false, None);
                                if IsIconic(hwnd).as_bool() {
                                    let _ = ShowWindow(hwnd, SW_RESTORE);
                                }
                                let _ = SetForegroundWindow(hwnd);
                                let url = v["url"].as_str().unwrap_or("crbrowser://newtab");
                                let title = v["title"].as_str().unwrap_or("");
                                let pinned = v["pinned"].as_bool().unwrap_or(false);
                                let insert_index = v["insert_index"]
                                    .as_u64()
                                    .map(|n| n as usize)
                                    .or_else(|| app.drag_insert_index.get());
                                webview::accept_merged_tab_at(&app, url, title, pinned, insert_index);
                                return LRESULT(1);
                            }
                        }
                    }
                    return LRESULT(0);
                }
            }
            LRESULT(0)
        }

        WM_APP_FLUSH_CLOSED => {
            app.flush_closed_webviews();
            LRESULT(0)
        }

        WM_APP_ASYNC_EVENT => {
            let events = drain_async_events_for_hwnd(hwnd);
            if !app.closing.get() {
                for ev in events {
                    if app.closing.get() {
                        break;
                    }
                    match ev {
                        AppAsyncEvent::Update(o) => webview::handle_update_outcome(&app, o),
                        AppAsyncEvent::Translate(o) => webview::handle_translate_outcome(&app, o),
                        AppAsyncEvent::TranslateBatch(o) => {
                            webview::handle_batch_translate_outcome(&app, o)
                        }
                        AppAsyncEvent::CodeRun(o) => webview::handle_code_run_outcome(&app, o),
                        AppAsyncEvent::Suggest(o) => webview::handle_suggest_outcome(&app, o),
                        AppAsyncEvent::CrxInstall(o) => {
                            webview::handle_crx_install_outcome(&app, o)
                        }
                        AppAsyncEvent::AdblockUpdated(o) => {
                            webview::handle_adblock_update_outcome(&app, o)
                        }
                        AppAsyncEvent::DirectDownload(ev) => {
                            webview::handle_direct_download_event(&app, ev)
                        }
                        AppAsyncEvent::MemoryMeasured(sample) => {
                            webview::handle_memory_measured(&app, sample)
                        }
                    }
                }
            }
            LRESULT(0)
        }

        WM_APP_DEFERRED_ACTION => {
            loop {
                let next_action = app.pending_deferred.borrow_mut().pop_front();
                let Some(action) = next_action else {
                    break;
                };
                if app.closing.get() {
                    if let DeferredAction::PromptDownloadSaveAs { deferral, .. } = action {
                        let _ = deferral.Complete();
                    }
                    continue;
                }
                webview::handle_deferred_action(&app, action);
            }
            LRESULT(0)
        }

        WM_SETFOCUS => {
            webview::focus_active_content_or_chrome(&app);
            LRESULT(0)
        }

        WM_ACTIVATE => {
            let active_state = (wparam.0 & 0xFFFF) as u32;
            if active_state == 0 {
                // Main window deactivated; keep popup open if focus moved to popup/submenu or its child WebView2 HWND
                let other = HWND(lparam.0 as *mut std::ffi::c_void);
                let pop = app.popup_hwnd.get();
                let sub = app.submenu_hwnd.get();
                let is_pop = !pop.0.is_null()
                    && !other.0.is_null()
                    && (other == pop || IsChild(pop, other).as_bool());
                let is_sub = !sub.0.is_null()
                    && !other.0.is_null()
                    && (other == sub || IsChild(sub, other).as_bool());
                if !is_pop && !is_sub {
                    app.hide_popup();
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        WM_TIMER => {
            if wparam.0 == TIMER_SLEEP_CHECK {
                webview::suspend_idle_tabs(&app);
            } else if wparam.0 == TIMER_UI_PUSH {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, TIMER_UI_PUSH);
                app.ui_push_pending.set(false);
                webview::flush_ui_state_now(&app);
            } else if wparam.0 == TIMER_CLOSE_FINISH {
                app.finish_close();
            } else if wparam.0 == TIMER_DL_BANNER {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, TIMER_DL_BANNER);
                if app.state.borrow().popup_kind == PopupKind::DownloadComplete {
                    app.hide_popup();
                }
            } else if wparam.0 == TIMER_ENV_RETRY {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, TIMER_ENV_RETRY);
                if !app.closing.get() && app.env.borrow().is_none() {
                    webview::init_environment(Rc::clone(&app));
                }
            } else if wparam.0 == TIMER_DL_POLL {
                webview::poll_active_downloads(&app);
            } else if wparam.0 == TIMER_TAB_DRAG {
                webview::poll_active_tab_drag(&app);
            } else if wparam.0 == TIMER_AUX_IDLE {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(hwnd, TIMER_AUX_IDLE);
                webview::handle_aux_idle_timer(&app);
            } else if wparam.0 == TIMER_DEVTOOLS_BRAND {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                    hwnd,
                    TIMER_DEVTOOLS_BRAND,
                );
                let _ = brand_all_watched_webview_windows();
            }
            LRESULT(0)
        }

        WM_CLOSE => {
            app.request_close();
            LRESULT(0)
        }

        WM_DESTROY => {
            if !app.closing.get() {
                crate::storage::flush_disk_writes();
            }
            app.stop_tab_drag_timer();
            app.destroy_drag_overlays();
            clear_async_events_for_hwnd(hwnd);
            let remaining = unregister_window(hwnd);
            if remaining == 0 {
                let extra_dirs: Vec<std::path::PathBuf> =
                    std::mem::take(&mut app.state.borrow_mut().extra_incognito_dirs);
                for d in extra_dirs {
                    crate::storage::cleanup_incognito_dir(&d);
                }
                app.state.borrow().storage.cleanup_incognito();
            }
            // Drop the Rc stored in GWLP_USERDATA
            let ptr = windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                0,
            ) as *const BrowserApp;
            if !ptr.is_null() {
                drop(Rc::from_raw(ptr));
            }
            if remaining == 0 {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn popup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_NCCREATE {
        if lparam.0 != 0 {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let existing = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            );
            if existing == 0 && !cs.lpCreateParams.is_null() {
                windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    cs.lpCreateParams as isize,
                );
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let Some(app) = get_app(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_DPICHANGED => {
            if lparam.0 != 0 {
                let suggested = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_MOUSEACTIVATE => {
            if app.popup_no_activate.get() {
                return LRESULT(3); // MA_NOACTIVATE
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE => {
            let active_state = (wparam.0 & 0xFFFF) as u32;
            if active_state == 0 && !app.popup_no_activate.get() {
                let other = HWND(lparam.0 as *mut std::ffi::c_void);
                let sub = app.submenu_hwnd.get();
                let is_sub = !sub.0.is_null()
                    && !other.0.is_null()
                    && (other == sub || IsChild(sub, other).as_bool());
                if !is_sub {
                    app.hide_popup();
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            let ptr = windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                0,
            ) as *const BrowserApp;
            if !ptr.is_null() {
                drop(Rc::from_raw(ptr));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn submenu_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_NCCREATE {
        if lparam.0 != 0 {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            let existing = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            );
            if existing == 0 && !cs.lpCreateParams.is_null() {
                windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    cs.lpCreateParams as isize,
                );
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let Some(app) = get_app(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_DPICHANGED => {
            if lparam.0 != 0 {
                let suggested = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_MOUSEACTIVATE => {
            LRESULT(3) // MA_NOACTIVATE: never steal focus from main menu popup
        }
        WM_ACTIVATE => {
            let active_state = (wparam.0 & 0xFFFF) as u32;
            if active_state == 0 {
                let other = HWND(lparam.0 as *mut std::ffi::c_void);
                let pop = app.popup_hwnd.get();
                let is_pop = !pop.0.is_null()
                    && !other.0.is_null()
                    && (other == pop || IsChild(pop, other).as_bool());
                if !is_pop {
                    app.hide_popup();
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            let ptr = windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                0,
            ) as *const BrowserApp;
            if !ptr.is_null() {
                drop(Rc::from_raw(ptr));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn drag_ghost_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_NCCREATE {
        if lparam.0 != 0 {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            if !cs.lpCreateParams.is_null() {
                windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    cs.lpCreateParams as isize,
                );
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let Some(app) = get_app(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let is_light = app.state.borrow().storage.settings.theme == "light";
            let (bg_col, border_col, title_col, sub_col) = if is_light {
                (
                    COLORREF(0x00FF_FFFF),
                    COLORREF(0x00FF_8C4F),
                    COLORREF(0x0022_1C1A),
                    COLORREF(0x00D4_6A2E),
                )
            } else {
                (
                    COLORREF(0x0024_1B18),
                    COLORREF(0x00FF_8C4F),
                    COLORREF(0x00F5_F2F0),
                    COLORREF(0x00FF_A86B),
                )
            };
            let bg = CreateSolidBrush(bg_col);
            let pen = CreatePen(PS_SOLID, 2, border_col);
            let old_brush = SelectObject(hdc, bg);
            let old_pen = SelectObject(hdc, pen);
            let r = app.scale(12);
            let _ = RoundRect(hdc, 1, 1, rc.right - 1, rc.bottom - 1, r, r);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(bg);
            let _ = DeleteObject(pen);

            let (title, sub) = {
                let g = app.drag_ghost_text.borrow();
                (g.0.clone(), g.1.clone())
            };
            let _ = SetBkMode(hdc, TRANSPARENT);
            let pad_x = app.scale(12);

            // Title row
            let font_t = CreateFontW(
                -app.scale(13),
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                w!("Segoe UI"),
            );
            let old_font = SelectObject(hdc, font_t);
            SetTextColor(hdc, title_col);
            let mut trc = RECT {
                left: pad_x,
                top: app.scale(7),
                right: rc.right - pad_x,
                bottom: app.scale(28),
            };
            let mut title_w: Vec<u16> = title.encode_utf16().collect();
            let _ = DrawTextW(
                hdc,
                &mut title_w,
                &mut trc,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(hdc, old_font);
            let _ = DeleteObject(font_t);

            // Subtitle / action hint row
            let font_s = CreateFontW(
                -app.scale(11),
                0,
                0,
                0,
                500,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                w!("Segoe UI"),
            );
            let old_font2 = SelectObject(hdc, font_s);
            SetTextColor(hdc, sub_col);
            let mut src_rc = RECT {
                left: pad_x,
                top: app.scale(28),
                right: rc.right - pad_x,
                bottom: rc.bottom - app.scale(6),
            };
            let mut sub_w: Vec<u16> = sub.encode_utf16().collect();
            let _ = DrawTextW(
                hdc,
                &mut sub_w,
                &mut src_rc,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(hdc, old_font2);
            let _ = DeleteObject(font_s);

            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                0,
            ) as *const BrowserApp;
            if !ptr.is_null() {
                drop(Rc::from_raw(ptr));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn dock_overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_NCCREATE {
        if lparam.0 != 0 {
            let cs = &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
            if !cs.lpCreateParams.is_null() {
                windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    cs.lpCreateParams as isize,
                );
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let Some(app) = get_app(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let fill = CreateSolidBrush(COLORREF(0x00FF_8C4F)); // BGR for #4F8CFF accent
            let border = CreatePen(PS_SOLID, 3, COLORREF(0x00FF_B878));
            let old_b = SelectObject(hdc, fill);
            let old_p = SelectObject(hdc, border);
            let r = app.scale(14);
            let _ = RoundRect(hdc, 2, 2, rc.right - 2, rc.bottom - 2, r, r);
            SelectObject(hdc, old_b);
            SelectObject(hdc, old_p);
            let _ = DeleteObject(fill);
            let _ = DeleteObject(border);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                0,
            ) as *const BrowserApp;
            if !ptr.is_null() {
                drop(Rc::from_raw(ptr));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_colorref_rejects_multibyte_utf8() {
        assert!(parse_hex_colorref("#4f8cff").is_some());
        assert_eq!(parse_hex_colorref("빨강"), None);
        assert_eq!(parse_hex_colorref("#빨강"), None);
    }

    #[test]
    fn sanitize_dialog_name_handles_invalid_chars() {
        assert_eq!(sanitize_dialog_default_name("a:b*c?.pdf", "page.pdf"), "a_b_c_.pdf");
        assert_eq!(sanitize_dialog_default_name("CON", "page.pdf"), "page.pdf");
    }

    #[test]
    fn has_other_open_windows_scopes_by_profile_and_closing() {
        clear_all_windows();
        let a = BrowserApp::new(false, "default", false, None, None);
        let b = BrowserApp::new(false, "default", false, None, None);
        let c = BrowserApp::new(true, "default", false, None, None);
        let mut h_slots = [0u8; 3];
        a.hwnd.set(HWND(std::ptr::addr_of_mut!(h_slots[0]).cast()));
        b.hwnd.set(HWND(std::ptr::addr_of_mut!(h_slots[1]).cast()));
        c.hwnd.set(HWND(std::ptr::addr_of_mut!(h_slots[2]).cast()));
        register_window(&a);
        register_window(&b);
        register_window(&c);

        assert!(has_other_open_windows(a.hwnd.get(), false, "default"));
        assert!(!has_other_open_windows(c.hwnd.get(), true, "default"));

        // Once b is marked closing, a is the last active window for ("default", normal)
        b.closing.set(true);
        assert!(!has_other_open_windows(a.hwnd.get(), false, "default"));
        clear_all_windows();
    }

    #[test]
    fn utf8_prefix_checks_never_panic_on_multibyte_urls() {
        for s in ["가나다라마바사", "a한글테스트문자열입니다", "data:text/html;charset=utf-8,안녕"] {
            let _ = s.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("data:"));
            let _ = s
                .get(..14)
                .is_some_and(|p| p.eq_ignore_ascii_case("data:text/html"));
        }
        assert!("DATA:text/html,hi"
            .get(..14)
            .is_some_and(|p| p.eq_ignore_ascii_case("data:text/html")));
    }

    #[test]
    fn canonical_aumid_matches_windows_shell_known_folders() {
        let folders = [
            (r"C:\Program Files\Common Files", "{6365D5A7-0F0D-45E5-87F6-0DA56B6A4F7D}"),
            (r"C:\Program Files (x86)\Common Files", "{DE974D24-D9C6-4D3E-BF91-F4455120B917}"),
            (r"C:\Program Files", "{6D809377-6AF0-444B-8957-A3773F02200E}"),
            (r"C:\Program Files (x86)", "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}"),
            (r"C:\Windows\System32", "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"),
            (r"C:\Windows", "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
        ];
        assert_eq!(
            canonical_aumid_for_path(r"C:\Program Files\CrBrowser\CrBrowser.exe", &folders),
            r"{6D809377-6AF0-444B-8957-A3773F02200E}\CrBrowser\CrBrowser.exe"
        );
        assert_eq!(
            canonical_aumid_for_path(r"\\?\c:\program files\CrBrowser\CrBrowser.exe", &folders),
            r"{6D809377-6AF0-444B-8957-A3773F02200E}\CrBrowser\CrBrowser.exe"
        );
        // Must NOT confuse "Program Files (x86)" with "Program Files"
        assert_eq!(
            canonical_aumid_for_path(r"C:\Program Files (x86)\CrBrowser\CrBrowser.exe", &folders),
            r"{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\CrBrowser\CrBrowser.exe"
        );
        // Per-user %LOCALAPPDATA%\Programs keeps full path verbatim (matching Get-StartApps)
        assert_eq!(
            canonical_aumid_for_path(
                r"C:\Users\test\AppData\Local\Programs\CrBrowser\CrBrowser.exe",
                &folders
            ),
            r"C:\Users\test\AppData\Local\Programs\CrBrowser\CrBrowser.exe"
        );
        assert!(!canonical_crbrowser_aumid().is_empty());
    }
}
