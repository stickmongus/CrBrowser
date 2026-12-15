package com.crbrowser.mobile.core

import java.net.URI

/**
 * Built-in ClearURLs tracking parameter cleaner (exact parity with PC CrBrowser `src/extensions.rs`).
 */
object ClearUrls {
    private val TRACKING_EXACT = setOf(
        "fbclid", "gclid", "dclid", "gbraid", "wbraid", "msclkid", "yclid", "twclid", "ttclid",
        "mc_cid", "mc_eid", "igshid", "igsh", "si", "spm", "scm", "ref_src", "ref_url",
        "mkt_tok", "vero_id", "oly_anon_id", "oly_enc_id", "_hsenc", "_hsmi", "hsa_cam",
        "hsa_grp", "hsa_mt", "hsa_src", "hsa_ad", "hsa_acc", "hsa_net", "hsa_ver", "hsa_la",
        "hsa_ol", "hsa_kw", "na_id", "na_source", "na_medium", "na_campaign", "n_media",
        "n_query", "n_rank", "n_ad_group", "n_ad", "n_campaign_type", "n_keyword_id",
        "n_keyword", "n_mall_pid", "n_mall_id", "n_ad_group_type", "trk", "trkcampaign",
        "feature", "pp"
    )

    private val TRACKING_PREFIXES = listOf("utm_", "ga_", "pk_", "mtm_", "icid")

    fun clean(url: String): String {
        val lower = url.lowercase()
        if (!lower.startsWith("http://") && !lower.startsWith("https://")) return url
        val qIdx = url.indexOf('?')
        if (qIdx < 0) return url
        val hashIdx = url.indexOf('#', qIdx)
        val base = url.substring(0, qIdx)
        val query = if (hashIdx >= 0) url.substring(qIdx + 1, hashIdx) else url.substring(qIdx + 1)
        val frag = if (hashIdx >= 0) url.substring(hashIdx) else ""
        if (query.isEmpty()) return url

        val host = runCatching { URI(url).host?.lowercase().orEmpty() }.getOrDefault("")
        val isYoutube = host.endsWith("youtube.com") || host == "youtu.be"

        var removed = false
        val kept = query.split('&').filter { pair ->
            if (pair.isEmpty()) return@filter false
            val key = pair.substringBefore('=').lowercase()
            // Preserve `feature` / `pp` only when needed; strip `si` on YouTube shares & standard trackers
            val isTracker = when {
                key == "feature" || key == "pp" -> isYoutube
                key in TRACKING_EXACT -> true
                TRACKING_PREFIXES.any { key.startsWith(it) } -> true
                else -> false
            }
            if (isTracker) {
                removed = true
                false
            } else {
                true
            }
        }
        if (!removed) return url
        return if (kept.isEmpty()) "$base$frag" else "$base?${kept.joinToString("&")}$frag"
    }
}
