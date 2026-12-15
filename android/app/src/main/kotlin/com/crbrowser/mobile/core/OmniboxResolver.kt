package com.crbrowser.mobile.core

import java.net.URLEncoder
import kotlin.math.abs
import kotlin.math.pow

data class BangMatch(val engineName: String, val url: String)

data class OmniboxSuggestion(
    val kind: String, // "url" | "calc" | "bang" | "bookmark" | "history" | "search"
    val title: String,
    val subtitle: String,
    val url: String
)

/**
 * Domain recognition, search engine routing, bang shortcuts, and inline math evaluator
 * matching PC CrBrowser `src/pages.rs` v2.10.7.
 */
object OmniboxResolver {
    const val NEWTAB_URL = "crbrowser://newtab"

    fun isInternalUrl(url: String): Boolean =
        url.startsWith("crbrowser://", ignoreCase = true) ||
            url.startsWith("cbrowser://", ignoreCase = true)

    fun extractHost(url: String): String {
        val trimmed = url.trim()
        val schemeIdx = trimmed.indexOf("://")
        val afterScheme = if (schemeIdx >= 0) trimmed.substring(schemeIdx + 3) else trimmed
        val hostPort = afterScheme.substringBefore('/').substringBefore('?').substringBefore('#')
        val withoutUser = hostPort.substringAfterLast('@')
        if (withoutUser.startsWith("[")) {
            val end = withoutUser.indexOf(']')
            if (end > 0) return withoutUser.substring(1, end).lowercase()
        }
        return withoutUser.substringBefore(':').trimEnd('.').lowercase()
    }

    fun isValidIpv4(host: String): Boolean {
        val parts = host.split('.')
        if (parts.size != 4) return false
        return parts.all { p ->
            p.isNotEmpty() && p.length <= 3 && p.all { it.isDigit() } && (p.toIntOrNull() in 0..255)
        }
    }

    fun looksLikeUrl(rawInput: String): Boolean {
        val s = rawInput.trim()
        if (s.isEmpty() || s.any { it.isWhitespace() }) return false
        val lower = s.lowercase()
        if (lower.startsWith("http://") || lower.startsWith("https://") ||
            lower.startsWith("crbrowser://") || lower.startsWith("about:") ||
            lower.startsWith("file://")
        ) return true

        // Email address -> search, not URL
        val beforeSlash = s.substringBefore('/').substringBefore('?').substringBefore('#')
        if ('@' in beforeSlash) return false

        // IPv6 bracketed literal e.g. [::1]:3000
        if (beforeSlash.startsWith("[") && beforeSlash.contains("]")) {
            return true
        }

        // Split host & optional port
        val colonIdx = beforeSlash.lastIndexOf(':')
        val hostPart: String
        val hasValidPort: Boolean
        if (colonIdx > 0) {
            val portStr = beforeSlash.substring(colonIdx + 1)
            val portNum = portStr.toIntOrNull()
            if (portNum != null && portNum in 1..65535 && portStr.all { it.isDigit() }) {
                hostPart = beforeSlash.substring(0, colonIdx)
                hasValidPort = true
            } else {
                return false
            }
        } else {
            hostPart = beforeSlash
            hasValidPort = false
        }

        val cleanHost = hostPart.trimEnd('.')
        if (cleanHost.isEmpty()) return false
        if (cleanHost.equals("localhost", ignoreCase = true)) return true
        if (isValidIpv4(cleanHost)) return true

        // Single-label host with explicit port (e.g. `myserver:8080`)
        if (hasValidPort && !cleanHost.contains('.')) {
            return cleanHost.all { it.isLetterOrDigit() || it == '-' }
        }

        // Standard domain check with IANA TLD registry
        if (!cleanHost.contains('.')) return false
        val labels = cleanHost.split('.')
        if (labels.any { it.isEmpty() || it.startsWith('-') || it.endsWith('-') }) return false

        // Reject common non-domain expressions: `React.useState` (camelCase member), `v1.0`
        val tld = labels.last()
        if (tld.all { it.isDigit() }) return false

        // If no scheme and no slash, reject CamelCase code identifiers like `React.useState`
        val hasPathOrQuery = s.contains('/') || s.contains('?')
        if (!hasPathOrQuery && labels.size == 2) {
            val hasUpperInTld = tld.any { it.isUpperCase() }
            if (hasUpperInTld && tld.any { it.isLowerCase() }) return false
        }

        // Reject 3-part filenames like `app.config.json` or `index.html`
        if (TldRegistry.isLikelyFileExtension(tld)) return false

        // Reject `react/index.html` where host has no dot
        return TldRegistry.isKnownTld(tld)
    }

    fun resolveBangSearch(input: String): BangMatch? {
        val trimmed = input.trim()
        if (!trimmed.startsWith("!") || trimmed.length < 3) return null
        val sp = trimmed.indexOf(' ')
        if (sp <= 1) return null
        val bang = trimmed.substring(1, sp).lowercase()
        val query = trimmed.substring(sp + 1).trim()
        if (query.isEmpty()) return null
        val enc = urlEncode(query)
        return when (bang) {
            "g", "google" -> BangMatch("Google", "https://www.google.com/search?q=$enc")
            "n", "naver" -> BangMatch("Naver", "https://search.naver.com/search.naver?query=$enc")
            "y", "yt", "youtube" -> BangMatch("YouTube", "https://www.youtube.com/results?search_query=$enc")
            "gh", "github" -> BangMatch("GitHub", "https://github.com/search?q=$enc")
            "w", "wiki" -> BangMatch("Wikipedia", "https://ko.wikipedia.org/w/index.php?search=$enc")
            "namu" -> BangMatch("나무위키", "https://namu.wiki/Search?q=$enc")
            "d", "ddg" -> BangMatch("DuckDuckGo", "https://duckduckgo.com/?q=$enc")
            "b", "bing" -> BangMatch("Bing", "https://www.bing.com/search?q=$enc")
            "m", "map", "maps" -> BangMatch("Google 지도", "https://www.google.com/maps/search/$enc")
            "tr", "papago" -> BangMatch("Papago 번역", "https://papago.naver.com/?sk=auto&tk=ko&st=$enc")
            else -> null
        }
    }

    fun buildSearchUrl(query: String, engine: String, customTemplate: String = ""): String {
        val enc = urlEncode(query.trim())
        return when (engine.lowercase()) {
            "naver" -> "https://search.naver.com/search.naver?query=$enc"
            "bing" -> "https://www.bing.com/search?q=$enc"
            "duckduckgo" -> "https://duckduckgo.com/?q=$enc"
            "custom" -> {
                val t = customTemplate.trim()
                if (t.startsWith("https://", ignoreCase = true) || t.startsWith("http://", ignoreCase = true)) {
                    if (t.contains("%s")) t.replace("%s", enc) else "$t$enc"
                } else {
                    "https://www.google.com/search?q=$enc"
                }
            }
            else -> "https://www.google.com/search?q=$enc"
        }
    }

    fun resolveNavigationUrl(
        rawInput: String,
        engine: String = "google",
        customTemplate: String = "",
        httpsFirst: Boolean = true
    ): String {
        val s = rawInput.trim()
        if (s.isEmpty()) return NEWTAB_URL
        resolveBangSearch(s)?.let { return it.url }

        val lower = s.lowercase()
        if (lower.startsWith("crbrowser://") || lower.startsWith("cbrowser://")) {
            return NEWTAB_URL
        }
        if (lower.startsWith("http://") || lower.startsWith("https://") || lower.startsWith("about:")) {
            if (httpsFirst && lower.startsWith("http://")) {
                val host = extractHost(s)
                if (!TldRegistry.isLocalOrPrivateHost(host)) {
                    return "https://" + s.substring(7)
                }
            }
            return s
        }
        if (looksLikeUrl(s)) {
            val host = extractHost(s)
            val scheme = if (TldRegistry.isLocalOrPrivateHost(host)) "http://" else "https://"
            return "$scheme$s"
        }
        return buildSearchUrl(s, engine, customTemplate)
    }

    fun urlEncode(s: String): String =
        runCatching { URLEncoder.encode(s, "UTF-8") }.getOrDefault(s)

    /**
     * Inline math expression evaluator (`+ - * / ^ ()`, exact precedence, overflow guard).
     * Returns formatted result string if input is a pure arithmetic expression with at least one operator.
     */
    fun evalMathExpression(raw: String): String? {
        val expr = raw.trim()
            .replace("×", "*")
            .replace("÷", "/")
            .replace(" ", "")
        if (expr.length < 3 || expr.length > 80) return null
        if (!expr.any { it in "+-*/^" }) return null
        if (expr.any { !it.isDigit() && it !in "+-*/^.()" }) return null
        val parser = MathParser(expr)
        val result = parser.parseExpression() ?: return null
        if (parser.pos != expr.length || !result.isFinite()) return null
        val rounded = result.toLong()
        return if (abs(result - rounded.toDouble()) < 1e-9 && abs(result) < 1e15) {
            rounded.toString()
        } else {
            String.format(java.util.Locale.US, "%.8f", result)
                .trimEnd('0')
                .trimEnd('.')
        }
    }

    private class MathParser(private val s: String) {
        var pos = 0

        fun parseExpression(): Double? {
            var v = parseTerm() ?: return null
            while (pos < s.length) {
                when (s[pos]) {
                    '+' -> { pos++; v += parseTerm() ?: return null }
                    '-' -> { pos++; v -= parseTerm() ?: return null }
                    else -> break
                }
            }
            return v
        }

        private fun parseTerm(): Double? {
            var v = parsePower() ?: return null
            while (pos < s.length) {
                when (s[pos]) {
                    '*' -> { pos++; v *= parsePower() ?: return null }
                    '/' -> {
                        pos++
                        val d = parsePower() ?: return null
                        if (d == 0.0) return null
                        v /= d
                    }
                    else -> break
                }
            }
            return v
        }

        private fun parsePower(): Double? {
            val base = parseUnary() ?: return null
            if (pos < s.length && s[pos] == '^') {
                pos++
                val exp = parsePower() ?: return null
                if (abs(exp) > 1000.0) return null
                return base.pow(exp)
            }
            return base
        }

        private fun parseUnary(): Double? {
            if (pos >= s.length) return null
            return when (s[pos]) {
                '+' -> { pos++; parseUnary() }
                '-' -> { pos++; parseUnary()?.let { -it } }
                else -> parsePrimary()
            }
        }

        private fun parsePrimary(): Double? {
            if (pos >= s.length) return null
            if (s[pos] == '(') {
                pos++
                val v = parseExpression() ?: return null
                if (pos >= s.length || s[pos] != ')') return null
                pos++
                return v
            }
            val start = pos
            var dotSeen = false
            while (pos < s.length) {
                val c = s[pos]
                if (c.isDigit()) {
                    pos++
                } else if (c == '.' && !dotSeen) {
                    dotSeen = true
                    pos++
                } else {
                    break
                }
            }
            if (pos == start) return null
            return s.substring(start, pos).toDoubleOrNull()
        }
    }
}
