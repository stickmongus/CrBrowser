use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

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

/// Checks if a user script's pattern matches the given URL.
pub fn matches_pattern(pattern: &str, url_str: &str) -> bool {
    let p = pattern.trim().to_lowercase();
    if p.is_empty() || p == "*" || p == "*://*/*" {
        return true;
    }
    let lower_url = url_str.to_lowercase();
    let host = Url::parse(url_str)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_lowercase()))
        .unwrap_or_default();

    for token in p.split([',', ' ']).map(str::trim).filter(|s| !s.is_empty()) {
        if token == "*" {
            return true;
        }
        if let Some(suffix) = token.strip_prefix("*.") {
            if host == suffix || host.ends_with(&format!(".{suffix}")) {
                return true;
            }
        } else if token.contains('/') {
            if lower_url.contains(token) {
                return true;
            }
        } else if host == token || host.ends_with(&format!(".{token}")) {
            return true;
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
    "si",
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
    if !raw_url.starts_with("http://") && !raw_url.starts_with("https://") {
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
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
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
/// using WinHTTP on a background thread (bypasses all webpage CORS/CSP restrictions!).
pub fn spawn_inline_translate(hwnd: HWND, msg_id: u32, tab_id: u64, req_id: u64, text: String) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let translated = translate_to_korean(&text, 600);
        let boxed = Box::new(TranslateOutcome {
            tab_id,
            req_id,
            translated,
        });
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
    });
}

/// Translates a batch of DOM text segments for full-page translation on a background thread.
pub fn spawn_batch_translate(
    hwnd: HWND,
    msg_id: u32,
    tab_id: u64,
    req_id: u64,
    items: Vec<String>,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let sep = "\n@@CRSEP91@@\n";
        let joined = items
            .iter()
            .map(|s| s.replace("@@CRSEP91@@", " "))
            .collect::<Vec<_>>()
            .join(sep);

        let results: Result<Vec<String>, String> = if items.is_empty() {
            Ok(Vec::new())
        } else if joined.chars().count() <= 3200 {
            match translate_to_korean(&joined, 3400) {
                Ok(tr) => {
                    let parts: Vec<String> = tr
                        .split("@@CRSEP91@@")
                        .map(|s| s.trim().to_string())
                        .collect();
                    if parts.len() == items.len() {
                        Ok(parts)
                    } else {
                        // Fallback: translate item-by-item if separator was altered
                        let mut out = Vec::with_capacity(items.len());
                        for it in &items {
                            match translate_to_korean(it, 600) {
                                Ok(t) => out.push(t),
                                Err(_) => out.push(it.clone()),
                            }
                        }
                        Ok(out)
                    }
                }
                Err(e) => Err(e),
            }
        } else {
            let mut out = Vec::with_capacity(items.len());
            for it in &items {
                match translate_to_korean(it, 600) {
                    Ok(t) => out.push(t),
                    Err(_) => out.push(it.clone()),
                }
            }
            Ok(out)
        };

        let boxed = Box::new(BatchTranslateOutcome {
            tab_id,
            req_id,
            results,
        });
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
    });
}

fn translate_to_korean(text: &str, max_chars: usize) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("빈 텍스트입니다".to_string());
    }
    let truncated: String = trimmed.chars().take(max_chars).collect();
    let encoded: String = url::form_urlencoded::byte_serialize(truncated.as_bytes()).collect();
    let path = format!("/translate_a/single?client=gtx&sl=auto&tl=ko&dt=t&q={encoded}");
    let ua_w = to_wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");
    let host_w = to_wide("translate.googleapis.com");
    let path_w = to_wide(&path);

    let bytes = unsafe {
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
        let _ = WinHttpSetTimeouts(h_session, 8_000, 8_000, 10_000, 12_000);
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), 443, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("번역 서버 연결 실패".to_string());
        }
        let h_request = WinHttpOpenRequest(
            h_connect,
            w!("GET"),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("요청 생성 실패".to_string());
        }

        let sent = WinHttpSendRequest(h_request, None, None, 0, 0, 0);
        if sent.is_err() || WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_err() {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("번역 요청 실패".to_string());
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

        let mut out = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                break;
            }
            let mut buf = vec![0u8; avail.min(32768) as usize];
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
            out.extend_from_slice(&buf);
        }
        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        if status >= 400 {
            return Err(format!("HTTP {status}"));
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
    msg_id: u32,
    seq: u64,
    target_tab_id: Option<u64>,
    engine: String,
    query: String,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let suggestions = fetch_search_suggestions(&engine, &query);
        let boxed = Box::new(SuggestOutcome {
            seq,
            target_tab_id,
            query,
            suggestions,
        });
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
    });
}

fn fetch_search_suggestions(engine: &str, query: &str) -> Vec<String> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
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
        let h_session = WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Vec::new();
        }
        let _ = WinHttpSetTimeouts(h_session, 2_000, 2_000, 2_500, 2_500);
        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), 443, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Vec::new();
        }
        let h_request = WinHttpOpenRequest(
            h_connect,
            w!("GET"),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Vec::new();
        }
        if WinHttpSendRequest(h_request, None, None, 0, 0, 0).is_err()
            || WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_err()
        {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Vec::new();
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

        let mut out = Vec::new();
        if status < 400 {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut buf = vec![0u8; avail.min(16384) as usize];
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
                out.extend_from_slice(&buf);
                if out.len() > 65536 {
                    break;
                }
            }
        }
        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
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

/// Early document_start YouTube Ad Blocker:
/// Strips `adPlacements`, `playerAds`, and `adSlots` from `ytInitialPlayerResponse` and
/// `/youtubei/v1/player`, `/youtubei/v1/next`, `/youtubei/v1/reel/reel_item_watch` JSON payloads
/// BEFORE the player ever starts rendering an ad.
pub const YOUTUBE_ADBLOCK_EARLY_JS: &str = r#"
(function() {
  const h = (location.hostname || '').toLowerCase();
  if (!(h === 'youtube.com' || h.endsWith('.youtube.com'))) return;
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

  function cleanAds(obj) {
    if (!obj || typeof obj !== 'object') return obj;
    try {
      if ('adPlacements' in obj) obj.adPlacements = [];
      if ('playerAds' in obj) obj.playerAds = [];
      if ('adSlots' in obj) obj.adSlots = [];
      if ('adBreakHeartbeatParams' in obj) delete obj.adBreakHeartbeatParams;
      if (obj.auxiliaryUi && obj.auxiliaryUi.messageRenderers) {
        delete obj.auxiliaryUi.messageRenderers.bkaEnforcementMessageViewModel;
        delete obj.auxiliaryUi.messageRenderers.enforcementMessageViewModel;
      }
      if (obj.playerResponse && typeof obj.playerResponse === 'object') {
        cleanAds(obj.playerResponse);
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
      // Strip feed/search/home ad slots from ytInitialData / browse / search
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
    } catch {}
    return obj;
  }

  // 1. Intercept window.ytInitialPlayerResponse & window.ytInitialData at document_start
  try {
    let currentPr = cleanAds(window.ytInitialPlayerResponse);
    Object.defineProperty(window, 'ytInitialPlayerResponse', {
      configurable: true,
      get() { return currentPr; },
      set(val) { currentPr = cleanAds(val); },
    });
  } catch {}
  try {
    let currentData = cleanAds(window.ytInitialData);
    Object.defineProperty(window, 'ytInitialData', {
      configurable: true,
      get() { return currentData; },
      set(val) { currentData = cleanAds(val); },
    });
  } catch {}

  const isTargetYtApi = (url) => {
    if (!url) return false;
    const s = String(url);
    return s.includes('/youtubei/v1/player')
      || s.includes('/youtubei/v1/next')
      || s.includes('/youtubei/v1/browse')
      || s.includes('/youtubei/v1/search')
      || s.includes('/youtubei/v1/reel/reel_item_watch');
  };

  // 2. Intercept window.fetch JSON responses for SPA video navigations
  const origFetch = window.fetch;
  if (typeof origFetch === 'function') {
    window.fetch = async function(input, init) {
      const url = typeof input === 'string' ? input : (input && input.url) || '';
      const res = await origFetch.apply(this, arguments);
      if (!isTargetYtApi(url) || !res || !res.ok) return res;
      try {
        const ct = (res.headers && res.headers.get('content-type')) || '';
        if (!ct.includes('json')) return res;
        const clone = res.clone();
        const data = await clone.json();
        cleanAds(data);
        const body = JSON.stringify(data);
        const headers = new Headers(res.headers);
        headers.delete('content-length');
        return new Response(body, {
          status: res.status,
          statusText: res.statusText,
          headers,
        });
      } catch {
        return res;
      }
    };
  }

  // 3. Intercept XMLHttpRequest JSON responses for player/next APIs
  const origOpen = XMLHttpRequest.prototype.open;
  const origRespText = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, 'responseText');
  const origResp = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, 'response');
  if (origOpen && origRespText && origRespText.get) {
    XMLHttpRequest.prototype.open = function(method, url) {
      this.__crYtUrl = url ? String(url) : '';
      return origOpen.apply(this, arguments);
    };
    const filterJsonStr = (raw) => {
      if (typeof raw !== 'string' || !raw.includes('ad')) return raw;
      try {
        const data = JSON.parse(raw);
        cleanAds(data);
        return JSON.stringify(data);
      } catch {
        return raw;
      }
    };
    Object.defineProperty(XMLHttpRequest.prototype, 'responseText', {
      configurable: true,
      get() {
        const raw = origRespText.get.call(this);
        if (this.readyState === 4 && isTargetYtApi(this.__crYtUrl)) {
          if (this.__crYtFiltered === undefined) {
            this.__crYtFiltered = filterJsonStr(raw);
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
          if (this.readyState === 4 && isTargetYtApi(this.__crYtUrl)) {
            if (typeof raw === 'string') {
              if (this.__crYtFiltered === undefined) {
                this.__crYtFiltered = filterJsonStr(raw);
              }
              return this.__crYtFiltered;
            }
            if (raw && typeof raw === 'object') {
              return cleanAds(raw);
            }
          }
          return raw;
        },
      });
    }
  }
})();
"#;

/// YouTube Enhancer: anti-adblock modal neutralizer + Shorts sponsored skip +
/// fallback ad fast-forward/skip + speed hotkeys ([ / ] / \).
pub const YOUTUBE_ENHANCER_JS: &str = r#"
(function() {
  if (!location.hostname.includes('youtube.com')) return;
  if (window.__crYtEnhancer) return;
  window.__crYtEnhancer = true;

  let savedRate = 1;
  let wasMuted = false;
  let inAd = false;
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
    if (skipBtn) {
      try { skipBtn.click(); } catch {}
    }
    const adShowing = player && (player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting'));
    if (adShowing && video) {
      if (!inAd) {
        inAd = true;
        wasMuted = video.muted;
        savedRate = video.playbackRate || 1;
      }
      video.muted = true;
      if (isFinite(video.duration) && video.duration > 0) {
        try { video.currentTime = Math.max(video.currentTime, video.duration - 0.15); } catch {}
      }
      try { video.playbackRate = 16; } catch {}
    } else if (inAd && video) {
      inAd = false;
      video.muted = wasMuted;
      try { video.playbackRate = savedRate; } catch {}
    }
  }

  setInterval(tickAds, 300);

  window.addEventListener('keydown', (e) => {
    const tag = (e.target && e.target.tagName || '').toLowerCase();
    if (tag === 'input' || tag === 'textarea' || (e.target && e.target.isContentEditable)) return;
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const video = document.querySelector('video.html5-main-video');
    if (!video) return;
    if (e.key === ']') {
      const r = Math.min(4, Math.round((video.playbackRate + 0.25) * 100) / 100);
      video.playbackRate = r; savedRate = r; showHud('재생 속도 ' + r + 'x');
    } else if (e.key === '[') {
      const r = Math.max(0.25, Math.round((video.playbackRate - 0.25) * 100) / 100);
      video.playbackRate = r; savedRate = r; showHud('재생 속도 ' + r + 'x');
    } else if (e.key === '\\') {
      video.playbackRate = 1; savedRate = 1; showHud('재생 속도 1.0x');
    }
  }, true);
})();
"#;

pub const YOUTUBE_HIDE_SHORTS_JS: &str = r#"
(function() {
  if (!location.hostname.includes('youtube.com')) return;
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

  function requestTranslate(text, rect) {
    const b = ensureBox();
    b.innerHTML = '<div style="padding:9px 12px;color:#9aa4b6;">번역 중...</div>';
    placeBox(rect, 320);
    const id = reqSeq++;
    pending.set(id, (tr, err) => {
      if (err) {
        b.innerHTML = '<div style="padding:9px 12px;color:#ff8589;">번역 실패: ' + String(err).replace(/</g,'&lt;') + '</div>';
        return;
      }
      b.innerHTML = '';
      const head = document.createElement('div');
      head.style.cssText = 'display:flex;align-items:center;justify-content:space-between;padding:6px 10px;border-bottom:1px solid rgba(255,255,255,0.08);font-size:11px;color:#94a0b4;';
      head.innerHTML = '<span>CrBrowser 인라인 번역</span>';
      const btns = document.createElement('div');
      btns.style.cssText = 'display:flex;gap:6px;';
      const cp = document.createElement('button');
      cp.textContent = '복사';
      cp.style.cssText = 'border:0;border-radius:5px;padding:2px 8px;background:rgba(79,140,255,0.22);color:#9cc4ff;cursor:pointer;font-size:11px;';
      cp.onclick = () => { try { navigator.clipboard.writeText(tr); cp.textContent = '복사됨'; } catch {} };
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
      // Re-clamp top if tall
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
      if (!/[A-Za-z\u3040-\u30ff\u4e00-\u9fff]/.test(text)) {
        hideBox();
        return;
      }
      if (!sel.rangeCount) return;
      const rect = sel.getRangeAt(0).getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) return;
      activeText = text;
      lastRect = rect;
      const b = ensureBox();
      b.innerHTML = '';
      const btn = document.createElement('button');
      btn.style.cssText = 'display:flex;align-items:center;gap:6px;border:0;background:transparent;color:#eef1f7;padding:6px 11px;cursor:pointer;font:600 12px "Segoe UI","Malgun Gothic",sans-serif;';
      btn.innerHTML = '<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="#4f8cff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><line x1="3" y1="12" x2="21" y2="12"/><path d="M12 3a14 14 0 0 1 0 18"/><path d="M12 3a14 14 0 0 0 0 18"/></svg><span>번역</span>';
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
    const blocks = [];
    const seen = new Set();
    const nodes = source.querySelectorAll('h1,h2,h3,p,blockquote,pre,li,img');
    for (const n of nodes) {
      if (n.closest('nav,header,footer,aside,.ad,.ads,[class*="banner"],[class*="comment"]')) continue;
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
  bar.innerHTML = `
    <div style="font-size:13px;font-weight:600;opacity:.85;">CrBrowser 읽기 모드 · ${art.host.replace(/</g,'&lt;')}</div>
    <div style="display:flex;align-items:center;gap:6px;">
      <button id="__cr_rd_sm" style="border:1px solid currentColor;background:transparent;color:inherit;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;">A-</button>
      <button id="__cr_rd_lg" style="border:1px solid currentColor;background:transparent;color:inherit;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;">A+</button>
      <button id="__cr_rd_tts" style="border:1px solid currentColor;background:transparent;color:inherit;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;">음성 읽기</button>
      <button data-th="dark" class="__cr_rd_th" style="border:1px solid currentColor;background:transparent;color:inherit;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;">다크</button>
      <button data-th="sepia" class="__cr_rd_th" style="border:1px solid currentColor;background:transparent;color:inherit;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;">세피아</button>
      <button data-th="light" class="__cr_rd_th" style="border:1px solid currentColor;background:transparent;color:inherit;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;">라이트</button>
      <button id="__cr_rd_close" style="border:0;background:#4f8cff;color:#fff;border-radius:7px;padding:5px 12px;cursor:pointer;font-size:12px;font-weight:600;">원본 보기 (Esc)</button>
    </div>
  `;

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
  bar.querySelector('#__cr_rd_close').onclick = close;
  bar.querySelector('#__cr_rd_sm').onclick = () => { fontSize = Math.max(13, fontSize - 2); applyTheme(); };
  bar.querySelector('#__cr_rd_lg').onclick = () => { fontSize = Math.min(28, fontSize + 2); applyTheme(); };
  bar.querySelector('#__cr_rd_tts').onclick = () => {
    window.chrome?.webview?.postMessage({ __cr_ext: 'toggle_tts_from_page' });
  };
  bar.querySelectorAll('.__cr_rd_th').forEach(b => {
    b.onclick = () => { theme = b.dataset.th; applyTheme(); };
  });
})();
"##;

/// Full-page non-destructive Korean translator with original-text restore toggle.
pub const FULL_PAGE_TRANSLATE_JS: &str = r##"
(function() {
  if (window.__crPageTrState && window.__crPageTrState.active) {
    window.__crPageTrRestore();
    return;
  }

  const SKIP_TAGS = new Set(['SCRIPT','STYLE','NOSCRIPT','CODE','PRE','TEXTAREA','INPUT','SELECT','OPTION','SVG','MATH','CANVAS','IFRAME']);

  function isMostlyKorean(s) {
    let ko = 0, letters = 0;
    for (const ch of s) {
      const c = ch.charCodeAt(0);
      if ((c >= 0xAC00 && c <= 0xD7A3) || (c >= 0x3131 && c <= 0x318E)) { ko++; letters++; }
      else if ((c >= 0x41 && c <= 0x5A) || (c >= 0x61 && c <= 0x7A) || c >= 0x00C0) { letters++; }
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
    bar.innerHTML = `<span id="__cr_ptr_msg">${text}</span>`
      + (showRestore ? `<button id="__cr_ptr_orig" style="border:1px solid rgba(255,255,255,0.22);background:rgba(79,140,255,0.22);color:#cfe0ff;border-radius:6px;padding:3px 9px;cursor:pointer;font-size:11.5px;font-weight:600;">원문 보기</button>` : '')
      + `<button id="__cr_ptr_x" style="border:0;background:transparent;color:#9aa4b6;cursor:pointer;font-size:14px;line-height:1;padding:2px 4px;">✕</button>`;
    const origBtn = bar.querySelector('#__cr_ptr_orig');
    if (origBtn) origBtn.onclick = () => window.__crPageTrRestore();
    bar.querySelector('#__cr_ptr_x').onclick = () => bar.remove();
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
      if (SKIP_TAGS.has(p.tagName) || p.closest('#__cr_page_tr_bar,#__cr_tts_bar,#__cr_tr_pop,script,style,code,pre,svg,noscript')) {
        return NodeFilter.FILTER_REJECT;
      }
      const txt = (node.nodeValue || '').trim();
      if (txt.length < 2 || txt.length > 500) return NodeFilter.FILTER_REJECT;
      if (isMostlyKorean(txt)) return NodeFilter.FILTER_REJECT;
      const cs = getComputedStyle(p);
      if (cs.display === 'none' || cs.visibility === 'hidden') return NodeFilter.FILTER_REJECT;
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

  const st = { active: true, entries, pending: new Map(), seq: 1, doneBatches: 0, totalBatches: 0 };
  window.__crPageTrState = st;

  window.__crPageTranslateBatchDone = function(reqId, results, err) {
    const cur = window.__crPageTrState;
    if (!cur || !cur.active) return;
    const batch = cur.pending.get(reqId);
    if (!batch) return;
    cur.pending.delete(reqId);
    cur.doneBatches++;
    if (!err && Array.isArray(results)) {
      for (let i = 0; i < batch.length && i < results.length; i++) {
        const entry = batch[i];
        const tr = results[i];
        if (tr && entry.node && entry.node.parentNode) {
          const lead = (entry.orig.match(/^\s*/) || [''])[0];
          const trail = (entry.orig.match(/\s*$/) || [''])[0];
          entry.node.nodeValue = lead + tr + trail;
        }
      }
    }
    if (cur.doneBatches >= cur.totalBatches) {
      showBar(`페이지 번역 완료 (${cur.entries.length}개 영역)`, true);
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
      if (s.length <= 180) {
        chunks.push(s);
      } else {
        for (let i = 0; i < s.length; i += 160) {
          chunks.push(s.slice(i, i + 160));
        }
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

  const bar = document.createElement('div');
  bar.id = '__cr_tts_bar';
  bar.style.cssText = 'position:fixed;right:18px;bottom:18px;z-index:2147483647;display:flex;flex-direction:column;gap:8px;width:320px;padding:12px 14px;border-radius:14px;background:rgba(22,25,33,0.95);color:#eef1f7;border:1px solid rgba(255,255,255,0.16);box-shadow:0 16px 40px rgba(0,0,0,0.52);backdrop-filter:blur(14px);font:12.5px/1.45 "Segoe UI Variable","Segoe UI","Malgun Gothic",sans-serif;';
  bar.innerHTML = `
    <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;">
      <span style="font-weight:700;font-size:12.5px;color:#8cb8ff;">CrBrowser 음성 읽기</span>
      <span id="__cr_tts_cnt" style="font-size:11px;color:#9aa4b6;">1 / ${chunks.length}</span>
      <button id="__cr_tts_x" style="border:0;background:transparent;color:#9aa4b6;cursor:pointer;font-size:14px;padding:0 4px;">✕</button>
    </div>
    <div id="__cr_tts_txt" style="font-size:12px;color:#dce2ee;max-height:54px;overflow:hidden;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;"></div>
    <div style="display:flex;align-items:center;justify-content:space-between;gap:6px;">
      <div style="display:flex;align-items:center;gap:6px;">
        <button id="__cr_tts_prev" style="border:1px solid rgba(255,255,255,0.16);background:rgba(255,255,255,0.06);color:#fff;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;">이전</button>
        <button id="__cr_tts_play" style="border:0;background:#4f8cff;color:#fff;border-radius:7px;padding:5px 14px;cursor:pointer;font-size:12px;font-weight:600;">일시정지</button>
        <button id="__cr_tts_next" style="border:1px solid rgba(255,255,255,0.16);background:rgba(255,255,255,0.06);color:#fff;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:12px;">다음</button>
      </div>
      <button id="__cr_tts_rate" style="border:1px solid rgba(255,255,255,0.16);background:rgba(255,255,255,0.08);color:#cfe0ff;border-radius:7px;padding:4px 9px;cursor:pointer;font-size:11.5px;font-weight:600;">1.0x</button>
    </div>
  `;
  document.documentElement.appendChild(bar);

  const cntEl = bar.querySelector('#__cr_tts_cnt');
  const txtEl = bar.querySelector('#__cr_tts_txt');
  const playBtn = bar.querySelector('#__cr_tts_play');
  const rateBtn = bar.querySelector('#__cr_tts_rate');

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
      if (closed || !playing) return;
      idx++;
      speakCurrent();
    };
    u.onerror = () => {
      if (closed || !playing) return;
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
    try { speechSynthesis.cancel(); } catch {}
    window.removeEventListener('pagehide', close);
    window.removeEventListener('beforeunload', close);
    bar.remove();
    delete window.__crTtsClose;
  };
  window.__crTtsClose = close;
  window.addEventListener('pagehide', close);
  window.addEventListener('beforeunload', close);

  bar.querySelector('#__cr_tts_x').onclick = close;
  playBtn.onclick = () => {
    if (playing) {
      playing = false;
      speechSynthesis.cancel();
      updateUi();
    } else {
      speakCurrent();
    }
  };
  bar.querySelector('#__cr_tts_prev').onclick = () => {
    idx = Math.max(0, idx - 1);
    speakCurrent();
  };
  bar.querySelector('#__cr_tts_next').onclick = () => {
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
