use std::collections::HashSet;
use std::sync::OnceLock;
use url::Url;

/// Comprehensive built-in ad, tracker, telemetry & error-reporter domain blocklist.
/// Matched by exact host or subdomain suffix (e.g. `doubleclick.net` matches `ad.doubleclick.net`).
pub const BLOCKED_DOMAINS: &[&str] = &[
    // Google Ads, Analytics, Tag Manager & Firebase Telemetry
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "analytics.google.com",
    "googleanalytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "adservice.google.com",
    "adservice.google.co.kr",
    "fundingchoicesmessages.google.com",
    "app-measurement.com",
    "firebase-settings.crashlytics.com",
    "crashlytics.com",
    "2mdn.net",
    "admeld.com",
    "admob.com",
    "urchin.com",
    "invitemedia.com",
    "ads.youtube.com",
    // Amazon Ads & Analytics
    "amazon-adsystem.com",
    "assoc-amazon.com",
    "adtago.s3.amazonaws.com",
    "analyticsengine.s3.amazonaws.com",
    "analytics.s3.amazonaws.com",
    "advice-ads.s3.amazonaws.com",
    "fls-na.amazon.com",
    "fls-eu.amazon.com",
    // Yahoo / Verizon / AOL
    "ads.yahoo.com",
    "analytics.yahoo.com",
    "geo.yahoo.com",
    "udc.yahoo.com",
    "udcm.yahoo.com",
    "analytics.query.yahoo.com",
    "partnerads.ysm.yahoo.com",
    "log.fc.yahoo.com",
    "gemini.yahoo.com",
    "adtech.yahooinc.com",
    "adserver.yahoo.com",
    "advertising.com",
    "adtech.de",
    "adtechus.com",
    // Yandex Ads & Metrika
    "mc.yandex.ru",
    "an.yandex.ru",
    "adfox.yandex.ru",
    "appmetrica.yandex.ru",
    "extmaps-api.yandex.net",
    "adfstat.yandex.ru",
    "metrika.yandex.ru",
    "offerwall.yandex.net",
    "adstat.yandex.ru",
    "bs.yandex.ru",
    "yabs.yandex.ru",
    "banners.adfox.ru",
    // Unity, Mobile Ad SDKs & Attribution
    "unityads.unity3d.com",
    "adcolony.com",
    "applovin.com",
    "ironsrc.com",
    "chartboost.com",
    "vungle.com",
    "inmobi.com",
    "tapjoy.com",
    "mopub.com",
    "fyber.com",
    "startappservice.com",
    "liftoff.io",
    "moloco.com",
    "pangle-global.com",
    "branch.io",
    "appsflyer.com",
    "adjust.com",
    "kochava.com",
    "onesignal.com",
    "singular.net",
    "tenjin.io",
    // Social Trackers (Meta, X/Twitter, TikTok, LinkedIn, Pinterest, Reddit, Snapchat)
    "an.facebook.com",
    "pixel.facebook.com",
    "connect.facebook.net",
    "analytics.facebook.com",
    "ads-twitter.com",
    "analytics.twitter.com",
    "ads-api.twitter.com",
    "advertising.twitter.com",
    "ads.tiktok.com",
    "analytics.tiktok.com",
    "ads-sg.tiktok.com",
    "analytics-sg.tiktok.com",
    "business-api.tiktok.com",
    "ads-api.tiktok.com",
    "log-va.tiktokv.com",
    "log.byteoversea.com",
    "mon.byteoversea.com",
    "ads.linkedin.com",
    "px.ads.linkedin.com",
    "analytics.pointdrive.linkedin.com",
    "snap.licdn.com",
    "ads.pinterest.com",
    "log.pinterest.com",
    "analytics.pinterest.com",
    "trk.pinterest.com",
    "ct.pinterest.com",
    "events.reddit.com",
    "events.redditmedia.com",
    "ads.reddit.com",
    "alb.reddit.com",
    "tr.snapchat.com",
    "sc-static.net",
    "tr6.snapchat.com",
    // Analytics, Session Replay, Error Trackers & Microsoft Telemetry
    "hotjar.com",
    "hotjar.io",
    "mouseflow.com",
    "freshmarketer.com",
    "luckyorange.com",
    "luckyorange.net",
    "stats.wp.com",
    "pixel.wp.com",
    "sentry.io",
    "sentry-cdn.com",
    "getsentry.com",
    "bugsnag.com",
    "mixpanel.com",
    "amplitude.com",
    "segment.io",
    "segment.com",
    "fullstory.com",
    "crazyegg.com",
    "heapanalytics.com",
    "kissmetrics.com",
    "optimizely.com",
    "logrocket.com",
    "logr-ingest.com",
    "datadoghq.com",
    "newrelic.com",
    "nr-data.net",
    "scorecardresearch.com",
    "quantserve.com",
    "quantcount.com",
    "chartbeat.com",
    "chartbeat.net",
    "parsely.com",
    "clarity.ms",
    "bat.bing.com",
    "events.data.microsoft.com",
    "vortex.data.microsoft.com",
    "telemetry.microsoft.com",
    "browser.events.data.msn.com",
    "watson.telemetry.microsoft.com",
    "braze.com",
    "clevertap.com",
    "leanplum.com",
    "mparticle.com",
    "tealiumiq.com",
    "tiqcdn.com",
    "ensighten.com",
    "pendo.io",
    "posthog.com",
    "matomo.cloud",
    "omtrdc.net",
    "2o7.net",
    "demdex.net",
    "everesttech.net",
    "imrworldwide.com",
    "comscore.com",
    "clicktale.net",
    "contentsquare.net",
    "inspectlet.com",
    "smartlook.com",
    "vwo.com",
    "visualwebsiteoptimizer.com",
    "abtasty.com",
    "track.hubspot.com",
    "js.hs-analytics.net",
    "js.hsadspixel.net",
    "munchkin.marketo.net",
    "pi.pardot.com",
    "getclicky.com",
    "go-mpulse.net",
    "dynatrace.com",
    // OEM Telemetry (Samsung, Apple, Xiaomi, Huawei, Oppo, Realme, OnePlus, LG, Roku)
    "samsungcloudsolution.com",
    "samsungcloudsolution.net",
    "samsungads.com",
    "smetrics.samsung.com",
    "nmetrics.samsung.com",
    "analytics-api.samsunghealthcn.com",
    "ad.samsungadhub.com",
    "samsungqbe.com",
    "metrics.icloud.com",
    "metrics.mzstatic.com",
    "api-adservices.apple.com",
    "books-analytics-events.apple.com",
    "weather-analytics-events.apple.com",
    "notes-analytics-events.apple.com",
    "iadsdk.apple.com",
    "iad.apple.com",
    "data.mistat.xiaomi.com",
    "data.mistat.india.xiaomi.com",
    "data.mistat.rus.xiaomi.com",
    "sdkconfig.ad.xiaomi.com",
    "sdkconfig.ad.intl.xiaomi.com",
    "tracking.rus.miui.com",
    "ad.xiaomi.com",
    "api.ad.xiaomi.com",
    "globalapi.ad.xiaomi.com",
    "metrics.data.hicloud.com",
    "metrics2.data.hicloud.com",
    "grs.hicloud.com",
    "logservice.hicloud.com",
    "logservice1.hicloud.com",
    "logbak.hicloud.com",
    "adx.hicloud.com",
    "adsfs.oppomobile.com",
    "adx.ads.oppomobile.com",
    "ck.ads.oppomobile.com",
    "data.ads.oppomobile.com",
    "iot-eu-logser.realme.com",
    "iot-logser.realme.com",
    "bdapi-ads.realmemobile.com",
    "bdapi-in-ads.realmemobile.com",
    "click.oneplus.cn",
    "open.oneplus.net",
    "ad.lgappstv.com",
    "logs.roku.com",
    "display.ravm.tv",
    // Global Ad Networks, Exchanges, DSP/SSP, Native & Popups
    "adnxs.com",
    "adsrvr.org",
    "adform.net",
    "adroll.com",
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
    "3lift.com",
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
    "krxd.net",
    "bluekai.com",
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
    "fastclick.net",
    "360yield.com",
    "adserverplus.com",
    "adblade.com",
    "adbutler.com",
    "adition.com",
    "adkernel.com",
    "adlightning.com",
    "admantx.com",
    "admixer.net",
    "adnium.com",
    "adotmob.com",
    "adpushup.com",
    "adrecover.com",
    "adskeeper.com",
    "adskeeper.co.uk",
    "adsniper.ru",
    "adspruce.com",
    "adswizz.com",
    "adsymptotic.com",
    "adtarget.me",
    "adthrive.com",
    "adtrue.com",
    "adzerk.net",
    "affec.tv",
    "amobee.com",
    "bidr.io",
    "bidvertiser.com",
    "buysellads.com",
    "carbonads.com",
    "carbonads.net",
    "chitika.net",
    "clickadu.com",
    "clickagy.com",
    "connatix.com",
    "contextweb.com",
    "conversantmedia.com",
    "dotomi.com",
    "emxdgt.com",
    "ezoic.net",
    "gumgum.com",
    "infolinks.com",
    "kargo.com",
    "lkqd.net",
    "mediavine.com",
    "mookie1.com",
    "nativo.com",
    "nend.net",
    "onetag-sys.com",
    "playwire.com",
    "primis.tech",
    "richaudience.com",
    "rhythmone.com",
    "rtbhouse.com",
    "seedtag.com",
    "simpli.fi",
    "skimresources.com",
    "smartclip.net",
    "sonobi.com",
    "spotxchange.com",
    "springserve.com",
    "stickyadstv.com",
    "undertone.com",
    "vidazoo.com",
    "vidoomy.com",
    "yieldlab.net",
    "zedo.com",
    "admaven.com",
    "trafficstars.com",
    "ero-advertising.com",
    "plugrush.com",
    "tsyndicate.com",
    "realsrv.com",
    "a-ads.com",
    "coinzilla.com",
    "cointraffic.io",
    "btloader.com",
    "permutive.com",
    "prebid.org",
    "confiant-integrations.net",
    "geoedge.be",
    "ad-delivery.net",
    "adsninja.ca",
    "adswerve.com",
    "adyoulike.com",
    "aniview.com",
    "anyclip.com",
    "audigent.com",
    "awstrack.me",
    "bannerflow.com",
    "bkrtx.com",
    "bounceexchange.com",
    "bouncex.net",
    "bttrack.com",
    "c1exchange.com",
    "deepintent.com",
    "districtm.io",
    "dotmetrics.net",
    "dpclk.com",
    "dtscout.com",
    "eskimi.com",
    "fwmrm.net",
    "gmossp-sp.jp",
    "i-mobile.co.jp",
    "im-apps.net",
    "microad.jp",
    "microad.net",
    "ladsp.com",
    "socdm.com",
    "geniee.jp",
    "genieesspv.jp",
    "fluct.jp",
    "adingo.jp",
    "ad-stir.com",
    "yads.c.yimg.jp",
    "yads.yahoo.co.jp",
    // Korean Ad Networks & Trackers
    "ad.daum.net",
    "display.ad.daum.net",
    "adfit.kakao.com",
    "track.tiara.kakao.com",
    "stat.tiara.kakao.com",
    "tiara.kakao.com",
    "siape.veta.naver.com",
    "nv.veta.naver.com",
    "g.tivan.naver.com",
    "adcr.naver.com",
    "ad.naver.com",
    "ntm.pstatic.net",
    "lcs.naver.com",
    "nlog.naver.com",
    "ads-partners.coupang.com",
    "ads.coupang.com",
    "ljc.coupang.com",
    "mobon.net",
    "enliple.com",
    "dable.io",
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
    "logger.co.kr",
    "smartlog.co.kr",
    "nasmedia.co.kr",
    "mezzomedia.co.kr",
    "targetview.co.kr",
    "adpopcorn.com",
    "acrosspf.com",
    "adtive.co.kr",
    "ad4989.co.kr",
    "keywordsconnect.com",
    "interworksmedia.co.kr",
    "manplus.co.kr",
    "recopick.com",
    "nsmartad.com",
    "adbay.co.kr",
    "admaru.com",
    "adpies.com",
    "tappx.com",
    "exelbid.com",
];

pub const BLOCKED_URL_FRAGMENTS: &[&str] = &[
    "/pagead/",
    "/ads/ga-audiences",
    "/adserver/",
    "/adsystem/",
    "/doubleclick/",
    "/googlesyndication/",
    "/adfit/",
    "t1.daumcdn.net/adfit",
    "ssl.pstatic.net/tveta",
    "/banner_ad",
    "/ad_banner",
    "/ad-banner",
    "/popunder",
    "/ads.js",
    "/pagead.js",
    "/advertising.js",
    "/adframe.js",
    "/adsbygoogle.js",
    "/show_ads.js",
    "/prebid.js",
    "/fbevents.js",
    "/adscript",
    "/ads-banner",
    "googlesyndication.com/pagead",
    "youtube.com/api/stats/ads",
    "youtube.com/pagead/",
    "youtube.com/ptracking",
    "doubleclick.net/pagead",
];

fn domain_set() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| BLOCKED_DOMAINS.iter().copied().collect())
}

/// Precomputed wide-string JSON payload for Chromium CDP `Network.setBlockedURLs`.
/// Native CDP blocking aborts matching requests with `net::ERR_BLOCKED_BY_CLIENT`
/// so `fetch(..., { mode: 'no-cors' })`, `<script>`, `<img>`, `XHR`, and `sendBeacon`
/// are all genuinely blocked at the network layer.
pub fn cdp_blocked_urls_json_wide() -> &'static [u16] {
    static PAYLOAD: OnceLock<Vec<u16>> = OnceLock::new();
    PAYLOAD.get_or_init(|| {
        let mut urls: Vec<String> = Vec::with_capacity(
            BLOCKED_DOMAINS.len() * 2 + BLOCKED_URL_FRAGMENTS.len(),
        );
        for d in BLOCKED_DOMAINS {
            urls.push(format!("*://{d}/*"));
            urls.push(format!("*://*.{d}/*"));
        }
        for frag in BLOCKED_URL_FRAGMENTS {
            urls.push(format!("*{frag}*"));
        }
        let json = serde_json::json!({ "urls": urls }).to_string();
        json.encode_utf16().chain(std::iter::once(0)).collect()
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

/// Cosmetic ad-hiding script injected at document_start & DOMContentLoaded when Adblock is enabled.
pub const COSMETIC_ADBLOCK_SCRIPT: &str = r#"
(function() {
  if (document.getElementById('__cbrowser_adblock_css')) return;
  const css = `
    ins.adsbygoogle,
    iframe[src*="doubleclick.net"],
    iframe[src*="googlesyndication.com"],
    iframe[src*="adfit.kakao.com"],
    iframe[src*="veta.naver.com"],
    iframe[src*="criteo."],
    iframe[src*="taboola."],
    iframe[src*="outbrain."],
    iframe[src*="dable.io"],
    iframe[src*="mobon.net"],
    div[id^="google_ads_iframe"],
    div[id^="div-gpt-ad"],
    div[data-google-query-id],
    .adsbygoogle,
    .adsbox,
    .ad-banner,
    .ad_banner,
    .banner_ad,
    .adfit_ad_container,
    .kakao_ad_area,
    #player-ads,
    ytd-ad-slot-renderer,
    ytd-banner-promo-renderer,
    ytd-promoted-sparkles-web-renderer,
    ytd-display-ad-renderer,
    ytd-in-feed-ad-layout-renderer,
    .ytp-ad-overlay-container,
    .ytp-ad-message-container {
      display: none !important;
      visibility: hidden !important;
      height: 0 !important;
      min-height: 0 !important;
    }
  `;
  const inject = () => {
    if (document.getElementById('__cbrowser_adblock_css')) return;
    const style = document.createElement('style');
    style.id = '__cbrowser_adblock_css';
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  };
  if (document.documentElement) inject();
  else document.addEventListener('DOMContentLoaded', inject, { once: true });
})();
"#;
