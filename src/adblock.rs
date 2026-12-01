use std::collections::HashSet;
use std::sync::OnceLock;
use url::Url;

/// Built-in fast ad & tracker domain blocklist (O(1) host suffix lookup)
const BLOCKED_DOMAINS: &[&str] = &[
    // Google Ads & Analytics
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "adservice.google.com",
    "adservice.google.co.kr",
    "pagead2.googlesyndication.com",
    "tpc.googlesyndication.com",
    "fundingchoicesmessages.google.com",
    // Major Ad Networks
    "adnxs.com",
    "adsrvr.org",
    "adform.net",
    "adroll.com",
    "advertising.com",
    "amazon-adsystem.com",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "indexww.com",
    "smartadserver.com",
    "bidswitch.net",
    "sharethrough.com",
    "triplelift.com",
    "33across.com",
    "lijit.com",
    "yieldmo.com",
    "teads.tv",
    "media.net",
    "mgid.com",
    "revcontent.com",
    "zemanta.com",
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "exoclick.com",
    "juicyads.com",
    "trafficjunky.net",
    "adsterra.com",
    "adcash.com",
    "hilltopads.net",
    "onclickalgo.com",
    "monetag.com",
    // Korean Ad Networks
    "ad.daum.net",
    "t1.daumcdn.net/adfit",
    "adfit.kakao.com",
    "siape.veta.naver.com",
    "nv.veta.naver.com",
    "g.tivan.naver.com",
    "adcr.naver.com",
    "ad.naver.com",
    "ads-partners.coupang.com",
    "ads.coupang.com",
    "mobon.net",
    "enliple.com",
    "dable.io",
    "ad.dable.io",
    "realclick.co.kr",
    "adpick.co.kr",
    "acecounter.com",
    "widerplanet.com",
    "cauly.co.kr",
    "admixer.co.kr",
    "tnkfactory.com",
    "buzzvil.com",
    "igaworks.com",
    "adbrix.io",
    // Trackers & Telemetry
    "scorecardresearch.com",
    "quantserve.com",
    "hotjar.com",
    "hotjar.io",
    "fullstory.com",
    "mouseflow.com",
    "crazyegg.com",
    "mixpanel.com",
    "amplitude.com",
    "segment.io",
    "segment.com",
    "branch.io",
    "appsflyer.com",
    "adjust.com",
    "kochava.com",
    "onesignal.com",
    "clarity.ms",
    "bat.bing.com",
    "ads.linkedin.com",
    "px.ads.linkedin.com",
    "ads-twitter.com",
    "static.ads-twitter.com",
    "analytics.twitter.com",
    "ads.tiktok.com",
    "analytics.tiktok.com",
    "an.facebook.com",
    "pixel.facebook.com",
    "connect.facebook.net",
    "tr.snapchat.com",
    "sc-static.net",
    "ads.pinterest.com",
    "ct.pinterest.com",
    "ads.yahoo.com",
    "analytics.yahoo.com",
    "gemini.yahoo.com",
    "krxd.net",
    "bluekai.com",
    "demdex.net",
    "omtrdc.net",
    "2o7.net",
    "everesttech.net",
    "rlcdn.com",
    "tapad.com",
    "liadm.com",
    "id5-sync.com",
    "agkn.com",
    "crwdcntrl.net",
    "exelator.com",
    "eyeota.net",
    "mathtag.com",
    "turn.com",
    "rfihub.com",
    "serving-sys.com",
    "flashtalking.com",
    "innovid.com",
    "moatads.com",
    "doubleverify.com",
    "adsafeprotected.com",
    "integralads.com",
    "chartbeat.com",
    "chartbeat.net",
    "parsely.com",
    "newrelic.com",
    "bam.nr-data.net",
    "sentry-cdn.com",
];

const BLOCKED_URL_FRAGMENTS: &[&str] = &[
    "/pagead/",
    "/ads/ga-audiences",
    "/adserver/",
    "/adsystem/",
    "/doubleclick/",
    "/googlesyndication/",
    "/adfit/",
    "/banner_ad",
    "/popunder",
    "googlesyndication.com/pagead",
    "youtube.com/api/stats/ads",
    "youtube.com/pagead/",
    "youtube.com/ptracking",
    "doubleclick.net/pagead",
];

fn domain_set() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| {
        BLOCKED_DOMAINS
            .iter()
            .filter(|d| !d.contains('/'))
            .copied()
            .collect()
    })
}

pub fn extract_host(raw_url: &str) -> Option<String> {
    Url::parse(raw_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_lowercase()))
}

pub fn is_host_whitelisted(host: &str, whitelist: &[String]) -> bool {
    let h = host.to_lowercase();
    whitelist.iter().any(|w| {
        let wl = w.to_lowercase();
        h == wl || h.ends_with(&format!(".{wl}"))
    })
}

/// Returns true if the request URL should be blocked by the ad/tracker blocker.
pub fn should_block(request_url: &str, page_host: Option<&str>, whitelist: &[String]) -> bool {
    // Never block internal pages or data URLs
    if request_url.starts_with("https://cbrowser.example")
        || request_url.starts_with("crbrowser://")
        || request_url.starts_with("cbrowser://")
        || request_url.starts_with("data:")
        || request_url.starts_with("blob:")
        || request_url.starts_with("about:")
    {
        return false;
    }

    if let Some(ph) = page_host {
        if is_host_whitelisted(ph, whitelist) {
            return false;
        }
    }

    let parsed = match Url::parse(request_url) {
        Ok(u) => u,
        Err(_) => return false,
    };

    let host = match parsed.host_str() {
        Some(h) => h.to_lowercase(),
        None => return false,
    };

    // Never block the main site's own exact root host unless explicitly an ad path
    let set = domain_set();
    let mut check = host.as_str();
    loop {
        if set.contains(check) {
            return true;
        }
        match check.find('.') {
            Some(dot) => check = &check[dot + 1..],
            None => break,
        }
    }

    let lower_url = request_url.to_lowercase();
    for frag in BLOCKED_URL_FRAGMENTS {
        if lower_url.contains(frag) {
            return true;
        }
    }

    false
}

/// Lightweight cosmetic ad-hiding script injected when Adblock is enabled for a site.
pub const COSMETIC_ADBLOCK_SCRIPT: &str = r#"
(function() {
  if (window.__cbrowserAdblockApplied) return;
  window.__cbrowserAdblockApplied = true;
  const css = `
    ins.adsbygoogle,
    iframe[src*="doubleclick.net"],
    iframe[src*="googlesyndication.com"],
    iframe[src*="adfit.kakao.com"],
    iframe[src*="veta.naver.com"],
    div[id^="google_ads_iframe"],
    div[data-google-query-id],
    .adsbygoogle,
    .adfit_ad_container,
    #player-ads,
    ytd-ad-slot-renderer,
    ytd-banner-promo-renderer,
    ytd-promoted-sparkles-web-renderer,
    .ytp-ad-overlay-container,
    .ytp-ad-message-container {
      display: none !important;
      visibility: hidden !important;
      height: 0 !important;
      min-height: 0 !important;
    }
  `;
  const style = document.createElement('style');
  style.id = '__cbrowser_adblock_css';
  style.textContent = css;
  (document.head || document.documentElement).appendChild(style);
})();
"#;
