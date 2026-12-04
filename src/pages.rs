use crate::storage::Settings;

pub const INTERNAL_HOST: &str = "https://cbrowser.example";

pub const CHROME_HTML: &str = include_str!("../assets/chrome.html");
pub const POPUP_HTML: &str = include_str!("../assets/popup.html");
pub const PAGES_HTML: &str = include_str!("../assets/pages.html");
pub const VTABS_HTML: &str = include_str!("../assets/vtabs.html");

pub fn to_display_url(webview_url: &str) -> String {
    if let Some(rest) = webview_url.strip_prefix(INTERNAL_HOST) {
        let route = if let Some((_, hash)) = rest.split_once('#') {
            hash.trim_start_matches('/')
        } else {
            let no_query = rest.split('?').next().unwrap_or(rest);
            no_query
                .trim_start_matches('/')
                .trim_start_matches("app.html")
                .trim_start_matches('/')
        };
        let route = if route.is_empty() { "newtab" } else { route };
        return format!("crbrowser://{route}");
    }
    if let Some(rest) = webview_url.strip_prefix("cbrowser://") {
        let route = rest.trim_matches('/');
        let route = if route.is_empty() { "newtab" } else { route };
        return format!("crbrowser://{route}");
    }
    webview_url.to_string()
}

pub fn is_internal_url(url: &str) -> bool {
    url.starts_with(INTERNAL_HOST)
        || url.starts_with("crbrowser://")
        || url.starts_with("cbrowser://")
}

pub fn internal_route_name(url: &str) -> String {
    let display = to_display_url(url);
    if let Some(rest) = display.strip_prefix("crbrowser://") {
        let base = rest.split(['?', '#']).next().unwrap_or(rest).trim_matches('/');
        if !base.is_empty() {
            return base.to_ascii_lowercase();
        }
    }
    "newtab".to_string()
}

/// Builds a 100% self-contained HTML string for `crbrowser://*` internal pages with the initial
/// route, per-process bridge token, and full `page_data` JSON embedded directly in `<script>`.
/// Loads via `NavigateToString` — zero virtual host, zero disk I/O, zero HTTP cache, zero blank screens!
pub fn build_internal_page_html(route: &str, token: &str, boot_json: &str) -> String {
    let route_json = serde_json::to_string(route).unwrap_or_else(|_| "\"newtab\"".to_string());
    let token_json = serde_json::to_string(token).unwrap_or_else(|_| "\"\"".to_string());
    let safe_boot = boot_json
        .replace("</", "<\\/")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    let inject = format!(
        "<script>window.__CR_ROUTE={route_json};window.__CR_TOKEN={token_json};window.__CR_BOOT_DATA={safe_boot};</script>"
    );
    if PAGES_HTML.contains("<!--__CR_BOOT__-->") {
        PAGES_HTML.replacen("<!--__CR_BOOT__-->", &inject, 1)
    } else {
        format!("{inject}{PAGES_HTML}")
    }
}

pub fn internal_route_title(url: &str) -> Option<&'static str> {
    let display = to_display_url(url);
    let route = display.strip_prefix("crbrowser://")?;
    let base = route.split(['?', '#']).next().unwrap_or(route);
    Some(match base {
        "newtab" | "" => "새 탭",
        "bookmarks" => "북마크",
        "history" => "방문 기록",
        "downloads" => "다운로드",
        "extensions" => "확장 기능",
        "code" => "코드 에디터",
        "tasks" => "작업 관리자",
        "settings" => "설정",
        "changelog" => "업데이트 로그",
        _ => "CrBrowser",
    })
}

/// Bang / keyword search shortcuts (e.g. `y 고양이`, `n 맛집`, `g rust`, `gh crbrowser`, `w 양자역학`).
/// Returns `(site_label, query_text, target_url)`.
pub fn resolve_bang_search(raw: &str) -> Option<(&'static str, String, String)> {
    let trimmed = raw.trim();
    let (prefix, rest) = trimmed.split_once(char::is_whitespace)?;
    let q = rest.trim();
    if q.is_empty() {
        return None;
    }
    let encoded: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    let p = prefix.to_ascii_lowercase();
    let (label, url) = match p.as_str() {
        "y" | "yt" | "!y" | "!yt" => (
            "YouTube",
            format!("https://www.youtube.com/results?search_query={encoded}"),
        ),
        "n" | "!n" => (
            "Naver",
            format!("https://search.naver.com/search.naver?query={encoded}"),
        ),
        "g" | "!g" => (
            "Google",
            format!("https://www.google.com/search?q={encoded}"),
        ),
        "gh" | "!gh" => (
            "GitHub",
            format!("https://github.com/search?q={encoded}"),
        ),
        "w" | "wiki" | "!w" => (
            "위키백과",
            format!("https://ko.wikipedia.org/w/index.php?search={encoded}"),
        ),
        "d" | "!d" => (
            "Daum",
            format!("https://search.daum.net/search?q={encoded}"),
        ),
        "m" | "map" | "!m" => (
            "네이버 지도",
            format!("https://map.naver.com/p/search/{encoded}"),
        ),
        _ => return None,
    };
    Some((label, q.to_string(), url))
}

/// Safe pure-Rust arithmetic expression evaluator for omnibox instant calculator.
/// Supports `+`, `-`, `*`, `/`, `%`, `^`, parentheses, decimals, and commas (e.g. `12,800 * 1.1`).
pub fn eval_math_expression(raw: &str) -> Option<String> {
    let s = raw.trim().strip_prefix('=').unwrap_or(raw).trim();
    if s.is_empty() || s.len() > 120 {
        return None;
    }
    // Must contain at least one binary operator so plain numbers / IPs aren't treated as math
    let has_op = s
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '%' | '^'));
    if !has_op {
        return None;
    }
    // Only allow digits, whitespace, commas, dots, parentheses, and arithmetic operators
    if !s.chars().all(|c| {
        c.is_ascii_digit()
            || matches!(c, ' ' | '\t' | ',' | '.' | '+' | '-' | '*' | '/' | '%' | '^' | '(' | ')')
    }) {
        return None;
    }
    let cleaned: String = s.chars().filter(|c| !matches!(c, ' ' | '\t' | ',')).collect();
    let bytes = cleaned.as_bytes();
    let mut pos = 0usize;

    fn parse_expr(b: &[u8], pos: &mut usize) -> Option<f64> {
        let mut left = parse_term(b, pos)?;
        while *pos < b.len() {
            match b[*pos] {
                b'+' => {
                    *pos += 1;
                    left += parse_term(b, pos)?;
                }
                b'-' => {
                    *pos += 1;
                    left -= parse_term(b, pos)?;
                }
                _ => break,
            }
        }
        Some(left)
    }

    fn parse_term(b: &[u8], pos: &mut usize) -> Option<f64> {
        let mut left = parse_power(b, pos)?;
        while *pos < b.len() {
            match b[*pos] {
                b'*' => {
                    *pos += 1;
                    left *= parse_power(b, pos)?;
                }
                b'/' => {
                    *pos += 1;
                    let r = parse_power(b, pos)?;
                    if r == 0.0 {
                        return None;
                    }
                    left /= r;
                }
                b'%' => {
                    *pos += 1;
                    let r = parse_power(b, pos)?;
                    if r == 0.0 {
                        return None;
                    }
                    left %= r;
                }
                _ => break,
            }
        }
        Some(left)
    }

    fn parse_power(b: &[u8], pos: &mut usize) -> Option<f64> {
        let base = parse_unary(b, pos)?;
        if *pos < b.len() && b[*pos] == b'^' {
            *pos += 1;
            let exp = parse_power(b, pos)?;
            if exp.abs() > 300.0 {
                return None;
            }
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn parse_unary(b: &[u8], pos: &mut usize) -> Option<f64> {
        if *pos < b.len() {
            if b[*pos] == b'+' {
                *pos += 1;
                return parse_unary(b, pos);
            }
            if b[*pos] == b'-' {
                *pos += 1;
                return Some(-parse_unary(b, pos)?);
            }
        }
        parse_primary(b, pos)
    }

    fn parse_primary(b: &[u8], pos: &mut usize) -> Option<f64> {
        if *pos >= b.len() {
            return None;
        }
        if b[*pos] == b'(' {
            *pos += 1;
            let v = parse_expr(b, pos)?;
            if *pos >= b.len() || b[*pos] != b')' {
                return None;
            }
            *pos += 1;
            return Some(v);
        }
        let start = *pos;
        let mut dot_seen = false;
        while *pos < b.len() {
            let ch = b[*pos];
            if ch.is_ascii_digit() {
                *pos += 1;
            } else if ch == b'.' && !dot_seen {
                dot_seen = true;
                *pos += 1;
            } else {
                break;
            }
        }
        if *pos == start {
            return None;
        }
        std::str::from_utf8(&b[start..*pos]).ok()?.parse::<f64>().ok()
    }

    let val = parse_expr(bytes, &mut pos)?;
    if pos != bytes.len() || !val.is_finite() {
        return None;
    }
    // Format cleanly without floating-point noise (e.g. 14080.0 -> "14,080", 3.14159 -> "3.14159")
    let rounded = (val * 1e9).round() / 1e9;
    if (rounded - rounded.trunc()).abs() < 1e-9 && rounded.abs() < 1e15 {
        Some(format_int_with_commas(rounded as i64))
    } else {
        let s = format!("{rounded:.8}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        Some(trimmed.to_string())
    }
}

fn format_int_with_commas(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Common non-TLD file extensions that users search for (e.g. `package.json`, `index.html`, `setup.exe`)
/// and should NOT be misclassified as `https://<filename>` domains when typed without a path slash.
const NON_TLD_FILE_EXTS: &[&str] = &[
    "html", "htm", "xhtml", "css", "scss", "less", "js", "mjs", "cjs", "jsx", "ts", "tsx", "json",
    "jsonc", "xml", "yml", "yaml", "toml", "ini", "cfg", "conf", "env", "lock", "log", "txt",
    "rtf", "csv", "tsv", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "hwp", "hwpx", "png",
    "jpg", "jpeg", "gif", "bmp", "webp", "svg", "ico", "avif", "mp3", "wav", "flac", "ogg", "m4a",
    "mp4", "mkv", "avi", "mov", "webm", "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "exe", "msi",
    "dll", "sys", "bat", "cmd", "ps1", "vbs", "apk", "ipa", "dmg", "iso", "cpp", "hpp", "cxx",
    "hxx", "java", "class", "jar", "swift", "php", "rb", "lua", "sql", "sqlite", "db", "bak",
    "tmp", "swp",
];

/// Returns true if a trimmed omnibox query looks like a URL/domain rather than a search query.
pub fn looks_like_url(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
        return false;
    }
    let lower = trimmed.to_lowercase();
    if lower.contains("://")
        || lower.starts_with("crbrowser:")
        || lower.starts_with("cbrowser:")
        || lower.starts_with("about:")
        || lower.starts_with("data:")
        || lower == "localhost"
        || lower.starts_with("localhost:")
        || lower.starts_with("localhost/")
        || lower.starts_with("127.")
        || lower.starts_with("192.168.")
        || lower.starts_with("10.")
    {
        return true;
    }
    if trimmed.contains('.') {
        let candidate = format!("https://{trimmed}");
        if let Ok(parsed) = url::Url::parse(&candidate) {
            if let Some(host) = parsed.host_str() {
                if let Some(tld) = host.rsplit('.').next() {
                    let tld_l = tld.to_ascii_lowercase();
                    let is_bare_file = !trimmed.contains('/')
                        && host.matches('.').count() == 1
                        && NON_TLD_FILE_EXTS.contains(&tld_l.as_str());
                    if !is_bare_file
                        && tld.len() >= 2
                        && tld.chars().all(|c| c.is_ascii_alphabetic())
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Convert omnibox user input into a navigable URL (display format).
pub fn resolve_omnibox_input(raw: &str, settings: &Settings) -> String {
    let input = raw.trim();
    if input.is_empty() {
        return "crbrowser://newtab".to_string();
    }

    // Bang keyword search shortcuts (y/n/g/gh/w/d/m)
    if let Some((_, _, url)) = resolve_bang_search(input) {
        return url;
    }

    // Direct known schemes
    let lower = input.to_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("crbrowser://")
        || lower.starts_with("cbrowser://")
        || lower.starts_with("chrome-extension://")
        || lower.starts_with("extension://")
        || lower.starts_with("edge://")
        || lower.starts_with("file://")
        || lower.starts_with("about:")
        || lower.starts_with("data:")
    {
        return to_display_url(input);
    }

    // Windows local file path (e.g. C:\foo\bar.html)
    if input.len() >= 3
        && input.as_bytes()[0].is_ascii_alphabetic()
        && input.as_bytes()[1] == b':'
        && (input.as_bytes()[2] == b'\\' || input.as_bytes()[2] == b'/')
    {
        return format!("file:///{}", input.replace('\\', "/"));
    }

    // Check if it looks like a hostname / URL (no spaces)
    if !input.contains(char::is_whitespace) {
        if lower == "localhost"
            || lower.starts_with("localhost:")
            || lower.starts_with("localhost/")
            || lower.starts_with("127.")
            || lower.starts_with("192.168.")
            || lower.starts_with("10.")
        {
            return format!("http://{input}");
        }
        if looks_like_url(input) {
            return format!("https://{input}");
        }
    }

    settings.search_url_for(input)
}

pub fn error_page_html(failed_url: &str, error_code: &str, message: &str) -> String {
    let esc_url = html_escape(failed_url);
    let esc_code = html_escape(error_code);
    let esc_msg = html_escape(message);
    format!(
        r#"<!DOCTYPE html>
<html lang="ko">
<head>
<meta charset="utf-8">
<title>연결할 수 없음 - CrBrowser</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; min-height: 100vh; display: flex; align-items: center; justify-content: center;
    background: #141519; color: #e8eaed; font-family: 'Segoe UI', 'Malgun Gothic', sans-serif;
  }}
  .card {{
    max-width: 540px; width: 92%; padding: 36px 32px; border-radius: 18px;
    background: #1d1f26; border: 1px solid rgba(255,255,255,0.08);
    box-shadow: 0 24px 60px rgba(0,0,0,0.45);
  }}
  .icon {{
    width: 48px; height: 48px; border-radius: 14px; background: rgba(255, 99, 99, 0.14);
    color: #ff7b7b; display: flex; align-items: center; justify-content: center;
    font-size: 24px; margin-bottom: 18px;
  }}
  h1 {{ margin: 0 0 10px; font-size: 21px; font-weight: 600; }}
  p {{ margin: 0 0 10px; color: #a7b0be; font-size: 14px; line-height: 1.6; }}
  .url {{
    margin: 16px 0; padding: 10px 12px; border-radius: 10px;
    background: rgba(255,255,255,0.04); color: #8c96a6; font-size: 12px;
    word-break: break-all; font-family: Consolas, monospace;
  }}
  .code {{ font-size: 12px; color: #6c7687; margin-bottom: 22px; }}
  .actions {{ display: flex; gap: 10px; }}
  button {{
    border: 0; border-radius: 10px; padding: 10px 18px; font-size: 13px; font-weight: 600;
    cursor: pointer; font-family: inherit; transition: opacity .15s;
  }}
  button:hover {{ opacity: .88; }}
  .primary {{ background: #4f8cff; color: #fff; }}
  .ghost {{ background: rgba(255,255,255,0.08); color: #e8eaed; }}
</style>
</head>
<body>
  <div class="card">
    <div class="icon">!</div>
    <h1>이 사이트에 연결할 수 없습니다</h1>
    <p>{esc_msg}</p>
    <p>네트워크 연결을 확인하거나 잠시 후 다시 시도해 주세요.</p>
    <div class="url">{esc_url}</div>
    <div class="code">ERR_{esc_code}</div>
    <div class="actions">
      <button class="primary" data-url="{esc_url}" onclick="location.href=this.dataset.url">다시 시도</button>
      <button class="ghost" onclick="history.back()">이전 페이지</button>
    </div>
  </div>
</body>
</html>"#
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
