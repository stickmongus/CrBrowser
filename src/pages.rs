use crate::storage::Settings;

pub const INTERNAL_HOST: &str = "https://cbrowser.example";

pub const CHROME_HTML: &str = include_str!("../assets/chrome.html");
pub const POPUP_HTML: &str = include_str!("../assets/popup.html");
pub const PAGES_HTML: &str = include_str!("../assets/pages.html");
pub const VTABS_HTML: &str = include_str!("../assets/vtabs.html");

const KNOWN_INTERNAL_ROUTES: &[&str] = &[
    "newtab",
    "bookmarks",
    "history",
    "downloads",
    "extensions",
    "code",
    "tasks",
    "settings",
    "changelog",
];

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s.is_char_boundary(prefix.len()) {
        let (head, tail) = s.split_at(prefix.len());
        if head.eq_ignore_ascii_case(prefix) {
            return Some(tail);
        }
    }
    None
}

/// Checks whether `url` has exact host `cbrowser.example` on `https://` (preventing prefix
/// spoofing like `https://cbrowser.example.evil.com`).
pub fn strip_internal_host_prefix(url: &str) -> Option<&str> {
    let rest = strip_prefix_ci(url, INTERNAL_HOST)?;
    if rest.is_empty()
        || rest.starts_with('/')
        || rest.starts_with('?')
        || rest.starts_with('#')
    {
        Some(rest)
    } else {
        None
    }
}

pub fn normalize_internal_route(raw: &str) -> &'static str {
    let base = raw
        .split(['?', '#'])
        .next()
        .unwrap_or(raw)
        .trim_matches('/')
        .to_ascii_lowercase();
    KNOWN_INTERNAL_ROUTES
        .iter()
        .copied()
        .find(|&r| r == base)
        .unwrap_or("newtab")
}

pub fn to_display_url(webview_url: &str) -> String {
    if let Some(rest) = strip_internal_host_prefix(webview_url) {
        let route_raw = if let Some((_, hash)) = rest.split_once('#') {
            hash.trim_start_matches('/')
        } else {
            let no_query = rest.split('?').next().unwrap_or(rest);
            no_query
                .trim_start_matches('/')
                .trim_start_matches("app.html")
                .trim_start_matches('/')
        };
        let route = normalize_internal_route(route_raw);
        return format!("crbrowser://{route}");
    }
    if let Some(rest) = strip_prefix_ci(webview_url, "crbrowser://")
        .or_else(|| strip_prefix_ci(webview_url, "cbrowser://"))
    {
        let route = normalize_internal_route(rest);
        return format!("crbrowser://{route}");
    }
    webview_url.to_string()
}

pub fn is_internal_url(url: &str) -> bool {
    strip_internal_host_prefix(url).is_some()
        || strip_prefix_ci(url, "crbrowser://").is_some()
        || strip_prefix_ci(url, "cbrowser://").is_some()
}

pub fn internal_route_name(url: &str) -> String {
    let display = to_display_url(url);
    if let Some(rest) = strip_prefix_ci(&display, "crbrowser://") {
        return normalize_internal_route(rest).to_string();
    }
    "newtab".to_string()
}

/// Escapes a JSON string for safe embedding inside an HTML `<script>` element.
fn escape_json_for_inline_script(json: &str) -> String {
    json.replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Builds a 100% self-contained HTML string for `crbrowser://*` internal pages with the initial
/// route, per-process bridge token, and full `page_data` JSON embedded directly in `<script>`.
/// Loads via `NavigateToString` — zero virtual host, zero disk I/O, zero HTTP cache, zero blank screens!
pub fn build_internal_page_html(route: &str, token: &str, boot_json: &str) -> String {
    let safe_route = normalize_internal_route(route);
    let route_json = escape_json_for_inline_script(
        &serde_json::to_string(safe_route).unwrap_or_else(|_| "\"newtab\"".to_string()),
    );
    let token_json = escape_json_for_inline_script(
        &serde_json::to_string(token).unwrap_or_else(|_| "\"\"".to_string()),
    );
    let safe_boot = escape_json_for_inline_script(boot_json);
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
    if !is_internal_url(url) {
        return None;
    }
    let display = to_display_url(url);
    let route = strip_prefix_ci(&display, "crbrowser://")?;
    let base = normalize_internal_route(route);
    Some(match base {
        "newtab" => "새 탭",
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
        let mut left = parse_unary(b, pos)?;
        while *pos < b.len() {
            match b[*pos] {
                b'*' => {
                    *pos += 1;
                    left *= parse_unary(b, pos)?;
                }
                b'/' => {
                    *pos += 1;
                    let r = parse_unary(b, pos)?;
                    if r == 0.0 {
                        return None;
                    }
                    left /= r;
                }
                b'%' => {
                    *pos += 1;
                    let r = parse_unary(b, pos)?;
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
        parse_power(b, pos)
    }

    fn parse_power(b: &[u8], pos: &mut usize) -> Option<f64> {
        let base = parse_primary(b, pos)?;
        if *pos < b.len() && b[*pos] == b'^' {
            *pos += 1;
            let exp = parse_unary(b, pos)?;
            if exp.abs() > 300.0 {
                return None;
            }
            Some(base.powf(exp))
        } else {
            Some(base)
        }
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
    // Avoid overflow when multiplying very large values by 1e9
    if val.abs() >= 1e15 {
        return Some(format!("{val:.6e}"));
    }
    let rounded = (val * 1e9).round() / 1e9;
    if !rounded.is_finite() {
        return None;
    }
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

/// IANA TLDs that overwhelmingly represent local filenames when typed bare
/// (single dot, no path/query/hash/port, no `www.` prefix).
const BARE_FILE_EXT_TLDS: &[&str] = &["java", "md", "mov", "py", "zip"];

fn is_windows_drive_path(input: &str) -> bool {
    let b = input.as_bytes();
    b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b[2] == b'\\' || b[2] == b'/')
}

fn is_direct_navigable_scheme(trimmed: &str, lower: &str) -> bool {
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let rest = if lower.starts_with("https://") {
            &trimmed["https://".len()..]
        } else {
            &trimmed["http://".len()..]
        };
        if rest.is_empty()
            || rest.starts_with('/')
            || rest.starts_with('?')
            || rest.starts_with('#')
        {
            return false;
        }
        return url::Url::parse(trimmed)
            .ok()
            .and_then(|u| u.host_str().map(|h| !h.is_empty()))
            .unwrap_or(false);
    }
    lower.starts_with("crbrowser://")
        || lower.starts_with("cbrowser://")
        || lower.starts_with("chrome-extension://")
        || lower.starts_with("extension://")
        || lower.starts_with("edge://")
        || lower.starts_with("file://")
        || lower.starts_with("about:")
        || lower.starts_with("data:")
        || lower.starts_with("view-source:")
        || lower.starts_with("mailto:")
        || lower.starts_with("tel:")
}

fn split_authority(input: &str) -> &str {
    input.split(['/', '?', '#']).next().unwrap_or(input)
}

fn is_valid_port(port: &str) -> bool {
    !port.is_empty() && port.parse::<u16>().ok().filter(|&n| n > 0).is_some()
}

fn is_valid_dns_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn looks_like_ipv4_host(input: &str) -> bool {
    let authority = split_authority(input);
    if authority.contains('@') {
        return false;
    }
    let (host, port_opt) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if let Some(p) = port_opt {
        if !is_valid_port(p) {
            return false;
        }
    }
    host.parse::<std::net::Ipv4Addr>().is_ok()
}

fn looks_like_ipv6_host(input: &str) -> bool {
    let authority = split_authority(input);
    if !authority.starts_with('[') || authority.contains('@') {
        return false;
    }
    let candidate = format!("http://{input}");
    matches!(
        url::Url::parse(&candidate)
            .ok()
            .and_then(|u| u.host().map(|h| h.to_owned())),
        Some(url::Host::Ipv6(_))
    )
}

fn is_valid_single_label_with_port(input: &str) -> bool {
    let authority = split_authority(input);
    if authority.contains('@') || authority.contains('.') {
        return false;
    }
    let Some((host, port)) = authority.split_once(':') else {
        return false;
    };
    is_valid_port(port)
        && is_valid_dns_label(host)
        && host.bytes().any(|b| b.is_ascii_alphabetic())
}

fn is_local_domain_tld(tld: &str) -> bool {
    matches!(tld, "local" | "lan" | "home" | "localhost")
}

/// Validates a scheme-less domain authority (`host[:port][/path]`) against DNS label rules
/// and the official IANA + RFC local TLD table. Returns `Some(tld_lower)` when valid.
fn parse_valid_domain_tld(trimmed: &str) -> Option<String> {
    if trimmed.contains(char::is_whitespace) || trimmed.contains("://") {
        return None;
    }
    let authority = split_authority(trimmed);
    if authority.is_empty() || authority.contains('@') || authority.starts_with('[') {
        return None;
    }
    let (raw_host, port_opt) = match authority.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if let Some(p) = port_opt {
        if !is_valid_port(p) {
            return None;
        }
    }
    // Allow at most one trailing FQDN dot (`naver.com.`), reject leading/consecutive dots
    let raw_no_trail = raw_host.strip_suffix('.').unwrap_or(raw_host);
    if !raw_no_trail.contains('.')
        || raw_no_trail.starts_with('.')
        || raw_no_trail.ends_with('.')
        || raw_no_trail.contains("..")
    {
        return None;
    }

    let candidate = format!("https://{trimmed}");
    let parsed = url::Url::parse(&candidate).ok()?;
    let url::Host::Domain(host) = parsed.host()? else {
        return None;
    };
    let norm_host = host.strip_suffix('.').unwrap_or(host);
    let labels: Vec<&str> = norm_host.split('.').collect();
    if labels.len() < 2 || !labels.iter().all(|l| is_valid_dns_label(l)) {
        return None;
    }
    let tld = labels.last()?.to_ascii_lowercase();
    if !crate::tlds::is_known_tld(&tld) {
        return None;
    }

    let has_path_query_hash = trimmed.contains(['/', '?', '#']);
    let has_port = port_opt.is_some();
    let is_bare_file = !has_path_query_hash
        && !has_port
        && labels.len() == 2
        && BARE_FILE_EXT_TLDS.contains(&tld.as_str());
    if is_bare_file {
        return None;
    }

    Some(tld)
}

fn is_local_http_target(input: &str, lower: &str) -> bool {
    if input.contains(char::is_whitespace) {
        return false;
    }
    let auth_lower = split_authority(lower);
    let is_localhost = auth_lower == "localhost"
        || auth_lower
            .strip_prefix("localhost:")
            .is_some_and(is_valid_port);
    if is_localhost
        || looks_like_ipv4_host(input)
        || looks_like_ipv6_host(input)
        || is_valid_single_label_with_port(input)
    {
        return true;
    }
    parse_valid_domain_tld(input).is_some_and(|tld| is_local_domain_tld(&tld))
}

/// Returns true if a trimmed omnibox query looks like a URL/domain rather than a search query.
pub fn looks_like_url(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_lowercase();
    if is_direct_navigable_scheme(trimmed, &lower) || is_windows_drive_path(trimmed) {
        return true;
    }
    if trimmed.contains(char::is_whitespace) || lower.contains("://") {
        return false;
    }
    is_local_http_target(trimmed, &lower) || parse_valid_domain_tld(trimmed).is_some()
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
    if is_direct_navigable_scheme(input, &lower) {
        return to_display_url(input);
    }

    // Windows local file path (e.g. C:\foo\bar #1.html) -> percent-encoded file:/// URL
    if is_windows_drive_path(input) {
        if let Ok(file_url) = url::Url::from_file_path(input) {
            return file_url.to_string();
        }
        return format!("file:///{}", input.replace('\\', "/"));
    }

    // Check if it looks like a hostname / URL (no spaces)
    if !input.contains(char::is_whitespace) {
        if is_local_http_target(input, &lower) {
            return format!("http://{input}");
        }
        if parse_valid_domain_tld(input).is_some() {
            return format!("https://{input}");
        }
    }

    settings.search_url_for(input)
}

pub fn error_page_html(failed_url: &str, error_code: &str, message: &str) -> String {
    let esc_url = html_escape(failed_url);
    let esc_code = html_escape(error_code);
    let esc_msg = html_escape(message);
    let can_retry = url::Url::parse(failed_url)
        .ok()
        .is_some_and(|u| matches!(u.scheme(), "http" | "https"));
    let retry_btn = if can_retry {
        format!(
            r#"<button class="primary" data-url="{esc_url}" onclick="location.href=this.dataset.url">다시 시도</button>"#
        )
    } else {
        String::new()
    };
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
      {retry_btn}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_host_prefix_confusion_blocked() {
        assert!(!is_internal_url("https://cbrowser.example.evil.com/settings"));
        assert!(is_internal_url("https://cbrowser.example/settings"));
        assert!(is_internal_url("CRBROWSER://Settings"));
        assert_eq!(
            to_display_url("https://cbrowser.example.evil.com/a"),
            "https://cbrowser.example.evil.com/a"
        );
        assert_eq!(to_display_url("CRBROWSER://SETTINGS"), "crbrowser://settings");
    }

    #[test]
    fn internal_page_html_escapes_script_breakout() {
        let html = build_internal_page_html(
            "newtab</script><script>alert(1)</script>",
            "tok</script>",
            r#"{"a":"<!--</script>"}"#,
        );
        assert!(!html.contains("alert(1)"));
        assert!(!html.contains("tok</script>"));
        assert!(!html.contains("<!--</script>"));
        assert!(html.contains(r#"window.__CR_ROUTE="newtab""#));
    }

    #[test]
    fn error_page_rejects_javascript_retry() {
        let html = error_page_html("javascript:alert(1)", "TEST", "err");
        assert!(!html.contains("location.href=this.dataset.url"));
        let ok = error_page_html("https://example.com", "TEST", "err");
        assert!(ok.contains("location.href=this.dataset.url"));
    }

    #[test]
    fn math_evaluator_precedence_and_overflow() {
        assert_eq!(eval_math_expression("-2^2").as_deref(), Some("-4"));
        assert_eq!(eval_math_expression("(-2)^2").as_deref(), Some("4"));
        assert_eq!(eval_math_expression("12,800 * 1.1").as_deref(), Some("14,080"));
        let big = eval_math_expression("10^300");
        assert!(big.as_deref().is_some_and(|s| !s.contains("inf")));
    }

    #[test]
    fn omnibox_resolution_edge_cases() {
        let s = Settings::default();
        assert!(!looks_like_url("10.5"));
        assert!(looks_like_url("127.0.0.1:8080"));
        assert!(!looks_like_url("ftp://example.com"));
        let resolved = resolve_omnibox_input("10.5", &s);
        assert!(!resolved.starts_with("http://10.5"));
        let local = resolve_omnibox_input(r"C:\Temp\a #1.html", &s);
        assert!(local.starts_with("file:///C:/Temp/a%20%231.html"));
    }

    #[test]
    fn domain_recognition_false_positives_and_negatives() {
        let s = Settings::default();

        // False positives that MUST be treated as search queries (NOT domains)
        let not_domains = [
            "react/index.html",
            "rust/cargo.toml",
            "foo/bar.txt",
            "search?v=1.0",
            "error#v2.1",
            "csharp#.net",
            "package.json",
            "app.config.json",
            "jquery.min.js",
            "index.html",
            "setup.exe",
            "report.hwp",
            "Cargo.toml",
            "Math.max",
            "React.useState",
            "document.querySelector",
            "System.out.println",
            "Mr.Beast",
            "Dr.Stone",
            "v1.0.beta",
            "archive.zip",
            "video.mov",
            "Main.java",
            "main.py",
            "README.md",
            "user@gmail.com",
            "10.5",
            "1.2.3",
            "12:30",
            "foo:bar",
            ".com",
            ".naver.com",
            "a..b.com",
            "naver.com..",
            "https://",
            "안녕하세요.반갑습니다",
            "hello world",
        ];
        for q in not_domains {
            assert!(!looks_like_url(q), "expected NOT a URL: {q}");
            let res = resolve_omnibox_input(q, &s);
            assert!(
                res.starts_with("https://www.google.com/search?q="),
                "expected search for {q}, got {res}"
            );
        }

        // Real domains & navigable URLs that MUST be recognized as URLs
        let valid_urls = [
            ("naver.com", "https://naver.com"),
            ("www.naver.com", "https://www.naver.com"),
            ("google.co.kr", "https://google.co.kr"),
            ("naver.com.", "https://naver.com."),
            ("claude.ai", "https://claude.ai"),
            ("op.gg", "https://op.gg"),
            ("namu.wiki", "https://namu.wiki"),
            ("arca.live", "https://arca.live"),
            ("github.io", "https://github.io"),
            ("docs.rs", "https://docs.rs"),
            ("bun.sh", "https://bun.sh"),
            ("notion.so", "https://notion.so"),
            ("x.com", "https://x.com"),
            ("t.me", "https://t.me"),
            ("youtu.be/dQw4w9WgXcQ", "https://youtu.be/dQw4w9WgXcQ"),
            ("예시.한국", "https://예시.한국"),
            ("한글.com", "https://한글.com"),
            ("localhost", "http://localhost"),
            ("localhost:3000/api", "http://localhost:3000/api"),
            ("127.0.0.1:8080", "http://127.0.0.1:8080"),
            ("192.168.0.1", "http://192.168.0.1"),
            ("[::1]:3000", "http://[::1]:3000"),
            ("[2001:db8::1]", "http://[2001:db8::1]"),
            ("myserver:8080", "http://myserver:8080"),
            ("nas:5000/ui", "http://nas:5000/ui"),
            ("router.local", "http://router.local"),
            ("app.internal/health", "https://app.internal/health"),
            ("https://naver.com", "https://naver.com"),
            ("HTTPS://NAVER.COM/foo", "HTTPS://NAVER.COM/foo"),
            (
                "https://example.com/search?q=hello world",
                "https://example.com/search?q=hello world",
            ),
            ("crbrowser://settings", "crbrowser://settings"),
            ("archive.zip/download", "https://archive.zip/download"),
            ("www.archive.zip", "https://www.archive.zip"),
            ("example.com.py", "https://example.com.py"),
        ];
        for (input, expected) in valid_urls {
            assert!(looks_like_url(input), "expected URL: {input}");
            assert_eq!(
                resolve_omnibox_input(input, &s),
                expected,
                "wrong resolution for {input}"
            );
        }
        assert!(looks_like_url(r"C:\Temp\a #1.html"));
    }
}
