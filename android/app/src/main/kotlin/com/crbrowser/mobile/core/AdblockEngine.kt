package com.crbrowser.mobile.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.atomic.AtomicReference

enum class BlockAction {
    ALLOW,
    BLOCK,
    SILENT_AUDIO
}

data class AdblockStats(
    val hostRules: Int = 0,
    val patternRules: Int = 0,
    val exceptionRules: Int = 0,
    val cosmeticRules: Int = 0,
    val loadedLists: Int = 0,
    val totalRules: Int = 0,
    val lastUpdatedMs: Long = 0L
)

private data class FilterListSpec(
    val fileName: String,
    val displayName: String,
    val urls: List<String>
)

private data class PatternRule(
    val pattern: String,
    val isAnchorHost: Boolean,
    val thirdPartyOnly: Boolean,
    val firstPartyOnly: Boolean,
    val includeDomains: List<String>,
    val excludeDomains: List<String>,
    val isException: Boolean
)

private class EngineSnapshot(
    val blockedHosts: HashSet<String>,
    val thirdPartyHosts: HashSet<String>,
    val allowedHosts: HashSet<String>,
    val documentExemptHosts: HashSet<String>,
    val generichideHosts: HashSet<String>,
    val elemhideHosts: HashSet<String>,
    val userBlockedHosts: HashSet<String>,
    val userAllowedHosts: HashSet<String>,
    val tokenIndex: HashMap<String, MutableList<Int>>,
    val unindexedBlockIndices: List<Int>,
    val patternRules: List<PatternRule>,
    val exceptionRules: List<PatternRule>,
    val siteCosmetics: HashMap<String, MutableList<String>>,
    val siteCosmeticExceptions: HashMap<String, HashSet<String>>,
    val stats: AdblockStats
)

/**
 * Full 6-list ABP Adblock Engine ported from PC CrBrowser (`src/adblock.rs` v2.10.7):
 * EasyList + EasyPrivacy + List-KR + Peter Lowe + HaGeZi Multi Normal + Fanboy CookieList.
 */
object AdblockEngine {
    private val FILTER_LISTS = listOf(
        FilterListSpec(
            "easylist.txt",
            "EasyList",
            listOf("https://easylist.to/easylist/easylist.txt")
        ),
        FilterListSpec(
            "easyprivacy.txt",
            "EasyPrivacy",
            listOf("https://easylist.to/easylist/easyprivacy.txt")
        ),
        FilterListSpec(
            "list_kr.txt",
            "List-KR (한국어)",
            listOf(
                "https://cdn.jsdelivr.net/gh/List-KR/List-KR@latest/filter.txt",
                "https://raw.githubusercontent.com/List-KR/List-KR/master/filter.txt"
            )
        ),
        FilterListSpec(
            "peter_lowe.txt",
            "Peter Lowe",
            listOf("https://pgl.yoyo.org/adservers/serverlist.php?hostformat=adblockplus&showintro=0&mimetype=plaintext")
        ),
        FilterListSpec(
            "hagezi_light.txt",
            "HaGeZi Multi Normal",
            listOf(
                "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/adblock/multi.txt",
                "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/adblock/multi.txt"
            )
        ),
        FilterListSpec(
            "cookie_list.txt",
            "Fanboy Cookie Notices",
            listOf(
                "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt",
                "https://filters.adtidy.org/extension/ublock/filters/18.txt"
            )
        )
    )

    // Core high-signal built-in domains so adblocking works immediately offline before first sync
    private val BUILTIN_AD_HOSTS = listOf(
        "doubleclick.net", "googlesyndication.com", "googleadservices.com",
        "adservice.google.com", "adservice.google.co.kr", "pagead2.googlesyndication.com",
        "tpc.googlesyndication.com", "google-analytics.com", "googletagmanager.com",
        "googletagservices.com", "adnxs.com", "adsrvr.org", "criteo.com", "criteo.net",
        "taboola.com", "outbrain.com", "pubmatic.com", "rubiconproject.com", "openx.net",
        "casalemedia.com", "amazon-adsystem.com", "moatads.com", "scorecardresearch.com",
        "quantserve.com", "hotjar.com", "fullstory.com", "mixpanel.com", "amplitude.com",
        "segment.io", "segment.com", "sentry.io", "newrelic.com", "nr-data.net",
        "clarity.ms", "bat.bing.com", "connect.facebook.net", "pixel.facebook.com",
        "analytics.tiktok.com", "ads.tiktok.com", "ads-twitter.com", "static.ads-twitter.com",
        "t1.daumcdn.net", "ad.daum.net", "display.ad.daum.net", "siape.veta.naver.com",
        "adcr.naver.com", "g.tivan.naver.com", "wcs.naver.net", "nv.veta.naver.com",
        "ad.naver.com", "adimg.nate.com", "ad.chosun.com", "ad.donga.com", "ad.joins.com",
        "realclick.co.kr", "mobon.net", "enliple.com", "dable.io", "adop.cc",
        "widerplanet.com", "targetinggates.com", "cauly.co.kr", "tnkfactory.com",
        "admixer.co.kr", "acecounter.com", "adpost.naver.com", "2mdn.net",
        "adstudio-assets.scdn.co", "creativeservice-production.scdn.co",
        "media-us.amillionads.com", "cf.adxcel.com", "adeventtracker.spotify.com",
        "sentry-cdn.com", "bugsnag.com", "branch.io", "appsflyer.com", "adjust.com",
        "onesignal.com", "braze.com", "popads.net", "popcash.net", "propellerads.com",
        "exoclick.com", "juicyads.com", "trafficjunky.net", "mgid.com", "revcontent.com",
        "zedo.com", "yieldmo.com", "sharethrough.com", "indexww.com", "3lift.com",
        "smartadserver.com", "teads.tv", "spotxchange.com", "bidswitch.net", "lijit.com"
    )

    private val SPOTIFY_AUDIO_AD_HOSTS = setOf(
        "adstudio-assets.scdn.co",
        "creativeservice-production.scdn.co",
        "media-us.amillionads.com",
        "cf.adxcel.com"
    )

    private val YOUTUBE_GENERICHIDE_HOSTS = listOf(
        "youtube.com",
        "youtube-nocookie.com",
        "youtu.be",
        "youtubekids.com"
    )

    private val snapshotRef = AtomicReference(buildEmptySnapshot(emptyList(), emptyList()))

    fun stats(): AdblockStats = snapshotRef.get().stats

    fun isHostWhitelisted(host: String, whitelist: List<String>): Boolean {
        val h = host.trim().trimEnd('.').lowercase()
        if (h.isEmpty()) return false
        return whitelist.any { raw ->
            val w = raw.trim().trimEnd('.').lowercase()
            w.isNotEmpty() && (h == w || h.endsWith(".$w"))
        }
    }

    fun reloadFromCache(
        cacheDir: File,
        customDomains: List<String>,
        allowedDomains: List<String>
    ): AdblockStats {
        val snap = compileEngine(cacheDir, customDomains, allowedDomains)
        snapshotRef.set(snap)
        return snap.stats
    }

    fun updateUserDomains(
        cacheDir: File,
        customDomains: List<String>,
        allowedDomains: List<String>
    ): AdblockStats = reloadFromCache(cacheDir, customDomains, allowedDomains)

    suspend fun downloadAndReloadLists(
        cacheDir: File,
        customDomains: List<String>,
        allowedDomains: List<String>,
        forceRefresh: Boolean = false
    ): AdblockStats = withContext(Dispatchers.IO) {
        cacheDir.mkdirs()
        val now = System.currentTimeMillis()
        val staleMs = 3L * 24 * 60 * 60 * 1000 // 3 days

        for (spec in FILTER_LISTS) {
            val file = File(cacheDir, spec.fileName)
            val needsFetch = forceRefresh || !file.exists() || file.length() < 512 ||
                (now - file.lastModified() > staleMs)
            if (!needsFetch) continue

            for (url in spec.urls) {
                val body = fetchFilterText(url)
                if (body != null && isValidFilterBody(body)) {
                    runCatching {
                        val tmp = File(cacheDir, "${spec.fileName}.tmp")
                        tmp.writeText(body, Charsets.UTF_8)
                        if (!tmp.renameTo(file)) {
                            tmp.copyTo(file, overwrite = true)
                            tmp.delete()
                        }
                    }
                    break
                }
            }
        }
        reloadFromCache(cacheDir, customDomains, allowedDomains)
    }

    private fun fetchFilterText(urlStr: String): String? = runCatching {
        val conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
            connectTimeout = 12_000
            readTimeout = 25_000
            instanceFollowRedirects = true
            setRequestProperty("User-Agent", "CrBrowser-Mobile/${com.crbrowser.mobile.BuildConfig.VERSION_NAME}")
            setRequestProperty("Accept", "text/plain, */*")
        }
        try {
            if (conn.responseCode !in 200..299) return null
            val bytes = conn.inputStream.use { it.readBytes() }
            if (bytes.size > 16 * 1024 * 1024) return null
            String(bytes, Charsets.UTF_8)
        } finally {
            conn.disconnect()
        }
    }.getOrNull()

    private fun isValidFilterBody(text: String): Boolean {
        if (text.length < 200) return false
        val head = text.take(512).lowercase()
        if (head.contains("<html") || head.contains("<!doctype html")) return false
        return text.lineSequence().take(40).any {
            val l = it.trim()
            l.startsWith("!") || l.startsWith("[adblock") || l.startsWith("||") || l.startsWith("##")
        }
    }

    fun shouldBlockRequest(
        reqUrl: String,
        pageHost: String,
        isMainFrame: Boolean
    ): BlockAction {
        if (isMainFrame) return BlockAction.ALLOW
        val lowerUrl = reqUrl.lowercase()
        if (!lowerUrl.startsWith("http://") && !lowerUrl.startsWith("https://")) {
            return BlockAction.ALLOW
        }
        // Never break explicit attachment downloads
        if (lowerUrl.contains("response-content-disposition=attachment") ||
            lowerUrl.contains("export=download") ||
            lowerUrl.contains("download=1")
        ) return BlockAction.ALLOW

        val reqHost = OmniboxResolver.extractHost(lowerUrl)
        if (reqHost.isEmpty()) return BlockAction.ALLOW
        val pHost = pageHost.trim().trimEnd('.').lowercase()

        // Never block essential YouTube playback / PoToken / BotGuard / Google verification endpoints
        // while keeping 100% adblocking on all other sites (synced with PC CrBrowser v2.11.6).
        if (isYoutubePlaybackEssential(reqHost, pHost)) {
            return BlockAction.ALLOW
        }

        // Spotify Web Player audio ad replacement (1s silent MP4)
        if (pHost.endsWith("spotify.com") && isSpotifyAudioAd(reqHost, lowerUrl)) {
            return BlockAction.SILENT_AUDIO
        }

        val snap = snapshotRef.get()

        // Document-level exception (`@@||site^$document`)
        if (pHost.isNotEmpty() && matchesHostSet(pHost, snap.documentExemptHosts)) {
            return BlockAction.ALLOW
        }

        // User-level overrides always win
        if (matchesHostSet(reqHost, snap.userAllowedHosts)) return BlockAction.ALLOW
        if (matchesHostSet(reqHost, snap.userBlockedHosts)) return BlockAction.BLOCK

        // Filter list host exceptions
        if (matchesHostSet(reqHost, snap.allowedHosts)) return BlockAction.ALLOW

        val isThirdParty = pHost.isNotEmpty() && registrableDomain(reqHost) != registrableDomain(pHost)

        // Fast host-table check
        var matchedBlock = matchesHostSet(reqHost, snap.blockedHosts) ||
            (isThirdParty && matchesHostSet(reqHost, snap.thirdPartyHosts))

        // Token-indexed pattern rules
        if (!matchedBlock) {
            val tokens = extractUrlTokens(lowerUrl)
            val checked = HashSet<Int>(16)
            for (tok in tokens) {
                val list = snap.tokenIndex[tok] ?: continue
                for (idx in list) {
                    if (checked.add(idx)) {
                        val rule = snap.patternRules[idx]
                        if (matchesPatternRule(rule, lowerUrl, reqHost, pHost, isThirdParty)) {
                            matchedBlock = true
                            break
                        }
                    }
                }
                if (matchedBlock) break
            }
            if (!matchedBlock) {
                for (idx in snap.unindexedBlockIndices) {
                    val rule = snap.patternRules[idx]
                    if (matchesPatternRule(rule, lowerUrl, reqHost, pHost, isThirdParty)) {
                        matchedBlock = true
                        break
                    }
                }
            }
        }

        if (!matchedBlock) return BlockAction.ALLOW

        // Check pattern exceptions (`@@...`)
        for (ex in snap.exceptionRules) {
            if (matchesPatternRule(ex, lowerUrl, reqHost, pHost, isThirdParty)) {
                return BlockAction.ALLOW
            }
        }

        // YouTube player videoplayback must never be hard-blocked or video fails to play
        if (reqHost.endsWith("googlevideo.com") && lowerUrl.contains("/videoplayback")) {
            return BlockAction.ALLOW
        }

        return BlockAction.BLOCK
    }

    private fun hostMatchesDomain(host: String, domain: String): Boolean {
        return host == domain || (host.length > domain.length && host.endsWith(".$domain"))
    }

    private fun isYoutubePlaybackEssential(reqHost: String, pageHost: String): Boolean {
        if (reqHost == "jnn-pa.googleapis.com") return true
        val onYt = hostMatchesDomain(pageHost, "youtube.com") ||
            hostMatchesDomain(pageHost, "youtube-nocookie.com") ||
            hostMatchesDomain(pageHost, "youtu.be") ||
            hostMatchesDomain(pageHost, "youtubekids.com")
        if (!onYt) return false
        return hostMatchesDomain(reqHost, "youtube.com") ||
            hostMatchesDomain(reqHost, "youtube-nocookie.com") ||
            hostMatchesDomain(reqHost, "youtu.be") ||
            hostMatchesDomain(reqHost, "youtubekids.com") ||
            hostMatchesDomain(reqHost, "googlevideo.com") ||
            hostMatchesDomain(reqHost, "ytimg.com") ||
            hostMatchesDomain(reqHost, "ggpht.com") ||
            hostMatchesDomain(reqHost, "googleapis.com") ||
            hostMatchesDomain(reqHost, "gstatic.com") ||
            hostMatchesDomain(reqHost, "googleusercontent.com") ||
            hostMatchesDomain(reqHost, "google.com") ||
            hostMatchesDomain(reqHost, "google.co.kr") ||
            hostMatchesDomain(reqHost, "doubleclick.net") ||
            hostMatchesDomain(reqHost, "googlesyndication.com") ||
            hostMatchesDomain(reqHost, "googleadservices.com") ||
            hostMatchesDomain(reqHost, "2mdn.net")
    }

    private fun isSpotifyAudioAd(reqHost: String, lowerUrl: String): Boolean {
        if (reqHost in SPOTIFY_AUDIO_AD_HOSTS) return true
        if ((reqHost.endsWith("spotifycdn.com") || reqHost.endsWith("scdn.co") || reqHost.endsWith("akamaized.net")) &&
            (lowerUrl.contains("/audio/") || lowerUrl.contains("/mp3-ad/"))
        ) return true
        if (reqHost.endsWith("2mdn.net") && (lowerUrl.contains(".mp4") || lowerUrl.contains(".mp3"))) return true
        return false
    }

    fun cosmeticCssForHost(pageHost: String): String {
        val pHost = pageHost.trim().trimEnd('.').lowercase()
        if (pHost.isEmpty()) return ""
        val snap = snapshotRef.get()
        if (matchesHostSet(pHost, snap.elemhideHosts) || matchesHostSet(pHost, snap.documentExemptHosts)) {
            return ""
        }
        val selectors = LinkedHashSet<String>()
        if (!matchesHostSet(pHost, snap.generichideHosts)) {
            selectors.addAll(GENERIC_COSMETIC_SELECTORS)
        }
        val exceptions = HashSet<String>()
        forEachHostSuffix(pHost) { suffix ->
            snap.siteCosmeticExceptions[suffix]?.let { exceptions.addAll(it) }
            snap.siteCosmetics[suffix]?.let { list ->
                for (sel in list) {
                    if (selectors.size < 180) selectors.add(sel)
                }
            }
        }
        selectors.removeAll(exceptions)
        if (selectors.isEmpty()) return ""
        return selectors.joinToString(",") + "{display:none!important;visibility:hidden!important;height:0!important;min-height:0!important;overflow:hidden!important;}"
    }

    private fun matchesHostSet(host: String, set: Set<String>): Boolean {
        if (set.isEmpty()) return false
        var cur = host
        while (true) {
            if (cur in set) return true
            val dot = cur.indexOf('.')
            if (dot < 0 || dot + 1 >= cur.length) return false
            cur = cur.substring(dot + 1)
        }
    }

    private inline fun forEachHostSuffix(host: String, block: (String) -> Unit) {
        var cur = host
        while (true) {
            block(cur)
            val dot = cur.indexOf('.')
            if (dot < 0 || dot + 1 >= cur.length) return
            cur = cur.substring(dot + 1)
        }
    }

    private fun matchesPatternRule(
        rule: PatternRule,
        lowerUrl: String,
        reqHost: String,
        pageHost: String,
        isThirdParty: Boolean
    ): Boolean {
        if (rule.thirdPartyOnly && !isThirdParty) return false
        if (rule.firstPartyOnly && isThirdParty) return false
        if (rule.includeDomains.isNotEmpty()) {
            if (pageHost.isEmpty() || rule.includeDomains.none { pageHost == it || pageHost.endsWith(".$it") }) {
                return false
            }
        }
        if (rule.excludeDomains.isNotEmpty() && pageHost.isNotEmpty()) {
            if (rule.excludeDomains.any { pageHost == it || pageHost.endsWith(".$it") }) {
                return false
            }
        }
        return if (rule.isAnchorHost) {
            val pat = rule.pattern
            val slash = pat.indexOf('/')
            if (slash < 0) {
                reqHost == pat || reqHost.endsWith(".$pat")
            } else {
                val dom = pat.substring(0, slash)
                val path = pat.substring(slash)
                (reqHost == dom || reqHost.endsWith(".$dom")) && lowerUrl.contains(path)
            }
        } else {
            wildcardContains(lowerUrl, rule.pattern)
        }
    }

    private fun wildcardContains(text: String, pattern: String): Boolean {
        if (!pattern.contains('*') && !pattern.contains('^')) {
            return text.contains(pattern)
        }
        val parts = pattern.split('*', '^').filter { it.isNotEmpty() }
        var pos = 0
        for (p in parts) {
            val found = text.indexOf(p, pos)
            if (found < 0) return false
            pos = found + p.length
        }
        return true
    }

    private fun extractUrlTokens(url: String): List<String> {
        val out = ArrayList<String>(12)
        var start = -1
        for (i in url.indices) {
            val c = url[i]
            val ok = (c in 'a'..'z') || (c in '0'..'9') || c == '_' || c == '-'
            if (ok) {
                if (start < 0) start = i
            } else if (start >= 0) {
                val len = i - start
                if (len in 3..32) {
                    val tok = url.substring(start, i)
                    if (tok != "http" && tok != "https" && tok != "www" && tok != "com") {
                        out.add(tok)
                    }
                }
                start = -1
            }
        }
        if (start >= 0) {
            val len = url.length - start
            if (len in 3..32) out.add(url.substring(start))
        }
        return out
    }

    private fun pickIndexToken(pattern: String): String? {
        var best: String? = null
        var start = -1
        for (i in pattern.indices) {
            val c = pattern[i]
            val ok = (c in 'a'..'z') || (c in '0'..'9') || c == '_' || c == '-'
            if (ok) {
                if (start < 0) start = i
            } else if (start >= 0) {
                val tok = pattern.substring(start, i)
                if (tok.length >= 4 && tok != "http" && tok != "https" && tok != "www") {
                    if (best == null || tok.length > best.length) best = tok
                }
                start = -1
            }
        }
        if (start >= 0) {
            val tok = pattern.substring(start)
            if (tok.length >= 4 && (best == null || tok.length > best.length)) best = tok
        }
        return best
    }

    private fun registrableDomain(host: String): String {
        val parts = host.split('.')
        if (parts.size <= 2) return host
        val last = parts.last()
        val prev = parts[parts.size - 2]
        val multiPartTld = (prev == "co" || prev == "or" || prev == "go" || prev == "ne" || prev == "ac" || prev == "com") &&
            last.length == 2
        return if (multiPartTld && parts.size >= 3) {
            "${parts[parts.size - 3]}.$prev.$last"
        } else {
            "$prev.$last"
        }
    }

    private fun buildEmptySnapshot(
        customDomains: List<String>,
        allowedDomains: List<String>
    ): EngineSnapshot {
        val blocked = HashSet<String>(BUILTIN_AD_HOSTS)
        val userB = customDomains.map { it.trim().trimEnd('.').lowercase() }.filter { it.isNotEmpty() }.toHashSet()
        val userA = allowedDomains.map { it.trim().trimEnd('.').lowercase() }.filter { it.isNotEmpty() }.toHashSet()
        return EngineSnapshot(
            blockedHosts = blocked,
            thirdPartyHosts = HashSet(),
            allowedHosts = HashSet(),
            documentExemptHosts = HashSet(),
            generichideHosts = HashSet(YOUTUBE_GENERICHIDE_HOSTS),
            elemhideHosts = HashSet(),
            userBlockedHosts = userB,
            userAllowedHosts = userA,
            tokenIndex = HashMap(),
            unindexedBlockIndices = emptyList(),
            patternRules = emptyList(),
            exceptionRules = emptyList(),
            siteCosmetics = HashMap(),
            siteCosmeticExceptions = HashMap(),
            stats = AdblockStats(
                hostRules = blocked.size + userB.size,
                totalRules = blocked.size + userB.size
            )
        )
    }

    private fun compileEngine(
        cacheDir: File,
        customDomains: List<String>,
        allowedDomains: List<String>
    ): EngineSnapshot {
        val blockedHosts = HashSet<String>(65536).apply { addAll(BUILTIN_AD_HOSTS) }
        val thirdPartyHosts = HashSet<String>(4096)
        val allowedHosts = HashSet<String>(1024)
        val docExemptHosts = HashSet<String>(256)
        val generichideHosts = HashSet<String>(256).apply { addAll(YOUTUBE_GENERICHIDE_HOSTS) }
        val elemhideHosts = HashSet<String>(256)
        val patternRules = ArrayList<PatternRule>(4096)
        val exceptionRules = ArrayList<PatternRule>(512)
        val siteCosmetics = HashMap<String, MutableList<String>>(2048)
        val siteCosmeticEx = HashMap<String, HashSet<String>>(256)
        var loadedLists = 0
        var latestMod = 0L

        for (spec in FILTER_LISTS) {
            val file = File(cacheDir, spec.fileName)
            if (!file.exists() || file.length() < 128) continue
            loadedLists++
            if (file.lastModified() > latestMod) latestMod = file.lastModified()
            runCatching {
                file.bufferedReader(Charsets.UTF_8).useLines { lines ->
                    for (raw in lines) {
                        parseLine(
                            raw,
                            blockedHosts,
                            thirdPartyHosts,
                            allowedHosts,
                            docExemptHosts,
                            generichideHosts,
                            elemhideHosts,
                            patternRules,
                            exceptionRules,
                            siteCosmetics,
                            siteCosmeticEx
                        )
                    }
                }
            }
        }

        val tokenIndex = HashMap<String, MutableList<Int>>(4096)
        val unindexed = ArrayList<Int>(256)
        patternRules.forEachIndexed { idx, r ->
            val tok = pickIndexToken(r.pattern)
            if (tok != null) {
                tokenIndex.getOrPut(tok) { ArrayList(4) }.add(idx)
            } else {
                unindexed.add(idx)
            }
        }

        val userB = customDomains.map { it.trim().trimEnd('.').lowercase() }.filter { it.isNotEmpty() }.toHashSet()
        val userA = allowedDomains.map { it.trim().trimEnd('.').lowercase() }.filter { it.isNotEmpty() }.toHashSet()
        val cosmeticCount = siteCosmetics.values.sumOf { it.size } + GENERIC_COSMETIC_SELECTORS.size
        val hostCount = blockedHosts.size + thirdPartyHosts.size + userB.size
        val total = hostCount + patternRules.size + exceptionRules.size + cosmeticCount

        return EngineSnapshot(
            blockedHosts = blockedHosts,
            thirdPartyHosts = thirdPartyHosts,
            allowedHosts = allowedHosts,
            documentExemptHosts = docExemptHosts,
            generichideHosts = generichideHosts,
            elemhideHosts = elemhideHosts,
            userBlockedHosts = userB,
            userAllowedHosts = userA,
            tokenIndex = tokenIndex,
            unindexedBlockIndices = unindexed,
            patternRules = patternRules,
            exceptionRules = exceptionRules,
            siteCosmetics = siteCosmetics,
            siteCosmeticExceptions = siteCosmeticEx,
            stats = AdblockStats(
                hostRules = hostCount,
                patternRules = patternRules.size,
                exceptionRules = exceptionRules.size + allowedHosts.size,
                cosmeticRules = cosmeticCount,
                loadedLists = loadedLists,
                totalRules = total,
                lastUpdatedMs = latestMod
            )
        )
    }

    private fun parseLine(
        rawLine: String,
        blockedHosts: HashSet<String>,
        thirdPartyHosts: HashSet<String>,
        allowedHosts: HashSet<String>,
        docExemptHosts: HashSet<String>,
        generichideHosts: HashSet<String>,
        elemhideHosts: HashSet<String>,
        patternRules: MutableList<PatternRule>,
        exceptionRules: MutableList<PatternRule>,
        siteCosmetics: HashMap<String, MutableList<String>>,
        siteCosmeticEx: HashMap<String, HashSet<String>>
    ) {
        val line = rawLine.trim()
        if (line.isEmpty() || line.startsWith("!") || line.startsWith("[")) return

        // Cosmetic rules: `domain##selector` or `domain#@#selector`
        val exCosIdx = line.indexOf("#@#")
        if (exCosIdx > 0) {
            val domains = line.substring(0, exCosIdx)
            val sel = line.substring(exCosIdx + 3).trim()
            if (sel.isNotEmpty() && !sel.contains(":has(") && !sel.contains(":-abp")) {
                for (d in domains.split(',')) {
                    val h = d.trim().lowercase()
                    if (h.isNotEmpty() && !h.startsWith("~")) {
                        siteCosmeticEx.getOrPut(h) { HashSet() }.add(sel)
                    }
                }
            }
            return
        }
        val cosIdx = line.indexOf("##")
        if (cosIdx >= 0) {
            if (cosIdx == 0) return // skip massive generic list to keep Android WebView CSS fast
            val domains = line.substring(0, cosIdx)
            val sel = line.substring(cosIdx + 2).trim()
            if (sel.isEmpty() || sel.startsWith("+js(") || sel.contains(":has-text") ||
                sel.contains(":upward") || sel.contains(":-abp") || sel.length > 160
            ) return
            for (d in domains.split(',')) {
                val h = d.trim().lowercase()
                if (h.isNotEmpty() && !h.startsWith("~")) {
                    val list = siteCosmetics.getOrPut(h) { ArrayList(4) }
                    if (list.size < 60) list.add(sel)
                }
            }
            return
        }
        if (line.contains("#?#") || line.contains("#$#")) return

        val isEx = line.startsWith("@@")
        val body = if (isEx) line.substring(2) else line
        if (body.startsWith("/") && body.endsWith("/") && body.length > 2) return // skip raw regex rules

        val dollarIdx = body.lastIndexOf('$')
        val patPart: String
        val optPart: String
        if (dollarIdx > 0) {
            patPart = body.substring(0, dollarIdx).lowercase()
            optPart = body.substring(dollarIdx + 1).lowercase()
        } else {
            patPart = body.lowercase()
            optPart = ""
        }
        if (patPart.length < 4) return

        var thirdParty = false
        var firstParty = false
        var isDoc = false
        var isGenericHide = false
        var isElemHide = false
        var skipUnsupported = false
        val incDomains = ArrayList<String>()
        val excDomains = ArrayList<String>()

        if (optPart.isNotEmpty()) {
            for (opt in optPart.split(',')) {
                val o = opt.trim()
                when {
                    o == "third-party" || o == "3p" -> thirdParty = true
                    o == "~third-party" || o == "first-party" || o == "1p" -> firstParty = true
                    o == "document" || o == "doc" -> isDoc = true
                    o == "generichide" || o == "ghide" -> isGenericHide = true
                    o == "elemhide" || o == "ehide" -> isElemHide = true
                    o == "popup" || o == "csp" || o.startsWith("csp=") || o.startsWith("redirect") ||
                        o.startsWith("removeparam") || o == "badfilter" -> skipUnsupported = true
                    o.startsWith("domain=") -> {
                        for (d in o.substring(7).split('|')) {
                            val dn = d.trim()
                            if (dn.startsWith("~") && dn.length > 1) excDomains.add(dn.substring(1))
                            else if (dn.isNotEmpty()) incDomains.add(dn)
                        }
                    }
                }
            }
        }
        if (skipUnsupported) return

        // Pure domain host rule: `||example.com^`
        if (patPart.startsWith("||")) {
            val rest = patPart.substring(2).trimEnd('^', '|')
            val isPureHost = rest.contains('.') && !rest.contains('/') && !rest.contains('*') &&
                !rest.contains('?') && !rest.contains('^') && incDomains.isEmpty() && excDomains.isEmpty()
            if (isPureHost) {
                if (isEx) {
                    when {
                        isDoc -> docExemptHosts.add(rest)
                        isGenericHide -> generichideHosts.add(rest)
                        isElemHide -> elemhideHosts.add(rest)
                        !thirdParty && !firstParty -> allowedHosts.add(rest)
                    }
                    return
                }
                if (!firstParty) {
                    if (thirdParty) thirdPartyHosts.add(rest) else blockedHosts.add(rest)
                    return
                }
            }
            if (isEx && (isDoc || isGenericHide || isElemHide)) return
            val rule = PatternRule(
                pattern = rest,
                isAnchorHost = true,
                thirdPartyOnly = thirdParty,
                firstPartyOnly = firstParty,
                includeDomains = incDomains,
                excludeDomains = excDomains,
                isException = isEx
            )
            if (isEx) {
                if (exceptionRules.size < 2500) exceptionRules.add(rule)
            } else {
                if (patternRules.size < 12000) patternRules.add(rule)
            }
            return
        }

        if (isEx && (isDoc || isGenericHide || isElemHide)) return
        val cleanPat = patPart.trim('|')
        if (cleanPat.length < 5) return
        val rule = PatternRule(
            pattern = cleanPat,
            isAnchorHost = false,
            thirdPartyOnly = thirdParty,
            firstPartyOnly = firstParty,
            includeDomains = incDomains,
            excludeDomains = excDomains,
            isException = isEx
        )
        if (isEx) {
            if (exceptionRules.size < 2500) exceptionRules.add(rule)
        } else {
            if (patternRules.size < 12000) patternRules.add(rule)
        }
    }

    private val GENERIC_COSMETIC_SELECTORS = listOf(
        "ins.adsbygoogle",
        "[id^=\"google_ads_iframe\"]",
        "iframe[src*=\"doubleclick.net\"]",
        "iframe[src*=\"googlesyndication.com\"]",
        "div[data-ad-slot]",
        ".ad-banner",
        ".ad-container",
        ".adsbox",
        ".adsbygoogle",
        ".kakao_ad_area",
        "ins.kakao_ad_area",
        "[id^=\"div-gpt-ad\"]",
        ".taboola-widget",
        ".OUTBRAIN",
        "[data-dable-widget]"
    )

    /**
     * Built-in YouTube Ad Blocker + Shorts Hider + Cookie Auto-Dismiss JS scriptlets
     * matching PC CrBrowser (`src/extensions.rs` + `src/adblock.rs`).
     */
    fun buildInjectedScript(
        pageHost: String,
        adblockActive: Boolean,
        youtubeEnhancer: Boolean,
        youtubeHideShorts: Boolean,
        cookieBannerBlocker: Boolean
    ): String {
        val sb = StringBuilder(2048)
        sb.append("(function(){'use strict';")

        // 1. Cosmetic CSS injection
        if (adblockActive) {
            val css = cosmeticCssForHost(pageHost)
            if (css.isNotEmpty()) {
                val escaped = css.replace("\\", "\\\\").replace("'", "\\'").replace("\n", "")
                sb.append(
                    "var st=document.getElementById('crb-cosmetic')||document.createElement('style');" +
                        "st.id='crb-cosmetic';st.textContent='$escaped';" +
                        "(document.head||document.documentElement).appendChild(st);"
                )
            }
        }

        // 2. YouTube Enhancer (Mobile m.youtube.com + Desktop youtube.com ad skipper & cleanup)
        if (adblockActive && youtubeEnhancer && pageHost.endsWith("youtube.com")) {
            sb.append(YOUTUBE_ENHANCER_JS)
            if (youtubeHideShorts) {
                sb.append(YOUTUBE_HIDE_SHORTS_JS)
            }
        }

        // 3. Cookie Banner Auto-Dismiss
        if (cookieBannerBlocker) {
            sb.append(COOKIE_BANNER_DISMISS_JS)
        }

        sb.append("})();")
        return sb.toString()
    }

    private const val YOUTUBE_ENHANCER_JS = """
if(!window.__crbYtHook){
  window.__crbYtHook=true;
  var ytCss=document.createElement('style');
  ytCss.textContent='.ytp-ad-overlay-container,ytm-promoted-sparkles-web-renderer,ytm-promoted-video-renderer,ytd-ad-slot-renderer,ytd-in-feed-ad-layout-renderer,ytd-display-ad-renderer,ad-slot-renderer{display:none!important}';
  (document.head||document.documentElement).appendChild(ytCss);
  var inAd=false,wasMuted=false,adVideoRef=null;
  var skipAds=function(){
    try{
      if(document.hidden)return;
      var btn=document.querySelector('.ytp-skip-ad-button,.ytp-ad-skip-button,.ytp-ad-skip-button-modern,.ytm-skip-ad-button,.ytp-ad-skip-button-slot button,.ytp-ad-overlay-close-button');
      if(btn&&!btn.disabled&&btn.getAttribute('aria-disabled')!=='true'){
        var cs=getComputedStyle(btn);
        if(!cs||(cs.display!=='none'&&cs.visibility!=='hidden')){btn.click();}
      }
      var p=document.querySelector('.ad-showing,.ad-interrupting');
      var v=document.querySelector('video.html5-main-video, video');
      if(p&&v){
        if(!inAd||adVideoRef!==v){inAd=true;adVideoRef=v;wasMuted=v.muted;}
        v.muted=true;
      }else if(inAd&&v){
        inAd=false;adVideoRef=null;v.muted=wasMuted;
      }
    }catch(e){}
  };
  setInterval(skipAds,350);
}
"""

    private const val YOUTUBE_HIDE_SHORTS_JS = """
var shCss=document.getElementById('crb-yt-shorts')||document.createElement('style');
shCss.id='crb-yt-shorts';
shCss.textContent='ytm-reel-shelf-renderer,ytd-reel-shelf-renderer,ytd-rich-section-renderer:has(a[href*="/shorts/"]),ytm-pivot-bar-item-renderer:has(.pivot-shorts){display:none!important}';
(document.head||document.documentElement).appendChild(shCss);
"""

    private const val COOKIE_BANNER_DISMISS_JS = """
if(!window.__crbCookieDone){
  window.__crbCookieDone=true;
  setTimeout(function(){
    try{
      var sels=['#onetrust-reject-all-handler','.ot-pc-refuse-all-handler','#CybotCookiebotDialogBodyButtonDecline','button[data-testid="reject-all"]','button[aria-label*="Reject"]','button[aria-label*="거부"]'];
      for(var i=0;i<sels.length;i++){
        var b=document.querySelector(sels[i]);
        if(b&&b.offsetParent!==null){b.click();break;}
      }
    }catch(e){}
  },900);
}
"""
}
