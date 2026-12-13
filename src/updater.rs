use serde::Serialize;
use serde_json::Value;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "stickmongus/CrBrowser";

struct WinHttpHandle(*mut std::ffi::c_void);
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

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
    // Reject prerelease tags (e.g. 2.9.6-beta.1) so stable users aren't auto-upgraded to betas
    if clean.contains('-') {
        return None;
    }
    let core = clean.split('+').next().unwrap_or(clean);
    let segments: Vec<&str> = core.split('.').collect();
    if segments.is_empty() || segments.len() > 3 {
        return None;
    }
    let major = segments[0].parse::<u32>().ok()?;
    let minor = match segments.get(1) {
        Some(p) => p.parse::<u32>().ok()?,
        None => 0,
    };
    let patch = match segments.get(2) {
        Some(p) => p.parse::<u32>().ok()?,
        None => 0,
    };
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

fn is_allowed_github_url(url_str: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url_str) else {
        return false;
    };
    if !parsed.scheme().eq_ignore_ascii_case("https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let h = host.to_ascii_lowercase();
    h == "github.com"
        || h == "api.github.com"
        || h == "objects.githubusercontent.com"
        || h == "release-assets.githubusercontent.com"
        || h.ends_with(".githubusercontent.com")
        || h.ends_with(".github.com")
}

fn http_get_to_writer<W, F>(
    url_str: &str,
    accept_json: bool,
    max_bytes: u64,
    writer: &mut W,
    mut on_progress: F,
) -> Result<u64, String>
where
    W: Write,
    F: FnMut(u64, u64),
{
    if !is_allowed_github_url(url_str) {
        return Err("허용되지 않은 업데이트 URL입니다 (HTTPS GitHub 도메인만 허용)".to_string());
    }
    let parsed = url::Url::parse(url_str).map_err(|e| e.to_string())?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "URL에 호스트가 없습니다".to_string())?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    let mut path_and_query = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }

    let ua_w = to_wide(&format!("CrBrowser/{APP_VERSION}"));
    let host_w = to_wide(host);
    let path_w = to_wide(&path_and_query);

    unsafe {
        let h_session = WinHttpHandle(WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if h_session.0.is_null() {
            return Err("WinHttpOpen 실패".to_string());
        }
        let _ = WinHttpSetTimeouts(h_session.0, 10_000, 10_000, 15_000, 30_000);

        let h_connect = WinHttpHandle(WinHttpConnect(h_session.0, PCWSTR(host_w.as_ptr()), port, 0));
        if h_connect.0.is_null() {
            return Err("WinHttpConnect 실패".to_string());
        }

        let h_request = WinHttpHandle(WinHttpOpenRequest(
            h_connect.0,
            w!("GET"),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if h_request.0.is_null() {
            return Err("WinHttpOpenRequest 실패".to_string());
        }

        // Disallow HTTPS -> HTTP downgrade on redirects
        let policy_bytes = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_le_bytes();
        let _ = WinHttpSetOption(
            Some(h_request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy_bytes),
        );

        let headers = if accept_json {
            w!("Accept: application/vnd.github+json\r\n")
        } else {
            w!("Accept: */*\r\n")
        };
        if WinHttpSendRequest(h_request.0, Some(headers.as_wide()), None, 0, 0, 0).is_err()
            || WinHttpReceiveResponse(h_request.0, std::ptr::null_mut()).is_err()
        {
            return Err("네트워크 요청 실패".to_string());
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            h_request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut std::ffi::c_void),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .is_err()
        {
            return Err("HTTP 상태 코드 확인 실패".to_string());
        }
        if status_code != 200 {
            return Err(format!("HTTP {status_code}"));
        }

        let mut cl_buf = [0u16; 32];
        let mut cl_bytes = (cl_buf.len() * 2) as u32;
        let total = if WinHttpQueryHeaders(
            h_request.0,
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

        if total > max_bytes {
            return Err("응답 크기가 허용 한도를 초과했습니다".to_string());
        }

        let mut received: u64 = 0;
        let mut buf = vec![0u8; 65536];
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request.0, &mut avail).is_err() {
                return Err("네트워크 수신 중 연결이 끊어졌습니다".to_string());
            }
            if avail == 0 {
                break;
            }
            let chunk_size = (avail as usize).min(buf.len());
            if received.saturating_add(chunk_size as u64) > max_bytes {
                return Err("응답 크기가 허용 한도를 초과했습니다".to_string());
            }
            let mut read: u32 = 0;
            if WinHttpReadData(
                h_request.0,
                buf.as_mut_ptr() as *mut std::ffi::c_void,
                chunk_size as u32,
                &mut read,
            )
            .is_err()
            {
                return Err("네트워크 데이터 읽기 실패".to_string());
            }
            if read == 0 {
                break;
            }
            writer
                .write_all(&buf[..read as usize])
                .map_err(|e| format!("파일 쓰기 실패: {e}"))?;
            received = received.saturating_add(read as u64);
            on_progress(received, total);
        }

        if total > 0 && received != total {
            return Err(format!(
                "다운로드가 불완전합니다 ({received}/{total} 바이트)"
            ));
        }

        Ok(received)
    }
}

fn http_get_bytes(url_str: &str, accept_json: bool) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    http_get_to_writer(url_str, accept_json, 4 * 1024 * 1024, &mut out, |_, _| {})?;
    Ok(out)
}

pub fn check_latest_release() -> Result<Option<UpdateInfo>, String> {
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let bytes = http_get_bytes(&api_url, true)?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let tag = v["tag_name"]
        .as_str()
        .ok_or_else(|| "릴리즈 태그가 없습니다".to_string())?;
    let Some((maj, min, pat)) = parse_semver(tag) else {
        return Ok(None);
    };
    let latest_clean = format!("{maj}.{min}.{pat}");

    if !is_newer(&latest_clean, APP_VERSION) {
        return Ok(None);
    }

    let default_release_page = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    let release_page_url = v["html_url"]
        .as_str()
        .filter(|u| is_allowed_github_url(u))
        .map(|s| s.to_string())
        .unwrap_or(default_release_page);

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
            .and_then(|a| a["browser_download_url"].as_str())
            .filter(|u| is_allowed_github_url(u))
            .map(|s| s.to_string())
    });

    Ok(Some(UpdateInfo {
        latest_version: latest_clean,
        notes,
        download_url,
        release_page_url,
    }))
}

fn post_outcome(hwnd_raw: isize, outcome: UpdateCheckOutcome) {
    crate::window::post_async_event(
        HWND(hwnd_raw as *mut std::ffi::c_void),
        crate::window::AppAsyncEvent::Update(outcome),
    );
}

pub fn spawn_update_check(hwnd: HWND, _msg_id: u32, manual: bool, delay_ms: u64) {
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
        post_outcome(hwnd_raw, outcome);
    });
}

fn private_updates_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("cBrowser_Data").join("updates");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn spawn_download_installer(
    hwnd: HWND,
    _msg_id: u32,
    download_url: String,
    fallback_url: String,
    version: String,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let Some((maj, min, pat)) = parse_semver(&version) else {
            post_outcome(
                hwnd_raw,
                UpdateCheckOutcome::DownloadFailed {
                    reason: "올바르지 않은 버전 형식입니다".to_string(),
                    fallback_url,
                },
            );
            return;
        };
        let safe_ver = format!("{maj}.{min}.{pat}");
        let updates_dir = private_updates_dir();
        let path = updates_dir.join(format!("CrBrowser_setup{safe_ver}.exe"));
        let part = updates_dir.join(format!(
            "CrBrowser_setup{safe_ver}.{}.part",
            std::process::id()
        ));

        let mut file = match File::create(&part) {
            Ok(f) => f,
            Err(e) => {
                post_outcome(
                    hwnd_raw,
                    UpdateCheckOutcome::DownloadFailed {
                        reason: format!("임시 파일 생성 실패: {e}"),
                        fallback_url,
                    },
                );
                return;
            }
        };

        let mut last_pct: u8 = 255;
        let dl_res = http_get_to_writer(
            &download_url,
            false,
            100 * 1024 * 1024,
            &mut file,
            |rec, tot| {
                let pct = rec
                    .saturating_mul(100)
                    .checked_div(tot)
                    .map_or(35, |p| p.min(99) as u8);
                if pct != last_pct && (last_pct == 255 || pct >= last_pct.saturating_add(4)) {
                    last_pct = pct;
                    post_outcome(
                        hwnd_raw,
                        UpdateCheckOutcome::DownloadProgress {
                            percent: pct,
                            received: rec,
                            total: tot,
                        },
                    );
                }
            },
        );
        let _ = file.sync_all();
        drop(file);

        let outcome = match dl_res {
            Ok(size) if size > 100_000 => {
                // Verify PE header ("MZ" + valid e_lfanew pointing to "PE\0\0")
                let valid_pe = verify_pe_header(&part);
                if !valid_pe {
                    let _ = std::fs::remove_file(&part);
                    UpdateCheckOutcome::DownloadFailed {
                        reason: "다운로드된 파일이 올바른 Windows 설치 파일이 아닙니다".to_string(),
                        fallback_url,
                    }
                } else {
                    let _ = std::fs::remove_file(&path);
                    match std::fs::rename(&part, &path) {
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
            }
            Ok(_) => {
                let _ = std::fs::remove_file(&part);
                UpdateCheckOutcome::DownloadFailed {
                    reason: "다운로드된 파일 크기가 비정상입니다".to_string(),
                    fallback_url,
                }
            }
            Err(reason) => {
                let _ = std::fs::remove_file(&part);
                UpdateCheckOutcome::DownloadFailed {
                    reason,
                    fallback_url,
                }
            }
        };
        post_outcome(hwnd_raw, outcome);
    });
}

fn verify_pe_header(path: &PathBuf) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut dos = [0u8; 64];
    if f.read_exact(&mut dos).is_err() || &dos[0..2] != b"MZ" {
        return false;
    }
    let pe_offset = u32::from_le_bytes([dos[60], dos[61], dos[62], dos[63]]) as u64;
    if !(64..=65536).contains(&pe_offset) {
        return false;
    }
    if f.seek(SeekFrom::Start(pe_offset)).is_err() {
        return false;
    }
    let mut sig = [0u8; 4];
    f.read_exact(&mut sig).is_ok() && &sig == b"PE\0\0"
}

#[derive(Debug)]
pub enum DirectDownloadEvent {
    Progress {
        id: String,
        received: u64,
        total: u64,
        speed_bps: u64,
    },
    Finished {
        id: String,
        save_path: String,
        total_bytes: u64,
    },
    Failed {
        id: String,
        message: String,
        cancelled: bool,
    },
}

pub fn is_safe_direct_download_url(raw: &str) -> bool {
    let Ok(u) = url::Url::parse(raw.trim()) else {
        return false;
    };
    matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| !h.is_empty())
}

fn sanitize_header_value(raw: &str) -> String {
    raw.chars()
        .filter(|c| !matches!(*c, '\r' | '\n' | '\0'))
        .collect()
}

fn post_direct_dl_event(hwnd_raw: isize, ev: DirectDownloadEvent) {
    crate::window::post_async_event(
        HWND(hwnd_raw as *mut std::ffi::c_void),
        crate::window::AppAsyncEvent::DirectDownload(ev),
    );
}

fn winhttp_query_header_string(h_request: *mut std::ffi::c_void, query_flag: u32) -> Option<String> {
    let mut buf = [0u16; 2048];
    let mut bytes = (buf.len() * 2) as u32;
    let ok = unsafe {
        WinHttpQueryHeaders(
            h_request,
            query_flag,
            PCWSTR::null(),
            Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
            &mut bytes,
            std::ptr::null_mut(),
        )
        .is_ok()
    };
    if !ok {
        return None;
    }
    let chars = (bytes as usize / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..chars])
        .trim_matches('\0')
        .trim()
        .to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn direct_download_worker(
    hwnd_raw: isize,
    id: &str,
    initial_url: &str,
    part_path: &PathBuf,
    cookie_header: Option<&str>,
    cancel_flag: &AtomicBool,
) -> Result<u64, (String, bool)> {
    const MAX_REDIRECTS: usize = 10;
    const MAX_BYTES: u64 = 10 * 1024 * 1024 * 1024; // 10 GiB cap
    const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";

    if !is_safe_direct_download_url(initial_url) {
        return Err(("지원하지 않는 URL 형식입니다 (HTTP/HTTPS만 가능)".to_string(), false));
    }

    let mut current_url = url::Url::parse(initial_url.trim())
        .map_err(|e| (format!("잘못된 URL: {e}"), false))?;
    let initial_host = current_url.host_str().unwrap_or("").to_ascii_lowercase();
    let safe_cookie = cookie_header
        .map(sanitize_header_value)
        .filter(|s| !s.is_empty());

    let ua_w = to_wide(BROWSER_UA);
    let h_session = unsafe {
        WinHttpHandle(WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))
    };
    if h_session.0.is_null() {
        return Err(("WinHttpOpen 실패".to_string(), false));
    }
    unsafe {
        let _ = WinHttpSetTimeouts(h_session.0, 15_000, 15_000, 30_000, 60_000);
    }

    let mut hops = 0usize;
    loop {
        if cancel_flag.load(Ordering::Acquire) {
            return Err(("사용자가 다운로드를 취소했습니다".to_string(), true));
        }

        let is_https = current_url.scheme() == "https";
        let host = current_url
            .host_str()
            .ok_or_else(|| ("URL에 호스트가 없습니다".to_string(), false))?;
        let port = current_url
            .port_or_known_default()
            .unwrap_or(if is_https { 443 } else { 80 });
        let mut path_and_query = current_url.path().to_string();
        if path_and_query.is_empty() {
            path_and_query.push('/');
        }
        if let Some(q) = current_url.query() {
            path_and_query.push('?');
            path_and_query.push_str(q);
        }

        let host_w = to_wide(host);
        let path_w = to_wide(&path_and_query);
        let h_connect = unsafe {
            WinHttpHandle(WinHttpConnect(h_session.0, PCWSTR(host_w.as_ptr()), port, 0))
        };
        if h_connect.0.is_null() {
            return Err(("서버 연결 실패".to_string(), false));
        }

        let req_flags = if is_https {
            WINHTTP_FLAG_SECURE
        } else {
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let h_request = unsafe {
            WinHttpHandle(WinHttpOpenRequest(
                h_connect.0,
                w!("GET"),
                PCWSTR(path_w.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                req_flags,
            ))
        };
        if h_request.0.is_null() {
            return Err(("요청 생성 실패".to_string(), false));
        }

        // Handle redirects manually so Cookies are never leaked to third-party CDN hosts
        // and HTTPS -> HTTP downgrades are strictly rejected.
        let never_bytes = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_le_bytes();
        unsafe {
            let _ = WinHttpSetOption(
                Some(h_request.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&never_bytes),
            );
        }

        let mut hdr_str = String::from("Accept: */*\r\n");
        if let Some(ref ck) = safe_cookie {
            if host.eq_ignore_ascii_case(&initial_host) {
                hdr_str.push_str("Cookie: ");
                hdr_str.push_str(ck);
                hdr_str.push_str("\r\n");
            }
        }
        let hdr_w: Vec<u16> = hdr_str.encode_utf16().collect();

        let send_ok = unsafe {
            WinHttpSendRequest(h_request.0, Some(&hdr_w), None, 0, 0, 0).is_ok()
                && WinHttpReceiveResponse(h_request.0, std::ptr::null_mut()).is_ok()
        };
        if !send_ok {
            return Err(("네트워크 요청 실패".to_string(), false));
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if unsafe {
            WinHttpQueryHeaders(
                h_request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status_code as *mut u32 as *mut std::ffi::c_void),
                &mut status_len,
                std::ptr::null_mut(),
            )
        }
        .is_err()
        {
            return Err(("HTTP 상태 코드 확인 실패".to_string(), false));
        }

        if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
            if hops >= MAX_REDIRECTS {
                return Err(("리다이렉트 횟수 초과".to_string(), false));
            }
            let Some(loc) = winhttp_query_header_string(h_request.0, WINHTTP_QUERY_LOCATION) else {
                return Err((format!("리다이렉트 대상 없음 (HTTP {status_code})"), false));
            };
            let next_url = current_url
                .join(&loc)
                .map_err(|e| (format!("잘못된 리다이렉트 URL: {e}"), false))?;
            if !is_safe_direct_download_url(next_url.as_str()) {
                return Err(("허용되지 않은 리다이렉트 프로토콜".to_string(), false));
            }
            if is_https && next_url.scheme() != "https" {
                return Err(("HTTPS에서 HTTP로 안전하지 않은 리다이렉트 차단".to_string(), false));
            }
            current_url = next_url;
            hops += 1;
            continue;
        }

        if status_code != 200 && status_code != 206 {
            return Err((format!("서버 응답 오류 (HTTP {status_code})"), false));
        }

        let total = winhttp_query_header_string(h_request.0, WINHTTP_QUERY_CONTENT_LENGTH)
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        if total > MAX_BYTES {
            return Err(("파일 크기가 허용 한도를 초과했습니다".to_string(), false));
        }

        let mut file = File::create(part_path)
            .map_err(|e| (format!("임시 파일 생성 실패: {e}"), false))?;
        let mut received: u64 = 0;
        let mut buf = vec![0u8; 65536];
        let mut last_report = Instant::now();
        let mut last_bytes: u64 = 0;

        post_direct_dl_event(
            hwnd_raw,
            DirectDownloadEvent::Progress {
                id: id.to_string(),
                received: 0,
                total,
                speed_bps: 0,
            },
        );

        loop {
            if cancel_flag.load(Ordering::Acquire) {
                return Err(("사용자가 다운로드를 취소했습니다".to_string(), true));
            }
            let mut avail: u32 = 0;
            if unsafe { WinHttpQueryDataAvailable(h_request.0, &mut avail) }.is_err() {
                return Err(("네트워크 수신 중 연결이 끊어졌습니다".to_string(), false));
            }
            if avail == 0 {
                break;
            }
            let chunk_size = (avail as usize).min(buf.len());
            if received.saturating_add(chunk_size as u64) > MAX_BYTES {
                return Err(("파일 크기가 허용 한도를 초과했습니다".to_string(), false));
            }
            let mut read: u32 = 0;
            if unsafe {
                WinHttpReadData(
                    h_request.0,
                    buf.as_mut_ptr() as *mut std::ffi::c_void,
                    chunk_size as u32,
                    &mut read,
                )
            }
            .is_err()
            {
                return Err(("네트워크 데이터 읽기 실패".to_string(), false));
            }
            if read == 0 {
                break;
            }
            file.write_all(&buf[..read as usize])
                .map_err(|e| (format!("파일 쓰기 실패: {e}"), false))?;
            received = received.saturating_add(read as u64);

            let elapsed = last_report.elapsed();
            if elapsed.as_millis() >= 250 {
                let dt_ms = elapsed.as_millis().max(1) as u64;
                let speed_bps = received
                    .saturating_sub(last_bytes)
                    .saturating_mul(1000)
                    / dt_ms;
                last_report = Instant::now();
                last_bytes = received;
                post_direct_dl_event(
                    hwnd_raw,
                    DirectDownloadEvent::Progress {
                        id: id.to_string(),
                        received,
                        total,
                        speed_bps,
                    },
                );
            }
        }

        if total > 0 && received != total {
            return Err((
                format!("다운로드가 불완전합니다 ({received}/{total} 바이트)"),
                false,
            ));
        }
        file.flush()
            .map_err(|e| (format!("파일 저장 실패: {e}"), false))?;
        let _ = file.sync_all();
        return Ok(received);
    }
}

pub fn spawn_direct_download(
    hwnd: HWND,
    id: String,
    url: String,
    save_path: PathBuf,
    cookie_header: Option<String>,
    cancel_flag: Arc<AtomicBool>,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        if let Some(parent) = save_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let part_name = format!(
            "{}.{}.crdirect.part",
            save_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("download"),
            crate::storage::now_millis()
        );
        let part_path = save_path.with_file_name(part_name);

        let res = direct_download_worker(
            hwnd_raw,
            &id,
            &url,
            &part_path,
            cookie_header.as_deref(),
            &cancel_flag,
        );

        let ev = match res {
            Ok(received) => {
                // Pick a fresh non-colliding filename if the target appeared while downloading
                let mut final_path = save_path.clone();
                if final_path.exists() {
                    let stem = save_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("download");
                    let ext = save_path.extension().and_then(|e| e.to_str());
                    for i in 1..=999 {
                        let cand_name = match ext {
                            Some(e) if !e.is_empty() => format!("{stem} ({i}).{e}"),
                            _ => format!("{stem} ({i})"),
                        };
                        let cand = save_path.with_file_name(cand_name);
                        if !cand.exists() {
                            final_path = cand;
                            break;
                        }
                    }
                }
                let rename_ok = std::fs::rename(&part_path, &final_path).or_else(|_| {
                    std::fs::copy(&part_path, &final_path).map(|_| {
                        let _ = std::fs::remove_file(&part_path);
                    })
                });
                match rename_ok {
                    Ok(()) => DirectDownloadEvent::Finished {
                        id,
                        save_path: final_path.to_string_lossy().to_string(),
                        total_bytes: received,
                    },
                    Err(e) => {
                        let _ = std::fs::remove_file(&part_path);
                        DirectDownloadEvent::Failed {
                            id,
                            message: format!("파일 이동 실패: {e}"),
                            cancelled: false,
                        }
                    }
                }
            }
            Err((message, cancelled)) => {
                let _ = std::fs::remove_file(&part_path);
                DirectDownloadEvent::Failed {
                    id,
                    message,
                    cancelled,
                }
            }
        };
        post_direct_dl_event(hwnd_raw, ev);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_strict() {
        assert_eq!(parse_semver("v2.9.6"), Some((2, 9, 6)));
        assert_eq!(parse_semver("2.9.6-beta.1"), None);
        assert_eq!(parse_semver("2.abc.9"), None);
        assert_eq!(parse_semver("9.9.9-..\\..\\evil"), None);
        assert!(is_newer("2.10.0", "2.9.5"));
        assert!(!is_newer("2.9.6-rc1", "2.9.5"));
    }

    #[test]
    fn updater_url_allowlist() {
        assert!(is_allowed_github_url("https://api.github.com/repos/stickmongus/CrBrowser/releases/latest"));
        assert!(is_allowed_github_url("https://objects.githubusercontent.com/file.exe"));
        assert!(!is_allowed_github_url("http://github.com/file.exe"));
        assert!(!is_allowed_github_url("https://evil-github.com/file.exe"));
    }

    #[test]
    fn direct_download_url_and_header_validation() {
        assert!(is_safe_direct_download_url("https://example.com/app.exe"));
        assert!(is_safe_direct_download_url("http://dl.example.org/file.zip?a=1"));
        assert!(!is_safe_direct_download_url("blob:https://example.com/1234"));
        assert!(!is_safe_direct_download_url("file:///C:/Windows/win.ini"));
        assert!(!is_safe_direct_download_url("javascript:alert(1)"));
        assert!(!is_safe_direct_download_url("data:application/octet-stream;base64,AA=="));
        assert_eq!(sanitize_header_value("a=1; b=2\r\nEvil: x\0"), "a=1; b=2Evil: x");
    }
}
