use crate::storage::is_http_or_https_url;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};
use url::Url;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

const MAX_TRANSLATE_CONCURRENT: usize = 6;
const MAX_SUGGEST_CONCURRENT: usize = 4;
const MAX_TRANSLATE_RESP_BYTES: usize = 1024 * 1024;

static ACTIVE_TRANSLATE: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_SUGGEST: AtomicUsize = AtomicUsize::new(0);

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
pub struct UserScript {
    pub id: String,
    pub name: String,
    pub pattern: String, // e.g. "*", "*.naver.com", "youtube.com"
    pub kind: String,    // "js" | "css"
    pub code: String,
    pub enabled: bool,
}

#[derive(Debug)]
pub struct TranslateOutcome {
    pub tab_id: u64,
    pub req_id: u64,
    pub translated: Result<String, String>,
}

#[derive(Debug)]
pub struct BatchTranslateOutcome {
    pub tab_id: u64,
    pub req_id: u64,
    pub results: Result<Vec<String>, String>,
}

#[derive(Debug)]
pub struct SuggestOutcome {
    pub seq: u64,
    pub target_tab_id: Option<u64>,
    pub query: String,
    pub suggestions: Vec<String>,
}

fn host_matches_pattern(host: &str, pat: &str) -> bool {
    if host.is_empty() || pat.is_empty() {
        return false;
    }
    if pat == "*" {
        return true;
    }
    if let Some(suffix) = pat.strip_prefix("*.") {
        if suffix.is_empty() {
            return false;
        }
        host == suffix || host.ends_with(&format!(".{suffix}"))
    } else {
        host == pat || host.ends_with(&format!(".{pat}"))
    }
}

fn path_matches_glob(path: &str, pat: &str) -> bool {
    if pat.is_empty() || pat == "*" || pat == "/*" {
        return true;
    }
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return path.starts_with(pat);
    }
    let mut pos = 0usize;
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if idx == 0 {
            if !path.starts_with(part) {
                return false;
            }
            pos = part.len();
        } else if let Some(rel) = path[pos..].find(part) {
            pos += rel + part.len();
        } else {
            return false;
        }
    }
    if let Some(last) = parts.last() {
        if !last.is_empty() && !path.ends_with(last) {
            return false;
        }
    }
    true
}

/// Checks if a user script's pattern matches the given URL.
/// Empty patterns match nothing; supports `*`, `*://*/*`, `*.domain.com`, `domain.com/path*`,
/// and `https://*.domain.com/path*` without cross-origin substring bypasses.
pub fn matches_pattern(pattern: &str, url_str: &str) -> bool {
    let p = pattern.trim().to_ascii_lowercase();
    if p.is_empty() {
        return false;
    }
    if p == "*" || p == "*://*/*" {
        return true;
    }
    let Ok(parsed) = Url::parse(url_str) else {
        return false;
    };
    let scheme = parsed.scheme().to_ascii_lowercase();
    let host = parsed
        .host_str()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let path_q = match parsed.query() {
        Some(q) => format!("{}?{q}", parsed.path()).to_ascii_lowercase(),
        None => parsed.path().to_ascii_lowercase(),
    };

    for token in p.split([',', ' ']).map(str::trim).filter(|s| !s.is_empty()) {
        if token == "*" || token == "*://*/*" {
            return true;
        }
        let (req_scheme, rest) = if let Some((sc, r)) = token.split_once("://") {
            (Some(sc), r)
        } else {
            (None, token)
        };
        if let Some(sc) = req_scheme {
            if sc != "*" && sc != scheme {
                continue;
            }
        }
        let (host_pat, path_pat) = if let Some((hp, pp)) = rest.split_once('/') {
            (hp.trim_end_matches('.'), Some(format!("/{pp}")))
        } else {
            (rest.trim_end_matches('.'), None)
        };
        if !host_matches_pattern(&host, host_pat) {
            continue;
        }
        match path_pat {
            None => return true,
            Some(pp) if path_matches_glob(&path_q, &pp) => return true,
            _ => {}
        }
    }
    false
}

/// Known tracking query parameters stripped by ClearURLs.
const TRACKING_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "utm_name",
    "utm_reader",
    "utm_referrer",
    "utm_social",
    "utm_social-type",
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "mc_cid",
    "mc_eid",
    "igshid",
    "igsh",
    "ref_src",
    "ref_url",
    "spm",
    "na_nclick",
    "napm",
    "n_media",
    "n_query",
    "n_rank",
    "n_ad_group",
    "n_ad",
    "n_campaign_type",
    "n_keyword_id",
    "n_keyword",
    "n_mall_pid",
    "_hsenc",
    "_hsmi",
    "hsctatracking",
    "mkt_tok",
    "vero_id",
    "oly_anon_id",
    "oly_enc_id",
    "wickedid",
    "rb_clickid",
    "s_cid",
];

/// Returns `Some(cleaned_url)` if any tracking query parameter was removed.
pub fn clean_tracking_url(raw_url: &str) -> Option<String> {
    if !is_http_or_https_url(raw_url) {
        return None;
    }
    let mut parsed = Url::parse(raw_url).ok()?;
    parsed.query()?;
    // `si` is only a share-tracking ID on YouTube / Spotify; keep it on Google Search & auth/session URLs
    let host = parsed.host_str().unwrap_or("").to_lowercase();
    let strip_si = host == "youtu.be"
        || host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "spotify.com"
        || host.ends_with(".spotify.com");

    let mut kept: Vec<(String, String)> = Vec::new();
    let mut removed_any = false;
    for (k, v) in parsed.query_pairs() {
        let kl = k.to_lowercase();
        let is_tracker = if kl == "si" {
            strip_si
        } else {
            kl.starts_with("utm_") || TRACKING_PARAMS.contains(&kl.as_str())
        };
        if is_tracker {
            removed_any = true;
        } else {
            kept.push((k.into_owned(), v.into_owned()));
        }
    }
    if !removed_any {
        return None;
    }
    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in kept {
            ser.append_pair(&k, &v);
        }
        let q = ser.finish();
        parsed.set_query(Some(&q));
    }
    Some(parsed.to_string())
}

/// Pure-Rust standard Base64 decoder (for CDP `Page.captureScreenshot` PNG bytes).
pub fn decode_base64(input: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity((input.len() / 4).saturating_mul(3).saturating_add(3));
    let mut val: u32 = 0;
    let mut bits: i32 = -8;
    for b in input.bytes() {
        let d = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        };
        val = (val << 6) | (d as u32);
        bits += 6;
        if bits >= 0 {
            out.push(((val >> bits) & 0xFF) as u8);
            bits -= 8;
        }
    }
    out
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Translates selected text to Korean via Google Translate's lightweight public endpoint
/// using WinHTTP on a background thread (bounded concurrency, safe async queue).
pub fn spawn_inline_translate(hwnd: HWND, _msg_id: u32, tab_id: u64, req_id: u64, text: String) {
    let prev = ACTIVE_TRANSLATE.fetch_add(1, Ordering::AcqRel);
    if prev >= MAX_TRANSLATE_CONCURRENT {
        ACTIVE_TRANSLATE.fetch_sub(1, Ordering::AcqRel);
        crate::window::post_async_event(
            hwnd,
            crate::window::AppAsyncEvent::Translate(TranslateOutcome {
                tab_id,
                req_id,
                translated: Err("번역 요청이 너무 많습니다. 잠시 후 다시 시도해 주세요.".to_string()),
            }),
        );
        return;
    }
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                ACTIVE_TRANSLATE.fetch_sub(1, Ordering::AcqRel);
            }
        }
        let _g = Guard;
        let translated = translate_to_korean(&text, 600);
        crate::window::post_async_event(
            HWND(hwnd_raw as *mut std::ffi::c_void),
            crate::window::AppAsyncEvent::Translate(TranslateOutcome {
                tab_id,
                req_id,
                translated,
            }),
        );
    });
}

/// Translates a batch of DOM text segments for full-page translation on a background thread.
pub fn spawn_batch_translate(
    hwnd: HWND,
    _msg_id: u32,
    tab_id: u64,
    req_id: u64,
    items: Vec<String>,
) {
    let prev = ACTIVE_TRANSLATE.fetch_add(1, Ordering::AcqRel);
    if prev >= MAX_TRANSLATE_CONCURRENT {
        ACTIVE_TRANSLATE.fetch_sub(1, Ordering::AcqRel);
        crate::window::post_async_event(
            hwnd,
            crate::window::AppAsyncEvent::TranslateBatch(BatchTranslateOutcome {
                tab_id,
                req_id,
                results: Err("번역 요청이 너무 많습니다".to_string()),
            }),
        );
        return;
    }
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                ACTIVE_TRANSLATE.fetch_sub(1, Ordering::AcqRel);
            }
        }
        let _g = Guard;

        let sep = "\n@@CRSEP91@@\n";
        let joined = items
            .iter()
            .map(|s| s.replace("@@CRSEP91@@", " "))
            .collect::<Vec<_>>()
            .join(sep);

        // Estimate URL-encoded byte length (CJK chars expand up to 9x) to avoid HTTP 414
        let est_encoded_len: usize = joined
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() { 1 } else { 3 })
            .sum();

        let translate_individually = |items: &[String]| -> Result<Vec<String>, String> {
            let mut out = Vec::with_capacity(items.len());
            let mut ok_count = 0usize;
            let mut last_err = String::new();
            for it in items {
                match translate_to_korean(it, 500) {
                    Ok(t) => {
                        ok_count += 1;
                        out.push(t);
                    }
                    Err(e) => {
                        last_err = e;
                        out.push(it.clone());
                    }
                }
            }
            if ok_count == 0 && !items.is_empty() {
                Err(if last_err.is_empty() {
                    "번역 실패".to_string()
                } else {
                    last_err
                })
            } else {
                Ok(out)
            }
        };

        let results: Result<Vec<String>, String> = if items.is_empty() {
            Ok(Vec::new())
        } else if est_encoded_len <= 4200 {
            match translate_to_korean(&joined, 3400) {
                Ok(tr) => {
                    let parts: Vec<String> = tr
                        .split("@@CRSEP91@@")
                        .map(|s| s.trim().to_string())
                        .collect();
                    if parts.len() == items.len() {
                        Ok(parts)
                    } else {
                        translate_individually(&items)
                    }
                }
                Err(e) => Err(e),
            }
        } else {
            translate_individually(&items)
        };

        crate::window::post_async_event(
            HWND(hwnd_raw as *mut std::ffi::c_void),
            crate::window::AppAsyncEvent::TranslateBatch(BatchTranslateOutcome {
                tab_id,
                req_id,
                results,
            }),
        );
    });
}

fn translate_to_korean(text: &str, max_chars: usize) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("빈 텍스트입니다".to_string());
    }
    let truncated: String = trimmed.chars().take(max_chars).collect();
    let encoded: String = url::form_urlencoded::byte_serialize(truncated.as_bytes()).collect();
    if encoded.len() > 6000 {
        return Err("번역 텍스트가 너무 깁니다".to_string());
    }
    let path = format!("/translate_a/single?client=gtx&sl=auto&tl=ko&dt=t&q={encoded}");
    let ua_w = to_wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");
    let host_w = to_wide("translate.googleapis.com");
    let path_w = to_wide(&path);

    let bytes = unsafe {
        let h_session = WinHttpHandle(WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if h_session.0.is_null() {
            return Err("네트워크 초기화 실패".to_string());
        }
        let _ = WinHttpSetTimeouts(h_session.0, 8_000, 8_000, 10_000, 12_000);
        let h_connect = WinHttpHandle(WinHttpConnect(h_session.0, PCWSTR(host_w.as_ptr()), 443, 0));
        if h_connect.0.is_null() {
            return Err("번역 서버 연결 실패".to_string());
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

        if WinHttpSendRequest(h_request.0, None, None, 0, 0, 0).is_err()
            || WinHttpReceiveResponse(h_request.0, std::ptr::null_mut()).is_err()
        {
            return Err("번역 요청 실패".to_string());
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
            return Err("번역 응답 상태 확인 실패".to_string());
        }
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }

        let mut out = Vec::new();
        let mut buf = vec![0u8; 32768];
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request.0, &mut avail).is_err() {
                return Err("번역 응답 수신 중 연결이 끊어졌습니다".to_string());
            }
            if avail == 0 {
                break;
            }
            let want = (avail as usize).min(buf.len());
            let mut read: u32 = 0;
            if WinHttpReadData(
                h_request.0,
                buf.as_mut_ptr() as *mut std::ffi::c_void,
                want as u32,
                &mut read,
            )
            .is_err()
            {
                return Err("번역 응답 읽기 실패".to_string());
            }
            if read == 0 {
                break;
            }
            if out.len().saturating_add(read as usize) > MAX_TRANSLATE_RESP_BYTES {
                return Err("번역 응답 크기가 허용 한도를 초과했습니다".to_string());
            }
            out.extend_from_slice(&buf[..read as usize]);
        }
        out
    };

    let v: Value = serde_json::from_slice(&bytes).map_err(|_| "응답 파싱 실패".to_string())?;
    let mut result = String::new();
    if let Some(arr) = v.get(0).and_then(|x| x.as_array()) {
        for seg in arr {
            if let Some(piece) = seg.get(0).and_then(|x| x.as_str()) {
                result.push_str(piece);
            }
        }
    }
    if result.trim().is_empty() {
        Err("번역 결과 없음".to_string())
    } else {
        Ok(result)
    }
}

/// Fetches live autocomplete suggestions from Google or Naver on a background WinHTTP thread.
pub fn spawn_search_suggest(
    hwnd: HWND,
    _msg_id: u32,
    seq: u64,
    target_tab_id: Option<u64>,
    engine: String,
    query: String,
) {
    let prev = ACTIVE_SUGGEST.fetch_add(1, Ordering::AcqRel);
    if prev >= MAX_SUGGEST_CONCURRENT {
        ACTIVE_SUGGEST.fetch_sub(1, Ordering::AcqRel);
        return;
    }
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                ACTIVE_SUGGEST.fetch_sub(1, Ordering::AcqRel);
            }
        }
        let _g = Guard;
        let suggestions = fetch_search_suggestions(&engine, &query);
        crate::window::post_async_event(
            HWND(hwnd_raw as *mut std::ffi::c_void),
            crate::window::AppAsyncEvent::Suggest(SuggestOutcome {
                seq,
                target_tab_id,
                query,
                suggestions,
            }),
        );
    });
}

fn fetch_search_suggestions(engine: &str, query: &str) -> Vec<String> {
    let trimmed = query.trim();
    let char_len = trimmed.chars().count();
    if !(2..=200).contains(&char_len) {
        return Vec::new();
    }
    let encoded: String = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect();
    let is_naver = engine.eq_ignore_ascii_case("naver");
    let (host, path) = if is_naver {
        (
            "ac.search.naver.com",
            format!("/nx/ac?q={encoded}&con=1&frm=nv&ans=2&r_format=json&r_enc=UTF-8&r_unicode=0&t_koreng=1&st=100"),
        )
    } else {
        (
            "suggestqueries.google.com",
            format!("/complete/search?client=firefox&hl=ko&q={encoded}"),
        )
    };

    let ua_w = to_wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");
    let host_w = to_wide(host);
    let path_w = to_wide(&path);

    let bytes = unsafe {
        let h_session = WinHttpHandle(WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if h_session.0.is_null() {
            return Vec::new();
        }
        let _ = WinHttpSetTimeouts(h_session.0, 2_000, 2_000, 2_500, 2_500);
        let h_connect = WinHttpHandle(WinHttpConnect(h_session.0, PCWSTR(host_w.as_ptr()), 443, 0));
        if h_connect.0.is_null() {
            return Vec::new();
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
            return Vec::new();
        }
        if WinHttpSendRequest(h_request.0, None, None, 0, 0, 0).is_err()
            || WinHttpReceiveResponse(h_request.0, std::ptr::null_mut()).is_err()
        {
            return Vec::new();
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
            || status != 200
        {
            return Vec::new();
        }

        let mut out = Vec::new();
        let mut buf = vec![0u8; 16384];
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request.0, &mut avail).is_err() {
                return Vec::new();
            }
            if avail == 0 {
                break;
            }
            let want = (avail as usize).min(buf.len());
            let mut read: u32 = 0;
            if WinHttpReadData(
                h_request.0,
                buf.as_mut_ptr() as *mut std::ffi::c_void,
                want as u32,
                &mut read,
            )
            .is_err()
            {
                return Vec::new();
            }
            if read == 0 {
                break;
            }
            out.extend_from_slice(&buf[..read as usize]);
            if out.len() > 65536 {
                break;
            }
        }
        out
    };

    if bytes.is_empty() {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
        return Vec::new();
    };
    let mut results = Vec::new();
    if is_naver {
        if let Some(arr) = v
            .get("items")
            .and_then(|x| x.get(0))
            .and_then(|x| x.as_array())
        {
            for item in arr {
                if let Some(s) = item.get(0).and_then(|x| x.as_str()) {
                    let s = s.trim();
                    if !s.is_empty()
                        && !s.eq_ignore_ascii_case(trimmed)
                        && !results.iter().any(|r: &String| r.eq_ignore_ascii_case(s))
                    {
                        results.push(s.to_string());
                        if results.len() >= 5 {
                            break;
                        }
                    }
                }
            }
        }
    } else if let Some(arr) = v.get(1).and_then(|x| x.as_array()) {
        for item in arr {
            if let Some(s) = item.as_str() {
                let s = s.trim();
                if !s.is_empty()
                    && !s.eq_ignore_ascii_case(trimmed)
                    && !results.iter().any(|r: &String| r.eq_ignore_ascii_case(s))
                {
                    results.push(s.to_string());
                    if results.len() >= 5 {
                        break;
                    }
                }
            }
        }
    }
    results
}

/// Early document_start YouTube Ad Blocker & Anti-Breakage Guard (aligned with live uBlock Origin `quick-fixes`):
/// 1. Renames `"adPlacements"` / `"adSlots"` -> `"no_ads"` on `/youtubei/v1/player`, `/youtubei/v1/get_watch`,
///    `/playlist?`, `/watch?` (leaving `playerAds` untouched on XHR/fetch per uBlock quick-fixes) and prunes
///    initial/feed ad cards & Shorts ad flags without breaking YouTube hydration.
/// 2. Neutralizes YouTube's `onAbnormalityDetected` Promise hook & 17s anti-adblock delay timer.
/// 3. Auto-recovers on `UNPLAYABLE` / error `282054944` / `onSnackbarMessage` / `Uint8Array(104|105)` /
///    `0.00 s`+`0x0` buffering stalls and SSAP ads using INNERTUBE `channel`/`oaeb`/`eafg` fallback reloads.
pub const YOUTUBE_ADBLOCK_EARLY_JS: &str = r#"
(function() {
  const h = (location.hostname || '').toLowerCase();
  if (!(h === 'youtube.com' || h.endsWith('.youtube.com') || h === 'youtube-nocookie.com' || h.endsWith('.youtube-nocookie.com'))) return;
  if (window.__crYtEarlyInstalled) return;
  window.__crYtEarlyInstalled = true;

  function isAdItem(it) {
    if (!it || typeof it !== 'object') return false;
    if (it.adSlotRenderer || it.promotedSparklesWebRenderer || it.inFeedAdLayoutRenderer
      || it.statementBannerRenderer || it.primetimePromoRenderer || it.bannerPromoRenderer) {
      return true;
    }
    if (it.richItemRenderer && it.richItemRenderer.content) {
      const c = it.richItemRenderer.content;
      if (c.adSlotRenderer || c.promotedSparklesWebRenderer || c.displayAdRenderer) return true;
    }
    return false;
  }

  function cleanInitialAds(obj, stripPlayerAds) {
    if (!obj || typeof obj !== 'object') return obj;
    try {
      if (Array.isArray(obj)) {
        for (let i = 0; i < obj.length; i++) {
          if (obj[i] && typeof obj[i] === 'object') cleanInitialAds(obj[i], stripPlayerAds);
        }
        return obj;
      }
      if ('adPlacements' in obj) delete obj.adPlacements;
      if ('adSlots' in obj) delete obj.adSlots;
      if ('legacyImportant' in obj) delete obj.legacyImportant;
      if (stripPlayerAds && 'playerAds' in obj) delete obj.playerAds;
      if (obj.auxiliaryUi && obj.auxiliaryUi.messageRenderers) {
        delete obj.auxiliaryUi.messageRenderers.bkaEnforcementMessageViewModel;
        delete obj.auxiliaryUi.messageRenderers.enforcementMessageViewModel;
      }
      if (obj.playerResponse && typeof obj.playerResponse === 'object') {
        cleanInitialAds(obj.playerResponse, stripPlayerAds);
      }
      if (obj.endpoint && obj.endpoint.watchEndpoint
        && obj.endpoint.watchEndpoint.unserializedPrefetchData
        && obj.endpoint.watchEndpoint.unserializedPrefetchData.playerResponse) {
        cleanInitialAds(obj.endpoint.watchEndpoint.unserializedPrefetchData.playerResponse, false);
      }
      if (Array.isArray(obj.entries)) {
        for (const ent of obj.entries) {
          const ep = ent && ent.command && ent.command.reelWatchEndpoint;
          if (ep && ep.adClientParams && 'isAd' in ep.adClientParams) {
            delete ep.adClientParams.isAd;
          }
        }
      }
      if (Array.isArray(obj.onResponseReceivedEndpoints)) {
        for (const ep of obj.onResponseReceivedEndpoints) {
          if (ep && ep.appendContinuationItemsAction && Array.isArray(ep.appendContinuationItemsAction.continuationItems)) {
            ep.appendContinuationItemsAction.continuationItems = ep.appendContinuationItemsAction.continuationItems.filter((it) => !isAdItem(it));
          }
        }
      }
      if (Array.isArray(obj.onResponseReceivedActions)) {
        for (const act of obj.onResponseReceivedActions) {
          if (act && act.appendContinuationItemsAction && Array.isArray(act.appendContinuationItemsAction.continuationItems)) {
            act.appendContinuationItemsAction.continuationItems = act.appendContinuationItemsAction.continuationItems.filter((it) => !isAdItem(it));
          }
        }
      }
      const tabs = obj.contents && obj.contents.twoColumnBrowseResultsRenderer && obj.contents.twoColumnBrowseResultsRenderer.tabs;
      if (Array.isArray(tabs)) {
        for (const tb of tabs) {
          const grid = tb && tb.tabRenderer && tb.tabRenderer.content && tb.tabRenderer.content.richGridRenderer;
          if (grid && Array.isArray(grid.contents)) {
            grid.contents = grid.contents.filter((it) => !isAdItem(it));
          }
        }
      }
      const secList = obj.contents && obj.contents.twoColumnSearchResultsRenderer
        && obj.contents.twoColumnSearchResultsRenderer.primaryContents
        && obj.contents.twoColumnSearchResultsRenderer.primaryContents.sectionListRenderer;
      if (secList && Array.isArray(secList.contents)) {
        for (const sec of secList.contents) {
          const items = sec && sec.itemSectionRenderer && sec.itemSectionRenderer.contents;
          if (Array.isArray(items)) {
            sec.itemSectionRenderer.contents = items.filter((it) => !isAdItem(it));
          }
        }
      }
      const watchSide = obj.contents && obj.contents.twoColumnWatchNextResults
        && obj.contents.twoColumnWatchNextResults.secondaryResults
        && obj.contents.twoColumnWatchNextResults.secondaryResults.secondaryResults;
      if (watchSide && Array.isArray(watchSide.results)) {
        watchSide.results = watchSide.results.filter((it) => !isAdItem(it));
      }
    } catch {}
    return obj;
  }

  // 1. Neutralize YouTube's `onAbnormalityDetected` Promise hook & 17s anti-adblock stall timer
  try {
    window.Promise.prototype.then = new Proxy(window.Promise.prototype.then, {
      apply(target, thisArg, args) {
        const fn = args && args[0];
        if (typeof fn === 'function' && Function.prototype.toString.call(fn).includes('onAbnormalityDetected')) {
          args[0] = function() {};
        }
        return Reflect.apply(target, thisArg, args);
      },
    });
  } catch {}
  try {
    window.setTimeout = new Proxy(window.setTimeout, {
      apply(target, thisArg, args) {
        if (args && args.length >= 2 && Number(args[1]) === 17000 && typeof args[0] === 'function') {
          try {
            if (Function.prototype.toString.call(args[0]).includes('[native code]')) {
              args[1] = 17;
            }
          } catch {}
        }
        return Reflect.apply(target, thisArg, args);
      },
    });
  } catch {}

  // 2. Intercept window.ytInitialPlayerResponse & window.ytInitialData at document_start
  try {
    let currentPr = cleanInitialAds(window.ytInitialPlayerResponse, true);
    Object.defineProperty(window, 'ytInitialPlayerResponse', {
      configurable: true,
      get() { return currentPr; },
      set(val) { currentPr = cleanInitialAds(val, true); },
    });
  } catch {}
  try {
    let currentData = cleanInitialAds(window.ytInitialData, false);
    Object.defineProperty(window, 'ytInitialData', {
      configurable: true,
      get() { return currentData; },
      set(val) { currentData = cleanInitialAds(val, false); },
    });
  } catch {}

  const isPlayerOrWatchApi = (url) => {
    if (!url) return false;
    const s = String(url);
    return s.includes('/youtubei/v1/player')
      || s.includes('/youtubei/v1/get_watch')
      || s.includes('/playlist?list=')
      || s.includes('/watch?')
      || s.includes('/youtubei/v1/navigation/resolve_url');
  };

  // Surgical string key rename (mirrors uBlock `trusted-rpfr` / `replace` without mutating `playerAds` or JSON structure)
  const patchPlayerResponseText = (rawText, url) => {
    if (typeof rawText !== 'string') return null;
    const isGetWatch = String(url).includes('/youtubei/v1/get_watch');
    const hasSlots = rawText.includes('"adSlots"');
    const hasPlacements = !isGetWatch && rawText.includes('"adPlacements"');
    if (!hasSlots && !hasPlacements) return null;
    let out = rawText;
    if (hasSlots) out = out.replace(/"adSlots"/g, '"no_ads"');
    if (hasPlacements) out = out.replace(/"adPlacements"/g, '"no_ads"');
    return out;
  };

  // 3. Proxy window.fetch (narrowly scoped to player/watch APIs, preserving native Response props)
  const makeFetchProxy = (origFetch) => new Proxy(origFetch, {
    apply(target, thisArg, args) {
      const input = args && args[0];
      const url = typeof input === 'string'
        ? input
        : (input instanceof URL ? input.href : (input && input.url) || '');
      const p = Reflect.apply(target, thisArg, args);
      if (!isPlayerOrWatchApi(url)) return p;
      return p.then(async (res) => {
        if (!res || !res.ok) return res;
        try {
          const ct = (res.headers && res.headers.get('content-type')) || '';
          if (!ct.includes('json')) return res;
          const clone = res.clone();
          const rawText = await clone.text();
          const body = patchPlayerResponseText(rawText, url);
          if (body === null) return res;
          const headers = new Headers(res.headers);
          headers.delete('content-length');
          headers.delete('content-encoding');
          const patched = new Response(body, {
            status: res.status,
            statusText: res.statusText,
            headers,
          });
          try {
            Object.defineProperties(patched, {
              url: { value: res.url, configurable: true },
              type: { value: res.type, configurable: true },
              redirected: { value: res.redirected, configurable: true },
            });
          } catch {}
          return patched;
        } catch {
          return res;
        }
      });
    },
  });

  if (typeof window.fetch === 'function') {
    window.fetch = makeFetchProxy(window.fetch);
    // Propagate fetch proxy into blank same-origin helper iframes (mirrors uBlock `trusted-prevent-dom-bypass`)
    try {
      const origAppend = Node.prototype.appendChild;
      Node.prototype.appendChild = new Proxy(origAppend, {
        apply(target, thisArg, args) {
          const node = Reflect.apply(target, thisArg, args);
          try {
            if (node && node.tagName === 'IFRAME' && node.contentWindow && typeof node.contentWindow.fetch === 'function') {
              const cw = node.contentWindow;
              if (!cw.__crFetchPatched) {
                cw.__crFetchPatched = true;
                cw.fetch = makeFetchProxy(cw.fetch);
              }
            }
          } catch {}
          return node;
        },
      });
    } catch {}
  }

  // 4. Intercept XMLHttpRequest JSON responses for player/watch APIs
  const origOpen = XMLHttpRequest.prototype.open;
  const origRespText = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, 'responseText');
  const origResp = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, 'response');
  if (origOpen && origRespText && origRespText.get) {
    XMLHttpRequest.prototype.open = new Proxy(origOpen, {
      apply(target, thisArg, args) {
        thisArg.__crYtUrl = args && args[1] ? String(args[1]) : '';
        thisArg.__crYtFiltered = undefined;
        return Reflect.apply(target, thisArg, args);
      },
    });
    Object.defineProperty(XMLHttpRequest.prototype, 'responseText', {
      configurable: true,
      get() {
        const raw = origRespText.get.call(this);
        if (this.readyState === 4 && isPlayerOrWatchApi(this.__crYtUrl)) {
          if (this.__crYtFiltered === undefined) {
            const patched = patchPlayerResponseText(raw, this.__crYtUrl);
            this.__crYtFiltered = patched !== null ? patched : raw;
          }
          return this.__crYtFiltered;
        }
        return raw;
      },
    });
    if (origResp && origResp.get) {
      Object.defineProperty(XMLHttpRequest.prototype, 'response', {
        configurable: true,
        get() {
          const raw = origResp.get.call(this);
          if (this.readyState === 4 && isPlayerOrWatchApi(this.__crYtUrl)) {
            if (typeof raw === 'string') {
              if (this.__crYtFiltered === undefined) {
                const patched = patchPlayerResponseText(raw, this.__crYtUrl);
                this.__crYtFiltered = patched !== null ? patched : raw;
              }
              return this.__crYtFiltered;
            }
            if (raw && typeof raw === 'object') {
              return cleanInitialAds(raw, false);
            }
          }
          return raw;
        },
      });
    }
  }

  // 5. Full live uBlock Origin `quick-fixes` recovery engine:
  //    - `Map.prototype.has('onSnackbarMessage')` + `Array.prototype.push(Uint8Array(104|105))`
  //    - `0.00 s` / `0x0` buffering stall detection
  //    - `UNPLAYABLE` / `answer/3037019` / error `282054944` recovery (watch, embed, and shorts)
  //    - SSAP server-side ad seek skip
  try {
    let baseClientUa = null;
    const defaultQueue = () => location.pathname.startsWith('/embed/') ? ['channel', 'eafg'] : ['channel', 'oaeb', 'eafg'];
    let fallbackQueue = defaultQueue();
    let stallArmed = false;
    let lastRecoveredKey = '';
    let lastRecoverAt = 0;

    const getClientObj = () => window.ytcfg && window.ytcfg.data_ && window.ytcfg.data_.INNERTUBE_CONTEXT && window.ytcfg.data_.INNERTUBE_CONTEXT.client;
    const setFallbackTag = (tag) => {
      const cli = getClientObj();
      if (!cli || typeof cli.userAgent !== 'string') return;
      if (baseClientUa === null) baseClientUa = cli.userAgent;
      if (tag) {
        const m = baseClientUa.match(/Mozilla\/5\.0 \([^)]+/);
        cli.userAgent = m ? baseClientUa.replace(m[0], m[0] + '; ' + tag) : baseClientUa;
      } else {
        cli.userAgent = baseClientUa;
      }
    };

    const getPlayerSnapshot = () => {
      const player = document.getElementById('movie_player') || document.querySelector('#shorts-player');
      return {
        player,
        response: player && typeof player.getPlayerResponse === 'function' ? player.getPlayerResponse() : null,
        stats: player && typeof player.getStatsForNerds === 'function' ? player.getStatsForNerds() : null,
        progress: player && typeof player.getProgressState === 'function' ? player.getProgressState() : null,
        isBuffering: !!(player && typeof player.getPlayerStateObject === 'function' && player.getPlayerStateObject() && player.getPlayerStateObject().isBuffering),
      };
    };

    const isZeroBufferStall = (isBuffering, stats, queue) =>
      isBuffering && stats && stats.buffer_health_seconds === '0.00 s' && stats.resolution === '0x0' && queue.length > 0;

    const armStallRecovery = () => {
      try {
        const { player, response, stats, isBuffering } = getPlayerSnapshot();
        if (!stallArmed && player && isZeroBufferStall(isBuffering, stats, fallbackQueue)) {
          const baseUrl = response && response.playbackTracking && response.playbackTracking.videostatsPlaybackUrl && response.playbackTracking.videostatsPlaybackUrl.baseUrl;
          if (typeof baseUrl === 'string' && baseUrl.includes('reloadxhr')) {
            fallbackQueue = fallbackQueue.slice(1);
          }
          stallArmed = true;
        }
      } catch {}
    };

    // Hook YouTube's internal stall/enforcement signals (exact uBlock quick-fixes hooks)
    try {
      window.Map.prototype.has = new Proxy(window.Map.prototype.has, {
        apply(target, thisArg, args) {
          if (args && args[0] === 'onSnackbarMessage' && !stallArmed) {
            armStallRecovery();
          }
          return Reflect.apply(target, thisArg, args);
        },
      });
    } catch {}
    try {
      window.Array.prototype.push = new Proxy(window.Array.prototype.push, {
        apply(target, thisArg, args) {
          const item = args && args[0];
          if (item && typeof item === 'object' && item.constructor && item.constructor.name === 'Uint8Array'
            && item.buffer && item.buffer.byteLength === item.length
            && (item.length === 104 || item.length === 105)) {
            armStallRecovery();
          }
          return Reflect.apply(target, thisArg, args);
        },
      });
    } catch {}

    // Inject fallback clientScreen/params on outbound YouTube player/attestation/embed payloads when tagged
    JSON.stringify = new Proxy(JSON.stringify, {
      apply(target, thisArg, args) {
        try {
          const obj = args && args[0];
          if (obj && typeof obj === 'object' && obj.context && obj.context.client && typeof obj.context.client.userAgent === 'string') {
            const ua = obj.context.client.userAgent;
            if (obj.createCommentParams) {
              obj.context.client.userAgent = ua.replace(/; (channel|oaeb|eafg|yaf4)\b/g, '');
            } else if (obj.attestationRequest) {
              if (ua.includes('channel') && obj.context.client.clientName === 'WEB') {
                obj.context.client.clientScreen = 'CHANNEL';
              }
              if (ua.includes('oaeb')) obj.params = 'oAEBogYBLg';
              else if (ua.includes('eafg')) obj.params = 'eAFgAQ';
              if (/(?:channel|oaeb|eafg|yaf4)/.test(ua) && obj.playbackContext && obj.playbackContext.contentPlaybackContext && typeof obj.playbackContext.contentPlaybackContext.referer === 'string') {
                if (!obj.playbackContext.contentPlaybackContext.referer.endsWith('#reloadxhr')) {
                  obj.playbackContext.contentPlaybackContext.referer += '#reloadxhr';
                }
              }
            } else if (obj.serializedThirdPartyEmbedConfig) {
              if (ua.includes('channel') && obj.context.client.clientName === 'WEB_EMBEDDED_PLAYER') {
                obj.context.client.clientScreen = 'CHANNEL';
              }
              if (ua.includes('eafg')) obj.params = 'eAFgAQ';
            }
            if (/(?:channel|eafg|yaf4)/.test(ua) && obj.context.thirdParty && obj.context.thirdParty.embeddedPlayerContext && typeof obj.context.thirdParty.embeddedPlayerContext.referer === 'string') {
              if (!obj.context.thirdParty.embeddedPlayerContext.referer.endsWith('#reloadxhr')) {
                obj.context.thirdParty.embeddedPlayerContext.referer += '#reloadxhr';
              }
            }
          }
        } catch {}
        return Reflect.apply(target, thisArg, args);
      },
    });

    const getVisibleErrorText = () => {
      const nodes = [
        document.getElementById('error-screen'),
        document.querySelector('#movie_player .ytp-error'),
        document.querySelector('.ytp-error-content-wrap'),
        document.querySelector('yt-playability-error-supported-renderers'),
      ];
      let combined = '';
      for (const el of nodes) {
        if (!el || el.hasAttribute('hidden')) continue;
        try {
          const cs = getComputedStyle(el);
          if (cs && (cs.display === 'none' || cs.visibility === 'hidden')) continue;
        } catch {}
        const txt = (el.textContent || '').trim();
        if (txt) combined += ' ' + txt;
      }
      return combined;
    };

    const triggerReload = (player, vid, startSec, tag) => {
      const now = Date.now();
      if (now - lastRecoverAt < 1800) return;
      const key = vid + ':' + (tag || 'reset');
      if (key === lastRecoveredKey && now - lastRecoverAt < 8000) return;
      lastRecoveredKey = key;
      lastRecoverAt = now;
      stallArmed = false;
      setFallbackTag(tag || '');
      if (player && typeof player.loadVideoById === 'function' && vid) {
        player.loadVideoById(vid, startSec);
      }
    };

    const checkPlayerRecovery = () => {
      try {
        if (location.href.startsWith('https://www.youtube.com/tv#/')) return;
        const masthead = document.getElementById('masthead');
        if (masthead && masthead.getAttribute('logo-type') === 'YOUTUBE_PREMIUM_LOGO') return;
        const path = location.pathname;
        const isWatch = path === '/watch' || path.startsWith('/embed/') || path.startsWith('/shorts/');
        if (!isWatch) {
          fallbackQueue = defaultQueue();
          stallArmed = false;
          setFallbackTag('');
          return;
        }
        const { player, response: resp, stats, progress: prog, isBuffering } = getPlayerSnapshot();
        if (!player) return;

        // SSAP server-side ad seek skip
        if (stats && typeof stats.debug_info === 'string' && stats.debug_info.startsWith('SSAP, AD') && prog && prog.duration > 0) {
          if (typeof player.seekTo === 'function') player.seekTo(prog.duration);
          return;
        }

        const errDomText = getVisibleErrorText();
        const hasDom282 = errDomText.includes('282054944');
        const ps = resp && resp.playabilityStatus;
        const vid = (resp && resp.videoDetails && resp.videoDetails.videoId)
          || new URLSearchParams(location.search).get('v')
          || (path.startsWith('/shorts/') ? path.slice('/shorts/'.length).split(/[/?#]/)[0] : '');
        const startSec = (resp && resp.playerConfig && resp.playerConfig.playbackStartConfig && resp.playerConfig.playbackStartConfig.startSeconds)
          || parseInt(new URLSearchParams(location.search).get('t') || '0', 10)
          || 0;

        if (hasDom282 || (ps && (ps.status === 'UNPLAYABLE' || ps.status === 'ERROR'))) {
          const err = ps && ps.errorScreen;
          if (err && err.playerErrorMessageRenderer && err.playerErrorMessageRenderer.playerCaptchaViewModel) return;
          const errStr = JSON.stringify(err || '') + ' ' + errDomText;
          const isAntiAdblockErr = hasDom282
            || errStr.includes('3037019')
            || errStr.includes('282054944')
            || errStr.includes('WEB_PAGE_TYPE_UNKNOWN');
          if (!isAntiAdblockErr) return;

          const tag = fallbackQueue.shift();
          triggerReload(player, vid, startSec, tag || '');
          return;
        }

        if (fallbackQueue.length === 0) {
          stallArmed = false;
          setFallbackTag('');
          return;
        }

        if (isZeroBufferStall(isBuffering, stats, fallbackQueue) && stallArmed && vid) {
          const tag = fallbackQueue[0];
          triggerReload(player, vid, startSec, tag);
        }
      } catch {}
    };

    const startRecoveryLoop = () => {
      checkPlayerRecovery();
      setInterval(checkPlayerRecovery, 800);
      try {
        let moTimer = 0;
        const mo = new MutationObserver(() => {
          if (!moTimer) {
            moTimer = setTimeout(() => { moTimer = 0; checkPlayerRecovery(); }, 180);
          }
        });
        mo.observe(document.documentElement || document, { childList: true, subtree: true });
      } catch {}
      window.addEventListener('yt-navigate-finish', () => {
        fallbackQueue = defaultQueue();
        stallArmed = false;
        lastRecoveredKey = '';
        setTimeout(checkPlayerRecovery, 350);
      });
    };
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', startRecoveryLoop, { once: true });
    } else {
      startRecoveryLoop();
    }
  } catch {}
})();
"#;

/// YouTube Enhancer: anti-adblock modal neutralizer + Shorts sponsored skip +
/// fallback ad fast-forward/skip + speed hotkeys ([ / ] / \).
pub const YOUTUBE_ENHANCER_JS: &str = r#"
(function() {
  const h = (location.hostname || '').toLowerCase();
  if (!(h === 'youtube.com' || h.endsWith('.youtube.com'))) return;
  if (window.__crYtEnhancer) return;
  window.__crYtEnhancer = true;

  let savedRate = 1;
  let wasMuted = false;
  let inAd = false;
  let adVideoRef = null;
  let lastShortsSkipAt = 0;

  function showHud(msg) {
    let hud = document.getElementById('__cr_yt_hud');
    if (!hud) {
      hud = document.createElement('div');
      hud.id = '__cr_yt_hud';
      hud.style.cssText = 'position:fixed;top:72px;right:24px;z-index:2147483647;padding:7px 14px;border-radius:10px;background:rgba(20,22,29,0.88);color:#eef1f7;border:1px solid rgba(255,255,255,0.14);font:600 13px "Segoe UI",sans-serif;pointer-events:none;transition:opacity .2s;box-shadow:0 8px 24px rgba(0,0,0,0.4);';
      document.documentElement.appendChild(hud);
    }
    hud.textContent = msg;
    hud.style.opacity = '1';
    clearTimeout(hud.__t);
    hud.__t = setTimeout(() => { hud.style.opacity = '0'; }, 1300);
  }

  function dismissAntiAdblockModal() {
    const enf = document.querySelector('ytd-enforcement-message-view-model');
    if (!enf) return;
    const dialog = enf.closest('tp-yt-paper-dialog') || enf;
    try {
      const dismissBtn = dialog.querySelector('#dismiss-button button, button[aria-label="닫기"], button[aria-label="Close"]');
      if (dismissBtn) dismissBtn.click();
    } catch {}
    try { dialog.style.display = 'none'; } catch {}
    document.querySelectorAll('tp-yt-iron-overlay-backdrop').forEach((bd) => {
      try { bd.remove(); } catch {}
    });
    const video = document.querySelector('video.html5-main-video');
    if (video && video.paused && video.readyState >= 2) {
      try { video.play().catch(() => {}); } catch {}
    }
  }

  function skipShortsSponsoredAd() {
    if (!location.pathname.startsWith('/shorts/')) return;
    const now = Date.now();
    if (now - lastShortsSkipAt < 900) return;
    const activeReel = document.querySelector('ytd-reel-video-renderer[is-active]');
    if (!activeReel) return;
    const isAd = activeReel.querySelector('ytd-ad-slot-renderer, ad-badge-view-model, [is-ad], .ytd-ad-slot-renderer');
    if (!isAd) return;
    const nextBtn = document.querySelector('#navigation-button-down button, button[aria-label*="다음"], button[aria-label*="Next"]');
    if (nextBtn) {
      lastShortsSkipAt = now;
      try { nextBtn.click(); } catch {}
    }
  }

  function tickAds() {
    if (document.hidden) return;
    dismissAntiAdblockModal();
    skipShortsSponsoredAd();

    const player = document.getElementById('movie_player');
    const video = document.querySelector('video.html5-main-video');
    const skipBtn = document.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-container button');
    if (skipBtn && skipBtn.offsetParent !== null) {
      try { skipBtn.click(); } catch {}
    }
    // Mute any fallback ad safely WITHOUT tampering playbackRate=16 or jumping currentTime,
    // which triggers YouTube's anti-tampering error 282054944.
    const adShowing = player && (player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting'));
    if (adShowing && video) {
      if (!inAd || adVideoRef !== video) {
        inAd = true;
        adVideoRef = video;
        wasMuted = video.muted;
        savedRate = video.playbackRate || 1;
      }
      video.muted = true;
    } else if (inAd && video) {
      inAd = false;
      adVideoRef = null;
      video.muted = wasMuted;
      try { video.playbackRate = savedRate; } catch {}
    }
  }

  setInterval(tickAds, 300);

  window.addEventListener('keydown', (e) => {
    const path = typeof e.composedPath === 'function' ? e.composedPath() : [e.target];
    for (const el of path) {
      const tag = (el && el.tagName || '').toLowerCase();
      if (tag === 'input' || tag === 'textarea' || (el && el.isContentEditable)) return;
    }
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const video = document.querySelector('video.html5-main-video');
    if (!video) return;
    if (e.key === ']') {
      e.preventDefault();
      const r = Math.min(4, Math.round((video.playbackRate + 0.25) * 100) / 100);
      video.playbackRate = r; savedRate = r; showHud('재생 속도 ' + r + 'x');
    } else if (e.key === '[') {
      e.preventDefault();
      const r = Math.max(0.25, Math.round((video.playbackRate - 0.25) * 100) / 100);
      video.playbackRate = r; savedRate = r; showHud('재생 속도 ' + r + 'x');
    } else if (e.key === '\\') {
      e.preventDefault();
      video.playbackRate = 1; savedRate = 1; showHud('재생 속도 1.0x');
    }
  }, true);
})();
"#;

pub const YOUTUBE_HIDE_SHORTS_JS: &str = r#"
(function() {
  const h = (location.hostname || '').toLowerCase();
  if (!(h === 'youtube.com' || h.endsWith('.youtube.com'))) return;
  if (document.getElementById('__cr_yt_shorts_css')) return;
  const st = document.createElement('style');
  st.id = '__cr_yt_shorts_css';
  st.textContent = `
    ytd-reel-shelf-renderer,
    ytd-rich-shelf-renderer[is-shorts],
    ytd-guide-entry-renderer a[title="Shorts"],
    ytd-mini-guide-entry-renderer[aria-label="Shorts"],
    ytd-rich-section-renderer:has(ytd-rich-shelf-renderer[is-shorts]) {
      display: none !important;
    }
  `;
  (document.head || document.documentElement).appendChild(st);
})();
"#;

/// Cookie / GDPR Consent Banner Auto-Blocker
pub const COOKIE_BLOCKER_JS: &str = r#"
(function() {
  if (window.__crCookieBlocker) return;
  window.__crCookieBlocker = true;
  const st = document.createElement('style');
  st.id = '__cr_cookie_css';
  st.textContent = `
    #onetrust-consent-sdk, #onetrust-banner-sdk, .onetrust-pc-dark-filter,
    #CybotCookiebotDialog, #CybotCookiebotDialogBodyUnderlay,
    .qc-cmp2-container, #didomi-host, .didomi-popup-backdrop,
    #truste-consent-track, .truste_overlay, .truste_box_overlay,
    #klaro, .osano-cm-window, .fc-consent-root,
    #cookie-law-info-bar, .cc-window, .cookie-consent-banner,
    [id*="cookie-banner"], [id*="cookieBanner"], [class*="cookie-banner"],
    [class*="CookieBanner"], [aria-label*="cookie" i][role="dialog"] {
      display: none !important;
      visibility: hidden !important;
      pointer-events: none !important;
    }
  `;
  (document.head || document.documentElement).appendChild(st);

  const unlockScroll = () => {
    if (document.body && getComputedStyle(document.body).overflow === 'hidden') {
      const hasConsent = document.querySelector('#onetrust-consent-sdk, #CybotCookiebotDialog, .qc-cmp2-container, #didomi-host, .fc-consent-root');
      if (hasConsent) {
        document.body.style.overflow = 'auto';
        document.documentElement.style.overflow = 'auto';
      }
    }
  };
  setTimeout(unlockScroll, 900);
  setTimeout(unlockScroll, 2200);
})();
"#;

/// Inline Selection Translator (floating tooltip directly above selected text, powered by Rust WinHTTP proxy)
pub const INLINE_TRANSLATE_JS: &str = r##"
(function() {
  if (window.__crInlineTrInstalled) return;
  window.__crInlineTrInstalled = true;

  let reqSeq = 1;
  const pending = new Map();
  let box = null;
  let activeText = '';
  let lastRect = null;

  function ensureBox() {
    if (box && document.documentElement.contains(box)) return box;
    box = document.createElement('div');
    box.id = '__cr_tr_pop';
    box.style.cssText = [
      'position:fixed', 'z-index:2147483647', 'display:none',
      'max-width:360px', 'min-width:60px',
      'background:#1c1f28', 'color:#eef1f7',
      'border:1px solid rgba(255,255,255,0.16)', 'border-radius:10px',
      'box-shadow:0 12px 32px rgba(0,0,0,0.48)',
      'font:12.5px/1.5 "Segoe UI Variable","Segoe UI","Malgun Gothic",sans-serif',
      'padding:0', 'overflow:hidden', 'user-select:text'
    ].join(';');
    box.addEventListener('mousedown', (e) => e.stopPropagation());
    document.documentElement.appendChild(box);
    return box;
  }

  function hideBox() {
    if (box) box.style.display = 'none';
  }

  function placeBox(rect, wGuess) {
    const b = ensureBox();
    const x = Math.max(10, Math.min(window.innerWidth - wGuess - 12, rect.left));
    const above = rect.top > 90;
    const y = above ? Math.max(10, rect.top - 42) : Math.min(window.innerHeight - 60, rect.bottom + 8);
    b.style.left = Math.round(x) + 'px';
    b.style.top = Math.round(y) + 'px';
    b.style.display = 'block';
  }

  window.__crTranslateResult = function(reqId, translated, err) {
    const fn = pending.get(reqId);
    if (!fn) return;
    pending.delete(reqId);
    fn(translated, err);
  };

  function clearEl(el) {
    while (el.firstChild) el.removeChild(el.firstChild);
  }

  function makeSvgIcon() {
    const ns = 'http://www.w3.org/2000/svg';
    const s = document.createElementNS(ns, 'svg');
    s.setAttribute('width', '13');
    s.setAttribute('height', '13');
    s.setAttribute('viewBox', '0 0 24 24');
    s.setAttribute('fill', 'none');
    s.setAttribute('stroke', '#4f8cff');
    s.setAttribute('stroke-width', '2');
    s.setAttribute('stroke-linecap', 'round');
    s.setAttribute('stroke-linejoin', 'round');
    const c = document.createElementNS(ns, 'circle');
    c.setAttribute('cx', '12'); c.setAttribute('cy', '12'); c.setAttribute('r', '9');
    const l = document.createElementNS(ns, 'line');
    l.setAttribute('x1', '3'); l.setAttribute('y1', '12'); l.setAttribute('x2', '21'); l.setAttribute('y2', '12');
    const p1 = document.createElementNS(ns, 'path');
    p1.setAttribute('d', 'M12 3a14 14 0 0 1 0 18');
    const p2 = document.createElementNS(ns, 'path');
    p2.setAttribute('d', 'M12 3a14 14 0 0 0 0 18');
    s.append(c, l, p1, p2);
    return s;
  }

  function requestTranslate(text, rect) {
    const b = ensureBox();
    clearEl(b);
    const loading = document.createElement('div');
    loading.style.cssText = 'padding:9px 12px;color:#9aa4b6;';
    loading.textContent = '번역 중...';
    b.appendChild(loading);
    placeBox(rect, 320);
    const id = reqSeq++;
    const timer = setTimeout(() => { pending.delete(id); }, 25000);
    pending.set(id, (tr, err) => {
      clearTimeout(timer);
      clearEl(b);
      if (err) {
        const er = document.createElement('div');
        er.style.cssText = 'padding:9px 12px;color:#ff8589;';
        er.textContent = '번역 실패: ' + String(err);
        b.appendChild(er);
        return;
      }
      const head = document.createElement('div');
      head.style.cssText = 'display:flex;align-items:center;justify-content:space-between;padding:6px 10px;border-bottom:1px solid rgba(255,255,255,0.08);font-size:11px;color:#94a0b4;';
      const titleSp = document.createElement('span');
      titleSp.textContent = 'CrBrowser 인라인 번역';
      head.appendChild(titleSp);
      const btns = document.createElement('div');
      btns.style.cssText = 'display:flex;gap:6px;';
      const cp = document.createElement('button');
      cp.textContent = '복사';
      cp.style.cssText = 'border:0;border-radius:5px;padding:2px 8px;background:rgba(79,140,255,0.22);color:#9cc4ff;cursor:pointer;font-size:11px;';
      cp.onclick = () => {
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(tr).then(() => { cp.textContent = '복사됨'; }).catch(() => { cp.textContent = '실패'; });
        }
      };
      const cl = document.createElement('button');
      cl.textContent = '닫기';
      cl.style.cssText = 'border:0;border-radius:5px;padding:2px 7px;background:rgba(255,255,255,0.08);color:#cbd5e1;cursor:pointer;font-size:11px;';
      cl.onclick = hideBox;
      btns.append(cp, cl);
      head.appendChild(btns);
      const body = document.createElement('div');
      body.style.cssText = 'padding:9px 12px;white-space:pre-wrap;word-break:break-word;max-height:200px;overflow-y:auto;';
      body.textContent = tr;
      b.append(head, body);
      const br = b.getBoundingClientRect();
      if (br.bottom > window.innerHeight - 10) {
        b.style.top = Math.max(10, window.innerHeight - br.height - 12) + 'px';
      }
      if (br.right > window.innerWidth - 10) {
        b.style.left = Math.max(10, window.innerWidth - br.width - 12) + 'px';
      }
    });
    window.chrome?.webview?.postMessage({ __cr_ext: 'inline_translate', req_id: id, text });
  }

  document.addEventListener('mouseup', (e) => {
    if (box && box.contains(e.target)) return;
    setTimeout(() => {
      const sel = window.getSelection();
      const text = (sel ? sel.toString() : '').trim();
      if (!text || text.length < 2 || text.length > 500) {
        hideBox();
        return;
      }
      // Show floating translate chip when selection contains non-Korean letters
      if (!/[A-Za-z\u00C0-\u024F\u0370-\u04FF\u0590-\u06FF\u0E00-\u0E7F\u3040-\u30FF\u4E00-\u9FFF]/.test(text)) {
        hideBox();
        return;
      }
      if (!sel.rangeCount) return;
      const rect = sel.getRangeAt(0).getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) return;
      activeText = text;
      lastRect = rect;
      const b = ensureBox();
      clearEl(b);
      const btn = document.createElement('button');
      btn.style.cssText = 'display:flex;align-items:center;gap:6px;border:0;background:transparent;color:#eef1f7;padding:6px 11px;cursor:pointer;font:600 12px "Segoe UI","Malgun Gothic",sans-serif;';
      const lbl = document.createElement('span');
      lbl.textContent = '번역';
      btn.append(makeSvgIcon(), lbl);
      btn.onclick = (ev) => {
        ev.stopPropagation();
        requestTranslate(activeText, lastRect);
      };
      b.appendChild(btn);
      placeBox(rect, 78);
    }, 30);
  });

  document.addEventListener('mousedown', (e) => {
    if (box && !box.contains(e.target)) hideBox();
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') hideBox();
  });
  window.addEventListener('scroll', hideBox, { passive: true });
})();
"##;

/// Clean Reader Mode overlay script (toggles distraction-free article view with font/theme controls).
pub const READER_MODE_JS: &str = r##"
(function() {
  if (typeof window.__crReaderClose === 'function') {
    window.__crReaderClose();
    return;
  }
  const existing = document.getElementById('__cr_reader_root');
  if (existing) {
    existing.remove();
    return;
  }

  function extractArticle() {
    const selectors = [
      'article',
      '#dic_area',
      '#newsct_article',
      '.se-main-container',
      '.article_view',
      '[role="main"] article',
      'main',
      '[role="main"]',
      '.post-content',
      '.entry-content',
      '#content'
    ];
    let best = null;
    let bestScore = 0;
    for (const sel of selectors) {
      for (const el of document.querySelectorAll(sel)) {
        const text = (el.innerText || '').trim();
        const score = text.length;
        if (score > bestScore && score > 160) {
          bestScore = score;
          best = el;
        }
      }
      if (bestScore > 500) break;
    }
    const source = best || document.body;
    if (!source) return { title: document.title || location.hostname, host: location.hostname, blocks: [] };
    const blocks = [];
    const seen = new Set();
    const nodes = source.querySelectorAll('h1,h2,h3,p,blockquote,pre,li,img');
    for (const n of nodes) {
      if (n.closest('nav,header,footer,aside,.ad,.ads,[class*="banner"],[class*="comment"]')) continue;
      // Avoid duplicating <p> text when parent <li> or <blockquote> also contains <p>
      if ((n.tagName === 'LI' || n.tagName === 'BLOCKQUOTE') && n.querySelector('p')) continue;
      if (n.tagName === 'IMG') {
        const src = n.currentSrc || n.src;
        if (src && (n.naturalWidth || n.width || 0) >= 180 && !seen.has(src)) {
          seen.add(src);
          blocks.push({ tag: 'img', src, alt: n.alt || '' });
        }
        continue;
      }
      const txt = (n.innerText || '').trim();
      if (!txt || txt.length < (n.tagName === 'P' ? 24 : 4)) continue;
      if (seen.has(txt)) continue;
      seen.add(txt);
      blocks.push({ tag: n.tagName.toLowerCase(), text: txt });
    }
    if (blocks.length === 0) {
      const raw = (source.innerText || '').split(/\n+/).map(s => s.trim()).filter(s => s.length > 20);
      for (const line of raw.slice(0, 120)) blocks.push({ tag: 'p', text: line });
    }
    return { title: document.title || location.hostname, host: location.hostname, blocks };
  }

  const art = extractArticle();
  let fontSize = 17;
  let theme = 'dark';
  const themes = {
    dark: { bg: '#14161c', card: '#1b1e26', text: '#e8ecf4', muted: '#9aa4b6', border: 'rgba(255,255,255,0.1)' },
    sepia: { bg: '#f4ecd8', card: '#fbf6e9', text: '#3b2f21', muted: '#7a6852', border: 'rgba(59,47,33,0.14)' },
    light: { bg: '#f6f7f9', card: '#ffffff', text: '#181c24', muted: '#5c6678', border: 'rgba(15,23,42,0.1)' }
  };

  const root = document.createElement('div');
  root.id = '__cr_reader_root';
  root.style.cssText = 'position:fixed;inset:0;z-index:2147483646;overflow-y:auto;font-family:"Segoe UI Variable","Segoe UI","Malgun Gothic",serif;transition:background .18s,color .18s;';

  const bar = document.createElement('div');
  bar.style.cssText = 'position:sticky;top:0;z-index:2;display:flex;align-items:center;justify-content:space-between;padding:10px 20px;backdrop-filter:blur(12px);border-bottom:1px solid transparent;';
  const barTitle = document.createElement('div');
  barTitle.style.cssText = 'font-size:13px;font-weight:600;opacity:.85;';
  barTitle.textContent = 'CrBrowser 읽기 모드 · ' + art.host;
  const barCtrls = document.createElement('div');
  barCtrls.style.cssText = 'display:flex;align-items:center;gap:6px;';
  const mkBtn = (label, primary) => {
    const bt = document.createElement('button');
    bt.textContent = label;
    bt.style.cssText = primary
      ? 'border:0;background:#4f8cff;color:#fff;border-radius:7px;padding:5px 12px;cursor:pointer;font-size:12px;font-weight:600;'
      : 'border:1px solid currentColor;background:transparent;color:inherit;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;';
    return bt;
  };
  const smBtn = mkBtn('A-', false);
  const lgBtn = mkBtn('A+', false);
  const ttsBtn = mkBtn('음성 읽기', false);
  const thDark = mkBtn('다크', false);
  const thSepia = mkBtn('세피아', false);
  const thLight = mkBtn('라이트', false);
  const closeBtn = mkBtn('원본 보기 (Esc)', true);
  barCtrls.append(smBtn, lgBtn, ttsBtn, thDark, thSepia, thLight, closeBtn);
  bar.append(barTitle, barCtrls);

  const body = document.createElement('article');
  body.style.cssText = 'max-width:740px;margin:32px auto 80px;padding:36px 40px;border-radius:18px;border:1px solid transparent;line-height:1.85;word-break:keep-all;';
  const h1 = document.createElement('h1');
  h1.textContent = art.title;
  h1.style.cssText = 'margin:0 0 22px;font-size:1.7em;line-height:1.35;font-weight:700;';
  body.appendChild(h1);

  for (const b of art.blocks) {
    if (b.tag === 'img') {
      const im = document.createElement('img');
      im.src = b.src;
      im.alt = b.alt;
      im.style.cssText = 'max-width:100%;height:auto;border-radius:10px;margin:16px 0;display:block;';
      body.appendChild(im);
    } else {
      const el = document.createElement(b.tag === 'li' ? 'p' : b.tag);
      el.textContent = b.tag === 'li' ? '• ' + b.text : b.text;
      if (b.tag === 'blockquote') el.style.cssText = 'margin:16px 0;padding:8px 16px;border-left:3px solid #4f8cff;opacity:.88;';
      else if (b.tag === 'pre') el.style.cssText = 'overflow-x:auto;padding:12px;border-radius:8px;background:rgba(128,128,128,0.12);font-family:Consolas,monospace;font-size:0.88em;';
      else el.style.margin = '0 0 14px';
      body.appendChild(el);
    }
  }

  root.append(bar, body);
  const prevOverflow = document.documentElement.style.overflow;
  document.documentElement.appendChild(root);
  document.documentElement.style.overflow = 'hidden';

  const applyTheme = () => {
    const t = themes[theme];
    root.style.background = t.bg;
    root.style.color = t.text;
    bar.style.background = t.bg + 'e6';
    bar.style.borderBottomColor = t.border;
    body.style.background = t.card;
    body.style.borderColor = t.border;
    body.style.fontSize = fontSize + 'px';
  };
  applyTheme();

  const close = () => {
    root.remove();
    document.documentElement.style.overflow = prevOverflow;
    window.removeEventListener('keydown', onKey, true);
    delete window.__crReaderClose;
  };
  window.__crReaderClose = close;
  const onKey = (e) => { if (e.key === 'Escape') { e.preventDefault(); close(); } };
  window.addEventListener('keydown', onKey, true);
  closeBtn.onclick = close;
  smBtn.onclick = () => { fontSize = Math.max(13, fontSize - 2); applyTheme(); };
  lgBtn.onclick = () => { fontSize = Math.min(28, fontSize + 2); applyTheme(); };
  ttsBtn.onclick = () => {
    window.chrome?.webview?.postMessage({ __cr_ext: 'toggle_tts_from_page' });
  };
  thDark.onclick = () => { theme = 'dark'; applyTheme(); };
  thSepia.onclick = () => { theme = 'sepia'; applyTheme(); };
  thLight.onclick = () => { theme = 'light'; applyTheme(); };
})();
"##;

/// Full-page non-destructive Korean translator with original-text restore toggle.
pub const FULL_PAGE_TRANSLATE_JS: &str = r##"
(function() {
  if (window.__crPageTrState && window.__crPageTrState.active) {
    window.__crPageTrRestore();
    return;
  }
  if (!document.body) return;

  const SKIP_TAGS = new Set(['SCRIPT','STYLE','NOSCRIPT','CODE','PRE','TEXTAREA','INPUT','SELECT','OPTION','SVG','MATH','CANVAS','IFRAME']);

  function isMostlyKorean(s) {
    let ko = 0, letters = 0;
    for (const ch of s) {
      if (/[\uAC00-\uD7A3\u3131-\u318E]/.test(ch)) { ko++; letters++; }
      else if (/\p{L}/u.test(ch)) { letters++; }
    }
    return letters === 0 || (ko / letters) >= 0.65;
  }

  function showBar(text, showRestore) {
    let bar = document.getElementById('__cr_page_tr_bar');
    if (!bar) {
      bar = document.createElement('div');
      bar.id = '__cr_page_tr_bar';
      bar.style.cssText = 'position:fixed;top:14px;right:16px;z-index:2147483647;display:flex;align-items:center;gap:8px;padding:8px 12px;border-radius:11px;background:rgba(24,27,36,0.94);color:#eef1f7;border:1px solid rgba(255,255,255,0.16);box-shadow:0 12px 32px rgba(0,0,0,0.45);backdrop-filter:blur(12px);font:12.5px/1.3 "Segoe UI Variable","Segoe UI","Malgun Gothic",sans-serif;';
      document.documentElement.appendChild(bar);
    }
    while (bar.firstChild) bar.removeChild(bar.firstChild);
    const msg = document.createElement('span');
    msg.textContent = String(text);
    bar.appendChild(msg);
    if (showRestore) {
      const origBtn = document.createElement('button');
      origBtn.textContent = '원문 보기';
      origBtn.style.cssText = 'border:1px solid rgba(255,255,255,0.22);background:rgba(79,140,255,0.22);color:#cfe0ff;border-radius:6px;padding:3px 9px;cursor:pointer;font-size:11.5px;font-weight:600;';
      origBtn.onclick = () => window.__crPageTrRestore();
      bar.appendChild(origBtn);
    }
    const closeBtn = document.createElement('button');
    closeBtn.textContent = '✕';
    closeBtn.style.cssText = 'border:0;background:transparent;color:#9aa4b6;cursor:pointer;font-size:14px;line-height:1;padding:2px 4px;';
    closeBtn.onclick = () => bar.remove();
    bar.appendChild(closeBtn);
  }

  window.__crPageTrRestore = function() {
    const st = window.__crPageTrState;
    if (st && st.entries) {
      for (const e of st.entries) {
        if (e.node && e.node.parentNode) e.node.nodeValue = e.orig;
      }
    }
    window.__crPageTrState = { active: false, entries: [], pending: new Map(), seq: 1 };
    const bar = document.getElementById('__cr_page_tr_bar');
    if (bar) bar.remove();
  };

  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      const p = node.parentElement;
      if (!p) return NodeFilter.FILTER_REJECT;
      const tag = (p.tagName || '').toUpperCase();
      if (SKIP_TAGS.has(tag) || p.hidden || p.style.display === 'none' || p.closest('#__cr_page_tr_bar,#__cr_tts_bar,#__cr_tr_pop,script,style,code,pre,svg,noscript')) {
        return NodeFilter.FILTER_REJECT;
      }
      const txt = (node.nodeValue || '').trim();
      if (txt.length < 2 || txt.length > 500) return NodeFilter.FILTER_REJECT;
      if (isMostlyKorean(txt)) return NodeFilter.FILTER_REJECT;
      return NodeFilter.FILTER_ACCEPT;
    }
  });

  const entries = [];
  let n;
  while ((n = walker.nextNode()) && entries.length < 160) {
    entries.push({ node: n, orig: n.nodeValue });
  }

  if (entries.length === 0) {
    showBar('번역할 외국어 텍스트가 없습니다', false);
    setTimeout(() => document.getElementById('__cr_page_tr_bar')?.remove(), 2200);
    return;
  }

  const st = { active: true, entries, pending: new Map(), seq: 1, doneBatches: 0, okBatches: 0, failedBatches: 0, totalBatches: 0 };
  window.__crPageTrState = st;

  window.__crPageTranslateBatchDone = function(reqId, results, err) {
    const cur = window.__crPageTrState;
    if (!cur || !cur.active) return;
    const batch = cur.pending.get(reqId);
    if (!batch) return;
    cur.pending.delete(reqId);
    cur.doneBatches++;
    if (!err && Array.isArray(results)) {
      cur.okBatches++;
      for (let i = 0; i < batch.length && i < results.length; i++) {
        const entry = batch[i];
        const tr = results[i];
        if (tr && entry.node && entry.node.parentNode) {
          const lead = (entry.orig.match(/^\s*/) || [''])[0];
          const trail = (entry.orig.match(/\s*$/) || [''])[0];
          entry.node.nodeValue = lead + tr + trail;
        }
      }
    } else {
      cur.failedBatches++;
    }
    if (cur.doneBatches >= cur.totalBatches) {
      if (cur.okBatches === 0) {
        showBar('페이지 번역에 실패했습니다 (네트워크 확인)', false);
      } else if (cur.failedBatches > 0) {
        showBar(`페이지 번역 일부 완료 (${cur.okBatches}/${cur.totalBatches} 묶음)`, true);
      } else {
        showBar(`페이지 번역 완료 (${cur.entries.length}개 영역)`, true);
      }
    } else {
      showBar(`페이지 번역 중 (${cur.doneBatches}/${cur.totalBatches})...`, true);
    }
  };

  // Group into batches of up to 14 items / 2200 chars
  const batches = [];
  let curBatch = [], curLen = 0;
  for (const e of entries) {
    const t = e.orig.trim();
    if (curBatch.length >= 14 || (curBatch.length > 0 && curLen + t.length > 2200)) {
      batches.push(curBatch);
      curBatch = [];
      curLen = 0;
    }
    curBatch.push(e);
    curLen += t.length + 18;
  }
  if (curBatch.length) batches.push(curBatch);

  st.totalBatches = batches.length;
  showBar(`페이지 번역 중 (0/${batches.length})...`, true);

  for (const batch of batches) {
    const reqId = st.seq++;
    st.pending.set(reqId, batch);
    window.chrome?.webview?.postMessage({
      __cr_ext: 'page_translate_batch',
      req_id: reqId,
      items: batch.map(e => e.orig.trim())
    });
  }
})();
"##;

/// Floating TTS (Text-to-Speech) reader with play/pause, sentence navigation, and speed control.
pub const TTS_READER_JS: &str = r##"
(function() {
  if (typeof window.__crTtsClose === 'function') {
    window.__crTtsClose();
    return;
  }
  if (!('speechSynthesis' in window)) {
    alert('이 페이지에서는 음성 읽기를 사용할 수 없습니다.');
    return;
  }

  function extractChunks() {
    const sel = (window.getSelection?.()?.toString() || '').trim();
    let raw = sel;
    if (!raw) {
      const reader = document.getElementById('__cr_reader_root');
      if (reader) {
        const art = reader.querySelector('article');
        raw = (art ? art.innerText : reader.innerText) || '';
      }
    }
    if (!raw) {
      const sels = ['article', '#dic_area', '#newsct_article', '.se-main-container', 'main', '[role="main"]', '.post-content', '#content'];
      let best = '';
      for (const s of sels) {
        for (const el of document.querySelectorAll(s)) {
          const t = (el.innerText || '').trim();
          if (t.length > best.length) best = t;
        }
        if (best.length > 400) break;
      }
      raw = best || (document.body?.innerText || '');
    }
    const cleaned = raw.replace(/\s+/g, ' ').trim();
    if (!cleaned) return [];
    const sentences = cleaned.split(/(?<=[.!?。？！])\s+|\n+/).map(s => s.trim()).filter(s => s.length >= 2);
    const chunks = [];
    for (const s of sentences) {
      const chars = Array.from(s);
      if (chars.length <= 180) {
        chunks.push(s);
      } else {
        let cur = '';
        for (const word of s.split(/\s+/)) {
          if (cur && cur.length + word.length + 1 > 160) {
            chunks.push(cur);
            cur = word;
          } else {
            cur = cur ? (cur + ' ' + word) : word;
          }
          if (cur.length > 180) {
            const wchars = Array.from(cur);
            for (let i = 0; i < wchars.length; i += 160) {
              chunks.push(wchars.slice(i, i + 160).join(''));
            }
            cur = '';
          }
        }
        if (cur) chunks.push(cur);
      }
    }
    return chunks.slice(0, 250);
  }

  const chunks = extractChunks();
  if (!chunks.length) return;

  let idx = 0;
  let playing = false;
  const rates = [1.0, 1.25, 1.5, 2.0, 0.8];
  let rateIdx = 0;
  let closed = false;
  let utteranceGen = 0;

  const bar = document.createElement('div');
  bar.id = '__cr_tts_bar';
  bar.style.cssText = 'position:fixed;right:18px;bottom:18px;z-index:2147483647;display:flex;flex-direction:column;gap:8px;width:320px;padding:12px 14px;border-radius:14px;background:rgba(22,25,33,0.95);color:#eef1f7;border:1px solid rgba(255,255,255,0.16);box-shadow:0 16px 40px rgba(0,0,0,0.52);backdrop-filter:blur(14px);font:12.5px/1.45 "Segoe UI Variable","Segoe UI","Malgun Gothic",sans-serif;';

  const topRow = document.createElement('div');
  topRow.style.cssText = 'display:flex;align-items:center;justify-content:space-between;gap:8px;';
  const titleEl = document.createElement('span');
  titleEl.style.cssText = 'font-weight:700;font-size:12.5px;color:#8cb8ff;';
  titleEl.textContent = 'CrBrowser 음성 읽기';
  const cntEl = document.createElement('span');
  cntEl.style.cssText = 'font-size:11px;color:#9aa4b6;';
  cntEl.textContent = `1 / ${chunks.length}`;
  const closeBtn = document.createElement('button');
  closeBtn.style.cssText = 'border:0;background:transparent;color:#9aa4b6;cursor:pointer;font-size:14px;padding:0 4px;';
  closeBtn.textContent = '✕';
  topRow.append(titleEl, cntEl, closeBtn);

  const txtEl = document.createElement('div');
  txtEl.style.cssText = 'font-size:12px;color:#dce2ee;max-height:54px;overflow:hidden;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;';

  const ctrlRow = document.createElement('div');
  ctrlRow.style.cssText = 'display:flex;align-items:center;justify-content:space-between;gap:6px;';
  const navGroup = document.createElement('div');
  navGroup.style.cssText = 'display:flex;align-items:center;gap:6px;';
  const prevBtn = document.createElement('button');
  prevBtn.style.cssText = 'border:1px solid rgba(255,255,255,0.16);background:rgba(255,255,255,0.06);color:#fff;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;';
  prevBtn.textContent = '이전';
  const playBtn = document.createElement('button');
  playBtn.style.cssText = 'border:0;background:#4f8cff;color:#fff;border-radius:7px;padding:5px 14px;cursor:pointer;font-size:12px;font-weight:600;';
  playBtn.textContent = '일시정지';
  const nextBtn = document.createElement('button');
  nextBtn.style.cssText = 'border:1px solid rgba(255,255,255,0.16);background:rgba(255,255,255,0.06);color:#fff;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;';
  nextBtn.textContent = '다음';
  navGroup.append(prevBtn, playBtn, nextBtn);
  const rateBtn = document.createElement('button');
  rateBtn.style.cssText = 'border:1px solid rgba(255,255,255,0.16);background:rgba(255,255,255,0.08);color:#cfe0ff;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:11.5px;font-weight:600;';
  rateBtn.textContent = '1.0x';
  ctrlRow.append(navGroup, rateBtn);

  bar.append(topRow, txtEl, ctrlRow);
  document.documentElement.appendChild(bar);

  function detectLang(s) {
    return /[\uAC00-\uD7A3]/.test(s) ? 'ko-KR' : 'en-US';
  }

  function updateUi() {
    cntEl.textContent = `${Math.min(idx + 1, chunks.length)} / ${chunks.length}`;
    txtEl.textContent = chunks[idx] || '';
    playBtn.textContent = playing ? '일시정지' : '재생';
    rateBtn.textContent = rates[rateIdx].toFixed(rates[rateIdx] % 1 === 0 ? 1 : 2).replace(/0$/, '') + 'x';
  }

  function speakCurrent() {
    if (closed) return;
    const myGen = ++utteranceGen;
    speechSynthesis.cancel();
    if (idx >= chunks.length) {
      playing = false;
      idx = 0;
      updateUi();
      return;
    }
    playing = true;
    updateUi();
    const u = new SpeechSynthesisUtterance(chunks[idx]);
    u.lang = detectLang(chunks[idx]);
    u.rate = rates[rateIdx];
    u.onend = () => {
      if (closed || !playing || myGen !== utteranceGen) return;
      idx++;
      speakCurrent();
    };
    u.onerror = (ev) => {
      if (closed || !playing || myGen !== utteranceGen) return;
      if (ev && (ev.error === 'canceled' || ev.error === 'interrupted')) return;
      idx++;
      if (idx < chunks.length) speakCurrent();
      else { playing = false; updateUi(); }
    };
    speechSynthesis.speak(u);
  }

  const close = () => {
    if (closed) return;
    closed = true;
    playing = false;
    utteranceGen++;
    try { speechSynthesis.cancel(); } catch {}
    window.removeEventListener('pagehide', close);
    window.removeEventListener('beforeunload', close);
    bar.remove();
    delete window.__crTtsClose;
  };
  window.__crTtsClose = close;
  window.addEventListener('pagehide', close);
  window.addEventListener('beforeunload', close);

  closeBtn.onclick = close;
  playBtn.onclick = () => {
    if (playing) {
      playing = false;
      utteranceGen++;
      speechSynthesis.cancel();
      updateUi();
    } else {
      speakCurrent();
    }
  };
  prevBtn.onclick = () => {
    idx = Math.max(0, idx - 1);
    speakCurrent();
  };
  nextBtn.onclick = () => {
    idx = Math.min(chunks.length - 1, idx + 1);
    speakCurrent();
  };
  rateBtn.onclick = () => {
    rateIdx = (rateIdx + 1) % rates.length;
    if (playing) speakCurrent(); else updateUi();
  };

  speakCurrent();
})();
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn userscript_pattern_blocks_empty_and_substring_bypass() {
        assert!(!matches_pattern("", "https://bank.com/"));
        assert!(matches_pattern("*", "https://bank.com/"));
        assert!(matches_pattern("https://bank.com/", "https://bank.com/account"));
        assert!(!matches_pattern("https://bank.com/", "https://evil.com/?q=https://bank.com/"));
        assert!(matches_pattern("https://*.naver.com/*", "https://blog.naver.com/post"));
        assert!(!matches_pattern("https://*.naver.com/*", "https://naver.com.evil.com/post"));
        assert!(!matches_pattern("*.", "about:blank"));
    }

    #[test]
    fn tracking_cleaner_case_insensitive_scheme() {
        assert_eq!(
            clean_tracking_url("HTTPS://example.com/a?utm_source=x&id=1").as_deref(),
            Some("https://example.com/a?id=1")
        );
    }
}
