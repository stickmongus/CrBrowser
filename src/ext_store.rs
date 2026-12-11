use crate::storage::{is_windows_reserved_name, now_millis};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_CRX_BYTES: usize = 64 * 1024 * 1024;
const MAX_ZIP_UNCOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 4096;

static TMP_ZIP_SEQ: AtomicU64 = AtomicU64::new(1);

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

fn lookup_i18n_key(dir: &Path, key: &str, default_locale: Option<&str>) -> Option<String> {
    let mut locales: Vec<&str> = Vec::with_capacity(4);
    if let Some(dl) = default_locale.filter(|s| !s.is_empty()) {
        locales.push(dl);
    }
    for l in ["ko", "en", "en_US"] {
        if !locales.iter().any(|x| x.eq_ignore_ascii_case(l)) {
            locales.push(l);
        }
    }
    for locale in locales {
        if locale.contains("..") || locale.contains('/') || locale.contains('\\') {
            continue;
        }
        let p = dir.join("_locales").join(locale).join("messages.json");
        if let Ok(txt) = fs::read_to_string(&p) {
            let trimmed = txt.trim_start_matches('\u{feff}');
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if let Some(m) = v.get(key).and_then(|x| x.get("message")).and_then(|x| x.as_str())
                {
                    if !m.trim().is_empty() {
                        return Some(m.trim().to_string());
                    }
                }
                if let Some(obj) = v.as_object() {
                    for (k, val) in obj {
                        if k.eq_ignore_ascii_case(key) {
                            if let Some(m) = val.get("message").and_then(|x| x.as_str()) {
                                if !m.trim().is_empty() {
                                    return Some(m.trim().to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn resolve_i18n_msg(dir: &Path, raw: &str, default_locale: Option<&str>) -> String {
    if !raw.contains("__MSG_") {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find("__MSG_") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 6..];
        if let Some(end) = after.find("__") {
            let key = &after[..end];
            if !key.is_empty() {
                if let Some(msg) = lookup_i18n_key(dir, key, default_locale) {
                    out.push_str(&msg);
                } else {
                    out.push_str(&rest[start..start + 6 + end + 2]);
                }
                rest = &after[end + 2..];
                continue;
            }
        }
        out.push_str("__MSG_");
        rest = after;
    }
    out.push_str(rest);
    out
}

fn sanitize_manifest_rel_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches("./").trim_start_matches('/');
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.chars().any(|c| c.is_control())
    {
        return None;
    }
    Some(trimmed.to_string())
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
    let default_locale = v["default_locale"].as_str();
    let name_raw = v["name"].as_str().unwrap_or("확장 프로그램");
    let name = resolve_i18n_msg(dir, name_raw, default_locale);
    let version = v["version"].as_str().unwrap_or("").to_string();
    let desc_raw = v["description"].as_str().unwrap_or("");
    let description = resolve_i18n_msg(dir, desc_raw, default_locale);
    let popup_path = v["action"]["default_popup"]
        .as_str()
        .or_else(|| v["browser_action"]["default_popup"].as_str())
        .or_else(|| v["page_action"]["default_popup"].as_str())
        .and_then(sanitize_manifest_rel_path);
    let options_path = v["options_ui"]["page"]
        .as_str()
        .or_else(|| v["options_page"].as_str())
        .and_then(sanitize_manifest_rel_path);
    Ok(ManifestMeta {
        name,
        version,
        description,
        popup_path,
        options_path,
    })
}

/// Validates ZIP central directory entries BEFORE calling `tar.exe`:
/// blocks ZipSlip (`..`, absolute/UNC/drive paths), symlinks, Windows reserved names,
/// excessive file counts, and Zip bombs.
fn validate_zip_archive(zip: &[u8]) -> Result<(), String> {
    if zip.len() < 22 || &zip[0..2] != b"PK" {
        return Err("올바른 ZIP 아카이브 형식이 아닙니다".to_string());
    }
    // Locate End of Central Directory (EOCD: PK\x05\x06) within the trailing 65KB + 22 bytes
    let search_start = zip.len().saturating_sub(65557);
    let mut eocd_pos = None;
    let mut i = zip.len().saturating_sub(22);
    loop {
        if &zip[i..i + 4] == b"PK\x05\x06" {
            let comment_len = u16::from_le_bytes([zip[i + 20], zip[i + 21]]) as usize;
            if i + 22 + comment_len == zip.len() {
                eocd_pos = Some(i);
                break;
            }
        }
        if i == search_start {
            break;
        }
        i -= 1;
    }
    let eocd = eocd_pos.ok_or_else(|| "ZIP 중앙 디렉터리(EOCD)를 찾을 수 없습니다".to_string())?;
    let total_entries = u16::from_le_bytes([zip[eocd + 10], zip[eocd + 11]]) as usize;
    let cd_size = u32::from_le_bytes([
        zip[eocd + 12],
        zip[eocd + 13],
        zip[eocd + 14],
        zip[eocd + 15],
    ]) as usize;
    let cd_offset = u32::from_le_bytes([
        zip[eocd + 16],
        zip[eocd + 17],
        zip[eocd + 18],
        zip[eocd + 19],
    ]) as usize;

    if total_entries == 0 || total_entries > MAX_ZIP_ENTRIES {
        return Err(format!(
            "확장 패키지 파일 수가 허용 범위를 벗어났습니다 ({total_entries}개)"
        ));
    }
    let cd_end = cd_offset
        .checked_add(cd_size)
        .filter(|&end| end <= eocd)
        .ok_or_else(|| "손상된 ZIP 중앙 디렉터리 오프셋입니다".to_string())?;

    let mut pos = cd_offset;
    let mut total_uncompressed: u64 = 0;
    let mut parsed_entries = 0usize;

    while pos < cd_end {
        if pos + 46 > cd_end || &zip[pos..pos + 4] != b"PK\x01\x02" {
            return Err("손상된 ZIP 파일 엔트리 헤더입니다".to_string());
        }
        let ver_made_by = u16::from_le_bytes([zip[pos + 4], zip[pos + 5]]);
        let uncomp_size = u32::from_le_bytes([
            zip[pos + 24],
            zip[pos + 25],
            zip[pos + 26],
            zip[pos + 27],
        ]) as u64;
        let name_len = u16::from_le_bytes([zip[pos + 28], zip[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([zip[pos + 30], zip[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([zip[pos + 32], zip[pos + 33]]) as usize;
        let ext_attr = u32::from_le_bytes([
            zip[pos + 38],
            zip[pos + 39],
            zip[pos + 40],
            zip[pos + 41],
        ]);

        // Reject Unix symlinks (mode 0120000) to prevent symlink-based arbitrary file reads/writes
        let host_os = ver_made_by >> 8;
        if host_os == 3 {
            let unix_mode = (ext_attr >> 16) & 0o170000;
            if unix_mode == 0o120000 {
                return Err("보안상 심볼릭 링크가 포함된 확장 패키지는 설치할 수 없습니다".to_string());
            }
        }

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        let next_pos = name_end + extra_len + comment_len;
        if next_pos > cd_end {
            return Err("손상된 ZIP 파일 이름 길이입니다".to_string());
        }
        let name = std::str::from_utf8(&zip[name_start..name_end])
            .map_err(|_| "ZIP 엔트리 파일 이름이 유효한 UTF-8이 아닙니다".to_string())?;
        let norm = name.replace('\\', "/");
        if norm.starts_with('/')
            || norm.contains(':')
            || norm.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
        {
            return Err(format!("허용되지 않은 패키지 경로입니다: {name}"));
        }
        for comp in norm.split('/').filter(|c| !c.is_empty()) {
            if comp == "." || comp == ".." || is_windows_reserved_name(comp) {
                return Err(format!("보안상 허용되지 않은 패키지 경로입니다: {name}"));
            }
        }

        total_uncompressed = total_uncompressed.saturating_add(uncomp_size);
        if total_uncompressed > MAX_ZIP_UNCOMPRESSED_BYTES {
            return Err("압축 해제 크기가 허용 한도(256MB)를 초과했습니다".to_string());
        }

        parsed_entries += 1;
        if parsed_entries > MAX_ZIP_ENTRIES {
            return Err("패키지 파일 수가 허용 한도를 초과했습니다".to_string());
        }
        pos = next_pos;
    }

    Ok(())
}

fn system_tar_exe() -> PathBuf {
    if let Ok(sys_root) = std::env::var("SystemRoot") {
        let p = PathBuf::from(sys_root).join("System32").join("tar.exe");
        if p.is_file() {
            return p;
        }
    }
    PathBuf::from(r"C:\Windows\System32\tar.exe")
}

fn create_unique_tmp_zip(data: &[u8]) -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for _ in 0..32 {
        let seq = TMP_ZIP_SEQ.fetch_add(1, Ordering::Relaxed);
        let p = base.join(format!("crbrowser_ext_{pid}_{}_{seq}.zip", now_millis()));
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                f.write_all(data)
                    .map_err(|e| format!("임시 ZIP 저장 실패: {e}"))?;
                return Ok(p);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("임시 ZIP 생성 실패: {e}")),
        }
    }
    Err("임시 ZIP 파일 생성에 실패했습니다".to_string())
}

/// Strips CRX2/CRX3 header (if present), validates the inner ZIP central directory,
/// and extracts safely into `dest_dir` using `%SystemRoot%\System32\tar.exe`.
pub fn extract_crx_or_zip_to_dir(bytes: &[u8], dest_dir: &Path) -> Result<PathBuf, String> {
    if bytes.len() > MAX_CRX_BYTES {
        return Err("확장 파일이 너무 큽니다 (최대 64MB)".to_string());
    }
    let zip_offset = if bytes.len() >= 12 && &bytes[0..4] == b"Cr24" {
        let ver = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if ver == 3 {
            let hdr_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            12usize.saturating_add(hdr_len)
        } else if ver == 2 {
            if bytes.len() < 16 {
                return Err("손상된 CRX2 패키지 헤더입니다".to_string());
            }
            let pk_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let sig_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            16usize.saturating_add(pk_len).saturating_add(sig_len)
        } else {
            return Err(format!("지원하지 않는 CRX 버전입니다 (v{ver})"));
        }
    } else if bytes.len() >= 4 && &bytes[0..2] == b"PK" {
        0
    } else {
        return Err("올바른 CRX 또는 ZIP 확장 패키지가 아닙니다".to_string());
    };

    if zip_offset >= bytes.len() {
        return Err("손상된 CRX 패키지입니다".to_string());
    }

    let zip_slice = &bytes[zip_offset..];
    validate_zip_archive(zip_slice)?;

    let tmp_zip = create_unique_tmp_zip(zip_slice)?;
    let _ = fs::remove_dir_all(dest_dir);
    if let Err(e) = fs::create_dir_all(dest_dir) {
        let _ = fs::remove_file(&tmp_zip);
        return Err(format!("확장 폴더 생성 실패: {e}"));
    }

    let tar_path = system_tar_exe();
    let status = Command::new(&tar_path)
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

fn is_allowed_store_url(parsed: &url::Url) -> bool {
    if !parsed.scheme().eq_ignore_ascii_case("https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    h == "clients2.google.com"
        || h == "clients2.googleusercontent.com"
        || h == "chromewebstore.google.com"
        || h.ends_with(".googleusercontent.com")
        || h.ends_with(".gvt1.com")
        || h.ends_with(".googleapis.com")
}

fn winhttp_get_follow(initial_url: &str, max_redirects: usize) -> Result<Vec<u8>, String> {
    let ua_w = to_wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");
    let h_session = WinHttpHandle(unsafe {
        WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    });
    if h_session.0.is_null() {
        return Err("네트워크 초기화 실패".to_string());
    }
    unsafe {
        let _ = WinHttpSetTimeouts(h_session.0, 10_000, 10_000, 15_000, 30_000);
    }

    let mut current_url = initial_url.to_string();
    let mut read_buf = vec![0u8; 65536];

    for _ in 0..=max_redirects {
        let parsed = url::Url::parse(&current_url).map_err(|e| format!("URL 오류: {e}"))?;
        if !is_allowed_store_url(&parsed) {
            return Err("허용되지 않은 스토어 다운로드 호스트 또는 프로토콜입니다".to_string());
        }
        let host = parsed.host_str().ok_or("호스트 없음")?.to_string();
        let port = parsed.port_or_known_default().unwrap_or(443);
        let mut path_q = parsed.path().to_string();
        if let Some(q) = parsed.query() {
            path_q.push('?');
            path_q.push_str(q);
        }

        let host_w = to_wide(&host);
        let path_w = to_wide(&path_q);

        enum Step {
            Redirect(String),
            Body(Vec<u8>),
        }

        let step = unsafe {
            let h_connect =
                WinHttpHandle(WinHttpConnect(h_session.0, PCWSTR(host_w.as_ptr()), port, 0));
            if h_connect.0.is_null() {
                return Err("서버 연결 실패".to_string());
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
                return Err("요청 생성 실패".to_string());
            }
            // Disable automatic redirects so we explicitly validate HTTPS + host allowlist on every hop
            let disable_redir = WINHTTP_DISABLE_REDIRECTS.to_le_bytes();
            let _ = WinHttpSetOption(
                Some(h_request.0),
                WINHTTP_OPTION_DISABLE_FEATURE,
                Some(&disable_redir),
            );

            if WinHttpSendRequest(h_request.0, None, None, 0, 0, 0).is_err()
                || WinHttpReceiveResponse(h_request.0, std::ptr::null_mut()).is_err()
            {
                return Err("스토어 다운로드 요청 실패".to_string());
            }

            let mut status: u32 = 0;
            let mut slen = std::mem::size_of::<u32>() as u32;
            if WinHttpQueryHeaders(
                h_request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut std::ffi::c_void),
                &mut slen,
                std::ptr::null_mut(),
            )
            .is_err()
            {
                return Err("HTTP 상태 코드 확인 실패".to_string());
            }

            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let mut loc_buf = vec![0u16; 4096];
                let mut loc_len = (loc_buf.len() * 2) as u32;
                let ok = WinHttpQueryHeaders(
                    h_request.0,
                    WINHTTP_QUERY_LOCATION,
                    PCWSTR::null(),
                    Some(loc_buf.as_mut_ptr() as *mut std::ffi::c_void),
                    &mut loc_len,
                    std::ptr::null_mut(),
                )
                .is_ok();
                if ok && loc_len > 0 {
                    let chars = (loc_len as usize / 2).min(loc_buf.len());
                    let loc = String::from_utf16_lossy(&loc_buf[..chars])
                        .trim_end_matches('\0')
                        .to_string();
                    let next = parsed.join(&loc).map(|u| u.to_string()).unwrap_or(loc);
                    Step::Redirect(next)
                } else {
                    return Err(format!("리다이렉트 위치 없음 (HTTP {status})"));
                }
            } else if status != 200 {
                return Err(format!("확장을 다운로드할 수 없습니다 (HTTP {status})"));
            } else {
                let mut out = Vec::new();
                loop {
                    let mut avail: u32 = 0;
                    if WinHttpQueryDataAvailable(h_request.0, &mut avail).is_err() {
                        return Err("확장 다운로드 중 연결이 끊어졌습니다".to_string());
                    }
                    if avail == 0 {
                        break;
                    }
                    let want = (avail as usize).min(read_buf.len());
                    let mut read: u32 = 0;
                    if WinHttpReadData(
                        h_request.0,
                        read_buf.as_mut_ptr() as *mut std::ffi::c_void,
                        want as u32,
                        &mut read,
                    )
                    .is_err()
                    {
                        return Err("확장 다운로드 데이터 읽기 실패".to_string());
                    }
                    if read == 0 {
                        break;
                    }
                    if out.len().saturating_add(read as usize) > MAX_CRX_BYTES {
                        return Err("확장 파일이 너무 큽니다 (최대 64MB)".to_string());
                    }
                    out.extend_from_slice(&read_buf[..read as usize]);
                }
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
    _msg_id: u32,
    ext_id: String,
    extensions_root: PathBuf,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let result = match parse_chrome_store_id(&ext_id) {
            None => Err("올바른 32자리 Chrome 웹 스토어 확장 ID가 아닙니다".to_string()),
            Some(valid_id) => {
                let crx_url = format!(
                    "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=136.0.7103.93&acceptformat=crx2,crx3&x=id%3D{valid_id}%26uc"
                );
                winhttp_get_follow(&crx_url, 6).and_then(|bytes| {
                    if bytes.is_empty() {
                        return Err(
                            "Chrome 웹 스토어에서 빈 응답이 왔습니다 (확장 ID를 확인해 주세요)"
                                .to_string(),
                        );
                    }
                    let seq = TMP_ZIP_SEQ.fetch_add(1, Ordering::Relaxed);
                    let dest = extensions_root.join(format!("{valid_id}_{}_{seq}", now_millis()));
                    let dir = extract_crx_or_zip_to_dir(&bytes, &dest)?;
                    Ok((dir, valid_id))
                })
            }
        };
        crate::window::post_async_event(
            HWND(hwnd_raw as *mut std::ffi::c_void),
            crate::window::AppAsyncEvent::CrxInstall(CrxInstallOutcome { result }),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_url_allowlist_blocks_http_and_ssrf() {
        assert!(is_allowed_store_url(
            &url::Url::parse("https://clients2.google.com/service/update2/crx").unwrap()
        ));
        assert!(is_allowed_store_url(
            &url::Url::parse("https://clients2.googleusercontent.com/crx/blobs/abc").unwrap()
        ));
        assert!(!is_allowed_store_url(
            &url::Url::parse("http://clients2.google.com/service/update2/crx").unwrap()
        ));
        assert!(!is_allowed_store_url(
            &url::Url::parse("https://127.0.0.1/evil.crx").unwrap()
        ));
    }

    #[test]
    fn manifest_rel_path_sanitization() {
        assert_eq!(
            sanitize_manifest_rel_path("/popup.html").as_deref(),
            Some("popup.html")
        );
        assert_eq!(sanitize_manifest_rel_path("../secret.html"), None);
        assert_eq!(sanitize_manifest_rel_path("javascript:alert(1)"), None);
    }
}
