use crate::storage::now_millis;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_CRX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserExtensionMeta {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub path: String,
    #[serde(default)]
    pub popup_path: Option<String>,
    #[serde(default)]
    pub options_path: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub managed: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug)]
pub struct CrxInstallOutcome {
    pub result: Result<(PathBuf, String), String>,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Extracts a 32-character Chrome Web Store extension ID (`a`-`p`) from a URL or raw ID.
pub fn parse_chrome_store_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let is_ext_id = |s: &str| {
        s.len() == 32 && s.bytes().all(|b| matches!(b, b'a'..=b'p' | b'A'..=b'P'))
    };
    if is_ext_id(trimmed) {
        return Some(trimmed.to_ascii_lowercase());
    }
    let clean = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    for seg in clean.split('/').rev() {
        if is_ext_id(seg) {
            return Some(seg.to_ascii_lowercase());
        }
    }
    None
}

fn resolve_i18n_msg(dir: &Path, raw: &str) -> String {
    let Some(rest) = raw.strip_prefix("__MSG_") else {
        return raw.to_string();
    };
    let Some(key) = rest.strip_suffix("__") else {
        return raw.to_string();
    };
    for locale in ["ko", "en", "en_US"] {
        let p = dir.join("_locales").join(locale).join("messages.json");
        if let Ok(txt) = fs::read_to_string(&p) {
            let trimmed = txt.trim_start_matches('\u{feff}');
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if let Some(m) = v.get(key).and_then(|x| x.get("message")).and_then(|x| x.as_str())
                {
                    if !m.trim().is_empty() {
                        return m.trim().to_string();
                    }
                }
                // Case-insensitive fallback (Chrome i18n keys are case-insensitive)
                if let Some(obj) = v.as_object() {
                    for (k, val) in obj {
                        if k.eq_ignore_ascii_case(key) {
                            if let Some(m) = val.get("message").and_then(|x| x.as_str()) {
                                if !m.trim().is_empty() {
                                    return m.trim().to_string();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    raw.to_string()
}

pub struct ManifestMeta {
    pub name: String,
    pub version: String,
    pub description: String,
    pub popup_path: Option<String>,
    pub options_path: Option<String>,
}

pub fn read_manifest_meta(dir: &Path) -> Result<ManifestMeta, String> {
    let manifest_path = dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|_| "선택한 폴더에 manifest.json이 없습니다".to_string())?;
    let v: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("manifest.json 파싱 실패: {e}"))?;
    let name_raw = v["name"].as_str().unwrap_or("확장 프로그램");
    let name = resolve_i18n_msg(dir, name_raw);
    let version = v["version"].as_str().unwrap_or("").to_string();
    let desc_raw = v["description"].as_str().unwrap_or("");
    let description = resolve_i18n_msg(dir, desc_raw);
    let popup_path = v["action"]["default_popup"]
        .as_str()
        .or_else(|| v["browser_action"]["default_popup"].as_str())
        .or_else(|| v["page_action"]["default_popup"].as_str())
        .map(|s| s.trim_start_matches('/').to_string())
        .filter(|s| !s.is_empty());
    let options_path = v["options_ui"]["page"]
        .as_str()
        .or_else(|| v["options_page"].as_str())
        .map(|s| s.trim_start_matches('/').to_string())
        .filter(|s| !s.is_empty());
    Ok(ManifestMeta {
        name,
        version,
        description,
        popup_path,
        options_path,
    })
}

/// Strips CRX2/CRX3 header (if present) and extracts the inner ZIP payload into `dest_dir`
/// using Windows built-in `tar.exe` (zero extra crates, zero console flash!).
pub fn extract_crx_or_zip_to_dir(bytes: &[u8], dest_dir: &Path) -> Result<PathBuf, String> {
    let zip_offset = if bytes.len() >= 12 && &bytes[0..4] == b"Cr24" {
        let ver = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if ver == 3 {
            let hdr_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            12usize.saturating_add(hdr_len)
        } else if ver == 2 && bytes.len() >= 16 {
            let pk_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let sig_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            16usize.saturating_add(pk_len).saturating_add(sig_len)
        } else {
            return Err(format!("지원하지 않는 CRX 버전입니다 (v{ver})"));
        }
    } else if bytes.len() >= 4 && &bytes[0..2] == b"PK" {
        0
    } else {
        // Fallback: search for PK\x03\x04 ZIP magic
        bytes
            .windows(4)
            .position(|w| w == b"PK\x03\x04")
            .ok_or_else(|| "올바른 CRX 또는 ZIP 확장 패키지가 아닙니다".to_string())?
    };

    if zip_offset >= bytes.len() {
        return Err("손상된 CRX 패키지입니다".to_string());
    }

    let _ = fs::remove_dir_all(dest_dir);
    fs::create_dir_all(dest_dir).map_err(|e| format!("확장 폴더 생성 실패: {e}"))?;

    let tmp_zip = std::env::temp_dir().join(format!(
        "crbrowser_ext_{}_{}.zip",
        std::process::id(),
        now_millis()
    ));
    fs::write(&tmp_zip, &bytes[zip_offset..])
        .map_err(|e| format!("임시 ZIP 저장 실패: {e}"))?;

    let status = Command::new("tar.exe")
        .arg("-xf")
        .arg(&tmp_zip)
        .arg("-C")
        .arg(dest_dir)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output();
    let _ = fs::remove_file(&tmp_zip);

    match status {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let _ = fs::remove_dir_all(dest_dir);
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!("압축 해제 실패: {err}"));
        }
        Err(e) => {
            let _ = fs::remove_dir_all(dest_dir);
            return Err(format!("tar.exe 실행 실패: {e}"));
        }
    }

    // Locate manifest.json (either at root or one nested folder deep)
    if dest_dir.join("manifest.json").is_file() {
        return Ok(dest_dir.to_path_buf());
    }
    if let Ok(entries) = fs::read_dir(dest_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join("manifest.json").is_file() {
                return Ok(p);
            }
        }
    }
    let _ = fs::remove_dir_all(dest_dir);
    Err("압축 해제된 패키지에 manifest.json이 없습니다".to_string())
}

fn winhttp_get_follow(initial_url: &str, max_redirects: usize) -> Result<Vec<u8>, String> {
    let mut current_url = initial_url.to_string();
    for _ in 0..=max_redirects {
        let parsed = url::Url::parse(&current_url).map_err(|e| format!("URL 오류: {e}"))?;
        let host = parsed.host_str().ok_or("호스트 없음")?.to_string();
        let is_https = parsed.scheme() == "https";
        let port = parsed.port_or_known_default().unwrap_or(if is_https { 443 } else { 80 });
        let mut path_q = parsed.path().to_string();
        if let Some(q) = parsed.query() {
            path_q.push('?');
            path_q.push_str(q);
        }

        let ua_w = to_wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");
        let host_w = to_wide(&host);
        let path_w = to_wide(&path_q);

        enum Step {
            Redirect(String),
            Body(Vec<u8>),
        }

        let step = unsafe {
            let h_session = WinHttpOpen(
                PCWSTR(ua_w.as_ptr()),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            );
            if h_session.is_null() {
                return Err("네트워크 초기화 실패".to_string());
            }
            let _ = WinHttpSetTimeouts(h_session, 10_000, 10_000, 15_000, 30_000);
            let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), port, 0);
            if h_connect.is_null() {
                let _ = WinHttpCloseHandle(h_session);
                return Err("서버 연결 실패".to_string());
            }
            let flags = if is_https { WINHTTP_FLAG_SECURE } else { Default::default() };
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
                return Err("요청 생성 실패".to_string());
            }
            if WinHttpSendRequest(h_request, None, None, 0, 0, 0).is_err()
                || WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_err()
            {
                let _ = WinHttpCloseHandle(h_request);
                let _ = WinHttpCloseHandle(h_connect);
                let _ = WinHttpCloseHandle(h_session);
                return Err("스토어 다운로드 요청 실패".to_string());
            }

            let mut status: u32 = 0;
            let mut slen = std::mem::size_of::<u32>() as u32;
            let _ = WinHttpQueryHeaders(
                h_request,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut std::ffi::c_void),
                &mut slen,
                std::ptr::null_mut(),
            );

            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let mut loc_buf = vec![0u16; 2048];
                let mut loc_len = (loc_buf.len() * 2) as u32;
                let ok = WinHttpQueryHeaders(
                    h_request,
                    WINHTTP_QUERY_LOCATION,
                    PCWSTR::null(),
                    Some(loc_buf.as_mut_ptr() as *mut std::ffi::c_void),
                    &mut loc_len,
                    std::ptr::null_mut(),
                )
                .is_ok();
                let _ = WinHttpCloseHandle(h_request);
                let _ = WinHttpCloseHandle(h_connect);
                let _ = WinHttpCloseHandle(h_session);
                if ok && loc_len > 0 {
                    let loc = String::from_utf16_lossy(&loc_buf[..(loc_len as usize / 2)])
                        .trim_end_matches('\0')
                        .to_string();
                    let next = parsed
                        .join(&loc)
                        .map(|u| u.to_string())
                        .unwrap_or(loc);
                    Step::Redirect(next)
                } else {
                    return Err(format!("리다이렉트 위치 없음 (HTTP {status})"));
                }
            } else if status >= 400 {
                let _ = WinHttpCloseHandle(h_request);
                let _ = WinHttpCloseHandle(h_connect);
                let _ = WinHttpCloseHandle(h_session);
                return Err(format!("확장을 다운로드할 수 없습니다 (HTTP {status})"));
            } else {
                let mut out = Vec::new();
                loop {
                    let mut avail: u32 = 0;
                    if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                        break;
                    }
                    let mut buf = vec![0u8; avail.min(65536) as usize];
                    let mut read: u32 = 0;
                    if WinHttpReadData(
                        h_request,
                        buf.as_mut_ptr() as *mut std::ffi::c_void,
                        buf.len() as u32,
                        &mut read,
                    )
                    .is_err()
                        || read == 0
                    {
                        break;
                    }
                    buf.truncate(read as usize);
                    if out.len() + buf.len() > MAX_CRX_BYTES {
                        let _ = WinHttpCloseHandle(h_request);
                        let _ = WinHttpCloseHandle(h_connect);
                        let _ = WinHttpCloseHandle(h_session);
                        return Err("확장 파일이 너무 큽니다 (최대 64MB)".to_string());
                    }
                    out.extend_from_slice(&buf);
                }
                let _ = WinHttpCloseHandle(h_request);
                let _ = WinHttpCloseHandle(h_connect);
                let _ = WinHttpCloseHandle(h_session);
                Step::Body(out)
            }
        };

        match step {
            Step::Redirect(next) => current_url = next,
            Step::Body(b) => return Ok(b),
        }
    }
    Err("리다이렉트 횟수 초과".to_string())
}

pub fn spawn_install_from_store(
    hwnd: HWND,
    msg_id: u32,
    ext_id: String,
    extensions_root: PathBuf,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let crx_url = format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=136.0.7103.93&acceptformat=crx2,crx3&x=id%3D{ext_id}%26uc"
        );
        let result = winhttp_get_follow(&crx_url, 6).and_then(|bytes| {
            if bytes.is_empty() {
                return Err("Chrome 웹 스토어에서 빈 응답이 왔습니다 (확장 ID를 확인해 주세요)".to_string());
            }
            let dest = extensions_root.join(format!("{ext_id}_{}", now_millis()));
            let dir = extract_crx_or_zip_to_dir(&bytes, &dest)?;
            Ok((dir, ext_id))
        });
        let ptr = Box::into_raw(Box::new(CrxInstallOutcome { result }));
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
    });
}
