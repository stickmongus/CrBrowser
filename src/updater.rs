use serde::Serialize;
use serde_json::Value;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "stickmongus/CrBrowser";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub notes: String,
    pub download_url: Option<String>,
    pub release_page_url: String,
}

#[derive(Debug)]
pub enum UpdateCheckOutcome {
    UpdateAvailable { info: UpdateInfo },
    UpToDate { manual: bool },
    Failed { manual: bool, reason: String },
    DownloadProgress { percent: u8, received: u64, total: u64 },
    DownloadReady { installer_path: PathBuf },
    DownloadFailed { reason: String, fallback_url: String },
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next().unwrap_or(clean);
    let mut parts = core.split('.').filter_map(|p| p.parse::<u32>().ok());
    let major = parts.next()?;
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

fn http_get_bytes<F>(url_str: &str, accept_json: bool, mut on_progress: F) -> Result<Vec<u8>, String>
where
    F: FnMut(u64, u64),
{
    let parsed = url::Url::parse(url_str).map_err(|e| e.to_string())?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "URL에 호스트가 없습니다".to_string())?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    let is_https = parsed.scheme().eq_ignore_ascii_case("https");
    let mut path_and_query = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }

    let ua_w = to_wide(&format!("CrBrowser/{APP_VERSION}"));
    let host_w = to_wide(host);
    let path_w = to_wide(&path_and_query);

    unsafe {
        let h_session = WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen 실패".to_string());
        }
        let _ = WinHttpSetTimeouts(h_session, 10_000, 10_000, 15_000, 30_000);

        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpConnect 실패".to_string());
        }

        let flags = if is_https {
            WINHTTP_FLAG_SECURE
        } else {
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let h_request = WinHttpOpenRequest(
            h_connect,
            w!("GET"),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest 실패".to_string());
        }

        let policy_bytes = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS.to_le_bytes();
        let _ = WinHttpSetOption(
            Some(h_request),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy_bytes),
        );

        let headers = if accept_json {
            w!("Accept: application/vnd.github+json\r\n")
        } else {
            w!("Accept: */*\r\n")
        };
        let sent = WinHttpSendRequest(h_request, Some(headers.as_wide()), None, 0, 0, 0);
        if sent.is_err() || WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("네트워크 요청 실패".to_string());
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            h_request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut std::ffi::c_void),
            &mut status_len,
            std::ptr::null_mut(),
        );
        if status_code >= 400 {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err(format!("HTTP {status_code}"));
        }

        let mut cl_buf = [0u16; 32];
        let mut cl_bytes = (cl_buf.len() * 2) as u32;
        let total = if WinHttpQueryHeaders(
            h_request,
            WINHTTP_QUERY_CONTENT_LENGTH,
            PCWSTR::null(),
            Some(cl_buf.as_mut_ptr() as *mut std::ffi::c_void),
            &mut cl_bytes,
            std::ptr::null_mut(),
        )
        .is_ok()
        {
            let chars = (cl_bytes as usize / 2).min(cl_buf.len());
            String::from_utf16_lossy(&cl_buf[..chars])
                .trim_matches('\0')
                .trim()
                .parse::<u64>()
                .unwrap_or(0)
        } else {
            0
        };

        const MAX_RESPONSE_BYTES: usize = 100 * 1024 * 1024; // 100 MB safety cap
        let mut out = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk_size = avail.min(65536);
            if out.len().saturating_add(chunk_size as usize) > MAX_RESPONSE_BYTES {
                let _ = WinHttpCloseHandle(h_request);
                let _ = WinHttpCloseHandle(h_connect);
                let _ = WinHttpCloseHandle(h_session);
                return Err("응답 크기가 허용 한도를 초과했습니다".to_string());
            }
            let mut buf = vec![0u8; chunk_size as usize];
            let mut read: u32 = 0;
            if WinHttpReadData(
                h_request,
                buf.as_mut_ptr() as *mut std::ffi::c_void,
                chunk_size,
                &mut read,
            )
            .is_err()
                || read == 0
            {
                break;
            }
            buf.truncate(read as usize);
            out.extend_from_slice(&buf);
            on_progress(out.len() as u64, total);
        }

        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        Ok(out)
    }
}

pub fn check_latest_release() -> Result<Option<UpdateInfo>, String> {
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let bytes = http_get_bytes(&api_url, true, |_, _| {})?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let tag = v["tag_name"]
        .as_str()
        .ok_or_else(|| "릴리즈 태그가 없습니다".to_string())?;
    let latest_clean = tag.trim_start_matches(['v', 'V']).to_string();

    if !is_newer(&latest_clean, APP_VERSION) {
        return Ok(None);
    }

    let release_page_url = v["html_url"]
        .as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("https://github.com/{GITHUB_REPO}/releases/latest"));

    let notes = v["body"].as_str().unwrap_or("").trim().to_string();

    let download_url = v["assets"].as_array().and_then(|assets| {
        assets
            .iter()
            .find(|a| {
                let name = a["name"].as_str().unwrap_or("").to_lowercase();
                name.ends_with(".exe") && name.contains("setup")
            })
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a["name"].as_str().unwrap_or("").to_lowercase().ends_with(".exe"))
            })
            .and_then(|a| a["browser_download_url"].as_str().map(|s| s.to_string()))
    });

    Ok(Some(UpdateInfo {
        latest_version: latest_clean,
        notes,
        download_url,
        release_page_url,
    }))
}

fn post_outcome(hwnd_raw: isize, msg_id: u32, outcome: UpdateCheckOutcome) {
    let boxed = Box::new(outcome);
    let ptr = Box::into_raw(boxed);
    unsafe {
        if PostMessageW(
            HWND(hwnd_raw as *mut std::ffi::c_void),
            msg_id,
            WPARAM(0),
            LPARAM(ptr as isize),
        )
        .is_err()
        {
            drop(Box::from_raw(ptr));
        }
    }
}

pub fn spawn_update_check(hwnd: HWND, msg_id: u32, manual: bool, delay_ms: u64) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        if delay_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        }
        let outcome = match check_latest_release() {
            Ok(Some(info)) => UpdateCheckOutcome::UpdateAvailable { info },
            Ok(None) => UpdateCheckOutcome::UpToDate { manual },
            Err(reason) => UpdateCheckOutcome::Failed { manual, reason },
        };
        post_outcome(hwnd_raw, msg_id, outcome);
    });
}

pub fn spawn_download_installer(
    hwnd: HWND,
    msg_id: u32,
    download_url: String,
    fallback_url: String,
    version: String,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut last_pct: u8 = 255;
        let outcome = match http_get_bytes(&download_url, false, |rec, tot| {
            let pct = rec
                .saturating_mul(100)
                .checked_div(tot)
                .map_or(35, |p| p.min(99) as u8);
            if pct != last_pct && (last_pct == 255 || pct >= last_pct.saturating_add(4)) {
                last_pct = pct;
                post_outcome(
                    hwnd_raw,
                    msg_id,
                    UpdateCheckOutcome::DownloadProgress {
                        percent: pct,
                        received: rec,
                        total: tot,
                    },
                );
            }
        }) {
            Ok(bytes) if bytes.len() > 100_000 && bytes.starts_with(b"MZ") => {
                let path = std::env::temp_dir().join(format!("CrBrowser_setup{version}.exe"));
                let part = std::env::temp_dir().join(format!(
                    "CrBrowser_setup{version}.{}.part",
                    std::process::id()
                ));
                let write_res = File::create(&part)
                    .and_then(|mut f| f.write_all(&bytes))
                    .and_then(|()| {
                        let _ = std::fs::remove_file(&path);
                        std::fs::rename(&part, &path)
                    });
                match write_res {
                    Ok(()) => UpdateCheckOutcome::DownloadReady {
                        installer_path: path,
                    },
                    Err(e) => {
                        let _ = std::fs::remove_file(&part);
                        UpdateCheckOutcome::DownloadFailed {
                            reason: e.to_string(),
                            fallback_url,
                        }
                    }
                }
            }
            Ok(bytes) if bytes.len() > 100_000 => UpdateCheckOutcome::DownloadFailed {
                reason: "다운로드된 파일이 올바른 Windows 설치 파일이 아닙니다".to_string(),
                fallback_url,
            },
            Ok(_) => UpdateCheckOutcome::DownloadFailed {
                reason: "다운로드된 파일 크기가 비정상입니다".to_string(),
                fallback_url,
            },
            Err(reason) => UpdateCheckOutcome::DownloadFailed {
                reason,
                fallback_url,
            },
        };
        post_outcome(hwnd_raw, msg_id, outcome);
    });
}
