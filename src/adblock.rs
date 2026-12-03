use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use url::Url;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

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
    "adex.ednplus.com",
    "ad.aceplanet.co.kr",
    "targetinggates.com",
    "tenping.kr",
    "linkprice.com",
    "ad.mediacategory.com",
    "mobwith.co.kr",
    "adn.inven.co.kr",
    "ad.ruliweb.com",
    "addc.dcinside.com",
    "ad.dcinside.com",
    "ad.fmkorea.com",
    "ad.clien.net",
    "ad.ppomppu.co.kr",
    "ad.etoland.co.kr",
    "ad.about.co.kr",
    "ads.priel.co.kr",
    "ad.chosun.com",
    "ad.joins.com",
    "ad.donga.com",
    "ad.hani.co.kr",
    "ad.khan.co.kr",
    "ad.mk.co.kr",
    "ad.hankyung.com",
    "ad.yna.co.kr",
    "ad.sbs.co.kr",
    "ad.mbc.co.kr",
    "ad.kbs.co.kr",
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
    "t1.daumcdn.net/kas",
    "ssl.pstatic.net/tveta",
    "ssl.pstatic.net/melona/libs/gfp",
    "ssl.pstatic.net/adimg",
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

/// Exact root domains that external filter lists are never allowed to block wholesale.
/// (Subdomains like `ad.naver.com` or `veta.naver.com` can still be blocked.)
const PROTECTED_ROOT_DOMAINS: &[&str] = &[
    "google.com",
    "google.co.kr",
    "gstatic.com",
    "googleapis.com",
    "recaptcha.net",
    "youtube.com",
    "youtu.be",
    "googlevideo.com",
    "ytimg.com",
    "naver.com",
    "pstatic.net",
    "daum.net",
    "daumcdn.net",
    "kakao.com",
    "kakaocdn.net",
    "github.com",
    "githubusercontent.com",
    "cloudflare.com",
    "microsoft.com",
    "live.com",
    "apple.com",
    "icloud.com",
    "amazon.com",
    "wikipedia.org",
    "namu.wiki",
    "dcinside.com",
    "fmkorea.com",
    "ruliweb.com",
    "clien.net",
    "inven.co.kr",
    "ppomppu.co.kr",
    "tistory.com",
    "coupang.com",
    "localhost",
];

/// Built-in site-specific cosmetic CSS rules for major Korean & global sites (works offline immediately).
const BUILTIN_SITE_COSMETIC: &[(&str, &[&str])] = &[
    (
        "naver.com",
        &[
            "#veta_top",
            "#ad_timeboard",
            "div[id^=\"veta_\"]",
            "div[id^=\"glad_\"]",
            "iframe[src*=\"veta.naver\"]",
            "iframe[src*=\"ad.naver\"]",
            ".ad_area",
            ".ad_wrap",
            ".nb_ad",
            ".power_link",
            ".ad_section",
            "[data-ad-area]",
            "#right_ad",
        ],
    ),
    (
        "daum.net",
        &[
            "ins.kakao_ad_area",
            ".kakao_ad_area",
            ".adfit_ad_container",
            ".revenue_unit_wrap",
            ".box_ad",
            ".ad_box",
            "#kakaoAd",
            "iframe[src*=\"adfit.kakao\"]",
            "iframe[src*=\"t1.daumcdn.net/kas\"]",
        ],
    ),
    (
        "tistory.com",
        &[
            "ins.kakao_ad_area",
            ".kakao_ad_area",
            ".revenue_unit_wrap",
            ".adfit_ad_container",
            ".google-auto-placed",
            "iframe[src*=\"adfit.kakao\"]",
            "iframe[src*=\"t1.daumcdn.net/kas\"]",
        ],
    ),
    (
        "dcinside.com",
        &[
            ".ad_bottom_list",
            "#ad_top",
            ".right_banner",
            ".left_wing_banner",
            "iframe[src*=\"addc.\"]",
            ".gall_list_ad",
            ".powerlink_box",
            ".ad_box",
            ".banner_box",
        ],
    ),
    (
        "namu.wiki",
        &[
            "ins.adsbygoogle",
            ".powerlink",
            "iframe[src*=\"doubleclick\"]",
            "iframe[src*=\"googlesyndication\"]",
            "div[data-google-query-id]",
        ],
    ),
    (
        "fmkorea.com",
        &[
            ".ad_banner",
            ".banner_ad",
            ".wing_ad",
            ".side_ad",
            ".powerlink",
            "#ad_banner",
            "iframe[src*=\"doubleclick\"]",
        ],
    ),
    (
        "ruliweb.com",
        &[
            ".ad_banner",
            ".banner_ad",
            ".ad_wrap",
            ".wing_ad",
            ".powerlink",
            "iframe[src*=\"ad.ruliweb\"]",
        ],
    ),
    (
        "clien.net",
        &[
            ".ad_banner",
            ".banner_ad",
            ".ad_wrap",
            ".side_ad",
            "iframe[src*=\"ad.clien\"]",
        ],
    ),
    (
        "inven.co.kr",
        &[
            ".ad_banner",
            ".banner_ad",
            ".ad_wrap",
            ".wing_ad",
            "iframe[src*=\"adn.inven\"]",
        ],
    ),
    (
        "ppomppu.co.kr",
        &[
            ".ad_banner",
            ".banner_ad",
            ".ad_wrap",
            ".powerlink",
            "iframe[src*=\"ad.ppomppu\"]",
        ],
    ),
    (
        "youtube.com",
        &[
            "#player-ads",
            "#masthead-ad",
            "ytd-ad-slot-renderer",
            "ytd-banner-promo-renderer",
            "ytd-promoted-sparkles-web-renderer",
            "ytd-display-ad-renderer",
            "ytd-in-feed-ad-layout-renderer",
            "ytd-action-companion-ad-renderer",
            "ytd-companion-slot-renderer",
            "ytd-promoted-video-renderer",
            "ytd-statement-banner-renderer",
            "ytd-primetime-promo-renderer",
            ".ytp-ad-overlay-container",
            ".ytp-ad-message-container",
            "ytd-enforcement-message-view-model",
            "tp-yt-paper-dialog:has(ytd-enforcement-message-view-model)",
        ],
    ),
];

/// Global baseline cosmetic selectors applied on all external pages.
const GLOBAL_COSMETIC_SELECTORS: &[&str] = &[
    "ins.adsbygoogle",
    "iframe[src*=\"doubleclick.net\"]",
    "iframe[src*=\"googlesyndication.com\"]",
    "iframe[src*=\"adfit.kakao.com\"]",
    "iframe[src*=\"veta.naver.com\"]",
    "iframe[src*=\"criteo.\"]",
    "iframe[src*=\"taboola.\"]",
    "iframe[src*=\"outbrain.\"]",
    "iframe[src*=\"dable.io\"]",
    "iframe[src*=\"mobon.net\"]",
    "div[id^=\"google_ads_iframe\"]",
    "div[id^=\"div-gpt-ad\"]",
    "div[data-google-query-id]",
    ".adsbygoogle",
    ".adsbox",
    ".ad-banner",
    ".ad_banner",
    ".banner_ad",
    ".adfit_ad_container",
    ".kakao_ad_area",
    "#player-ads",
    "ytd-ad-slot-renderer",
    "ytd-banner-promo-renderer",
    "ytd-promoted-sparkles-web-renderer",
    "ytd-display-ad-renderer",
    "ytd-in-feed-ad-layout-renderer",
    ".ytp-ad-overlay-container",
    ".ytp-ad-message-container",
];

const MAX_CDP_DOMAINS: usize = 2_800;

#[derive(Debug, Clone, Default, Serialize)]
pub struct AdblockStats {
    pub network_domains: usize,
    pub cdp_patterns: usize,
    pub cosmetic_hosts: usize,
    pub cosmetic_rules: usize,
    pub list_kr_rules: usize,
    pub peter_lowe_rules: usize,
}

#[derive(Debug)]
pub struct AdblockUpdateOutcome {
    pub ok: bool,
    pub message: String,
    pub updated_ms: u64,
}

struct AdblockEngine {
    cdp_payload_wide: Vec<u16>,
    cosmetic_by_host: HashMap<String, Vec<String>>,
    stats: AdblockStats,
}

impl AdblockEngine {
    fn build(
        cache_dir: Option<&Path>,
        custom_domains: &[String],
        allowed_domains: &[String],
    ) -> Self {
        let mut exceptions: HashSet<String> = HashSet::new();
        for d in allowed_domains {
            let norm = normalize_domain(d);
            if !norm.is_empty() {
                exceptions.insert(norm);
            }
        }

        let mut list_kr_domains: Vec<String> = Vec::new();
        let mut peter_lowe_domains: Vec<String> = Vec::new();
        let mut cosmetic_by_host: HashMap<String, Vec<String>> = HashMap::new();
        let mut cosmetic_exceptions: HashMap<String, HashSet<String>> = HashMap::new();

        // Seed built-in Korean & global site cosmetic rules first
        for (host, sels) in BUILTIN_SITE_COSMETIC {
            let entry = cosmetic_by_host.entry((*host).to_string()).or_default();
            for s in *sels {
                entry.push((*s).to_string());
            }
        }

        let mut list_kr_rules = 0usize;
        let mut peter_lowe_rules = 0usize;

        if let Some(dir) = cache_dir {
            if let Ok(text) = fs::read_to_string(dir.join("list_kr.txt")) {
                let parsed = parse_abp_filter_list(&text);
                list_kr_rules = parsed.network_domains.len() + parsed.cosmetic_rule_count;
                for ex in parsed.exceptions {
                    exceptions.insert(ex);
                }
                list_kr_domains = parsed.network_domains;
                for (h, sels) in parsed.cosmetic_by_host {
                    cosmetic_by_host.entry(h).or_default().extend(sels);
                }
                for (h, exs) in parsed.cosmetic_exceptions {
                    cosmetic_exceptions.entry(h).or_default().extend(exs);
                }
            }
            if let Ok(text) = fs::read_to_string(dir.join("peter_lowe.txt")) {
                let parsed = parse_abp_filter_list(&text);
                peter_lowe_rules = parsed.network_domains.len();
                for ex in parsed.exceptions {
                    exceptions.insert(ex);
                }
                peter_lowe_domains = parsed.network_domains;
            }
        }

        // Apply cosmetic exceptions & deduplicate per host (capped at 180 selectors/host)
        let mut total_cosmetic_rules = GLOBAL_COSMETIC_SELECTORS.len();
        for (host, sels) in &mut cosmetic_by_host {
            let ex_set = cosmetic_exceptions.get(host);
            let mut seen = HashSet::new();
            sels.retain(|s| {
                if let Some(ex) = ex_set {
                    if ex.contains(s) {
                        return false;
                    }
                }
                seen.insert(s.clone())
            });
            if sels.len() > 180 {
                sels.truncate(180);
            }
            total_cosmetic_rules += sels.len();
        }

        // Assemble prioritized network domain blocklist (user -> built-in -> List-KR -> Peter Lowe)
        let mut ordered_domains: Vec<String> = Vec::with_capacity(MAX_CDP_DOMAINS);
        let mut seen_domains: HashSet<String> = HashSet::new();

        let mut push_domain = |raw: &str, allow_protected: bool| {
            if ordered_domains.len() >= MAX_CDP_DOMAINS {
                return;
            }
            let d = normalize_domain(raw);
            if d.is_empty() || !d.contains('.') {
                return;
            }
            if !allow_protected && is_protected_root(&d) {
                return;
            }
            if is_domain_allowed(&d, &exceptions) {
                return;
            }
            if seen_domains.insert(d.clone()) {
                ordered_domains.push(d);
            }
        };

        for d in custom_domains {
            push_domain(d, true);
        }
        for d in BLOCKED_DOMAINS {
            push_domain(d, false);
        }
        for d in &list_kr_domains {
            push_domain(d, false);
        }
        for d in &peter_lowe_domains {
            push_domain(d, false);
        }

        // Build compact, exact CDP Network.setBlockedURLs pattern list
        let mut urls: Vec<String> =
            Vec::with_capacity(ordered_domains.len() * 2 + BLOCKED_URL_FRAGMENTS.len());
        for d in &ordered_domains {
            urls.push(format!("*://{d}/*"));
            // Only add wildcard subdomain pattern for 2-label domains (e.g. doubleclick.net)
            // or key multi-label ad roots; deep subdomains like ads.foo.bar.com only need exact host.
            let dot_count = d.bytes().filter(|&b| b == b'.').count();
            if dot_count <= 2 {
                urls.push(format!("*://*.{d}/*"));
            }
        }
        for frag in BLOCKED_URL_FRAGMENTS {
            urls.push(format!("*{frag}*"));
        }

        let cdp_patterns = urls.len();
        let json = serde_json::json!({ "urls": urls }).to_string();
        let cdp_payload_wide: Vec<u16> = json.encode_utf16().chain(std::iter::once(0)).collect();

        let stats = AdblockStats {
            network_domains: ordered_domains.len(),
            cdp_patterns,
            cosmetic_hosts: cosmetic_by_host.len(),
            cosmetic_rules: total_cosmetic_rules,
            list_kr_rules,
            peter_lowe_rules,
        };

        Self {
            cdp_payload_wide,
            cosmetic_by_host,
            stats,
        }
    }
}

static ENGINE: OnceLock<RwLock<AdblockEngine>> = OnceLock::new();

fn engine_lock() -> &'static RwLock<AdblockEngine> {
    ENGINE.get_or_init(|| RwLock::new(AdblockEngine::build(None, &[], &[])))
}

/// Initializes or rebuilds the global adblock engine from cached filter lists and user rules.
pub fn reload_engine(
    cache_dir: &Path,
    custom_domains: &[String],
    allowed_domains: &[String],
) -> AdblockStats {
    let built = AdblockEngine::build(Some(cache_dir), custom_domains, allowed_domains);
    let stats = built.stats.clone();
    if let Ok(mut guard) = engine_lock().write() {
        *guard = built;
    }
    stats
}

pub fn engine_stats() -> AdblockStats {
    engine_lock()
        .read()
        .map(|g| g.stats.clone())
        .unwrap_or_default()
}

/// Returns the wide-string JSON payload for Chromium CDP `Network.setBlockedURLs`.
pub fn cdp_blocked_urls_json_wide() -> Vec<u16> {
    engine_lock()
        .read()
        .map(|g| g.cdp_payload_wide.clone())
        .unwrap_or_else(|_| {
            r#"{"urls":[]}"#
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect()
        })
}

fn is_protected_root(domain: &str) -> bool {
    PROTECTED_ROOT_DOMAINS
        .iter()
        .any(|&p| domain == p || domain == format!("www.{p}"))
}

fn is_domain_allowed(domain: &str, allowed: &HashSet<String>) -> bool {
    if allowed.contains(domain) {
        return true;
    }
    let mut rest = domain;
    while let Some(idx) = rest.find('.') {
        rest = &rest[idx + 1..];
        if allowed.contains(rest) {
            return true;
        }
    }
    false
}

pub fn normalize_domain(raw: &str) -> String {
    let s = raw
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_start_matches("||")
        .trim_end_matches('^')
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .trim_matches('.')
        .to_ascii_lowercase();
    if s.is_empty()
        || s.len() > 200
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        return String::new();
    }
    s
}

struct ParsedFilterList {
    network_domains: Vec<String>,
    exceptions: Vec<String>,
    cosmetic_by_host: HashMap<String, Vec<String>>,
    cosmetic_exceptions: HashMap<String, Vec<String>>,
    cosmetic_rule_count: usize,
}

fn is_valid_standard_css_selector(sel: &str) -> bool {
    let s = sel.trim();
    if s.is_empty() || s.len() > 260 {
        return false;
    }
    // Reject AdGuard/uBO procedural pseudo-selectors that are invalid in native Chromium CSS
    const UNSUPPORTED: &[&str] = &[
        ":-abp-",
        ":has-text(",
        ":contains(",
        ":matches-css(",
        ":xpath(",
        ":upward(",
        ":remove(",
        ":style(",
        ":watch-attr(",
        ":matches-path(",
        ":min-text-length(",
        ":others(",
        "{",
        "}",
    ];
    !UNSUPPORTED.iter().any(|bad| s.contains(bad))
}

fn parse_abp_filter_list(text: &str) -> ParsedFilterList {
    let mut out = ParsedFilterList {
        network_domains: Vec::new(),
        exceptions: Vec::new(),
        cosmetic_by_host: HashMap::new(),
        cosmetic_exceptions: HashMap::new(),
        cosmetic_rule_count: 0,
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with('!')
            || line.starts_with('[')
            || line.starts_with('#')
        {
            continue;
        }

        // 1. Cosmetic exception: host#@#selector
        if let Some((domains_part, sel)) = line.split_once("#@#") {
            let sel = sel.trim();
            if !domains_part.is_empty() && is_valid_standard_css_selector(sel) {
                for raw_h in domains_part.split(',') {
                    if raw_h.starts_with('~') {
                        continue;
                    }
                    let h = normalize_domain(raw_h);
                    if !h.is_empty() && h.contains('.') {
                        out.cosmetic_exceptions
                            .entry(h)
                            .or_default()
                            .push(sel.to_string());
                    }
                }
            }
            continue;
        }

        // Skip scriptlets / extended CSS / HTML filters (#%#, #$#, #?#, $$)
        if line.contains("#%#")
            || line.contains("#$#")
            || line.contains("#?#")
            || line.contains("$$")
        {
            continue;
        }

        // 2. Domain-specific cosmetic rule: host1,host2##selector
        if let Some((domains_part, sel)) = line.split_once("##") {
            let sel = sel.trim();
            if !domains_part.is_empty() && is_valid_standard_css_selector(sel) {
                for raw_h in domains_part.split(',') {
                    if raw_h.starts_with('~') {
                        continue;
                    }
                    let h = normalize_domain(raw_h);
                    if !h.is_empty() && h.contains('.') {
                        out.cosmetic_by_host
                            .entry(h)
                            .or_default()
                            .push(sel.to_string());
                        out.cosmetic_rule_count += 1;
                    }
                }
            }
            continue;
        }

        // 3. Network exception: @@||domain.com^
        if let Some(rest) = line.strip_prefix("@@||") {
            if let Some((dom, opts)) = rest.split_once('^') {
                if opts.is_empty() || opts == "$document" || opts == "$all" {
                    let d = normalize_domain(dom);
                    if !d.is_empty() && d.contains('.') {
                        out.exceptions.push(d);
                    }
                }
            }
            continue;
        }

        // 4. Pure domain network block: ||domain.com^ (optionally simple global modifiers)
        if let Some(rest) = line.strip_prefix("||") {
            if let Some((dom, opts)) = rest.split_once('^') {
                if dom.contains('/') || dom.contains('*') || dom.contains('$') {
                    continue;
                }
                // Skip domain-scoped rules (`$domain=...`) so we never over-block globally
                let simple_opts = opts.is_empty()
                    || matches!(
                        opts,
                        "$third-party"
                            | "$3p"
                            | "$all"
                            | "$document"
                            | "$script"
                            | "$image"
                            | "$subdocument"
                            | "$xmlhttprequest"
                            | "$popup"
                            | "$important"
                    );
                if simple_opts {
                    let d = normalize_domain(dom);
                    if !d.is_empty() && d.contains('.') {
                        out.network_domains.push(d);
                    }
                }
            }
        }
    }

    out
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn winhttp_fetch_text(host: &str, path: &str) -> Option<String> {
    let ua_w = to_wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");
    let host_w = to_wide(host);
    let path_w = to_wide(path);

    unsafe {
        let h_session = WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(h_session, 6_000, 6_000, 12_000, 12_000);
        let policy_bytes = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS.to_le_bytes();
        let _ = WinHttpSetOption(
            Some(h_session),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy_bytes),
        );

        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), 443, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return None;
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
            return None;
        }

        let ok = WinHttpSendRequest(h_request, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_ok();
        if !ok {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return None;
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
        if status != 200 {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }

        let mut body: Vec<u8> = Vec::with_capacity(256 * 1024);
        const MAX_BYTES: usize = 8 * 1024 * 1024;
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(65_536);
            let mut chunk = vec![0u8; to_read];
            let mut read: u32 = 0;
            if WinHttpReadData(
                h_request,
                chunk.as_mut_ptr() as *mut std::ffi::c_void,
                to_read as u32,
                &mut read,
            )
            .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() >= MAX_BYTES {
                break;
            }
        }

        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        String::from_utf8(body).ok()
    }
}

/// Downloads latest List-KR (Korean) and Peter Lowe filter lists in a background thread,
/// persists them to `cache_dir`, reloads the live engine, and posts `msg_id` to `hwnd`.
pub fn spawn_filter_list_update(
    hwnd: HWND,
    msg_id: u32,
    cache_dir: PathBuf,
    custom_domains: Vec<String>,
    allowed_domains: Vec<String>,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let _ = fs::create_dir_all(&cache_dir);

        let kr_text = winhttp_fetch_text(
            "filters.adtidy.org",
            "/extension/chromium/filters/227.txt",
        )
        .filter(|t| t.len() > 20_000)
        .or_else(|| {
            winhttp_fetch_text(
                "raw.githubusercontent.com",
                "/yous/YousList/master/youslist.txt",
            )
            .filter(|t| t.len() > 20_000)
        });
        let pl_text = winhttp_fetch_text(
            "pgl.yoyo.org",
            "/adservers/serverlist.php?hostformat=adblockplus&showintro=0&mimetype=plaintext",
        );

        let mut updated_lists = Vec::new();
        if let Some(txt) = kr_text {
            if fs::write(cache_dir.join("list_kr.txt"), txt.as_bytes()).is_ok() {
                updated_lists.push("List-KR");
            }
        }
        if let Some(txt) = pl_text.filter(|t| t.len() > 2_000) {
            if fs::write(cache_dir.join("peter_lowe.txt"), txt.as_bytes()).is_ok() {
                updated_lists.push("Peter Lowe");
            }
        }

        let stats = reload_engine(&cache_dir, &custom_domains, &allowed_domains);
        let ok = !updated_lists.is_empty();
        let message = if ok {
            format!(
                "광고 필터 업데이트 완료 ({} · 네트워크 {} / 코스메틱 {})",
                updated_lists.join(" + "),
                stats.network_domains,
                stats.cosmetic_rules
            )
        } else {
            "광고 필터 서버에 연결할 수 없어 기존 캐시 규칙을 유지합니다".to_string()
        };
        let updated_ms = crate::storage::now_millis();
        let boxed = Box::new(AdblockUpdateOutcome {
            ok,
            message,
            updated_ms,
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

/// Counts user custom cosmetic rules that apply to `host`.
pub fn count_custom_cosmetic_for_host(host: &str, custom_cosmetic: &[String]) -> usize {
    let h = host.to_ascii_lowercase();
    if h.is_empty() {
        return 0;
    }
    custom_cosmetic
        .iter()
        .filter(|rule| {
            if let Some((doms, _)) = rule.split_once("##") {
                doms.split(',').any(|d| {
                    let dl = d.trim().to_ascii_lowercase();
                    !dl.is_empty() && (h == dl || h.ends_with(&format!(".{dl}")))
                })
            } else {
                false
            }
        })
        .count()
}

/// Generates a per-host cosmetic ad-hiding JS snippet combining global rules, built-in Korean/site rules,
/// List-KR domain rules for `host`, and user Element-Picker/custom rules.
pub fn cosmetic_script_for_host(host: &str, custom_cosmetic: &[String]) -> String {
    let h = host.to_ascii_lowercase();
    let mut selectors: Vec<String> = GLOBAL_COSMETIC_SELECTORS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let mut seen: HashSet<String> = selectors.iter().cloned().collect();

    if !h.is_empty() {
        // Walk host suffixes (e.g. `news.naver.com` -> `news.naver.com`, `naver.com`)
        let mut candidates: Vec<&str> = vec![h.as_str()];
        let mut rest = h.as_str();
        while let Some(idx) = rest.find('.') {
            rest = &rest[idx + 1..];
            if rest.contains('.') {
                candidates.push(rest);
            }
        }

        if let Ok(guard) = engine_lock().read() {
            for cand in &candidates {
                if let Some(sels) = guard.cosmetic_by_host.get(*cand) {
                    for s in sels {
                        if seen.insert(s.clone()) {
                            selectors.push(s.clone());
                        }
                    }
                }
            }
        }
    }

    // Apply user custom cosmetic rules (`host##selector` or global `##selector`)
    for rule in custom_cosmetic {
        let r = rule.trim();
        if let Some((doms, sel)) = r.split_once("##") {
            let sel = sel.trim();
            if !is_valid_standard_css_selector(sel) {
                continue;
            }
            let applies = if doms.trim().is_empty() {
                true
            } else if h.is_empty() {
                false
            } else {
                doms.split(',').any(|d| {
                    let dl = d.trim().to_ascii_lowercase();
                    !dl.is_empty() && (h == dl || h.ends_with(&format!(".{dl}")))
                })
            };
            if applies && seen.insert(sel.to_string()) {
                selectors.push(sel.to_string());
            }
        }
    }

    // Chunk selectors safely into CSS rules (prevents one quirky selector from invalidating all rules)
    let mut css = String::with_capacity(selectors.len() * 42);
    for chunk in selectors.chunks(16) {
        css.push_str(&chunk.join(",\n"));
        css.push_str(
            " {\n  display: none !important;\n  visibility: hidden !important;\n  height: 0 !important;\n  min-height: 0 !important;\n}\n",
        );
    }

    let css_json = serde_json::to_string(&css).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        "(function(){{const css={css_json};const apply=()=>{{let st=document.getElementById('__cbrowser_adblock_css');if(!st){{st=document.createElement('style');st.id='__cbrowser_adblock_css';(document.head||document.documentElement).appendChild(st);}}st.textContent=css;}};if(document.documentElement)apply();else document.addEventListener('DOMContentLoaded',apply,{{once:true}});}})();"
    )
}

/// Early baseline cosmetic ad-hiding script injected at document_start before DOMContentLoaded.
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

/// Interactive Element Picker (uBlock-style element hider).
/// Hover to highlight, Wheel or ↑/↓ to expand/narrow parent, Click to lock & save permanent per-host CSS rule.
pub const ELEMENT_PICKER_JS: &str = r##"
(function() {
  if (window.__crPickerDestroy) {
    window.__crPickerDestroy();
    return;
  }

  const host = (location.hostname || '').toLowerCase();
  if (!host) return;

  const escCss = (s) => (window.CSS && CSS.escape) ? CSS.escape(s) : String(s).replace(/([^a-zA-Z0-9_-])/g, '\\$1');

  function buildSelector(el) {
    if (!el || el === document.body || el === document.documentElement) return '';
    if (el.id && !/^\d/.test(el.id) && el.id.length <= 64) {
      const s = '#' + escCss(el.id);
      try { if (document.querySelectorAll(s).length === 1) return s; } catch {}
    }
    const parts = [];
    let cur = el;
    let depth = 0;
    while (cur && cur.nodeType === 1 && cur !== document.body && cur !== document.documentElement && depth < 4) {
      const tag = cur.tagName.toLowerCase();
      if (cur.id && !/^\d/.test(cur.id) && cur.id.length <= 64) {
        parts.unshift('#' + escCss(cur.id));
        break;
      }
      const clsList = Array.from(cur.classList || [])
        .filter(c => c.length >= 2 && c.length <= 40 && !/^(active|hover|focus|selected|open|show|visible|hidden)$/i.test(c))
        .slice(0, 2);
      let seg = tag + (clsList.length ? '.' + clsList.map(escCss).join('.') : '');
      const parent = cur.parentElement;
      if (parent) {
        const same = Array.from(parent.children).filter(ch => ch.tagName === cur.tagName);
        if (same.length > 1 && clsList.length === 0) {
          seg += ':nth-of-type(' + (same.indexOf(cur) + 1) + ')';
        }
      }
      parts.unshift(seg);
      const joined = parts.join(' > ');
      try {
        const matches = document.querySelectorAll(joined).length;
        if (matches >= 1 && matches <= 3) return joined;
      } catch {}
      cur = parent;
      depth++;
    }
    return parts.join(' > ');
  }

  const hl = document.createElement('div');
  hl.id = '__cr_picker_hl';
  hl.style.cssText = 'position:fixed;z-index:2147483646;pointer-events:none;border:2px solid #4f8cff;background:rgba(79,140,255,0.22);border-radius:4px;box-sizing:border-box;display:none;transition:all 40ms ease;';
  document.documentElement.appendChild(hl);

  const hud = document.createElement('div');
  hud.id = '__cr_picker_hud';
  hud.style.cssText = [
    'position:fixed', 'right:18px', 'bottom:18px', 'z-index:2147483647',
    'width:340px', 'max-width:calc(100vw - 36px)',
    'background:#181a22', 'color:#edf0f6',
    'border:1px solid rgba(255,255,255,0.16)', 'border-radius:12px',
    'box-shadow:0 16px 40px rgba(0,0,0,0.55)',
    'font:12px/1.45 "Segoe UI Variable","Segoe UI","Malgun Gothic",sans-serif',
    'padding:12px', 'user-select:none'
  ].join(';');
  hud.innerHTML = `
    <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px;">
      <strong style="font-size:12.5px;color:#fff;">CrBrowser 요소 선택 차단기</strong>
      <span style="font-size:11px;color:#93a0b6;">ESC 취소</span>
    </div>
    <div id="__cr_pk_hint" style="font-size:11px;color:#9aa5ba;margin-bottom:6px;">숨길 광고나 배너 위에 마우스를 올리고 클릭하세요. (휠 / ↑↓ 범위 조절)</div>
    <input id="__cr_pk_sel" type="text" readonly style="width:100%;box-sizing:border-box;background:#101218;color:#9cc4ff;border:1px solid rgba(255,255,255,0.12);border-radius:7px;padding:6px 8px;font:11.5px Consolas,monospace;margin-bottom:9px;outline:none;" placeholder="선택된 요소 없음" />
    <div style="display:flex;gap:6px;align-items:center;">
      <button id="__cr_pk_up" style="flex:0 0 auto;background:#252936;color:#d6deec;border:1px solid rgba(255,255,255,0.1);border-radius:7px;padding:5px 9px;cursor:pointer;font-size:11.5px;">상위 ↑</button>
      <button id="__cr_pk_dn" style="flex:0 0 auto;background:#252936;color:#d6deec;border:1px solid rgba(255,255,255,0.1);border-radius:7px;padding:5px 9px;cursor:pointer;font-size:11.5px;">하위 ↓</button>
      <div style="flex:1;"></div>
      <button id="__cr_pk_cancel" style="background:#262a36;color:#cbd5e1;border:0;border-radius:7px;padding:6px 10px;cursor:pointer;font-size:11.5px;">취소</button>
      <button id="__cr_pk_save" style="background:#4f8cff;color:#fff;border:0;border-radius:7px;padding:6px 12px;cursor:pointer;font-size:11.5px;font-weight:600;">숨기기 저장</button>
    </div>
  `;
  document.documentElement.appendChild(hud);

  const selInput = hud.querySelector('#__cr_pk_sel');
  const hintEl = hud.querySelector('#__cr_pk_hint');
  let targetEl = null;
  let locked = false;
  let childStack = [];

  function highlight(el) {
    if (!el || el === document.body || el === document.documentElement || hud.contains(el) || el === hl) {
      hl.style.display = 'none';
      return;
    }
    targetEl = el;
    const r = el.getBoundingClientRect();
    hl.style.left = Math.max(0, r.left) + 'px';
    hl.style.top = Math.max(0, r.top) + 'px';
    hl.style.width = Math.max(0, r.width) + 'px';
    hl.style.height = Math.max(0, r.height) + 'px';
    hl.style.display = 'block';
    hl.style.borderColor = locked ? '#ef4444' : '#4f8cff';
    hl.style.background = locked ? 'rgba(239,68,68,0.24)' : 'rgba(79,140,255,0.20)';
    const s = buildSelector(el);
    selInput.value = s;
    selInput.readOnly = !locked;
  }

  function stepUp() {
    if (!targetEl || !targetEl.parentElement || targetEl.parentElement === document.body || targetEl.parentElement === document.documentElement) return;
    childStack.push(targetEl);
    highlight(targetEl.parentElement);
  }

  function stepDown() {
    const prev = childStack.pop();
    if (prev && document.documentElement.contains(prev)) highlight(prev);
  }

  function saveRule() {
    const selector = (selInput.value || '').trim();
    if (!selector) return;
    try {
      let st = document.getElementById('__cbrowser_adblock_css');
      if (!st) {
        st = document.createElement('style');
        st.id = '__cbrowser_adblock_css';
        (document.head || document.documentElement).appendChild(st);
      }
      st.textContent += `\n${selector} { display: none !important; visibility: hidden !important; height: 0 !important; }\n`;
    } catch {}
    try {
      window.chrome?.webview?.postMessage({
        __cr_ext: 'adblock_pick_rule',
        host,
        selector,
      });
    } catch {}
    destroy();
  }

  const onMove = (e) => {
    if (locked) return;
    const el = document.elementFromPoint(e.clientX, e.clientY);
    if (!el || hud.contains(el) || el === hl) return;
    childStack = [];
    highlight(el);
  };

  const onClick = (e) => {
    if (hud.contains(e.target)) return;
    e.preventDefault();
    e.stopPropagation();
    const el = document.elementFromPoint(e.clientX, e.clientY);
    if (el && !hud.contains(el) && el !== hl) {
      locked = true;
      childStack = [];
      highlight(el);
      hintEl.textContent = '선택됨! 범위를 조절한 뒤 "숨기기 저장"을 누르거나 Enter를 누르세요.';
    }
  };

  const onWheel = (e) => {
    if (!targetEl) return;
    if (hud.contains(e.target)) return;
    e.preventDefault();
    if (e.deltaY < 0) stepUp();
    else stepDown();
  };

  const onKey = (e) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      destroy();
    } else if (e.key === 'ArrowUp' && document.activeElement !== selInput) {
      e.preventDefault();
      stepUp();
    } else if (e.key === 'ArrowDown' && document.activeElement !== selInput) {
      e.preventDefault();
      stepDown();
    } else if (e.key === 'Enter' && selInput.value.trim()) {
      e.preventDefault();
      saveRule();
    }
  };

  hud.querySelector('#__cr_pk_up').onclick = (e) => { e.stopPropagation(); stepUp(); };
  hud.querySelector('#__cr_pk_dn').onclick = (e) => { e.stopPropagation(); stepDown(); };
  hud.querySelector('#__cr_pk_cancel').onclick = (e) => { e.stopPropagation(); destroy(); };
  hud.querySelector('#__cr_pk_save').onclick = (e) => { e.stopPropagation(); saveRule(); };

  document.addEventListener('mousemove', onMove, true);
  document.addEventListener('click', onClick, true);
  document.addEventListener('wheel', onWheel, { capture: true, passive: false });
  document.addEventListener('keydown', onKey, true);

  function destroy() {
    document.removeEventListener('mousemove', onMove, true);
    document.removeEventListener('click', onClick, true);
    document.removeEventListener('wheel', onWheel, true);
    document.removeEventListener('keydown', onKey, true);
    hl.remove();
    hud.remove();
    delete window.__crPickerDestroy;
  }

  window.__crPickerDestroy = destroy;
})();
"##;
