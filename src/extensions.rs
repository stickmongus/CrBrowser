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

/// YouTube Enhancer: anti-adblock modal neutralizer + Shorts sponsored skip +
/// fallback ad mute/skip + speed hotkeys ([ / ] / \).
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
    const skipBtn = document.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-slot button, .ytp-ad-skip-button-container button');
    if (skipBtn && !skipBtn.disabled && skipBtn.getAttribute('aria-disabled') !== 'true') {
      try {
        const cs = getComputedStyle(skipBtn);
        if (!cs || (cs.display !== 'none' && cs.visibility !== 'hidden')) {
          skipBtn.click();
        }
      } catch {}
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

/// Android-style contrast-preserving Smart Dark Mode engine:
/// - Auto-skips pages that already render a native dark background (YouTube/GitHub/Gemini dark)
/// - Remaps light backgrounds -> deep charcoal surfaces (preserving subtle tinted hues like Drive selection)
/// - Lifts dark text -> WCAG-readable light/pastel hues (never black-on-dark invisible text)
/// - Lifts monochrome dark SVG UI icons while preserving colored brand icons, photos, videos, and canvas
/// - Uses incremental MutationObserver + rAF batching + WeakMap original style backup for instant clean disable
pub const SMART_DARK_JS: &str = r##"
(function() {
  if (window.__crSmartDarkEnable) {
    window.__crSmartDarkEnable();
    return;
  }

  const BASE_ID = '__cr_smart_dark_base';
  const SKIP_TAGS = new Set([
    'IMG', 'VIDEO', 'AUDIO', 'PICTURE', 'CANVAS', 'SCRIPT', 'STYLE',
    'LINK', 'META', 'NOSCRIPT', 'HEAD', 'SOURCE', 'IFRAME', 'BR', 'WBR'
  ]);
  const SVG_TAGS = new Set([
    'SVG', 'PATH', 'CIRCLE', 'RECT', 'POLYGON', 'POLYLINE', 'LINE', 'ELLIPSE', 'G', 'USE'
  ]);
  const COLOR_RE = /^rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)(?:\s*,\s*([\d.]+))?\s*\)$/;

  let active = false;
  let mutating = false;
  let observer = null;
  let rafId = 0;
  let visBound = false;
  const origStyles = new WeakMap();
  const touched = new Set();
  const queue = new Set();

  function parseRgb(str) {
    if (!str || str === 'none' || str === 'transparent') return null;
    const m = COLOR_RE.exec(str);
    if (!m) return null;
    return [
      parseFloat(m[1]),
      parseFloat(m[2]),
      parseFloat(m[3]),
      m[4] === undefined ? 1 : parseFloat(m[4]),
    ];
  }

  function relLum(r, g, b) {
    return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  }

  function rgbToHsl(r, g, b) {
    r /= 255; g /= 255; b /= 255;
    const max = Math.max(r, g, b), min = Math.min(r, g, b);
    let h = 0, s = 0;
    const l = (max + min) / 2;
    if (max !== min) {
      const d = max - min;
      s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
      if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
      else if (max === g) h = ((b - r) / d + 2) / 6;
      else h = ((r - g) / d + 4) / 6;
    }
    return [h, s, l];
  }

  function hslToRgb(h, s, l) {
    if (s === 0) {
      const v = Math.round(l * 255);
      return [v, v, v];
    }
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    const hue = (t) => {
      if (t < 0) t += 1;
      if (t > 1) t -= 1;
      if (t < 1 / 6) return p + (q - p) * 6 * t;
      if (t < 1 / 2) return q;
      if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
      return p;
    };
    return [
      Math.round(hue(h + 1 / 3) * 255),
      Math.round(hue(h) * 255),
      Math.round(hue(h - 1 / 3) * 255),
    ];
  }

  function fmtRgba(r, g, b, a) {
    return a >= 0.999 ? `rgb(${r}, ${g}, ${b})` : `rgba(${r}, ${g}, ${b}, ${+a.toFixed(3)})`;
  }

  function remapBg(c) {
    if (!c || c[3] < 0.04) return null;
    const [h, s, l] = rgbToHsl(c[0], c[1], c[2]);
    if (l <= 0.52) return null;
    // Neutral light surfaces (#fff -> #18191e, #f8f9fa -> #1e2028, #e8eaed -> #262933)
    if (s < 0.14) {
      const nl = Math.min(0.24, Math.max(0.105, 0.105 + (1 - l) * 0.28));
      const [nr, ng, nb] = hslToRgb(225 / 360, 0.11, nl);
      return fmtRgba(nr, ng, nb, c[3]);
    }
    // Tinted light surfaces (e.g. Google Drive selected row, badges) keep recognizable hue
    const nl = Math.min(0.28, Math.max(0.12, 0.12 + (1 - l) * 0.34));
    const ns = Math.min(s, 0.48);
    const [nr, ng, nb] = hslToRgb(h, ns, nl);
    return fmtRgba(nr, ng, nb, c[3]);
  }

  function remapText(c) {
    if (!c || c[3] < 0.05) return null;
    const lum = relLum(c[0], c[1], c[2]);
    if (lum >= 0.52) return null;
    const [h, s, l] = rgbToHsl(c[0], c[1], c[2]);
    if (s < 0.18) {
      const nl = Math.min(0.92, Math.max(0.74, 0.92 - l * 0.34));
      const [nr, ng, nb] = hslToRgb(220 / 360, 0.08, nl);
      return fmtRgba(nr, ng, nb, c[3]);
    }
    // Colored text (links, warnings, status labels): boost lightness into readable dark-theme pastel
    const nl = Math.min(0.84, Math.max(0.68, 0.88 - l * 0.34));
    const ns = Math.min(0.95, Math.max(s, 0.55));
    const [nr, ng, nb] = hslToRgb(h, ns, nl);
    return fmtRgba(nr, ng, nb, c[3]);
  }

  function remapBorder(c) {
    if (!c || c[3] < 0.05) return null;
    const [h, s, l] = rgbToHsl(c[0], c[1], c[2]);
    if (l <= 0.58) return null;
    const nl = Math.min(0.34, Math.max(0.22, 0.22 + (1 - l) * 0.26));
    const ns = Math.min(s, 0.22);
    const [nr, ng, nb] = hslToRgb(s < 0.1 ? 225 / 360 : h, ns, nl);
    return fmtRgba(nr, ng, nb, c[3]);
  }

  function remapSvgMono(c) {
    if (!c || c[3] < 0.05) return null;
    const lum = relLum(c[0], c[1], c[2]);
    if (lum >= 0.42) return null;
    const [, s, l] = rgbToHsl(c[0], c[1], c[2]);
    // Keep colored logos/folder icons intact; lift only monochrome dark UI icons
    if (s >= 0.25) return null;
    const nl = Math.min(0.88, Math.max(0.74, 0.88 - l * 0.25));
    const [nr, ng, nb] = hslToRgb(220 / 360, 0.08, nl);
    return fmtRgba(nr, ng, nb, c[3]);
  }

  function setProp(el, prop, val) {
    let rec = origStyles.get(el);
    if (!rec) {
      rec = new Map();
      origStyles.set(el, rec);
    }
    if (!rec.has(prop)) {
      rec.set(prop, [el.style.getPropertyValue(prop), el.style.getPropertyPriority(prop)]);
    }
    el.style.setProperty(prop, val, 'important');
    touched.add(el);
  }

  function isPageNativelyDark() {
    try {
      const meta = document.querySelector('meta[name="color-scheme"]');
      if (meta) {
        const mc = (meta.getAttribute('content') || '').toLowerCase();
        if (mc.includes('dark') && !mc.includes('light')) return true;
      }
      for (const node of [document.body, document.documentElement]) {
        if (!node) continue;
        const bg = parseRgb(getComputedStyle(node).backgroundColor);
        if (bg && bg[3] > 0.5 && relLum(bg[0], bg[1], bg[2]) < 0.28) return true;
      }
    } catch {}
    return false;
  }

  function ensureBaseStyle() {
    if (document.getElementById(BASE_ID)) return;
    const s = document.createElement('style');
    s.id = BASE_ID;
    s.textContent = `
      html[data-cr-smart-dark="1"] { color-scheme: dark !important; background-color: #18191e !important; color: #e8eaed !important; }
      html[data-cr-smart-dark="1"] body { background-color: #18191e !important; color: #e8eaed !important; }
      html[data-cr-smart-dark="1"] input, html[data-cr-smart-dark="1"] textarea, html[data-cr-smart-dark="1"] select, html[data-cr-smart-dark="1"] [contenteditable] {
        color-scheme: dark !important;
        caret-color: #e8eaed !important;
      }
      html[data-cr-smart-dark="1"] ::placeholder { color: #9aa0a6 !important; opacity: 1 !important; }
      /* Google Docs / Sheets render document text & grid lines directly onto <canvas> tiles */
      html[data-cr-smart-dark="1"] canvas.kix-canvas-tile-content,
      html[data-cr-smart-dark="1"] .kix-canvas-tile-content canvas,
      html[data-cr-smart-dark="1"] .kix-appview-editor canvas,
      html[data-cr-smart-dark="1"] .kix-paginateddocumentplugin canvas,
      html[data-cr-smart-dark="1"] #waffle-grid-container canvas,
      html[data-cr-smart-dark="1"] .grid-container canvas,
      html[data-cr-smart-dark="1"] .docs-ruler-face canvas {
        filter: invert(0.89) hue-rotate(180deg) !important;
      }
      html[data-cr-smart-dark="1"] .kix-cursor-caret {
        border-color: #e8eaed !important;
      }
    `;
    (document.head || document.documentElement).appendChild(s);
  }

  function processElement(el) {
    if (!el || el.nodeType !== 1) return;
    const tag = el.tagName ? el.tagName.toUpperCase() : '';
    if (SKIP_TAGS.has(tag)) return;
    let cs;
    try {
      cs = getComputedStyle(el);
    } catch {
      return;
    }
    if (!cs) return;

    if (SVG_TAGS.has(tag)) {
      const nf = remapSvgMono(parseRgb(cs.fill));
      if (nf) setProp(el, 'fill', nf);
      const ns = remapSvgMono(parseRgb(cs.stroke));
      if (ns) setProp(el, 'stroke', ns);
      return;
    }

    const bgParsed = parseRgb(cs.backgroundColor);
    const nbg = remapBg(bgParsed);
    if (nbg) setProp(el, 'background-color', nbg);

    // Keep dark text dark if it sits on an intentionally un-remapped vivid bright button (e.g. #fbbc04)
    const brightUnremappedBg =
      !nbg && bgParsed && bgParsed[3] > 0.6 && relLum(bgParsed[0], bgParsed[1], bgParsed[2]) > 0.55;
    if (!brightUnremappedBg) {
      const nfg = remapText(parseRgb(cs.color));
      if (nfg) setProp(el, 'color', nfg);
    }

    if (cs.borderTopWidth !== '0px') {
      const nb = remapBorder(parseRgb(cs.borderTopColor));
      if (nb) setProp(el, 'border-top-color', nb);
    }
    if (cs.borderRightWidth !== '0px') {
      const nb = remapBorder(parseRgb(cs.borderRightColor));
      if (nb) setProp(el, 'border-right-color', nb);
    }
    if (cs.borderBottomWidth !== '0px') {
      const nb = remapBorder(parseRgb(cs.borderBottomColor));
      if (nb) setProp(el, 'border-bottom-color', nb);
    }
    if (cs.borderLeftWidth !== '0px') {
      const nb = remapBorder(parseRgb(cs.borderLeftColor));
      if (nb) setProp(el, 'border-left-color', nb);
    }

    const bgImg = cs.backgroundImage;
    if (bgImg && bgImg !== 'none' && bgImg.includes('gradient(') && /rgba?\(\s*25[0-5]\s*,\s*25[0-5]\s*,\s*25[0-5]/.test(bgImg)) {
      const darkGrad = bgImg.replace(/rgba?\(\s*25[0-5]\s*,\s*25[0-5]\s*,\s*25[0-5](\s*,\s*[\d.]+)?\s*\)/g, (_, a) =>
        a ? `rgba(24, 25, 30${a})` : 'rgb(24, 25, 30)'
      );
      setProp(el, 'background-image', darkGrad);
    }
  }

  function enqueueSubtree(root) {
    if (!root || root.nodeType !== 1) return;
    queue.add(root);
    const all = root.querySelectorAll ? root.querySelectorAll('*') : [];
    for (let i = 0; i < all.length; i++) queue.add(all[i]);
    scheduleFlush();
  }

  function flushQueue() {
    rafId = 0;
    if (!active || document.hidden || queue.size === 0) return;
    mutating = true;
    try {
      let processed = 0;
      for (const el of queue) {
        queue.delete(el);
        if (el.isConnected) processElement(el);
        if (++processed >= 280) break;
      }
    } finally {
      mutating = false;
    }
    if (queue.size > 0 && active) scheduleFlush();
  }

  function scheduleFlush() {
    if (!rafId && active && !document.hidden) {
      rafId = requestAnimationFrame(flushQueue);
    }
  }

  function enable() {
    if (active) {
      if (document.body) enqueueSubtree(document.body);
      return;
    }
    if (isPageNativelyDark()) return;
    active = true;
    document.documentElement.dataset.crSmartDark = '1';
    ensureBaseStyle();

    mutating = true;
    try {
      const root = document.body || document.documentElement;
      if (root) {
        processElement(root);
        const all = root.querySelectorAll('*');
        const immediate = Math.min(all.length, 600);
        for (let i = 0; i < immediate; i++) processElement(all[i]);
        for (let i = immediate; i < all.length; i++) queue.add(all[i]);
      }
    } finally {
      mutating = false;
    }
    if (queue.size > 0) scheduleFlush();

    if (!observer) {
      observer = new MutationObserver((mutations) => {
        if (!active || mutating) return;
        for (const m of mutations) {
          if (m.type === 'childList') {
            for (const n of m.addedNodes) {
              if (n.nodeType === 1) enqueueSubtree(n);
            }
          } else if (m.type === 'attributes' && m.target && m.target.nodeType === 1) {
            queue.add(m.target);
            scheduleFlush();
          }
        }
      });
      observer.observe(document.documentElement, {
        childList: true,
        subtree: true,
        attributes: true,
        attributeFilter: ['style', 'class'],
      });
    }
    if (!visBound) {
      visBound = true;
      document.addEventListener('visibilitychange', () => {
        if (!document.hidden && active && queue.size > 0) scheduleFlush();
      });
    }
  }

  function disable() {
    active = false;
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
    queue.clear();
    if (observer) {
      observer.disconnect();
      observer = null;
    }
    const base = document.getElementById(BASE_ID);
    if (base) base.remove();
    delete document.documentElement.dataset.crSmartDark;

    mutating = true;
    try {
      for (const el of touched) {
        const rec = origStyles.get(el);
        if (!rec) continue;
        for (const [prop, [origVal, origPrio]] of rec.entries()) {
          if (origVal) el.style.setProperty(prop, origVal, origPrio || '');
          else el.style.removeProperty(prop);
        }
        origStyles.delete(el);
      }
      touched.clear();
    } finally {
      mutating = false;
    }
  }

  window.__crSmartDarkEnable = enable;
  window.__crSmartDarkDisable = disable;
  enable();
})();
"##;

pub const SMART_DARK_DISABLE_JS: &str =
    "if (typeof window.__crSmartDarkDisable === 'function') window.__crSmartDarkDisable();";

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

    #[test]
    fn youtube_enhancer_avoids_player_and_prototype_tampering() {
        for forbidden in [
            "ytInitialPlayerResponse",
            "Promise.prototype",
            "XMLHttpRequest",
            "JSON.stringify",
            "Array.prototype.push",
            "Map.prototype.has",
            "Node.prototype.appendChild",
            "playbackRate = 16",
        ] {
            assert!(
                !YOUTUBE_ENHANCER_JS.contains(forbidden),
                "YOUTUBE_ENHANCER_JS must not tamper with {forbidden}"
            );
        }
    }
}
