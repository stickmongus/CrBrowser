use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use url::Url;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_DECOMPRESSION_FLAG_DEFLATE, WINHTTP_DECOMPRESSION_FLAG_GZIP, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_DECOMPRESSION, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE,
};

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
    "pangleglobal.com",
    "ironsource.mobi",
    "branch.io",
    "bnc.lt",
    "appsflyer.com",
    "adjust.com",
    "kochava.com",
    "onesignal.com",
    "singular.net",
    "tenjin.io",
    "rudderstack.com",
    "tagmanager.google.com",
    "dai.google.com",
    "prd.jwpltx.com",
    "mineralt.io",
    "ads.snapchat.com",
    "ads.x.com",
    "ads.huawei.com",
    "xp.apple.com",
    "us.ibs.lgappstv.com",
    "ngfts.lge.com",
    "settings-win.data.microsoft.com",
    "vortex-win.data.microsoft.com",
    "amoeba.web.roku.com",
    "tvinteractive.tv",
    "cdn.dynamicyield.com",
    "click.mailchimp.com",
    "static.klaviyo.com",
    "a.klaviyo.com",
    // Consent Management Platform (CMP) cookie banner & tracking endpoints
    "cdn.cookielaw.org",
    "geolocation.onetrust.com",
    "privacyportal.onetrust.com",
    "consent.cookiebot.com",
    "consentcdn.cookiebot.com",
    "cookiebot.com",
    "consent.trustarc.com",
    "sdk.privacy-center.org",
    "cdn.privacy-mgmt.com",
    "app.usercentrics.eu",
    "cmp.usercentrics.eu",
    "cmp.osano.com",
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
    "doubleclick.net/pagead",
    "vk.com/rtrg",
];

/// Third-party-only built-in tracker rules: blocked when embedded on OTHER websites (`$3p`),
/// while keeping first-party usage (and listed parent sites) 100% functional!
const BUILTIN_THIRD_PARTY_DOMAINS: &[(&str, &[&str])] = &[
    ("s.youtube.com", &["youtube.com", "youtu.be"]),
    ("redirector.googlevideo.com", &["youtube.com", "youtu.be"]),
    ("graph.facebook.com", &["facebook.com", "instagram.com", "messenger.com", "meta.com"]),
    ("graph.instagram.com", &["instagram.com", "facebook.com", "meta.com"]),
    ("i.instagram.com", &["instagram.com", "facebook.com", "meta.com"]),
    ("widgets.pinterest.com", &["pinterest.com"]),
    ("list-manage.com", &["mailchimp.com", "list-manage.com"]),
    ("widget.intercom.io", &["intercom.com", "intercom.io"]),
    ("clientstream.launchdarkly.com", &["launchdarkly.com"]),
];

/// Exact root domains that external filter lists are never allowed to block wholesale.
/// (Subdomains like `ad.naver.com` or `veta.naver.com`, and path-specific rules like `||youtube.com/pagead/`,
/// can still be blocked.)
const PROTECTED_ROOT_DOMAINS: &[&str] = &[
    "google.com",
    "google.co.kr",
    "gstatic.com",
    "googleapis.com",
    "googleusercontent.com",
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
    "office.com",
    "apple.com",
    "icloud.com",
    "amazon.com",
    "wikipedia.org",
    "wikimedia.org",
    "namu.wiki",
    "dcinside.com",
    "fmkorea.com",
    "ruliweb.com",
    "clien.net",
    "inven.co.kr",
    "ppomppu.co.kr",
    "tistory.com",
    "coupang.com",
    "reddit.com",
    "redd.it",
    "redditstatic.com",
    "x.com",
    "twitter.com",
    "twimg.com",
    "twitch.tv",
    "instagram.com",
    "facebook.com",
    "fbcdn.net",
    "discord.com",
    "discordapp.com",
    "notion.so",
    "chzzk.naver.com",
    "sooplive.co.kr",
    "spotify.com",
    "scdn.co",
    "spotifycdn.com",
    "localhost",
];

/// Built-in site-specific cosmetic CSS rules for major Korean & global sites (works offline immediately).
const BUILTIN_SITE_COSMETIC: &[(&str, &[&str])] = &[
    (
        "naver.com",
        &[
            "#veta_top",
            "#ad_timeboard",
            "#timeboard",
            "div[id^=\"veta_\"]",
            "div[id^=\"glad_\"]",
            "div[id^=\"ad_timeboard\"]",
            "iframe[src*=\"veta.naver\"]",
            "iframe[src*=\"ad.naver\"]",
            "iframe[src*=\"tivan.naver\"]",
            ".ad_area",
            ".ad_wrap",
            ".nb_ad",
            ".power_link",
            ".ad_section",
            ".sp_nadvert",
            "._ad_area",
            "[data-ad-area]",
            "[data-da-position]",
            "#right_ad",
            "#pcol2 .ad_area",
        ],
    ),
    (
        "google.com",
        &[
            "#tads",
            "#tadsb",
            "#bottomads",
            "#rhs [data-text-ad]",
            "[data-text-ad]",
            ".commercial-unit-desktop-top",
            ".commercial-unit-desktop-rhs",
            ".pla-unit-container",
        ],
    ),
    (
        "google.co.kr",
        &[
            "#tads",
            "#tadsb",
            "#bottomads",
            "[data-text-ad]",
            ".commercial-unit-desktop-top",
            ".commercial-unit-desktop-rhs",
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
            "iframe[src*=\"display.ad.daum.net\"]",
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
            ".adsbygoogle",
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
            ".bottom_ad",
            ".view_ad",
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
        "reddit.com",
        &[
            "shreddit-ad-post",
            "shreddit-comments-page-ad",
            ".promotedlink",
            "[data-testid=\"promoted-post\"]",
            "aside [data-adclicklocation]",
        ],
    ),
    (
        "x.com",
        &[
            "[data-testid=\"placementTracking\"]",
        ],
    ),
    (
        "twitter.com",
        &[
            "[data-testid=\"placementTracking\"]",
        ],
    ),
    (
        "spotify.com",
        &[
            "[data-testid=\"ad-slot\"]",
            "[data-testid=\"leaderboard-ad\"]",
            "[data-testid=\"billboard-ad\"]",
            "[data-testid=\"hpto-parent-container\"]",
            "[data-testid=\"audio-ad-container\"]",
            "div[aria-label=\"Advertisement\"]",
            "a[data-context-item-type=\"ad\"]",
            "#leaderboard-ad-element",
            ".ads-container",
            "[href^=\"https://adclick.g.doubleclick.net/\"]",
        ],
    ),
    (
        "youtube.com",
        &[
            "#masthead-ad",
            "ytd-ad-slot-renderer",
            "ytd-banner-promo-renderer",
            "ytd-promoted-sparkles-web-renderer",
            "ytd-promoted-sparkles-text-search-renderer",
            "ytd-display-ad-renderer",
            "ytd-in-feed-ad-layout-renderer",
            "ytd-action-companion-ad-renderer",
            "ytd-companion-slot-renderer",
            "ytd-promoted-video-renderer",
            "ytd-statement-banner-renderer",
            "ytd-primetime-promo-renderer",
            "yt-mealbar-promo-renderer",
            "ytd-engagement-panel-section-list-renderer[target-id=\"engagement-panel-ads\"]",
            "ytd-rich-item-renderer:has(> #content > ytd-ad-slot-renderer)",
            "ytd-rich-section-renderer:has(ytd-statement-banner-renderer)",
            ".ytp-ad-overlay-container",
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
    "iframe[src*=\"realclick.co.kr\"]",
    "iframe[src*=\"widerplanet.com\"]",
    "iframe[src*=\"adnxs.com\"]",
    "iframe[src*=\"amazon-adsystem.com\"]",
    "div[id^=\"google_ads_iframe\"]",
    "div[id^=\"div-gpt-ad\"]",
    "div[data-google-query-id]",
    "div[id^=\"taboola-\"]",
    "div[class*=\"taboola\"]",
    ".OUTBRAIN",
    ".adsbygoogle",
    ".adsbox",
    ".ad-banner",
    ".ad_banner",
    ".banner_ad",
    ".banner-ad",
    ".adfit_ad_container",
    ".kakao_ad_area",
    ".google-auto-placed",
    "#masthead-ad",
    "ytd-ad-slot-renderer",
    "ytd-banner-promo-renderer",
    "ytd-promoted-sparkles-web-renderer",
    "ytd-display-ad-renderer",
    "ytd-in-feed-ad-layout-renderer",
    ".ytp-ad-overlay-container",
];

// Resource type bitflags matching WebView2 COREWEBVIEW2_WEB_RESOURCE_CONTEXT & ABP modifiers
pub const TYPE_OTHER: u16 = 1 << 0;
pub const TYPE_SCRIPT: u16 = 1 << 1;
pub const TYPE_IMAGE: u16 = 1 << 2;
pub const TYPE_STYLESHEET: u16 = 1 << 3;
pub const TYPE_XHR: u16 = 1 << 4;
pub const TYPE_SUBDOCUMENT: u16 = 1 << 5;
pub const TYPE_MEDIA: u16 = 1 << 6;
pub const TYPE_FONT: u16 = 1 << 7;
pub const TYPE_PING: u16 = 1 << 8;
pub const TYPE_ALL: u16 = 0xFFFF;

/// Decision returned by the native Rust network blocker for each subresource request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockAction {
    Allow,
    Block,
    /// Fulfill intercepted audio ad (`$media`) with a 0.1s silent MP3 so players like Spotify Web
    /// immediately skip past the ad slot instead of retrying or stalling.
    SilentAudio,
}

/// Valid 1.0s silent H.264+AAC MP4 (`noop-1s.mp4`, 3,753 bytes) used by uBlock Origin on
/// Chromium/Spotify Web Player. Unlike 0.1s MP3 stubs (which can finish before Spotify's
/// ad state machine transitions and freeze playback until reload), a 1.0s MP4 plays cleanly
/// in both `<audio>` and `<video>` ad slots and reliably fires `ended`.
const SILENT_MP4_BYTES: &[u8] = include_bytes!("../assets/silent_1s.mp4");

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn silent_mp4_base64() -> &'static str {
    static B64: OnceLock<String> = OnceLock::new();
    B64.get_or_init(|| encode_base64(SILENT_MP4_BYTES)).as_str()
}

/// HTTP response parts for CDP `Fetch.fulfillRequest` on an intercepted Spotify audio/video ad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilentMediaResponse {
    pub status_code: u16,
    pub content_type: &'static str,
    pub body_b64: String,
    pub content_length: usize,
    pub content_range: Option<String>,
}

/// Builds an RFC 9110 `200 OK` or `206 Partial Content` response for our embedded 1.0s silent MP4.
/// Chromium `<audio>`/`<video>` always send `Range: bytes=0-`; replying with exact `Content-Range`
/// and `Content-Length` prevents media-pipeline stalls in Spotify Web Player.
pub fn silent_media_http_response(range_header: Option<&str>) -> SilentMediaResponse {
    let total = SILENT_MP4_BYTES.len();
    if let Some(raw_range) = range_header {
        let trimmed = raw_range.trim();
        if let Some(spec) = trimmed
            .strip_prefix("bytes=")
            .or_else(|| trimmed.strip_prefix("BYTES="))
        {
            // Handle single byte range; ignore multi-range lists gracefully (fall back to 200 OK).
            if !spec.contains(',') {
                if let Some((start_s, end_s)) = spec.split_once('-') {
                    let start_s = start_s.trim();
                    let end_s = end_s.trim();
                    let parsed = if start_s.is_empty() {
                        // Suffix range: `bytes=-N`
                        end_s.parse::<usize>().ok().and_then(|n| {
                            if n == 0 || total == 0 {
                                None
                            } else {
                                let start = total.saturating_sub(n);
                                Some((start, total - 1))
                            }
                        })
                    } else if end_s.is_empty() {
                        // Open-ended range: `bytes=start-`
                        start_s.parse::<usize>().ok().and_then(|start| {
                            if start < total {
                                Some((start, total - 1))
                            } else {
                                None
                            }
                        })
                    } else {
                        // Explicit range: `bytes=start-end`
                        match (start_s.parse::<usize>(), end_s.parse::<usize>()) {
                            (Ok(start), Ok(end)) if start < total && start <= end => {
                                Some((start, end.min(total - 1)))
                            }
                            _ => None,
                        }
                    };
                    if let Some((start, end)) = parsed {
                        let len = end - start + 1;
                        let body_b64 = if start == 0 && end + 1 == total {
                            silent_mp4_base64().to_string()
                        } else {
                            encode_base64(&SILENT_MP4_BYTES[start..=end])
                        };
                        return SilentMediaResponse {
                            status_code: 206,
                            content_type: "video/mp4",
                            body_b64,
                            content_length: len,
                            content_range: Some(format!("bytes {start}-{end}/{total}")),
                        };
                    }
                }
            }
        }
    }
    SilentMediaResponse {
        status_code: 200,
        content_type: "video/mp4",
        body_b64: silent_mp4_base64().to_string(),
        content_length: total,
        content_range: None,
    }
}

fn is_youtube_playback_essential(req_host: &str, _after_host: &str, page_lower: &str) -> bool {
    if req_host == "jnn-pa.googleapis.com" {
        return true;
    }
    let on_yt = host_matches_domain(page_lower, "youtube.com")
        || host_matches_domain(page_lower, "youtube-nocookie.com")
        || host_matches_domain(page_lower, "youtu.be")
        || host_matches_domain(page_lower, "youtubekids.com");
    if !on_yt {
        return false;
    }
    host_matches_domain(req_host, "youtube.com")
        || host_matches_domain(req_host, "youtube-nocookie.com")
        || host_matches_domain(req_host, "youtu.be")
        || host_matches_domain(req_host, "youtubekids.com")
        || host_matches_domain(req_host, "googlevideo.com")
        || host_matches_domain(req_host, "ytimg.com")
        || host_matches_domain(req_host, "ggpht.com")
        || host_matches_domain(req_host, "googleapis.com")
        || host_matches_domain(req_host, "gstatic.com")
        || host_matches_domain(req_host, "googleusercontent.com")
        || host_matches_domain(req_host, "google.com")
        || host_matches_domain(req_host, "google.co.kr")
        || host_matches_domain(req_host, "doubleclick.net")
        || host_matches_domain(req_host, "googlesyndication.com")
        || host_matches_domain(req_host, "googleadservices.com")
        || host_matches_domain(req_host, "2mdn.net")
}

fn is_spotify_audio_ad_media(req_host: &str, after_host: &str, page_lower: &str, res_type: u16) -> bool {
    if res_type != TYPE_MEDIA || !host_matches_domain(page_lower, "spotify.com") {
        return false;
    }
    if host_matches_domain(req_host, "adstudio-assets.scdn.co")
        || host_matches_domain(req_host, "creativeservice-production.scdn.co")
        || host_matches_domain(req_host, "amillionads.com")
        || host_matches_domain(req_host, "adxcel.com")
        || host_matches_domain(req_host, "2mdn.net")
        || host_matches_domain(req_host, "doubleclick.net")
    {
        return true;
    }
    if host_matches_domain(req_host, "spotify.com")
        && (after_host.starts_with("/ad-logic/") || after_host.starts_with("/ads/"))
    {
        return true;
    }
    if (after_host.starts_with("/audio/")
        || after_host.starts_with("/mp3-ad/")
        || after_host.starts_with("/mp3/"))
        && (host_matches_domain(req_host, "spotifycdn.com")
            || host_matches_domain(req_host, "scdn.co")
            || host_matches_domain(req_host, "akamaized.net"))
    {
        return true;
    }
    false
}

const MAX_GENERIC_COSMETIC: usize = 2_500;
const MAX_HOST_COSMETIC: usize = 400;
const MAX_HOST_PROCEDURAL: usize = 40;

#[derive(Debug, Clone, Default, Serialize)]
pub struct AdblockStats {
    pub network_rules: usize,
    pub network_domains: usize,
    pub cosmetic_hosts: usize,
    pub cosmetic_rules: usize,
    pub procedural_rules: usize,
    pub easylist_rules: usize,
    pub easyprivacy_rules: usize,
    pub list_kr_rules: usize,
    pub peter_lowe_rules: usize,
    pub hagezi_rules: usize,
    pub cookie_rules: usize,
}

#[derive(Debug)]
pub struct AdblockUpdateOutcome {
    pub ok: bool,
    pub message: String,
    pub updated_ms: u64,
}

#[derive(Debug, Clone)]
struct NetRule {
    /// Lowercase ABP pattern (empty for whole-domain rules; for domain+path rules, the path suffix after domain).
    pattern: String,
    anchor_start: bool,
    anchor_end: bool,
    types: u16,
    third_party: Option<bool>,
    include_domains: Vec<String>,
    exclude_domains: Vec<String>,
    important: bool,
}

impl NetRule {
    #[inline]
    fn matches_meta(&self, page_host: &str, res_type: u16, is_3p: bool) -> bool {
        if (self.types & res_type) == 0 {
            return false;
        }
        if let Some(req_3p) = self.third_party {
            if req_3p != is_3p {
                return false;
            }
        }
        if !self.include_domains.is_empty()
            && (page_host.is_empty()
                || !self
                    .include_domains
                    .iter()
                    .any(|d| host_matches_domain(page_host, d)))
        {
            return false;
        }
        !(!self.exclude_domains.is_empty()
            && !page_host.is_empty()
            && self
                .exclude_domains
                .iter()
                .any(|d| host_matches_domain(page_host, d)))
    }

    #[inline]
    fn matches_haystack(&self, haystack: &str) -> bool {
        if self.pattern.is_empty() {
            return true;
        }
        matches_abp_pattern(haystack, &self.pattern, self.anchor_start, self.anchor_end)
    }
}

#[derive(Debug, Clone, Serialize)]
struct ProceduralRule {
    base: String,
    text: String,
    upward_n: u8,
    upward_sel: String,
}

struct AdblockEngine {
    /// Fast O(1) unconditional domain block set (no path, no `$domain`, no type/party condition).
    pure_blocked_domains: HashSet<String>,
    /// User-added custom blocked domains (can override protected roots).
    custom_blocked_domains: HashSet<String>,
    /// User-allowed domains (1-click Shield exceptions; always take precedence).
    user_allowed_domains: HashSet<String>,
    /// Domain-anchored network block rules (`||domain.com...`).
    domain_block_rules: HashMap<String, Vec<NetRule>>,
    /// Domain-anchored network exception rules (`@@||domain.com...`).
    domain_allow_rules: HashMap<String, Vec<NetRule>>,
    /// Generic URL pattern block rules + token inverted index.
    pattern_block_pool: Vec<NetRule>,
    pattern_block_index: HashMap<String, Vec<u32>>,
    /// Built-in / short pattern block rules whose tokens are too short for the inverted index (e.g. `/ads.js`).
    unindexed_pattern_blocks: Vec<NetRule>,
    /// Generic URL pattern exception rules + token inverted index.
    pattern_allow_pool: Vec<NetRule>,
    pattern_allow_index: HashMap<String, Vec<u32>>,
    /// Global `$document` exceptions (`@@||site.com^$document`).
    document_exceptions: HashSet<String>,
    /// Hosts where only generic `##` cosmetic rules are skipped (`@@||site.com^$generichide`).
    generichide_hosts: HashSet<String>,
    /// Hosts where all cosmetic hiding is skipped (`@@||site.com^$elemhide`).
    elemhide_hosts: HashSet<String>,

    /// Generic cosmetic selectors (`##selector`), pre-filtered & prioritized.
    generic_cosmetic: Vec<String>,
    /// Generic cosmetic selectors that should be excluded on specific hosts (`~host##sel` or `host#@#sel`).
    cosmetic_exceptions_by_host: HashMap<String, HashSet<String>>,
    /// Domain-specific cosmetic selectors (`host##selector`).
    cosmetic_by_host: HashMap<String, Vec<String>>,
    /// Domain-specific procedural cosmetic rules (`:has-text(...)`, `:upward(...)`).
    procedural_by_host: HashMap<String, Vec<ProceduralRule>>,

    stats: AdblockStats,
}

#[inline]
fn host_matches_domain(host: &str, domain: &str) -> bool {
    host == domain
        || (host.len() > domain.len()
            && host.ends_with(domain)
            && host.as_bytes()[host.len() - domain.len() - 1] == b'.')
}

#[inline]
fn is_abp_sep(b: u8) -> bool {
    !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'%'))
}

fn match_piece_at(h: &[u8], pos: usize, piece: &[u8]) -> Option<usize> {
    let mut hi = pos;
    for &pb in piece {
        if pb == b'^' {
            if hi == h.len() {
                // `^` matches end-of-URL cleanly
                continue;
            }
            if !is_abp_sep(h[hi]) {
                return None;
            }
            hi += 1;
        } else {
            if hi >= h.len() || h[hi] != pb {
                return None;
            }
            hi += 1;
        }
    }
    Some(hi)
}

fn find_piece(h: &[u8], start: usize, piece: &[u8]) -> Option<usize> {
    if piece.is_empty() {
        return Some(start);
    }
    let first = piece[0];
    let mut i = start;
    while i <= h.len() {
        if first != b'^' {
            if i >= h.len() {
                return None;
            }
            // Jump ahead to next matching first byte
            let rel = h[i..].iter().position(|&b| b == first)?;
            i += rel;
        }
        if let Some(end) = match_piece_at(h, i, piece) {
            return Some(end);
        }
        i += 1;
    }
    None
}

fn matches_abp_pattern(haystack: &str, pattern: &str, anchor_start: bool, anchor_end: bool) -> bool {
    if pattern.is_empty() {
        return true;
    }
    // Fast path: no `*` and no `^` -> pure SIMD substring/prefix/suffix match
    if !pattern.contains('*') && !pattern.contains('^') {
        return match (anchor_start, anchor_end) {
            (true, true) => haystack == pattern,
            (true, false) => haystack.starts_with(pattern),
            (false, true) => haystack.ends_with(pattern),
            (false, false) => haystack.contains(pattern),
        };
    }

    let hb = haystack.as_bytes();
    let mut pos = 0usize;
    let mut pieces = pattern.split('*').peekable();
    let mut is_first = true;

    while let Some(piece_str) = pieces.next() {
        let is_last = pieces.peek().is_none();
        let pb = piece_str.as_bytes();
        if pb.is_empty() {
            is_first = false;
            continue;
        }
        if is_first && anchor_start {
            let Some(end) = match_piece_at(hb, 0, pb) else {
                return false;
            };
            if is_last && anchor_end && end != hb.len() {
                return false;
            }
            pos = end;
        } else if is_last && anchor_end {
            // Must align with end of haystack (accounting for optional trailing `^` at EOF)
            let min_len = pb
                .iter()
                .filter(|&&b| b != b'^')
                .count();
            if hb.len() < pos + min_len {
                return false;
            }
            let mut matched = false;
            let start_min = hb.len().saturating_sub(pb.len()).max(pos);
            for cand in start_min..=hb.len() {
                if match_piece_at(hb, cand, pb) == Some(hb.len()) {
                    matched = true;
                    break;
                }
            }
            if !matched {
                return false;
            }
            pos = hb.len();
        } else {
            let Some(end) = find_piece(hb, pos, pb) else {
                return false;
            };
            pos = end;
        }
        is_first = false;
    }
    true
}

/// Computes eTLD+1 registrable domain (handles `.co.kr`, `.or.kr`, `.co.jp`, `.co.uk`, `.com.au`, etc.)
/// for accurate first-party vs third-party (`$3p` / `$1p`) classification.
pub fn registrable_domain(host: &str) -> &str {
    let h = host.trim_matches('.');
    // IPv4 / IPv6 literals are their own host, never split by dots
    if h.starts_with('[') || h.parse::<std::net::Ipv4Addr>().is_ok() {
        return h;
    }
    let mut dots = [0usize; 4];
    let mut count = 0usize;
    for (i, b) in h.bytes().enumerate().rev() {
        if b == b'.' {
            if count < dots.len() {
                dots[count] = i;
            }
            count += 1;
            if count >= 3 {
                break;
            }
        }
    }
    if count <= 1 {
        return h;
    }
    let last_dot = dots[0];
    let prev_dot = dots[1];
    let tld = &h[last_dot + 1..];
    let sld = &h[prev_dot + 1..last_dot];
    let is_two_part_tld = matches!(
        (sld, tld),
        ("co" | "or" | "ne" | "go" | "ac" | "re" | "pe" | "hs" | "ms" | "es", "kr")
            | ("co" | "ne" | "or" | "go" | "ac" | "gr" | "ed", "jp")
            | ("co" | "org" | "ac" | "gov" | "me" | "ltd", "uk")
            | ("co" | "org" | "ac" | "gov" | "net", "nz" | "in" | "za" | "il")
            | ("com" | "net" | "org" | "edu" | "gov", "au" | "cn" | "tw" | "hk" | "sg" | "br" | "mx" | "tr" | "ar")
            | ("github", "io")
            | ("pages", "dev")
            | ("cloudfront", "net")
    );
    if is_two_part_tld {
        if count >= 3 {
            &h[dots[2] + 1..]
        } else {
            h
        }
    } else {
        &h[prev_dot + 1..]
    }
}

fn is_common_noise_token(tok: &str) -> bool {
    matches!(
        tok,
        "http"
            | "https"
            | "www"
            | "com"
            | "net"
            | "org"
            | "html"
            | "htm"
            | "php"
            | "asp"
            | "jsp"
            | "json"
            | "xml"
            | "cdn"
            | "static"
            | "assets"
            | "images"
            | "image"
            | "img"
            | "media"
            | "content"
            | "files"
            | "file"
            | "public"
            | "dist"
            | "main"
            | "index"
            | "default"
            | "page"
            | "view"
            | "data"
            | "api"
            | "app"
            | "web"
            | "site"
            | "core"
            | "common"
            | "client"
            | "script"
            | "scripts"
            | "style"
            | "styles"
            | "css"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "svg"
            | "woff"
            | "woff2"
            | "mp4"
            | "webm"
            | "true"
            | "false"
            | "null"
            | "none"
            | "auto"
            | "init"
            | "load"
            | "open"
            | "show"
            | "hide"
            | "link"
            | "click"
            | "user"
            | "info"
            | "list"
            | "item"
            | "post"
            | "news"
            | "blog"
            | "home"
            | "search"
            | "query"
            | "login"
            | "auth"
            | "token"
            | "session"
            | "cookie"
            | "cache"
            | "version"
            | "config"
            | "embed"
            | "frame"
            | "widget"
            | "video"
            | "player"
            | "stream"
            | "live"
            | "play"
    )
}

/// Extracts a non-noise (`>= 4` chars) alphanumeric token that is strictly bounded on both sides
/// by non-alphanumeric, non-wildcard characters so exact URL token lookup never false-negatives.
fn pick_bounded_index_token(pattern: &str) -> Option<String> {
    let bytes = pattern.as_bytes();
    let mut best: Option<&str> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && !bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        if i - start >= 4 {
            let left_ok = start > 0 && bytes[start - 1] != b'*';
            let right_ok = i < bytes.len() && bytes[i] != b'*';
            if left_ok && right_ok {
                let tok = &pattern[start..i];
                if !is_common_noise_token(tok) && best.is_none_or(|b| tok.len() > b.len()) {
                    best = Some(tok);
                }
            }
        }
    }
    best.map(|s| s.to_string())
}

/// Extracts the single best (longest non-noise, >= 4 chars) alphanumeric token for inverted indexing.
fn pick_index_token(pattern: &str) -> Option<String> {
    let bytes = pattern.as_bytes();
    let mut best: Option<&str> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && !bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        if i - start >= 4 {
            let tok = &pattern[start..i];
            if !is_common_noise_token(tok) && best.is_none_or(|b| tok.len() > b.len()) {
                best = Some(tok);
            }
        }
    }
    best.map(|s| s.to_string())
}

/// Iterates over every alphanumeric token (`len >= 4`) in `url_lower` with zero heap allocation.
fn for_each_url_token<F>(url_lower: &str, mut f: F)
where
    F: FnMut(&str) -> bool,
{
    let bytes = url_lower.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && !bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        if i - start >= 4 && f(&url_lower[start..i]) {
            return;
        }
    }
}

/// Extracts lowercase host (handling `http`/`https`/`ws`/`wss`, `userinfo@`, `[ipv6]`, and
/// trailing-dot FQDNs) and the slice immediately following the host.
fn split_url_host(url_lower: &str) -> Option<(&str, &str)> {
    let after_scheme = url_lower
        .strip_prefix("https://")
        .or_else(|| url_lower.strip_prefix("http://"))
        .or_else(|| url_lower.strip_prefix("wss://"))
        .or_else(|| url_lower.strip_prefix("ws://"))?;
    let auth_end = after_scheme
        .bytes()
        .position(|b| matches!(b, b'/' | b'?' | b'#'))
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..auth_end];
    let host_port = match authority.rfind('@') {
        Some(at) => &authority[at + 1..],
        None => authority,
    };
    let (raw_host, port_offset) = if host_port.starts_with('[') {
        let close = host_port.find(']')?;
        (&host_port[..=close], close + 1)
    } else {
        let end = host_port.find(':').unwrap_or(host_port.len());
        (&host_port[..end], end)
    };
    let host = raw_host.trim_end_matches('.');
    if host.is_empty() {
        return None;
    }
    // Offset in `after_scheme` right after the host (pointing at `:port`, `/path`, `?query`, or EOF)
    let host_start_in_after = host_port.as_ptr() as usize - after_scheme.as_ptr() as usize;
    let after_host = &after_scheme[host_start_in_after + port_offset..];
    Some((host, after_host))
}

impl AdblockEngine {
    fn build(
        cache_dir: Option<&Path>,
        custom_domains: &[String],
        allowed_domains: &[String],
    ) -> Self {
        let mut user_allowed_domains: HashSet<String> = HashSet::new();
        for d in allowed_domains {
            let norm = normalize_domain(d);
            if !norm.is_empty() && norm.contains('.') {
                user_allowed_domains.insert(norm);
            }
        }

        let mut custom_blocked_domains: HashSet<String> = HashSet::new();
        for d in custom_domains {
            let norm = normalize_domain(d);
            if !norm.is_empty() && norm.contains('.') && !is_domain_allowed(&norm, &user_allowed_domains) {
                custom_blocked_domains.insert(norm);
            }
        }

        let mut pure_blocked_domains: HashSet<String> = HashSet::new();
        for &d in BLOCKED_DOMAINS {
            let norm = normalize_domain(d);
            if !norm.is_empty() && !is_protected_root(&norm) {
                pure_blocked_domains.insert(norm);
            }
        }

        let mut domain_block_rules: HashMap<String, Vec<NetRule>> = HashMap::new();
        for &(dom, excludes) in BUILTIN_THIRD_PARTY_DOMAINS {
            let norm = normalize_domain(dom);
            if !norm.is_empty() {
                domain_block_rules.entry(norm).or_default().push(NetRule {
                    pattern: String::new(),
                    anchor_start: true,
                    anchor_end: false,
                    types: TYPE_ALL,
                    third_party: Some(true),
                    include_domains: Vec::new(),
                    exclude_domains: excludes.iter().map(|s| (*s).to_string()).collect(),
                    important: false,
                });
            }
        }
        // Built-in Spotify Web Player ad API path rules (blocks audio/banner ads on all regional spclient subdomains
        // without touching music streams, DRM, or login)
        for sp_path in ["/ads/", "/ad-logic/"] {
            domain_block_rules
                .entry("spotify.com".to_string())
                .or_default()
                .push(NetRule {
                    pattern: sp_path.to_string(),
                    anchor_start: true,
                    anchor_end: false,
                    types: TYPE_ALL,
                    third_party: None,
                    include_domains: Vec::new(),
                    exclude_domains: Vec::new(),
                    important: false,
                });
        }
        let mut domain_allow_rules: HashMap<String, Vec<NetRule>> = HashMap::new();
        let mut pattern_block_pool: Vec<NetRule> = Vec::new();
        let mut pattern_block_index: HashMap<String, Vec<u32>> = HashMap::new();
        let mut unindexed_pattern_blocks: Vec<NetRule> = Vec::new();
        let mut pattern_allow_pool: Vec<NetRule> = Vec::new();
        let mut pattern_allow_index: HashMap<String, Vec<u32>> = HashMap::new();
        let mut document_exceptions: HashSet<String> = HashSet::new();
        let mut generichide_hosts: HashSet<String> = HashSet::new();
        for yt_host in ["youtube.com", "youtube-nocookie.com", "youtu.be", "youtubekids.com"] {
            generichide_hosts.insert(yt_host.to_string());
        }
        let mut elemhide_hosts: HashSet<String> = HashSet::new();

        // Seed built-in URL fragments into pattern index (keeping short/unindexable ones like `/ads.js`)
        for &frag in BLOCKED_URL_FRAGMENTS {
            let pat = frag.to_ascii_lowercase();
            let rule = NetRule {
                pattern: pat.clone(),
                anchor_start: false,
                anchor_end: false,
                types: TYPE_ALL,
                third_party: None,
                include_domains: Vec::new(),
                exclude_domains: Vec::new(),
                important: false,
            };
            // Only index if the token is bounded on both sides inside the pattern (otherwise `/popunder` misses `/popunder2.js`)
            if let Some(tok) = pick_bounded_index_token(&pat) {
                let idx = pattern_block_pool.len() as u32;
                pattern_block_pool.push(rule);
                pattern_block_index.entry(tok).or_default().push(idx);
            } else {
                unindexed_pattern_blocks.push(rule);
            }
        }

        let mut cosmetic_by_host: HashMap<String, Vec<String>> = HashMap::new();
        let mut cosmetic_exceptions_by_host: HashMap<String, HashSet<String>> = HashMap::new();
        let mut global_cosmetic_exceptions: HashSet<String> = HashSet::new();
        let mut procedural_by_host: HashMap<String, Vec<ProceduralRule>> = HashMap::new();

        // Seed built-in Korean & global site cosmetic rules first
        for (host, sels) in BUILTIN_SITE_COSMETIC {
            let entry = cosmetic_by_host.entry((*host).to_string()).or_default();
            for s in *sels {
                entry.push((*s).to_string());
            }
        }
        // Match uBlock Origin `youtube.com#@##player-ads`: hiding the `#player-ads` bait
        // container triggers YouTube's anti-adblock "Something went wrong" error.
        cosmetic_exceptions_by_host
            .entry("youtube.com".to_string())
            .or_default()
            .insert("#player-ads".to_string());

        let mut generic_cosmetic: Vec<String> = GLOBAL_COSMETIC_SELECTORS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let mut generic_seen: HashSet<String> = generic_cosmetic.iter().cloned().collect();

        let mut list_kr_generic: Vec<String> = Vec::new();
        let mut easylist_generic: Vec<String> = Vec::new();
        let mut cookie_generic: Vec<String> = Vec::new();

        let mut easylist_rules = 0usize;
        let mut easyprivacy_rules = 0usize;
        let mut list_kr_rules = 0usize;
        let mut peter_lowe_rules = 0usize;
        let mut hagezi_rules = 0usize;
        let mut cookie_rules = 0usize;

        let mut merge_parsed = |parsed: ParsedFilterList, target_generic: Option<&mut Vec<String>>| {
            for d in parsed.pure_block_domains {
                if !is_protected_root(&d) {
                    pure_blocked_domains.insert(d);
                }
            }
            for (d, rules) in parsed.domain_block_rules {
                domain_block_rules.entry(d).or_default().extend(rules);
            }
            for (d, rules) in parsed.domain_allow_rules {
                domain_allow_rules.entry(d).or_default().extend(rules);
            }
            for r in parsed.pattern_block_rules {
                if let Some(tok) = pick_index_token(&r.pattern) {
                    let idx = pattern_block_pool.len() as u32;
                    pattern_block_pool.push(r);
                    pattern_block_index.entry(tok).or_default().push(idx);
                }
            }
            for r in parsed.pattern_allow_rules {
                if let Some(tok) = pick_index_token(&r.pattern) {
                    let idx = pattern_allow_pool.len() as u32;
                    pattern_allow_pool.push(r);
                    pattern_allow_index.entry(tok).or_default().push(idx);
                }
            }
            for d in parsed.document_exceptions {
                document_exceptions.insert(d);
            }
            for d in parsed.generichide_hosts {
                generichide_hosts.insert(d);
            }
            for d in parsed.elemhide_hosts {
                elemhide_hosts.insert(d);
            }
            if let Some(gvec) = target_generic {
                gvec.extend(parsed.generic_cosmetic);
            }
            for (h, sels) in parsed.cosmetic_by_host {
                cosmetic_by_host.entry(h).or_default().extend(sels);
            }
            for (h, exs) in parsed.cosmetic_exceptions {
                cosmetic_exceptions_by_host.entry(h).or_default().extend(exs);
            }
            for ex in parsed.global_cosmetic_exceptions {
                global_cosmetic_exceptions.insert(ex);
            }
            for (h, prs) in parsed.procedural_by_host {
                procedural_by_host.entry(h).or_default().extend(prs);
            }
        };

        if let Some(dir) = cache_dir {
            // 1. List-KR (highest priority for Korean cosmetic + network rules)
            if let Ok(text) = fs::read_to_string(dir.join("list_kr.txt")) {
                let parsed = parse_abp_filter_list(&text);
                list_kr_rules = parsed.total_accepted();
                merge_parsed(parsed, Some(&mut list_kr_generic));
            }
            // 2. EasyList (global ads: network + generic & site cosmetic)
            if let Ok(text) = fs::read_to_string(dir.join("easylist.txt")) {
                let parsed = parse_abp_filter_list(&text);
                easylist_rules = parsed.total_accepted();
                merge_parsed(parsed, Some(&mut easylist_generic));
            }
            // 3. EasyPrivacy (global trackers, beacons, pixels)
            if let Ok(text) = fs::read_to_string(dir.join("easyprivacy.txt")) {
                let parsed = parse_abp_filter_list(&text);
                easyprivacy_rules = parsed.total_accepted();
                merge_parsed(parsed, None);
            }
            // 4. Peter Lowe (ad/tracking server host list)
            if let Ok(text) = fs::read_to_string(dir.join("peter_lowe.txt")) {
                let parsed = parse_abp_filter_list(&text);
                peter_lowe_rules = parsed.total_accepted();
                merge_parsed(parsed, None);
            }
            // 5. HaGeZi Multi Normal / AdGuard DNS (comprehensive ad, tracker & telemetry host list)
            if let Ok(text) = fs::read_to_string(dir.join("hagezi_light.txt")) {
                let parsed = parse_abp_filter_list(&text);
                hagezi_rules = parsed.total_accepted();
                merge_parsed(parsed, None);
            }
            // 6. Fanboy's Cookie Monster / AdGuard Cookie Notices (CMP & cookie banner network + cosmetic)
            if let Ok(text) = fs::read_to_string(dir.join("cookie_list.txt")) {
                let parsed = parse_abp_filter_list(&text);
                cookie_rules = parsed.total_accepted();
                merge_parsed(parsed, Some(&mut cookie_generic));
            }
        }

        // Assemble prioritized generic cosmetic rules: Global built-in -> List-KR -> CookieList -> EasyList
        for sel in list_kr_generic {
            if generic_cosmetic.len() >= MAX_GENERIC_COSMETIC {
                break;
            }
            if !global_cosmetic_exceptions.contains(&sel) && generic_seen.insert(sel.clone()) {
                generic_cosmetic.push(sel);
            }
        }
        // Include high-signal cookie banner generic selectors (capped so EasyList retains budget)
        let cookie_cap = (generic_cosmetic.len() + 350).min(MAX_GENERIC_COSMETIC);
        for sel in cookie_generic {
            if generic_cosmetic.len() >= cookie_cap {
                break;
            }
            if !global_cosmetic_exceptions.contains(&sel) && generic_seen.insert(sel.clone()) {
                generic_cosmetic.push(sel);
            }
        }
        // Prioritize fast Blink-indexed generic selectors from EasyList (#id, iframe/ins/a[href], .ad/.sponsor/.banner)
        let mut easylist_rest = Vec::new();
        for sel in easylist_generic {
            if generic_cosmetic.len() >= MAX_GENERIC_COSMETIC {
                break;
            }
            if global_cosmetic_exceptions.contains(&sel) {
                continue;
            }
            let high_signal = sel.starts_with('#')
                || sel.starts_with("iframe[")
                || sel.starts_with("ins.")
                || sel.starts_with("div[id^=")
                || sel.starts_with("a[href")
                || sel.contains("adsbygoogle")
                || sel.contains("doubleclick")
                || sel.contains("taboola")
                || sel.contains("outbrain")
                || sel.contains("criteo")
                || sel.contains("sponsor")
                || sel.contains("ad-banner")
                || sel.contains("ad_banner");
            if high_signal {
                if generic_seen.insert(sel.clone()) {
                    generic_cosmetic.push(sel);
                }
            } else {
                easylist_rest.push(sel);
            }
        }
        for sel in easylist_rest {
            if generic_cosmetic.len() >= MAX_GENERIC_COSMETIC {
                break;
            }
            if generic_seen.insert(sel.clone()) {
                generic_cosmetic.push(sel);
            }
        }

        // Deduplicate & apply exceptions per host for domain cosmetic rules
        let mut total_cosmetic_rules = generic_cosmetic.len();
        for (host, sels) in &mut cosmetic_by_host {
            let ex_set = cosmetic_exceptions_by_host.get(host);
            let mut seen = HashSet::new();
            sels.retain(|s| {
                if global_cosmetic_exceptions.contains(s) {
                    return false;
                }
                if let Some(ex) = ex_set {
                    if ex.contains(s) {
                        return false;
                    }
                }
                seen.insert(s.clone())
            });
            if sels.len() > MAX_HOST_COSMETIC {
                sels.truncate(MAX_HOST_COSMETIC);
            }
            total_cosmetic_rules += sels.len();
        }

        let mut total_procedural_rules = 0usize;
        for prs in procedural_by_host.values_mut() {
            let mut seen = HashSet::new();
            prs.retain(|p| seen.insert((p.base.clone(), p.text.clone(), p.upward_n, p.upward_sel.clone())));
            if prs.len() > MAX_HOST_PROCEDURAL {
                prs.truncate(MAX_HOST_PROCEDURAL);
            }
            total_procedural_rules += prs.len();
        }

        let domain_rule_count: usize = domain_block_rules.values().map(Vec::len).sum();
        let allow_rule_count: usize =
            domain_allow_rules.values().map(Vec::len).sum::<usize>() + pattern_allow_pool.len();
        let network_rules = pure_blocked_domains.len()
            + custom_blocked_domains.len()
            + domain_rule_count
            + pattern_block_pool.len()
            + unindexed_pattern_blocks.len()
            + allow_rule_count;
        let network_domains =
            pure_blocked_domains.len() + custom_blocked_domains.len() + domain_block_rules.len();

        let stats = AdblockStats {
            network_rules,
            network_domains,
            cosmetic_hosts: cosmetic_by_host.len(),
            cosmetic_rules: total_cosmetic_rules + total_procedural_rules,
            procedural_rules: total_procedural_rules,
            easylist_rules,
            easyprivacy_rules,
            list_kr_rules,
            peter_lowe_rules,
            hagezi_rules,
            cookie_rules,
        };

        Self {
            pure_blocked_domains,
            custom_blocked_domains,
            user_allowed_domains,
            domain_block_rules,
            domain_allow_rules,
            pattern_block_pool,
            pattern_block_index,
            unindexed_pattern_blocks,
            pattern_allow_pool,
            pattern_allow_index,
            document_exceptions,
            generichide_hosts,
            elemhide_hosts,
            generic_cosmetic,
            cosmetic_exceptions_by_host,
            cosmetic_by_host,
            procedural_by_host,
            stats,
        }
    }

    fn evaluate_request(&self, req_url: &str, page_host: &str, res_type: u16) -> BlockAction {
        let url_lower = req_url.to_ascii_lowercase();
        let Some((req_host, after_host)) = split_url_host(&url_lower) else {
            return BlockAction::Allow;
        };
        if req_host == "localhost"
            || req_host == "127.0.0.1"
            || req_host == "[::1]"
            || req_host == "cbrowser.example"
            || req_host.ends_with(".local")
        {
            return BlockAction::Allow;
        }
        let page_lower = page_host.to_ascii_lowercase();

        // 1. User 1-click Shield exceptions always win
        if !self.user_allowed_domains.is_empty() && is_domain_allowed(req_host, &self.user_allowed_domains) {
            return BlockAction::Allow;
        }
        // 2. Document-level filter list exception for current page host
        if !page_lower.is_empty()
            && !self.document_exceptions.is_empty()
            && is_domain_allowed(&page_lower, &self.document_exceptions)
        {
            return BlockAction::Allow;
        }

        // 2b. Spotify Web Player audio ad `$media` redirect -> 1.0s silent MP4
        //     (Real music streams use DRM XHR/MSE, while audio ads use plain `<audio>` `$media`.)
        if is_spotify_audio_ad_media(req_host, after_host, &page_lower, res_type) {
            return BlockAction::SilentAudio;
        }

        // 2c. Never block essential YouTube playback / PoToken / BotGuard attestation endpoints
        //     (blocking `jnn-pa.googleapis.com` or `api/stats/qoe` triggers YouTube "Something went wrong").
        if is_youtube_playback_essential(req_host, after_host, &page_lower) {
            return BlockAction::Allow;
        }

        let is_3p = !page_lower.is_empty()
            && registrable_domain(req_host) != registrable_domain(&page_lower);

        let mut matched_normal = false;
        let mut matched_important = false;

        // 3. Walk request host suffixes for O(1) pure domain & domain-anchored rules
        let mut cand = req_host;
        loop {
            if self.custom_blocked_domains.contains(cand) {
                matched_important = true;
                break;
            }
            if !matched_normal && self.pure_blocked_domains.contains(cand) && !is_protected_root(req_host) {
                matched_normal = true;
            }
            if let Some(rules) = self.domain_block_rules.get(cand) {
                for r in rules {
                    if !r.important && matched_normal {
                        continue;
                    }
                    // Protect exact root domains against whole-domain (empty pattern) rules
                    if r.pattern.is_empty() && is_protected_root(req_host) {
                        continue;
                    }
                    if r.matches_meta(&page_lower, res_type, is_3p)
                        && r.matches_haystack(after_host)
                    {
                        if r.important {
                            matched_important = true;
                            break;
                        }
                        matched_normal = true;
                    }
                }
                if matched_important {
                    break;
                }
            }
            match cand.find('.') {
                Some(dot) => {
                    cand = &cand[dot + 1..];
                    if !cand.contains('.') {
                        break;
                    }
                }
                None => break,
            }
        }

        // 4. Token-indexed + unindexed generic URL pattern rules (only when not already `$important` matched)
        if !matched_important && !self.pattern_block_index.is_empty() {
            for_each_url_token(&url_lower, |tok| {
                if let Some(ids) = self.pattern_block_index.get(tok) {
                    for &id in ids {
                        let r = &self.pattern_block_pool[id as usize];
                        if !r.important && matched_normal {
                            continue;
                        }
                        if r.matches_meta(&page_lower, res_type, is_3p)
                            && r.matches_haystack(&url_lower)
                        {
                            if r.important {
                                matched_important = true;
                                return true;
                            }
                            matched_normal = true;
                        }
                    }
                }
                false
            });
        }
        if !matched_important && !self.unindexed_pattern_blocks.is_empty() {
            for r in &self.unindexed_pattern_blocks {
                if !r.important && matched_normal {
                    continue;
                }
                if r.matches_meta(&page_lower, res_type, is_3p) && r.matches_haystack(&url_lower) {
                    if r.important {
                        matched_important = true;
                        break;
                    }
                    matched_normal = true;
                }
            }
        }

        if !matched_normal && !matched_important {
            return BlockAction::Allow;
        }

        // 5. Exception rules (`@@...`) unless overridden by `$important`
        if !matched_important {
            let mut ex_cand = req_host;
            loop {
                if let Some(rules) = self.domain_allow_rules.get(ex_cand) {
                    for r in rules {
                        if r.matches_meta(&page_lower, res_type, is_3p)
                            && r.matches_haystack(after_host)
                        {
                            return BlockAction::Allow;
                        }
                    }
                }
                match ex_cand.find('.') {
                    Some(dot) => {
                        ex_cand = &ex_cand[dot + 1..];
                        if !ex_cand.contains('.') {
                            break;
                        }
                    }
                    None => break,
                }
            }

            if !self.pattern_allow_index.is_empty() {
                let mut allowed = false;
                for_each_url_token(&url_lower, |tok| {
                    if let Some(ids) = self.pattern_allow_index.get(tok) {
                        for &id in ids {
                            let r = &self.pattern_allow_pool[id as usize];
                            if r.matches_meta(&page_lower, res_type, is_3p)
                                && r.matches_haystack(&url_lower)
                            {
                                allowed = true;
                                return true;
                            }
                        }
                    }
                    false
                });
                if allowed {
                    return BlockAction::Allow;
                }
            }
        }

        // Never hard-fail an intercepted `$media` ad on Spotify Web (`ERR_BLOCKED_BY_CLIENT` stalls the
        // player until page refresh); fulfill with our 1.0s silent MP4 so the ad slot advances cleanly.
        if res_type == TYPE_MEDIA && host_matches_domain(&page_lower, "spotify.com") {
            return BlockAction::SilentAudio;
        }

        BlockAction::Block
    }
}

static ENGINE: OnceLock<RwLock<AdblockEngine>> = OnceLock::new();

fn engine_lock() -> &'static RwLock<AdblockEngine> {
    ENGINE.get_or_init(|| RwLock::new(AdblockEngine::build(None, &[], &[])))
}

/// Initializes or rebuilds the global adblock engine from cached filter lists and user rules.
/// Drops the old engine outside the write lock to avoid blocking network requests during deallocation.
pub fn reload_engine(
    cache_dir: &Path,
    custom_domains: &[String],
    allowed_domains: &[String],
) -> AdblockStats {
    let built = AdblockEngine::build(Some(cache_dir), custom_domains, allowed_domains);
    let stats = built.stats.clone();
    let old = engine_lock()
        .write()
        .ok()
        .map(|mut guard| std::mem::replace(&mut *guard, built));
    drop(old);
    stats
}

/// Fast O(1) in-place update of user custom blocked/allowed domains without reparsing 30MB of filter lists on the UI thread.
pub fn update_user_domains(custom_domains: &[String], allowed_domains: &[String]) -> AdblockStats {
    if let Ok(mut guard) = engine_lock().write() {
        guard.custom_blocked_domains.clear();
        for d in custom_domains {
            let norm = normalize_domain(d);
            if !norm.is_empty() && norm.contains('.') {
                guard.custom_blocked_domains.insert(norm);
            }
        }
        guard.user_allowed_domains.clear();
        for d in allowed_domains {
            let norm = normalize_domain(d);
            if !norm.is_empty() && norm.contains('.') {
                guard.user_allowed_domains.insert(norm);
            }
        }
        let domain_rule_count: usize = guard.domain_block_rules.values().map(Vec::len).sum();
        let allow_rule_count: usize = guard.domain_allow_rules.values().map(Vec::len).sum();
        guard.stats.network_rules = guard.pure_blocked_domains.len()
            + guard.custom_blocked_domains.len()
            + domain_rule_count
            + guard.pattern_block_pool.len()
            + guard.unindexed_pattern_blocks.len()
            + allow_rule_count;
        guard.stats.network_domains = guard.pure_blocked_domains.len()
            + guard.custom_blocked_domains.len()
            + guard.domain_block_rules.len();
        return guard.stats.clone();
    }
    engine_stats()
}

pub fn engine_stats() -> AdblockStats {
    engine_lock()
        .read()
        .map(|g| g.stats.clone())
        .unwrap_or_default()
}

/// Evaluates a subresource network request against the full EasyList + EasyPrivacy + List-KR + Peter Lowe engine.
pub fn should_block_request(req_url: &str, page_host: &str, res_type: u16) -> BlockAction {
    engine_lock()
        .read()
        .map(|g| g.evaluate_request(req_url, page_host, res_type))
        .unwrap_or(BlockAction::Allow)
}

/// Returns true if any core filter list file is missing on disk (triggers immediate update even if <24h).
pub fn needs_initial_download(cache_dir: &Path) -> bool {
    !cache_dir.join("easylist.txt").is_file()
        || !cache_dir.join("easyprivacy.txt").is_file()
        || !cache_dir.join("list_kr.txt").is_file()
        || !cache_dir.join("peter_lowe.txt").is_file()
        || !cache_dir.join("hagezi_light.txt").is_file()
        || !cache_dir.join("cookie_list.txt").is_file()
}

fn is_protected_root(domain: &str) -> bool {
    static PROTECTED_SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    let set = PROTECTED_SET.get_or_init(|| PROTECTED_ROOT_DOMAINS.iter().copied().collect());
    let base = domain.strip_prefix("www.").unwrap_or(domain);
    set.contains(base)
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
    pure_block_domains: Vec<String>,
    domain_block_rules: HashMap<String, Vec<NetRule>>,
    domain_allow_rules: HashMap<String, Vec<NetRule>>,
    pattern_block_rules: Vec<NetRule>,
    pattern_allow_rules: Vec<NetRule>,
    document_exceptions: Vec<String>,
    generichide_hosts: Vec<String>,
    elemhide_hosts: Vec<String>,
    generic_cosmetic: Vec<String>,
    cosmetic_by_host: HashMap<String, Vec<String>>,
    cosmetic_exceptions: HashMap<String, Vec<String>>,
    global_cosmetic_exceptions: Vec<String>,
    procedural_by_host: HashMap<String, Vec<ProceduralRule>>,
    accepted_count: usize,
}

impl ParsedFilterList {
    fn total_accepted(&self) -> usize {
        self.accepted_count
    }
}

/// Validates that `sel` is a safe standard CSS selector (blocks CSS injection via `@import`, `;`,
/// `{`, `}`, comments `/*`, newlines, unbalanced quotes/brackets, and overly broad `*`/`html`/`body`).
pub fn is_valid_standard_css_selector(sel: &str) -> bool {
    let s = sel.trim();
    if s.is_empty() || s.len() > 260 {
        return false;
    }
    if s == "*" || s.eq_ignore_ascii_case("html") || s.eq_ignore_ascii_case("body") {
        return false;
    }
    if s.bytes()
        .any(|b| matches!(b, b'{' | b'}' | b';' | b'@' | b'\r' | b'\n' | b'\0'))
        || s.contains("/*")
        || s.contains("*/")
        || s.contains("</")
    {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    const UNSUPPORTED: &[&str] = &[
        ":-abp-",
        ":has-text(",
        ":contains(",
        ":matches-css(",
        ":matches-css-before(",
        ":matches-css-after(",
        ":matches-attr(",
        ":matches-media(",
        ":xpath(",
        ":upward(",
        ":nth-ancestor(",
        ":remove(",
        ":remove-attr(",
        ":remove-class(",
        ":style(",
        ":watch-attr(",
        ":matches-path(",
        ":min-text-length(",
        ":others(",
    ];
    if UNSUPPORTED.iter().any(|bad| lower.contains(bad)) {
        return false;
    }
    // Verify balanced quotes, brackets, and parentheses so selectors cannot break out of a chunk
    let mut in_quote: Option<u8> = None;
    let mut escaped = false;
    let mut parens: i32 = 0;
    let mut brackets: i32 = 0;
    for b in s.bytes() {
        if escaped {
            escaped = false;
            continue;
        }
        if b == b'\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = in_quote {
            if b == q {
                in_quote = None;
            }
            continue;
        }
        match b {
            b'"' | b'\'' => in_quote = Some(b),
            b'(' => parens += 1,
            b')' => {
                parens -= 1;
                if parens < 0 {
                    return false;
                }
            }
            b'[' => brackets += 1,
            b']' => {
                brackets -= 1;
                if brackets < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    !escaped && in_quote.is_none() && parens == 0 && brackets == 0
}

/// Parses safe domain-scoped procedural rules like `div.card:has-text(광고)` or `span:has-text(AD):upward(tr)`.
fn parse_procedural_rule(sel: &str) -> Option<ProceduralRule> {
    let s = sel.trim();
    if s.len() > 240 || s.contains('{') || s.contains('}') {
        return None;
    }
    // Reject unsupported extended operators
    let lower = s.to_ascii_lowercase();
    for bad in [
        ":matches-css(",
        ":matches-css-before(",
        ":matches-css-after(",
        ":matches-attr(",
        ":matches-media(",
        ":xpath(",
        ":remove(",
        ":remove-attr(",
        ":remove-class(",
        ":nth-ancestor(",
        ":style(",
        ":watch-attr(",
        ":matches-path(",
        ":min-text-length(",
        ":others(",
        ":-abp-has(",
    ] {
        if lower.contains(bad) {
            return None;
        }
    }

    let (before_up, upward_n, upward_sel) = if let Some(up_pos) = s.rfind(":upward(") {
        if !s.ends_with(')') {
            return None;
        }
        let arg = s[up_pos + 8..s.len() - 1].trim();
        let before = &s[..up_pos];
        if let Ok(n) = arg.parse::<u8>() {
            if n == 0 || n > 10 {
                return None;
            }
            (before, n, String::new())
        } else if is_valid_standard_css_selector(arg) {
            (before, 0, arg.to_string())
        } else {
            return None;
        }
    } else {
        (s, 0, String::new())
    };

    let (base, text_raw) = if let Some(p) = before_up.find(":has-text(") {
        if !before_up.ends_with(')') {
            return None;
        }
        let inner = &before_up[p + 10..before_up.len() - 1];
        // Reject chained pseudo-classes like `:has-text(AD):not(...)`
        if inner.contains(')') {
            return None;
        }
        (&before_up[..p], inner)
    } else {
        let p = before_up.find(":-abp-contains(")?;
        if !before_up.ends_with(')') {
            return None;
        }
        let inner = &before_up[p + 15..before_up.len() - 1];
        if inner.contains(')') {
            return None;
        }
        (&before_up[..p], inner)
    };

    let base = base.trim();
    if base.is_empty()
        || base == "*"
        || base.eq_ignore_ascii_case("body")
        || base.eq_ignore_ascii_case("html")
        || !is_valid_standard_css_selector(base)
    {
        return None;
    }
    let text = text_raw.trim().trim_matches('"').trim_matches('\'');
    // Skip regex patterns `/.../` and overly short 1-char needles
    if text.len() < 2 || (text.starts_with('/') && text.ends_with('/')) {
        return None;
    }
    Some(ProceduralRule {
        base: base.to_string(),
        text: text.to_string(),
        upward_n,
        upward_sel,
    })
}

struct ParsedModifiers {
    types: u16,
    third_party: Option<bool>,
    include_domains: Vec<String>,
    exclude_domains: Vec<String>,
    important: bool,
    is_document_only: bool,
    is_generichide: bool,
    is_elemhide: bool,
}

fn parse_modifiers(opts_str: &str, is_exception: bool) -> Option<ParsedModifiers> {
    let mut pos_types: u16 = 0;
    let mut neg_types: u16 = 0;
    let mut third_party: Option<bool> = None;
    let mut include_domains: Vec<String> = Vec::new();
    let mut exclude_domains: Vec<String> = Vec::new();
    let mut saw_positive_domain = false;
    let mut important = false;
    let mut has_document = false;
    let mut has_generichide = false;
    let mut has_elemhide = false;

    for raw in opts_str.split(',') {
        let opt = raw.trim();
        if opt.is_empty() {
            continue;
        }
        let opt_l = opt.to_ascii_lowercase();
        match opt_l.as_str() {
            "third-party" | "3p" => third_party = Some(true),
            "~third-party" | "1p" | "first-party" => third_party = Some(false),
            "script" => pos_types |= TYPE_SCRIPT,
            "~script" => neg_types |= TYPE_SCRIPT,
            "image" => pos_types |= TYPE_IMAGE,
            "~image" => neg_types |= TYPE_IMAGE,
            "stylesheet" | "css" => pos_types |= TYPE_STYLESHEET,
            "~stylesheet" | "~css" => neg_types |= TYPE_STYLESHEET,
            "xmlhttprequest" | "xhr" | "fetch" => pos_types |= TYPE_XHR,
            "~xmlhttprequest" | "~xhr" | "~fetch" => neg_types |= TYPE_XHR,
            "subdocument" | "frame" => pos_types |= TYPE_SUBDOCUMENT,
            "~subdocument" | "~frame" => neg_types |= TYPE_SUBDOCUMENT,
            "media" => pos_types |= TYPE_MEDIA,
            "~media" => neg_types |= TYPE_MEDIA,
            "font" => pos_types |= TYPE_FONT,
            "~font" => neg_types |= TYPE_FONT,
            "ping" | "beacon" => pos_types |= TYPE_PING,
            "~ping" | "~beacon" => neg_types |= TYPE_PING,
            "other" | "object" | "object-subrequest" | "websocket" => pos_types |= TYPE_OTHER,
            "~other" | "~object" | "~object-subrequest" | "~websocket" => neg_types |= TYPE_OTHER,
            "all" => pos_types |= TYPE_ALL,
            "important" => important = true,
            "match-case" | "~match-case" => {}
            "document" | "doc" => {
                if is_exception {
                    has_document = true;
                } else {
                    return None;
                }
            }
            "generichide" | "ghide" => {
                if is_exception {
                    has_generichide = true;
                } else {
                    return None;
                }
            }
            "elemhide" | "ehide" => {
                if is_exception {
                    has_elemhide = true;
                } else {
                    return None;
                }
            }
            "specifichide" | "shide" | "genericblock" => {
                return None;
            }
            "badfilter" | "popup" | "popunder" | "strict1p" | "strict3p" | "inline-script"
            | "inline-font" | "webrtc" | "empty" | "mp4" | "noop" => {
                return None;
            }
            _ => {
                if let Some(dom_list) = opt_l
                    .strip_prefix("domain=")
                    .or_else(|| opt_l.strip_prefix("from="))
                {
                    for raw_d in dom_list.split('|') {
                        let raw_d = raw_d.trim();
                        if raw_d.is_empty() {
                            continue;
                        }
                        if let Some(neg) = raw_d.strip_prefix('~') {
                            if neg.contains('*') || neg.starts_with('/') {
                                continue;
                            }
                            let d = normalize_domain(neg);
                            if !d.is_empty() && d.contains('.') {
                                exclude_domains.push(d);
                            }
                        } else {
                            saw_positive_domain = true;
                            if raw_d.contains('*') || raw_d.starts_with('/') {
                                continue;
                            }
                            let d = normalize_domain(raw_d);
                            if !d.is_empty() && d.contains('.') {
                                include_domains.push(d);
                            }
                        }
                    }
                } else if opt_l.starts_with("redirect=") {
                    // Treat `$redirect=` as a normal block rule (our surrogate stubs handle major scripts)
                } else {
                    // Skip rules with unsupported modifiers (`$csp=`, `$removeparam=`, `$header=`, `$denyallow=`, `$redirect-rule=`, etc.)
                    return None;
                }
            }
        }
    }

    // Critical safety: if a rule specified positive domain restrictions (e.g. `$domain=google.*`)
    // and NONE survived normalization, NEVER widen it to a global rule!
    if saw_positive_domain && include_domains.is_empty() {
        return None;
    }

    let types = if pos_types != 0 {
        pos_types & !neg_types
    } else {
        TYPE_ALL & !neg_types
    };
    let is_document_only = has_document && pos_types == 0 && neg_types == 0;
    let is_generichide = has_generichide && !has_document && pos_types == 0 && neg_types == 0;
    let is_elemhide = has_elemhide && !has_document && pos_types == 0 && neg_types == 0;
    if types == 0 && !is_document_only && !is_generichide && !is_elemhide {
        return None;
    }

    Some(ParsedModifiers {
        types,
        third_party,
        include_domains,
        exclude_domains,
        important,
        is_document_only,
        is_generichide,
        is_elemhide,
    })
}

/// Splits a network rule into `(pattern_part, optional_options_part)` safely (ignoring `$` inside regexes).
fn split_network_options(rule: &str) -> (&str, Option<&str>) {
    if let Some(pos) = rule.rfind('$') {
        let opts = &rule[pos + 1..];
        // Valid ABP options never contain `/` unless inside `domain=/regex/`
        if !opts.is_empty() && !opts.contains("://") && !opts.contains(' ') {
            return (&rule[..pos], Some(opts));
        }
    }
    (rule, None)
}

fn parse_abp_filter_list(text: &str) -> ParsedFilterList {
    let mut out = ParsedFilterList {
        pure_block_domains: Vec::new(),
        domain_block_rules: HashMap::new(),
        domain_allow_rules: HashMap::new(),
        pattern_block_rules: Vec::new(),
        pattern_allow_rules: Vec::new(),
        document_exceptions: Vec::new(),
        generichide_hosts: Vec::new(),
        elemhide_hosts: Vec::new(),
        generic_cosmetic: Vec::new(),
        cosmetic_by_host: HashMap::new(),
        cosmetic_exceptions: HashMap::new(),
        global_cosmetic_exceptions: Vec::new(),
        procedural_by_host: HashMap::new(),
        accepted_count: 0,
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
            continue;
        }
        // Skip hosts-file comments (`# comment`) while keeping generic cosmetic rules (`##...` / `#@#...`)
        if line.starts_with('#') && !line.starts_with("##") && !line.starts_with("#@#") {
            continue;
        }

        // Skip scriptlets / CSS injection / HTML filtering (`#%#`, `#$#`, `#?#`, `$$`, `##+js`, `##^`, `#@?#`, etc.)
        if line.contains("#%#")
            || line.contains("#$#")
            || line.contains("#?#")
            || line.contains("#$?#")
            || line.contains("#@$#")
            || line.contains("#@%#")
            || line.contains("#@?#")
            || line.contains("#@#^")
            || line.contains("#@#+js(")
            || line.contains("$$")
            || line.contains("$@$")
            || line.contains("##+js(")
            || line.contains("##^")
        {
            continue;
        }

        // 1. Cosmetic exception: `host#@#selector` or global `#@#selector`
        if let Some((domains_part, sel)) = line.split_once("#@#") {
            let sel = sel.trim();
            if is_valid_standard_css_selector(sel) {
                if domains_part.is_empty() {
                    out.global_cosmetic_exceptions.push(sel.to_string());
                } else {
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
            }
            continue;
        }

        // 2. Cosmetic hiding rule: `##selector` (generic), `~host##selector`, or `host1,host2##selector`
        if let Some((domains_part, sel)) = line.split_once("##") {
            let sel = sel.trim();
            if sel.is_empty() {
                continue;
            }
            if domains_part.is_empty() {
                // Generic cosmetic rule (`##.ad-banner`, `###ad_top`, etc.)
                if is_valid_standard_css_selector(sel) {
                    out.generic_cosmetic.push(sel.to_string());
                    out.accepted_count += 1;
                }
                continue;
            }

            let mut inc_hosts = Vec::new();
            let mut exc_hosts = Vec::new();
            let mut saw_positive_host = false;
            for raw_h in domains_part.split(',') {
                let raw_h = raw_h.trim();
                if raw_h.is_empty() {
                    continue;
                }
                if let Some(neg) = raw_h.strip_prefix('~') {
                    let h = normalize_domain(neg);
                    if !h.is_empty() && h.contains('.') {
                        exc_hosts.push(h);
                    }
                } else {
                    saw_positive_host = true;
                    let h = normalize_domain(raw_h);
                    if !h.is_empty() && h.contains('.') {
                        inc_hosts.push(h);
                    }
                }
            }

            // Never promote a domain-scoped rule like `google.*,~mail.google.com##.ad` into a global rule!
            if saw_positive_host && inc_hosts.is_empty() {
                continue;
            }

            if inc_hosts.is_empty() && !exc_hosts.is_empty() {
                // Generic cosmetic rule with negated exclusions (`~example.com##.ad`)
                if is_valid_standard_css_selector(sel) {
                    out.generic_cosmetic.push(sel.to_string());
                    for ex in exc_hosts {
                        out.cosmetic_exceptions
                            .entry(ex)
                            .or_default()
                            .push(sel.to_string());
                    }
                    out.accepted_count += 1;
                }
            } else if !inc_hosts.is_empty() {
                if is_valid_standard_css_selector(sel) {
                    for h in inc_hosts {
                        out.cosmetic_by_host
                            .entry(h)
                            .or_default()
                            .push(sel.to_string());
                        out.accepted_count += 1;
                    }
                    for ex in exc_hosts {
                        out.cosmetic_exceptions
                            .entry(ex)
                            .or_default()
                            .push(sel.to_string());
                    }
                } else if let Some(proc_rule) = parse_procedural_rule(sel) {
                    for h in inc_hosts {
                        out.procedural_by_host
                            .entry(h)
                            .or_default()
                            .push(proc_rule.clone());
                        out.accepted_count += 1;
                    }
                }
            }
            continue;
        }

        // 3. Network rules (block & `@@` exception)
        let (is_exception, body) = if let Some(rest) = line.strip_prefix("@@") {
            (true, rest)
        } else {
            (false, line)
        };

        let (pat_raw, opts_opt) = split_network_options(body);
        let pat_raw = pat_raw.trim();
        if pat_raw.len() < 4 {
            continue;
        }
        // Skip regex network rules `/.../`
        if pat_raw.starts_with('/') && pat_raw.ends_with('/') && pat_raw.len() > 2 {
            continue;
        }

        let mods = match opts_opt {
            Some(o) => match parse_modifiers(o, is_exception) {
                Some(m) => m,
                None => continue,
            },
            None => ParsedModifiers {
                types: TYPE_ALL,
                third_party: None,
                include_domains: Vec::new(),
                exclude_domains: Vec::new(),
                important: false,
                is_document_only: false,
                is_generichide: false,
                is_elemhide: false,
            },
        };

        // 3a. Domain-anchored rule: `||domain.com...`
        if let Some(after_anchor) = pat_raw.strip_prefix("||") {
            let split_idx = after_anchor
                .bytes()
                .position(|b| matches!(b, b'^' | b'/' | b'*' | b'|' | b':' | b'?'))
                .unwrap_or(after_anchor.len());
            let dom_raw = &after_anchor[..split_idx];
            let dom = normalize_domain(dom_raw);
            if dom.is_empty() || !dom.contains('.') {
                continue;
            }
            let rest = &after_anchor[split_idx..];

            // Handle `@@||site.com^$document`, `$generichide`, and `$elemhide` properly
            // (only promote to global host exception when not restricted by `$domain=` or `$3p`)
            if is_exception
                && (rest.is_empty() || rest == "^")
                && mods.include_domains.is_empty()
                && mods.exclude_domains.is_empty()
                && mods.third_party.is_none()
            {
                if mods.is_document_only {
                    out.document_exceptions.push(dom);
                    out.accepted_count += 1;
                    continue;
                }
                if mods.is_generichide || mods.is_elemhide {
                    if mods.is_generichide {
                        out.generichide_hosts.push(dom.clone());
                    }
                    if mods.is_elemhide {
                        out.elemhide_hosts.push(dom);
                    }
                    continue;
                }
            }
            if mods.is_generichide || mods.is_elemhide {
                continue;
            }

            let is_whole_domain = rest.is_empty() || rest == "^" || rest == "/";
            let (mut pat_clean, anchor_end) = if is_whole_domain {
                (String::new(), false)
            } else {
                let mut r = rest.to_ascii_lowercase();
                let ae = if let Some(stripped) = r.strip_suffix('|') {
                    r = stripped.to_string();
                    true
                } else {
                    false
                };
                // Normalize `^/` prefix to `/` since after_host starts right after domain
                if let Some(stripped) = r.strip_prefix('^') {
                    if stripped.is_empty() {
                        (String::new(), false)
                    } else if stripped.starts_with('/') || stripped.starts_with('*') {
                        (stripped.to_string(), ae)
                    } else {
                        (r, ae)
                    }
                } else {
                    (r, ae)
                }
            };
            if pat_clean == "*" {
                pat_clean.clear();
            }

            let is_pure_unconditional = !is_exception
                && pat_clean.is_empty()
                && mods.types == TYPE_ALL
                && mods.third_party.is_none()
                && mods.include_domains.is_empty()
                && mods.exclude_domains.is_empty()
                && !mods.important;

            if is_pure_unconditional {
                out.pure_block_domains.push(dom);
                out.accepted_count += 1;
            } else {
                let rule = NetRule {
                    pattern: pat_clean,
                    anchor_start: true,
                    anchor_end,
                    types: mods.types,
                    third_party: mods.third_party,
                    include_domains: mods.include_domains,
                    exclude_domains: mods.exclude_domains,
                    important: mods.important,
                };
                if is_exception {
                    out.domain_allow_rules.entry(dom).or_default().push(rule);
                } else {
                    out.domain_block_rules.entry(dom).or_default().push(rule);
                }
                out.accepted_count += 1;
            }
            continue;
        }

        // 3b. Generic URL pattern rule (`/pagead/*`, `_ad_300x250.`, `|https://...`)
        if mods.is_document_only || mods.is_generichide || mods.is_elemhide {
            continue;
        }
        let mut p = pat_raw.to_ascii_lowercase();
        let anchor_start = if let Some(stripped) = p.strip_prefix('|') {
            p = stripped.to_string();
            true
        } else {
            false
        };
        let anchor_end = if let Some(stripped) = p.strip_suffix('|') {
            p = stripped.to_string();
            true
        } else {
            false
        };
        let p = p.trim_matches('*').to_string();
        if p.len() < 6 {
            continue;
        }
        if pick_index_token(&p).is_none() {
            continue;
        }
        let rule = NetRule {
            pattern: p,
            anchor_start,
            anchor_end,
            types: mods.types,
            third_party: mods.third_party,
            include_domains: mods.include_domains,
            exclude_domains: mods.exclude_domains,
            important: mods.important,
        };
        if is_exception {
            out.pattern_allow_rules.push(rule);
        } else {
            out.pattern_block_rules.push(rule);
        }
        out.accepted_count += 1;
    }

    out
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_valid_filter_list_body(text: &str) -> bool {
    let head = text.trim_start_matches('\u{feff}').trim_start();
    let head_lower: String = head.chars().take(64).collect::<String>().to_ascii_lowercase();
    !(head_lower.starts_with("<!doctype html")
        || head_lower.starts_with("<html")
        || head_lower.starts_with("<?xml"))
}

fn winhttp_fetch_text(host: &str, path: &str) -> Option<String> {
    let ua_w = to_wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36");
    let host_w = to_wide(host);
    let path_w = to_wide(path);

    unsafe {
        let h_session = WinHttpHandle(WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if h_session.0.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(h_session.0, 8_000, 8_000, 15_000, 25_000);
        let policy_bytes = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_le_bytes();
        let _ = WinHttpSetOption(
            Some(h_session.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy_bytes),
        );
        let decomp_bytes = (WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE).to_le_bytes();
        let _ = WinHttpSetOption(
            Some(h_session.0),
            WINHTTP_OPTION_DECOMPRESSION,
            Some(&decomp_bytes),
        );

        let h_connect = WinHttpHandle(WinHttpConnect(h_session.0, PCWSTR(host_w.as_ptr()), 443, 0));
        if h_connect.0.is_null() {
            return None;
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
            return None;
        }

        let ok = WinHttpSendRequest(h_request.0, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_request.0, std::ptr::null_mut()).is_ok();
        if !ok {
            return None;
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
            return None;
        }

        let mut body: Vec<u8> = Vec::with_capacity(512 * 1024);
        let mut chunk = vec![0u8; 65_536];
        const MAX_BYTES: usize = 24 * 1024 * 1024;
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request.0, &mut avail).is_err() {
                return None;
            }
            if avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(chunk.len());
            let mut read: u32 = 0;
            if WinHttpReadData(
                h_request.0,
                chunk.as_mut_ptr() as *mut std::ffi::c_void,
                to_read as u32,
                &mut read,
            )
            .is_err()
            {
                return None;
            }
            if read == 0 {
                break;
            }
            if body.len().saturating_add(read as usize) > MAX_BYTES {
                return None;
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }

        String::from_utf8(body)
            .ok()
            .filter(|s| is_valid_filter_list_body(s))
    }
}

/// Downloads EasyList, EasyPrivacy, List-KR (Korean), Peter Lowe, HaGeZi, and CookieList in parallel,
/// atomically persists them to `cache_dir`, reloads the live Rust ABP engine (preserving any
/// concurrent user-domain toggles), and posts an `AppAsyncEvent::AdblockUpdated` to `hwnd`.
pub fn spawn_filter_list_update(
    hwnd: HWND,
    _msg_id: u32,
    cache_dir: PathBuf,
    custom_domains: Vec<String>,
    allowed_domains: Vec<String>,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let _ = fs::create_dir_all(&cache_dir);

        let (el_text, ep_text, kr_text, pl_text, hz_text, ck_text) = std::thread::scope(|s| {
            let t_el = s.spawn(|| {
                winhttp_fetch_text("easylist.to", "/easylist/easylist.txt")
                    .filter(|t| t.len() > 200_000)
                    .or_else(|| {
                        winhttp_fetch_text(
                            "filters.adtidy.org",
                            "/extension/chromium/filters/2.txt",
                        )
                        .filter(|t| t.len() > 200_000)
                    })
            });
            let t_ep = s.spawn(|| {
                winhttp_fetch_text("easylist.to", "/easylist/easyprivacy.txt")
                    .filter(|t| t.len() > 100_000)
                    .or_else(|| {
                        winhttp_fetch_text(
                            "filters.adtidy.org",
                            "/extension/chromium/filters/3.txt",
                        )
                        .filter(|t| t.len() > 100_000)
                    })
            });
            let t_kr = s.spawn(|| {
                winhttp_fetch_text(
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
                })
            });
            let t_pl = s.spawn(|| {
                winhttp_fetch_text(
                    "pgl.yoyo.org",
                    "/adservers/serverlist.php?hostformat=adblockplus&showintro=0&mimetype=plaintext",
                )
                .filter(|t| t.len() > 2_000)
            });
            let t_hz = s.spawn(|| {
                winhttp_fetch_text(
                    "cdn.jsdelivr.net",
                    "/gh/hagezi/dns-blocklists@latest/adblock/multi.txt",
                )
                .filter(|t| t.len() > 200_000)
                .or_else(|| {
                    winhttp_fetch_text(
                        "cdn.jsdelivr.net",
                        "/gh/hagezi/dns-blocklists@latest/adblock/light.txt",
                    )
                    .filter(|t| t.len() > 100_000)
                })
                .or_else(|| {
                    winhttp_fetch_text(
                        "adguardteam.github.io",
                        "/AdGuardSDNSFilter/Filters/filter.txt",
                    )
                    .filter(|t| t.len() > 100_000)
                })
            });
            let t_ck = s.spawn(|| {
                winhttp_fetch_text("secure.fanboy.co.nz", "/fanboy-cookiemonster.txt")
                    .filter(|t| t.len() > 50_000)
                    .or_else(|| {
                        winhttp_fetch_text(
                            "filters.adtidy.org",
                            "/extension/chromium/filters/18.txt",
                        )
                        .filter(|t| t.len() > 50_000)
                    })
            });
            (
                t_el.join().ok().flatten(),
                t_ep.join().ok().flatten(),
                t_kr.join().ok().flatten(),
                t_pl.join().ok().flatten(),
                t_hz.join().ok().flatten(),
                t_ck.join().ok().flatten(),
            )
        });

        let mut updated_lists = Vec::new();
        if let Some(txt) = el_text {
            if crate::storage::write_file_atomic(&cache_dir.join("easylist.txt"), txt.as_bytes()).is_ok() {
                updated_lists.push("EasyList");
            }
        }
        if let Some(txt) = ep_text {
            if crate::storage::write_file_atomic(&cache_dir.join("easyprivacy.txt"), txt.as_bytes()).is_ok() {
                updated_lists.push("EasyPrivacy");
            }
        }
        if let Some(txt) = kr_text {
            if crate::storage::write_file_atomic(&cache_dir.join("list_kr.txt"), txt.as_bytes()).is_ok() {
                updated_lists.push("List-KR");
            }
        }
        if let Some(txt) = pl_text {
            if crate::storage::write_file_atomic(&cache_dir.join("peter_lowe.txt"), txt.as_bytes()).is_ok() {
                updated_lists.push("Peter Lowe");
            }
        }
        if let Some(txt) = hz_text {
            if crate::storage::write_file_atomic(&cache_dir.join("hagezi_light.txt"), txt.as_bytes()).is_ok() {
                updated_lists.push("HaGeZi");
            }
        }
        if let Some(txt) = ck_text {
            if crate::storage::write_file_atomic(&cache_dir.join("cookie_list.txt"), txt.as_bytes()).is_ok() {
                updated_lists.push("CookieList");
            }
        }

        // Preserve any user custom/allowed domain toggles made while downloading
        let mut built = AdblockEngine::build(Some(&cache_dir), &custom_domains, &allowed_domains);
        let stats = {
            let old = if let Ok(mut guard) = engine_lock().write() {
                if !guard.custom_blocked_domains.is_empty() || !guard.user_allowed_domains.is_empty() {
                    built.custom_blocked_domains = guard.custom_blocked_domains.clone();
                    built.user_allowed_domains = guard.user_allowed_domains.clone();
                }
                let st = built.stats.clone();
                let prev = std::mem::replace(&mut *guard, built);
                Some((prev, st))
            } else {
                None
            };
            match old {
                Some((prev, st)) => {
                    drop(prev);
                    st
                }
                None => engine_stats(),
            }
        };

        let ok = !updated_lists.is_empty();
        let message = if ok {
            format!(
                "광고 필터 업데이트 완료 ({} · 네트워크 {} / 코스메틱 {})",
                updated_lists.join(" + "),
                stats.network_rules,
                stats.cosmetic_rules
            )
        } else {
            "광고 필터 서버에 연결할 수 없어 기존 캐시 규칙을 유지합니다".to_string()
        };
        let updated_ms = crate::storage::now_millis();
        crate::window::post_async_event(
            HWND(hwnd_raw as *mut std::ffi::c_void),
            crate::window::AppAsyncEvent::AdblockUpdated(AdblockUpdateOutcome {
                ok,
                message,
                updated_ms,
            }),
        );
    });
}

pub fn extract_host(raw_url: &str) -> Option<String> {
    Url::parse(raw_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_end_matches('.').to_ascii_lowercase()))
}

pub fn is_host_whitelisted(host: &str, whitelist: &[String]) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    whitelist.iter().any(|w| {
        let wl = w.trim_end_matches('.').to_ascii_lowercase();
        !wl.is_empty() && host_matches_domain(&h, &wl)
    })
}

pub fn remove_matching_whitelist_entries(host: &str, whitelist: &mut Vec<String>) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    let before = whitelist.len();
    whitelist.retain(|w| {
        let wl = w.trim_end_matches('.').to_ascii_lowercase();
        wl.is_empty() || !host_matches_domain(&h, &wl)
    });
    whitelist.len() != before
}

/// Counts user custom cosmetic rules that apply to `host`.
pub fn count_custom_cosmetic_for_host(host: &str, custom_cosmetic: &[String]) -> usize {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    if h.is_empty() {
        return 0;
    }
    custom_cosmetic
        .iter()
        .filter(|rule| {
            if let Some((doms, _)) = rule.split_once("##") {
                doms.split(',').any(|d| {
                    let dl = d.trim().trim_end_matches('.').to_ascii_lowercase();
                    !dl.is_empty() && host_matches_domain(&h, &dl)
                })
            } else {
                false
            }
        })
        .count()
}

/// Generates a per-host cosmetic ad-hiding JS snippet combining prioritized generic rules,
/// built-in Korean/global site rules, EasyList + List-KR domain rules, user Element-Picker rules,
/// dynamic `<style>` persistence guard, and procedural `:has-text()` / `:upward()` hiding.
pub fn cosmetic_script_for_host(host: &str, custom_cosmetic: &[String]) -> String {
    let h = host.to_ascii_lowercase();
    let mut selectors: Vec<String> = Vec::with_capacity(512);
    let mut seen: HashSet<String> = HashSet::with_capacity(512);
    let mut procedural: Vec<ProceduralRule> = Vec::new();

    let mut candidates: Vec<&str> = Vec::new();
    if !h.is_empty() {
        candidates.push(h.as_str());
        let mut rest = h.as_str();
        while let Some(idx) = rest.find('.') {
            rest = &rest[idx + 1..];
            if rest.contains('.') {
                candidates.push(rest);
            }
        }
    }

    if let Ok(guard) = engine_lock().read() {
        let skip_all_cosmetic = !h.is_empty()
            && !guard.elemhide_hosts.is_empty()
            && is_domain_allowed(&h, &guard.elemhide_hosts);
        let skip_generic_cosmetic = skip_all_cosmetic
            || (!h.is_empty()
                && !guard.generichide_hosts.is_empty()
                && is_domain_allowed(&h, &guard.generichide_hosts));

        // Collect per-host cosmetic exceptions across host suffixes
        let mut host_ex: HashSet<&str> = HashSet::new();
        for cand in &candidates {
            if let Some(ex) = guard.cosmetic_exceptions_by_host.get(*cand) {
                for s in ex {
                    host_ex.insert(s.as_str());
                }
            }
        }

        // 1. Generic cosmetic selectors (skipped on `$generichide` / `$elemhide` hosts)
        if !skip_generic_cosmetic {
            for s in &guard.generic_cosmetic {
                if !host_ex.contains(s.as_str()) && seen.insert(s.clone()) {
                    selectors.push(s.clone());
                }
            }
        }

        // 2. Host-specific cosmetic & procedural rules (skipped only on `$elemhide` hosts)
        if !skip_all_cosmetic {
            for cand in &candidates {
                if let Some(sels) = guard.cosmetic_by_host.get(*cand) {
                    for s in sels {
                        if !host_ex.contains(s.as_str()) && seen.insert(s.clone()) {
                            selectors.push(s.clone());
                        }
                    }
                }
                if let Some(prs) = guard.procedural_by_host.get(*cand) {
                    for p in prs {
                        if procedural.len() < MAX_HOST_PROCEDURAL {
                            procedural.push(p.clone());
                        }
                    }
                }
            }
        }
    } else {
        for &s in GLOBAL_COSMETIC_SELECTORS {
            if seen.insert(s.to_string()) {
                selectors.push(s.to_string());
            }
        }
    }

    // 3. Apply user custom cosmetic rules (`host##selector` or global `##selector`)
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
                    let dl = d.trim().trim_end_matches('.').to_ascii_lowercase();
                    !dl.is_empty() && host_matches_domain(&h, &dl)
                })
            };
            if applies && seen.insert(sel.to_string()) {
                selectors.push(sel.to_string());
            }
        }
    }

    // Chunk selectors safely into CSS rules (prevents one quirky selector from invalidating all rules)
    let mut css = String::with_capacity(selectors.len() * 38);
    for chunk in selectors.chunks(20) {
        css.push_str(&chunk.join(",\n"));
        css.push_str(
            " {\n  display: none !important;\n  visibility: hidden !important;\n  height: 0 !important;\n  min-height: 0 !important;\n}\n",
        );
    }

    let css_json = serde_json::to_string(&css).unwrap_or_else(|_| "\"\"".to_string());
    let proc_json = if procedural.is_empty() {
        "[]".to_string()
    } else {
        serde_json::to_string(&procedural).unwrap_or_else(|_| "[]".to_string())
    };

    format!(
        r#"(function(){{
  const css={css_json};
  const procs={proc_json};
  const applyCss=()=>{{
    let st=document.getElementById('__cbrowser_adblock_css');
    if(!st){{
      st=document.createElement('style');
      st.id='__cbrowser_adblock_css';
      (document.head||document.documentElement).appendChild(st);
    }}
    if(st.textContent!==css) st.textContent=css;
  }};
  const hideEl=(el,r)=>{{
    if(!el||el.__crAdHid) return;
    const txt=(el.textContent||'');
    if(!txt.includes(r.text)) return;
    let target=el;
    if(r.upward_sel){{
      try{{ target=el.closest(r.upward_sel); }}catch{{ target=null; }}
    }}else if(r.upward_n>0){{
      let cur=el;
      for(let k=0;k<r.upward_n&&cur;k++) cur=cur.parentElement;
      target=cur;
    }}
    if(target&&target!==document.body&&target!==document.documentElement){{
      target.style.setProperty('display','none','important');
      target.style.setProperty('visibility','hidden','important');
      el.__crAdHid=true;
    }}
  }};
  const scanRoot=(root)=>{{
    if(!procs.length||!root||root.nodeType!==1) return;
    for(let i=0;i<procs.length;i++){{
      const r=procs[i];
      try{{ if(root.matches&&root.matches(r.base)) hideEl(root,r); }}catch{{}}
      let nodes;
      try{{ nodes=root.querySelectorAll(r.base); }}catch{{ continue; }}
      const lim=nodes.length>400?400:nodes.length;
      for(let j=0;j<lim;j++) hideEl(nodes[j],r);
    }}
  }};
  const boot=()=>{{
    applyCss();
    if(document.body) scanRoot(document.body);
    if(window.__crAdObserver){{
      try{{ window.__crAdObserver.disconnect(); }}catch{{}}
      window.__crAdObserver=null;
    }}
    const obsTarget=procs.length>0?document.documentElement:(document.head||document.documentElement);
    if(obsTarget){{
      let raf=0;
      let lastProcMs=0;
      let scanFull=false;
      const pendingRoots=new Set();
      const flushProcs=()=>{{
        raf=0;
        if(document.hidden) return;
        lastProcMs=performance.now();
        if(scanFull){{
          scanFull=false;
          pendingRoots.clear();
          if(document.body) scanRoot(document.body);
          return;
        }}
        if(!pendingRoots.size) return;
        const batch=Array.from(pendingRoots);
        pendingRoots.clear();
        for(let i=0;i<batch.length;i++){{
          const n=batch[i];
          if(n&&n.isConnected) scanRoot(n);
        }}
      }};
      const mo=new MutationObserver((records)=>{{
        if(!document.getElementById('__cbrowser_adblock_css')) applyCss();
        if(!procs.length) return;
        if(!scanFull){{
          for(let i=0;i<records.length;i++){{
            const added=records[i].addedNodes;
            if(!added||!added.length) continue;
            for(let j=0;j<added.length;j++){{
              const n=added[j];
              if(n&&n.nodeType===1){{
                pendingRoots.add(n);
                if(pendingRoots.size>60){{ scanFull=true; pendingRoots.clear(); break; }}
              }}
            }}
            if(scanFull) break;
          }}
        }}
        if((scanFull||pendingRoots.size)&&!raf&&!document.hidden){{
          const now=performance.now();
          if(now-lastProcMs>=250){{
            raf=requestAnimationFrame(flushProcs);
          }}
        }}
      }});
      mo.observe(obsTarget,{{childList:true,subtree:procs.length>0}});
      window.__crAdObserver=mo;
    }}
  }};
  if(document.documentElement) boot();
  else document.addEventListener('DOMContentLoaded',boot,{{once:true}});
}})();"#
    )
}

/// Early baseline cosmetic ad-hiding + anti-adblock bait defuser injected at document_start.
/// Respects `@@||www.youtube.com^$generichide` by omitting generic bait classes (`.adsbox`,
/// `.adsbygoogle`, `.ad-banner`, etc.) on YouTube hosts so YouTube's pre-DOMContentLoaded
/// bait probes cannot trigger error `282054944`.
pub const COSMETIC_ADBLOCK_SCRIPT: &str = r#"
(function() {
  const h = (location.hostname || '').toLowerCase();
  const isYt = h === 'youtube.com' || h.endsWith('.youtube.com') || h === 'youtube-nocookie.com' || h.endsWith('.youtube-nocookie.com');
  if (!isYt) {
    try {
      if (typeof window.canRunAds === 'undefined') window.canRunAds = true;
      if (typeof window.isAdBlockActive === 'undefined') window.isAdBlockActive = false;
    } catch {}
  }
  if (document.getElementById('__cbrowser_adblock_css')) return;
  const css = isYt ? `
    ytd-ad-slot-renderer,
    ytd-banner-promo-renderer,
    ytd-promoted-sparkles-web-renderer,
    ytd-display-ad-renderer,
    ytd-in-feed-ad-layout-renderer,
    .ytp-ad-overlay-container {
      display: none !important;
      visibility: hidden !important;
      height: 0 !important;
      min-height: 0 !important;
    }
  ` : `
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
    #masthead-ad {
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

/// Early document_start Spotify Web Player (`open.spotify.com`) Audio & Video Ad Blocker:
/// 1. Lets Spotify's `https://` URL validator accept our `data:video/mp4;base64,...` 1.0s silent MP4.
/// 2. Replaces `spotify:ad:` internal media URLs via Promise.then proxy.
/// 3. Rewrites ad audio/video URLs in BOTH `/storage-resolve/files/audio/interactive` (never v2 DRM)
///    and `/track-playback` (`state_machine.tracks[*]` with `metadata.uri` starting with `spotify:ad:`).
/// 4. Runs a safe stalled-ad watchdog (including in background tabs) that nudges stuck ad slots
///    without ever overriding intentional user pauses or real music tracks.
const SPOTIFY_ADBLOCK_EARLY_JS_TEMPLATE: &str = r#"
(function() {
  const h = (location.hostname || '').toLowerCase();
  if (!(h === 'spotify.com' || h.endsWith('.spotify.com'))) return;
  if (window.__crSpotifyAdblock) return;
  window.__crSpotifyAdblock = true;

  const SILENT_PREFIX = 'data:video/mp4;base64,';
  const SILENT_MEDIA = SILENT_PREFIX + '__SILENT_MP4_B64__';
  const AD_MEDIA_URL_RE = /adstudio-assets|creativeservice-production|amillionads\.com|adxcel\.com|2mdn\.net|doubleclick\.net|\/mp3-ad\/|\/mp3\/|\/ad-logic\//i;
  const AD_CDN_REPLACE_RE = /https:\/\/(?:[a-zA-Z0-9\-]+\.)+(?:spotifycdn\.com|scdn\.co|akamaized\.net|amillionads\.com|adxcel\.com|2mdn\.net)\/[^\s"']+/g;

  let lastUserPauseAt = 0;

  // 1. Allow Spotify's `https://` URL RegExp check to accept our `data:video/mp4;base64,...` surrogate
  try {
    const origRegExpTest = RegExp.prototype.test;
    RegExp.prototype.test = function(str) {
      if (typeof str === 'string' && str.startsWith(SILENT_PREFIX)) {
        return origRegExpTest.call(this, 'https://');
      }
      return origRegExpTest.call(this, str);
    };
  } catch {}

  // 2. Intercept internal Spotify Web Player ad track promise resolution (`spotify:ad:*`)
  try {
    const seenFns = new WeakMap();
    const innerProxy = {
      apply(target, thisArg, args) {
        try {
          const item = args && args[0];
          if (item && typeof item._uri === 'string' && item._uri.startsWith('spotify:ad:') && item._url) {
            item._url = SILENT_MEDIA;
          }
        } catch {}
        return Reflect.apply(target, thisArg, args);
      },
    };
    const thenProxy = {
      apply(target, thisArg, args) {
        try {
          const cb = args && args[0];
          if (typeof cb === 'function') {
            let match = seenFns.get(cb);
            if (match === undefined) {
              match = Function.prototype.toString.call(cb).includes('this._getCacheKey');
              seenFns.set(cb, match);
            }
            if (match) {
              args[0] = new Proxy(cb, innerProxy);
            }
          }
        } catch {}
        return Reflect.apply(target, thisArg, args);
      },
    };
    window.Promise.prototype.then = new Proxy(window.Promise.prototype.then, thenProxy);
  } catch {}

  // 3. Rewrite ad audio URLs in `/storage-resolve/files/audio/interactive` and `/track-playback`
  function patchTrackArray(tracks) {
    if (!Array.isArray(tracks)) return false;
    let changed = false;
    for (let i = 0; i < tracks.length; i++) {
      const tr = tracks[i];
      const uri = tr && tr.metadata && typeof tr.metadata.uri === 'string' ? tr.metadata.uri : '';
      if (!uri.startsWith('spotify:ad:')) continue;
      if (tr.manifest && typeof tr.manifest === 'object') {
        const keys = ['file_urls_mp3', 'file_urls_mp4', 'file_urls_ogg', 'file_urls_aac'];
        for (let k = 0; k < keys.length; k++) {
          const arr = tr.manifest[keys[k]];
          if (Array.isArray(arr)) {
            for (let j = 0; j < arr.length; j++) {
              const entry = arr[j];
              if (entry && typeof entry === 'object') {
                if (!entry.file_id) entry.file_id = 1;
                entry.file_url = SILENT_MEDIA;
                changed = true;
              }
            }
          }
        }
      }
      if (tr.restrictions && typeof tr.restrictions === 'object' && tr.restrictions.disallow_seeking) {
        delete tr.restrictions.disallow_seeking;
        changed = true;
      }
    }
    return changed;
  }

  const origFetch = window.fetch;
  if (typeof origFetch === 'function') {
    window.fetch = async function(input, init) {
      const url = typeof input === 'string'
        ? input
        : (input instanceof URL ? input.href : (input && input.url) || '');
      const res = await origFetch.apply(this, arguments);
      if (!url || !res || !res.ok) return res;

      const isStorageAd = url.includes('spclient')
        && url.includes('.spotify.com/storage-resolve/files/audio/interactive')
        && !url.includes('/storage-resolve/v2/');
      const isTrackPlayback = url.includes('.spotify.com/') && url.includes('/track-playback');

      if (!isStorageAd && !isTrackPlayback) return res;

      try {
        const clone = res.clone();
        const text = await clone.text();
        let replaced = null;

        if (isStorageAd) {
          try {
            const data = JSON.parse(text);
            if (data && Array.isArray(data.cdnurl) && data.cdnurl.length > 0) {
              data.cdnurl = [SILENT_MEDIA];
              replaced = JSON.stringify(data);
            }
          } catch {}
          if (replaced === null && AD_CDN_REPLACE_RE.test(text)) {
            AD_CDN_REPLACE_RE.lastIndex = 0;
            replaced = text.replace(AD_CDN_REPLACE_RE, SILENT_MEDIA);
          }
        } else if (isTrackPlayback) {
          if (!text.includes('spotify:ad:')) return res;
          const data = JSON.parse(text);
          let changed = false;
          if (data && data.state_machine && patchTrackArray(data.state_machine.tracks)) {
            changed = true;
          }
          if (data && patchTrackArray(data.tracks)) {
            changed = true;
          }
          if (changed) {
            replaced = JSON.stringify(data);
          }
        }

        if (replaced === null) return res;
        const headers = new Headers(res.headers);
        headers.delete('content-length');
        headers.delete('content-encoding');
        return new Response(replaced, {
          status: res.status,
          statusText: res.statusText,
          headers,
        });
      } catch {
        return res;
      }
    };
  }

  // 4. Safe runtime stalled-ad watchdog (works even when Spotify is in a background tab)
  const trackedMedia = new Set();
  try {
    const trackEl = (el) => {
      if (!el || typeof el !== 'object') return;
      trackedMedia.add(el);
      if (trackedMedia.size > 30) {
        for (const old of trackedMedia) {
          if (old !== el && old.isConnected === false) trackedMedia.delete(old);
        }
      }
    };
    const origPlay = HTMLMediaElement.prototype.play;
    if (typeof origPlay === 'function') {
      HTMLMediaElement.prototype.play = function() {
        trackEl(this);
        return origPlay.apply(this, arguments);
      };
    }
    const origLoad = HTMLMediaElement.prototype.load;
    if (typeof origLoad === 'function') {
      HTMLMediaElement.prototype.load = function() {
        trackEl(this);
        return origLoad.apply(this, arguments);
      };
    }
  } catch {}

  if (typeof document !== 'undefined' && document.addEventListener) {
    document.addEventListener('click', (e) => {
      try {
        const t = e.target && e.target.closest ? e.target.closest('[data-testid="control-button-playpause"]') : null;
        if (t && e.isTrusted) lastUserPauseAt = Date.now();
      } catch {}
    }, true);
    document.addEventListener('keydown', (e) => {
      try {
        if (!e.isTrusted || e.code !== 'Space') return;
        const tag = (e.target && e.target.tagName || '').toLowerCase();
        if (tag === 'input' || tag === 'textarea' || (e.target && e.target.isContentEditable)) return;
        lastUserPauseAt = Date.now();
      } catch {}
    }, true);
  }

  function isAdUiActive() {
    try {
      if (typeof document === 'undefined') return false;
      if (document.querySelector(
        '[data-testid="context-item-info-ad-title"],[data-testid="context-item-info-ad-subtitle"],a[data-context-item-type="ad"],[data-testid="now-playing-widget"][aria-label*="Advertisement" i],[data-testid="now-playing-widget"][aria-label*="광고"]'
      )) {
        return true;
      }
      const title = document.title || '';
      return /^(?:Advertisement|광고)\b|^Spotify\s*[–-]\s*(?:Advertisement|광고)/i.test(title);
    } catch {
      return false;
    }
  }

  function isAdMediaEl(el, adUi) {
    try {
      const src = String(el.currentSrc || el.src || '');
      if (src.startsWith(SILENT_PREFIX)) return true;
      if (src && AD_MEDIA_URL_RE.test(src)) return true;
      if (adUi && src && !src.startsWith('blob:')) return true;
      return false;
    } catch {
      return false;
    }
  }

  function nudgePlayPauseButton() {
    try {
      const btn = document.querySelector('[data-testid="control-button-playpause"]');
      if (!btn || btn.disabled) return false;
      const label = (btn.getAttribute('aria-label') || '').toLowerCase();
      if (label.includes('pause') || label.includes('일시')) {
        btn.click();
        setTimeout(() => {
          try {
            const b2 = document.querySelector('[data-testid="control-button-playpause"]');
            if (b2 && !b2.disabled) b2.click();
          } catch {}
        }, 320);
      } else {
        btn.click();
      }
      return true;
    } catch {
      return false;
    }
  }

  let stallKey = '';
  let stallSince = 0;
  let lastNudgeAt = 0;
  let nudgesForSlot = 0;
  let uiPosLast = '';
  let uiPosSince = 0;

  function tickWatchdog() {
    if (typeof document === 'undefined' || !document.body) return;
    const now = Date.now();
    const adUi = isAdUiActive();
    const userPausedRecently = (now - lastUserPauseAt) < 10000;

    const mediaSet = new Set(trackedMedia);
    try {
      document.querySelectorAll('audio,video').forEach((m) => mediaSet.add(m));
    } catch {}

    let foundAdMedia = false;
    for (const el of mediaSet) {
      if (!isAdMediaEl(el, adUi)) {
        if (el.__crAdMuted && !adUi) {
          try { el.muted = false; } catch {}
          el.__crAdMuted = false;
        }
        continue;
      }
      foundAdMedia = true;
      if (!el.muted) {
        try {
          el.__crAdMuted = true;
          el.muted = true;
        } catch {}
      }
      const src = String(el.currentSrc || el.src || '');
      const dur = Number(el.duration);
      const cur = Number(el.currentTime) || 0;
      if (!src.startsWith(SILENT_PREFIX) && isFinite(dur) && dur > 2.2) {
        try { el.currentTime = Math.max(cur, dur - 0.15); } catch {}
        if (el.paused && !userPausedRecently) {
          try { el.play().catch(() => {}); } catch {}
        }
      }

      const key = src.slice(0, 96) + '@' + Math.round(cur * 10);
      if (key !== stallKey) {
        if (!src.startsWith(stallKey.split('@')[0] || '\0')) {
          nudgesForSlot = 0;
        }
        stallKey = key;
        stallSince = now;
      } else if (!userPausedRecently && (now - stallSince) >= 2500) {
        const stuckMs = now - stallSince;
        if (el.error || el.ended || el.paused || stuckMs >= 2500) {
          if (nudgesForSlot === 0 && (now - lastNudgeAt) >= 2000) {
            lastNudgeAt = now;
            nudgesForSlot = 1;
            try {
              if (isFinite(dur) && dur > 0) el.currentTime = dur;
              el.dispatchEvent(new Event('ended'));
              if (el.paused) el.play().catch(() => {});
            } catch {}
          } else if (stuckMs >= 4500 && nudgesForSlot < 3 && (now - lastNudgeAt) >= 4500) {
            lastNudgeAt = now;
            nudgesForSlot += 1;
            nudgePlayPauseButton();
          }
        }
      }
    }

    if (!foundAdMedia && adUi && !userPausedRecently) {
      const posEl = document.querySelector('[data-testid="playback-position"]');
      const posTxt = posEl ? (posEl.textContent || '').trim() : 'ad';
      if (posTxt !== uiPosLast) {
        uiPosLast = posTxt;
        uiPosSince = now;
      } else if ((now - uiPosSince) >= 4000 && nudgesForSlot < 3 && (now - lastNudgeAt) >= 4500) {
        lastNudgeAt = now;
        nudgesForSlot += 1;
        nudgePlayPauseButton();
      }
    } else if (!adUi && !foundAdMedia) {
      stallKey = '';
      stallSince = 0;
      uiPosLast = '';
      uiPosSince = 0;
      nudgesForSlot = 0;
    }
  }

  if (typeof setInterval === 'function') {
    setInterval(tickWatchdog, 600);
  }
})();
"#;

pub fn spotify_adblock_early_js() -> &'static str {
    static JS: OnceLock<String> = OnceLock::new();
    JS.get_or_init(|| {
        SPOTIFY_ADBLOCK_EARLY_JS_TEMPLATE.replace("__SILENT_MP4_B64__", silent_mp4_base64())
    })
    .as_str()
}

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

  const hdr = document.createElement('div');
  hdr.style.cssText = 'display:flex;align-items:center;justify-content:space-between;margin-bottom:8px;';
  const titleStrong = document.createElement('strong');
  titleStrong.style.cssText = 'font-size:12.5px;color:#fff;';
  titleStrong.textContent = 'CrBrowser 요소 선택 차단기';
  const escSpan = document.createElement('span');
  escSpan.style.cssText = 'font-size:11px;color:#93a0b6;';
  escSpan.textContent = 'ESC 취소';
  hdr.append(titleStrong, escSpan);

  const hintEl = document.createElement('div');
  hintEl.style.cssText = 'font-size:11px;color:#9aa5ba;margin-bottom:6px;';
  hintEl.textContent = '숨길 광고나 배너 위에 마우스를 올리고 클릭하세요. (휠 / ↑↓ 범위 조절)';

  const selInput = document.createElement('input');
  selInput.type = 'text';
  selInput.readOnly = true;
  selInput.placeholder = '선택된 요소 없음';
  selInput.style.cssText = 'width:100%;box-sizing:border-box;background:#101218;color:#9cc4ff;border:1px solid rgba(255,255,255,0.12);border-radius:7px;padding:6px 8px;font:11.5px Consolas,monospace;margin-bottom:9px;outline:none;user-select:text;';

  const actions = document.createElement('div');
  actions.style.cssText = 'display:flex;gap:6px;align-items:center;';
  const upBtn = document.createElement('button');
  upBtn.textContent = '상위 ↑';
  upBtn.style.cssText = 'flex:0 0 auto;background:#252936;color:#d6deec;border:1px solid rgba(255,255,255,0.1);border-radius:7px;padding:5px 9px;cursor:pointer;font-size:11.5px;';
  const dnBtn = document.createElement('button');
  dnBtn.textContent = '하위 ↓';
  dnBtn.style.cssText = 'flex:0 0 auto;background:#252936;color:#d6deec;border:1px solid rgba(255,255,255,0.1);border-radius:7px;padding:5px 9px;cursor:pointer;font-size:11.5px;';
  const spacer = document.createElement('div');
  spacer.style.flex = '1';
  const cancelBtn = document.createElement('button');
  cancelBtn.textContent = '취소';
  cancelBtn.style.cssText = 'background:#262a36;color:#cbd5e1;border:0;border-radius:7px;padding:6px 10px;cursor:pointer;font-size:11.5px;';
  const saveBtn = document.createElement('button');
  saveBtn.textContent = '숨기기 저장';
  saveBtn.style.cssText = 'background:#4f8cff;color:#fff;border:0;border-radius:7px;padding:6px 12px;cursor:pointer;font-size:11.5px;font-weight:600;';
  actions.append(upBtn, dnBtn, spacer, cancelBtn, saveBtn);

  hud.append(hdr, hintEl, selInput, actions);
  document.documentElement.appendChild(hud);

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
    if (!selector || /[{}@;\r\n]/.test(selector) || selector === '*' || /^(html|body)$/i.test(selector)) {
      hintEl.textContent = '유효하지 않은 CSS 선택자입니다.';
      return;
    }
    try {
      document.querySelector(selector);
    } catch {
      hintEl.textContent = 'CSS 선택자 문법이 올바르지 않습니다.';
      return;
    }
    try {
      let st = document.getElementById('__cbrowser_adblock_picker_css');
      if (!st) {
        st = document.createElement('style');
        st.id = '__cbrowser_adblock_picker_css';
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

  upBtn.onclick = (e) => { e.stopPropagation(); stepUp(); };
  dnBtn.onclick = (e) => { e.stopPropagation(); stepDown(); };
  cancelBtn.onclick = (e) => { e.stopPropagation(); destroy(); };
  saveBtn.onclick = (e) => { e.stopPropagation(); saveRule(); };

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registrable_domain() {
        assert_eq!(registrable_domain("news.naver.com"), "naver.com");
        assert_eq!(registrable_domain("ad.ppomppu.co.kr"), "ppomppu.co.kr");
        assert_eq!(registrable_domain("ssl.pstatic.net"), "pstatic.net");
        assert_eq!(registrable_domain("a.b.co.uk"), "b.co.uk");
        assert_eq!(registrable_domain("localhost"), "localhost");
    }

    #[test]
    fn test_abp_full_network_matching_and_exceptions() {
        let dir = std::env::temp_dir().join(format!("cr_abp_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let rules = r#"
! Test ABP rules
||ads.example.com^
||tracker.net/beacon*$third-party,xmlhttprequest
||cdn.site.com/promo/banner*$image,domain=news.kr|~safe.news.kr
@@||cdn.site.com/promo/banner_ok.png$image
||important-ad.io^$important
@@||important-ad.io^
/special_ad_banner_300x250.$script
||youtube.com/pagead/*
##.generic-ad-slot
###top_ad_banner
~whitelist.kr##.promo-strip
news.kr##.sponsored-card:has-text(광고):upward(2)
"#;
        fs::write(dir.join("easylist.txt"), rules).unwrap();

        let eng = AdblockEngine::build(Some(&dir), &[], &[]);
        // 1. Pure domain block + subdomain
        assert_eq!(
            eng.evaluate_request("https://sub.ads.example.com/a.js", "naver.com", TYPE_SCRIPT),
            BlockAction::Block
        );
        // 2. Google Ads script & iframe blocked cleanly
        assert_eq!(
            eng.evaluate_request(
                "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
                "namu.wiki",
                TYPE_SCRIPT
            ),
            BlockAction::Block
        );
        // 3. Ad iframe blocked cleanly
        assert_eq!(
            eng.evaluate_request(
                "https://tpc.googlesyndication.com/safeframe/1-0-40/html/container.html",
                "namu.wiki",
                TYPE_SUBDOCUMENT
            ),
            BlockAction::Block
        );
        // 4. Third-party + XHR modifier
        assert_eq!(
            eng.evaluate_request("https://tracker.net/beacon?id=1", "blog.com", TYPE_XHR),
            BlockAction::Block
        );
        assert_eq!(
            eng.evaluate_request("https://tracker.net/beacon?id=1", "tracker.net", TYPE_XHR),
            BlockAction::Allow
        );
        assert_eq!(
            eng.evaluate_request("https://tracker.net/beacon?id=1", "blog.com", TYPE_IMAGE),
            BlockAction::Allow
        );
        // 5. Domain-scoped + negated domain + exception
        assert_eq!(
            eng.evaluate_request("https://cdn.site.com/promo/banner1.png", "news.kr", TYPE_IMAGE),
            BlockAction::Block
        );
        assert_eq!(
            eng.evaluate_request("https://cdn.site.com/promo/banner1.png", "safe.news.kr", TYPE_IMAGE),
            BlockAction::Allow
        );
        assert_eq!(
            eng.evaluate_request("https://cdn.site.com/promo/banner_ok.png", "news.kr", TYPE_IMAGE),
            BlockAction::Allow
        );
        // 6. $important beats @@ exception
        assert_eq!(
            eng.evaluate_request("https://important-ad.io/x.js", "news.kr", TYPE_SCRIPT),
            BlockAction::Block
        );
        // 7. Generic URL token-indexed pattern
        assert_eq!(
            eng.evaluate_request("https://random.org/special_ad_banner_300x250.js", "random.org", TYPE_SCRIPT),
            BlockAction::Block
        );
        // 8. Protected root domain allowed for normal paths, blocked for path-specific ad rules
        assert_eq!(
            eng.evaluate_request("https://www.youtube.com/watch?v=abc", "youtube.com", TYPE_XHR),
            BlockAction::Allow
        );
        assert_eq!(
            eng.evaluate_request("https://www.youtube.com/pagead/adview", "blog.com", TYPE_XHR),
            BlockAction::Block
        );
        // 9. Generic cosmetic & negated generic cosmetic & procedural cosmetic
        assert!(eng.generic_cosmetic.contains(&".generic-ad-slot".to_string()));
        assert!(eng.generic_cosmetic.contains(&"#top_ad_banner".to_string()));
        assert!(eng.generic_cosmetic.contains(&".promo-strip".to_string()));
        assert!(eng
            .cosmetic_exceptions_by_host
            .get("whitelist.kr")
            .is_some_and(|s| s.contains(".promo-strip")));
        assert_eq!(eng.procedural_by_host.get("news.kr").map(Vec::len), Some(1));

        // 10. `$generichide` must NOT disable network blocking (e.g. open.spotify.com)
        fs::write(
            dir.join("easylist.txt"),
            format!("{rules}\n@@||open.spotify.com^$generichide\n"),
        )
        .unwrap();
        let eng2 = AdblockEngine::build(Some(&dir), &[], &[]);
        assert!(eng2.generichide_hosts.contains("open.spotify.com"));
        assert!(!eng2.document_exceptions.contains("open.spotify.com"));
        assert_eq!(
            eng2.evaluate_request(
                "https://spclient.wg.spotify.com/ads/v2/config",
                "open.spotify.com",
                TYPE_XHR
            ),
            BlockAction::Block
        );
        assert_eq!(
            eng2.evaluate_request(
                "https://gae2-spclient.spotify.com/ad-logic/state/config",
                "open.spotify.com",
                TYPE_XHR
            ),
            BlockAction::Block
        );
        assert_eq!(
            eng2.evaluate_request(
                "https://spclient.wg.spotify.com/metadata/4/track/123",
                "open.spotify.com",
                TYPE_XHR
            ),
            BlockAction::Allow
        );
        assert_eq!(
            eng2.evaluate_request(
                "https://audio-fa.scdn.co/audio/abc123",
                "open.spotify.com",
                TYPE_MEDIA
            ),
            BlockAction::SilentAudio
        );
        // Real DRM music stream uses XHR/Fetch, NOT `$media` -> must remain allowed!
        assert_eq!(
            eng2.evaluate_request(
                "https://audio-fa.scdn.co/audio/abc123",
                "open.spotify.com",
                TYPE_XHR
            ),
            BlockAction::Allow
        );
        assert_eq!(
            eng2.evaluate_request(
                "https://adstudio-assets.scdn.co/ad123.mp3",
                "open.spotify.com",
                TYPE_MEDIA
            ),
            BlockAction::SilentAudio
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_spotify_ad_media_never_hard_blocks_and_covers_all_cdns() {
        let eng = AdblockEngine::build(None, &[], &[]);
        // All Spotify ad media CDNs/paths must return SilentAudio (never Block or Allow)
        for ad_url in [
            "https://adstudio-assets.scdn.co/mp3/0cdfc2cda2f86152c4faa23470a5d88cb939608f.mp3",
            "https://audio4-ak-spotify-com.akamaized.net/audio/abc123def456",
            "https://audio-fa.scdn.co/mp3-ad/xyz987.mp3",
            "https://audio-fa.scdn.co/mp3/xyz987.mp3",
            "https://media-ap.amillionads.com/spot/ad.mp3",
            "https://cdn.adxcel.com/spot/ad.mp3",
            "https://s0.2mdn.net/ads/video_ad.mp4",
            "https://pubads.g.doubleclick.net/gampad/media/ad.mp4",
            "https://gae2-spclient.spotify.com/ad-logic/media/ad.mp3",
        ] {
            assert_eq!(
                eng.evaluate_request(ad_url, "open.spotify.com", TYPE_MEDIA),
                BlockAction::SilentAudio,
                "expected SilentAudio for Spotify ad media URL: {ad_url}"
            );
        }
        // Real DRM music stream (XHR) and legitimate podcast ($media) must remain Allowed
        assert_eq!(
            eng.evaluate_request(
                "https://audio4-ak-spotify-com.akamaized.net/audio/abc123def456",
                "open.spotify.com",
                TYPE_XHR
            ),
            BlockAction::Allow
        );
        assert_eq!(
            eng.evaluate_request(
                "https://traffic.megaphone.fm/POD123456.mp3",
                "open.spotify.com",
                TYPE_MEDIA
            ),
            BlockAction::Allow
        );
    }

    #[test]
    fn test_silent_media_http_range_response() {
        let total = SILENT_MP4_BYTES.len();
        assert_eq!(total, 3753);
        assert_eq!(&SILENT_MP4_BYTES[4..8], b"ftyp");

        // 1. No Range header -> 200 OK full payload
        let r200 = silent_media_http_response(None);
        assert_eq!(r200.status_code, 200);
        assert_eq!(r200.content_type, "video/mp4");
        assert_eq!(r200.content_length, total);
        assert_eq!(r200.content_range, None);
        assert_eq!(crate::extensions::decode_base64(&r200.body_b64), SILENT_MP4_BYTES);

        // 2. Open-ended `Range: bytes=0-` (Chromium <audio> default) -> 206 full range
        let r_open = silent_media_http_response(Some("bytes=0-"));
        assert_eq!(r_open.status_code, 206);
        assert_eq!(r_open.content_length, total);
        assert_eq!(
            r_open.content_range.as_deref(),
            Some(format!("bytes 0-{}/{total}", total - 1).as_str())
        );
        assert_eq!(r_open.body_b64, r200.body_b64);

        // 3. Explicit sub-range `bytes=0-1023` -> 206 exact 1024-byte slice
        let r_sub = silent_media_http_response(Some("bytes=0-1023"));
        assert_eq!(r_sub.status_code, 206);
        assert_eq!(r_sub.content_length, 1024);
        assert_eq!(
            r_sub.content_range.as_deref(),
            Some(format!("bytes 0-1023/{total}").as_str())
        );
        assert_eq!(
            crate::extensions::decode_base64(&r_sub.body_b64),
            &SILENT_MP4_BYTES[0..1024]
        );

        // 4. Middle sub-range `bytes=100-199` and suffix range `bytes=-500`
        let r_mid = silent_media_http_response(Some("bytes=100-199"));
        assert_eq!(r_mid.status_code, 206);
        assert_eq!(r_mid.content_length, 100);
        assert_eq!(
            crate::extensions::decode_base64(&r_mid.body_b64),
            &SILENT_MP4_BYTES[100..200]
        );

        let r_suf = silent_media_http_response(Some("bytes=-500"));
        assert_eq!(r_suf.status_code, 206);
        assert_eq!(r_suf.content_length, 500);
        assert_eq!(
            crate::extensions::decode_base64(&r_suf.body_b64),
            &SILENT_MP4_BYTES[total - 500..total]
        );

        // 5. Out-of-bounds / invalid range falls back cleanly to 200 OK (never 416 stall)
        let r_bad = silent_media_http_response(Some("bytes=99999-"));
        assert_eq!(r_bad.status_code, 200);
        assert_eq!(r_bad.content_length, total);

        // 6. Early JS has placeholder replaced cleanly
        let js = spotify_adblock_early_js();
        assert!(!js.contains("__SILENT_MP4_B64__"));
        assert!(js.contains("data:video/mp4;base64,"));
        assert!(js.contains("/track-playback"));
    }

    #[test]
    fn test_security_and_parser_regressions() {
        // 1. CSS injection & broad selector blocking
        assert!(!is_valid_standard_css_selector(".x{} @import url(https://evil.com); .y"));
        assert!(!is_valid_standard_css_selector("*"));
        assert!(!is_valid_standard_css_selector("body"));
        assert!(!is_valid_standard_css_selector("div[attr='unclosed"));
        assert!(is_valid_standard_css_selector("div.ad-banner > a[href^='https://']"));

        // 2. Wildcard `$domain=foo.*` and `google.*,~mail.google.com##.ad` must NEVER widen globally
        let parsed = parse_abp_filter_list(
            "||example-cdn.net/script.js$domain=foo.*\ngoogle.*,~mail.google.com##.wild-ad\n",
        );
        assert!(parsed.domain_block_rules.is_empty());
        assert!(parsed.generic_cosmetic.is_empty());

        // 3. Trailing-dot FQDN, userinfo@, WebSocket, and short `/ads.js` fragments
        let eng = AdblockEngine::build(None, &[], &[]);
        assert_eq!(
            eng.evaluate_request("https://doubleclick.net./ad.js", "news.kr", TYPE_SCRIPT),
            BlockAction::Block
        );
        assert_eq!(
            eng.evaluate_request("https://user:pass@doubleclick.net/ad.js", "news.kr", TYPE_SCRIPT),
            BlockAction::Block
        );
        assert_eq!(
            eng.evaluate_request("wss://doubleclick.net/ws", "news.kr", TYPE_OTHER),
            BlockAction::Block
        );
        assert_eq!(
            eng.evaluate_request("https://example.org/ads.js", "example.org", TYPE_SCRIPT),
            BlockAction::Block
        );
        assert_eq!(registrable_domain("127.0.0.1"), "127.0.0.1");
    }

    #[test]
    fn test_youtube_playback_essential_endpoints_and_bait_exemptions() {
        let eng = AdblockEngine::build(None, &[], &[]);
        // PoToken / BotGuard / video playback / QoE must never be blocked
        assert_eq!(
            eng.evaluate_request(
                "https://jnn-pa.googleapis.com/$rpc/google.internal.waa.v1.Waa/Create",
                "www.youtube.com",
                TYPE_XHR
            ),
            BlockAction::Allow
        );
        assert_eq!(
            eng.evaluate_request(
                "https://rr1---sn-a5mlrn7s.googlevideo.com/videoplayback?expire=1799999999",
                "www.youtube.com",
                TYPE_XHR
            ),
            BlockAction::Allow
        );
        assert_eq!(
            eng.evaluate_request(
                "https://www.youtube.com/api/stats/qoe?event=streamingstats",
                "www.youtube.com",
                TYPE_XHR
            ),
            BlockAction::Allow
        );
        // YouTube attestation/integrity endpoints must never be blocked on youtube.com
        for essential in [
            "https://www.youtube.com/api/stats/atr?ns=yt&ver=2&cmt=1.0&fs=0",
            "https://www.youtube.com/generate_204?cpn=abc",
            "https://www.youtube.com/ptracking?html5=1&video_id=abc",
            "https://www.youtube.com/pcs/activeview?xai=1",
            "https://play.google.com/generate_204",
        ] {
            assert_eq!(
                eng.evaluate_request(essential, "www.youtube.com", TYPE_IMAGE),
                BlockAction::Allow,
                "essential YouTube endpoint must stay allowed: {essential}"
            );
        }
        // On YouTube itself, first-party & DoubleClick bait requests stay allowed so YouTube
        // CATSTAT / BotGuard telemetry never trips error 282054944
        assert_eq!(
            eng.evaluate_request(
                "https://static.doubleclick.net/instream/ad_status.js",
                "www.youtube.com",
                TYPE_SCRIPT
            ),
            BlockAction::Allow
        );
        assert_eq!(
            eng.evaluate_request(
                "https://www.youtube.com/pagead/adview?ai=123",
                "www.youtube.com",
                TYPE_XHR
            ),
            BlockAction::Allow
        );
        // Non-Google third-party ad networks on YouTube and DoubleClick/YouTube ads on other sites remain blocked
        assert_eq!(
            eng.evaluate_request(
                "https://ads.pubmatic.com/AdServer/js/pwt.js",
                "www.youtube.com",
                TYPE_SCRIPT
            ),
            BlockAction::Block
        );
        assert_eq!(
            eng.evaluate_request(
                "https://static.doubleclick.net/instream/ad_status.js",
                "namu.wiki",
                TYPE_SCRIPT
            ),
            BlockAction::Block
        );
        assert_eq!(
            eng.evaluate_request(
                "https://www.youtube.com/pagead/adview?ai=123",
                "namu.wiki",
                TYPE_XHR
            ),
            BlockAction::Block
        );
        // `#player-ads`, generic bait selectors, and `.ytp-ad-player-overlay-layout` (Skip button host)
        // must NOT be hidden on youtube.com
        assert!(!COSMETIC_ADBLOCK_SCRIPT.contains("#player-ads"));
        assert!(COSMETIC_ADBLOCK_SCRIPT.contains("const isYt ="));
        let yt_script = cosmetic_script_for_host("www.youtube.com", &[]);
        assert!(!yt_script.contains("#player-ads"));
        assert!(!yt_script.contains(".adsbox"));
        assert!(!yt_script.contains(".adsbygoogle"));
        assert!(!yt_script.contains(".ytp-ad-player-overlay-layout"));

        let mut wl = vec![
            "youtube.com".to_string(),
            "www.youtube.com".to_string(),
            "gemini.google.com".to_string(),
        ];
        assert!(remove_matching_whitelist_entries("www.youtube.com", &mut wl));
        assert_eq!(wl, vec!["gemini.google.com".to_string()]);
        assert!(!remove_matching_whitelist_entries("www.youtube.com", &mut wl));

        // Cosmetic observer must use incremental addedNodes scanning & pause when document.hidden
        assert!(yt_script.contains("records[i].addedNodes"));
        assert!(yt_script.contains("if(document.hidden) return;"));
        assert!(yt_script.contains("procs.length>0?document.documentElement:(document.head||document.documentElement)"));
    }
}
