use crate::storage::Settings;

pub const INTERNAL_HOST: &str = "https://cbrowser.example";

pub const CHROME_HTML: &str = include_str!("../assets/chrome.html");
pub const POPUP_HTML: &str = include_str!("../assets/popup.html");
pub const PAGES_HTML: &str = include_str!("../assets/pages.html");

pub fn to_webview_url(display_url: &str) -> String {
    let trimmed = display_url.trim();
    if let Some(rest) = trimmed
        .strip_prefix("crbrowser://")
        .or_else(|| trimmed.strip_prefix("cbrowser://"))
    {
        let route = rest.trim_matches('/');
        let route = if route.is_empty() { "newtab" } else { route };
        let ver = crate::updater::APP_VERSION;
        return format!("{INTERNAL_HOST}/app.html?v={ver}#{route}");
    }
    trimmed.to_string()
}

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
        "settings" => "설정",
        "changelog" => "업데이트 로그",
        _ => "CrBrowser",
    })
}

/// Convert omnibox user input into a navigable URL (display format).
pub fn resolve_omnibox_input(raw: &str, settings: &Settings) -> String {
    let input = raw.trim();
    if input.is_empty() {
        return "crbrowser://newtab".to_string();
    }

    // Direct known schemes
    let lower = input.to_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("crbrowser://")
        || lower.starts_with("cbrowser://")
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
        if input.contains('.') {
            let candidate = format!("https://{input}");
            if let Ok(parsed) = url::Url::parse(&candidate) {
                if let Some(host) = parsed.host_str() {
                    if let Some(tld) = host.rsplit('.').next() {
                        if tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()) {
                            return candidate;
                        }
                    }
                }
            }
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
      <button class="primary" onclick="location.href='{esc_url}'">다시 시도</button>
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
