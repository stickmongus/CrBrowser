package com.crbrowser.mobile.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL

data class MobileUpdateInfo(
    val latestVersion: String,
    val notes: String,
    val apkDownloadUrl: String,
    val releasePageUrl: String
)

/**
 * Unified GitHub Releases update checker for CrBrowser Mobile.
 * Queries the same `stickmongus/CrBrowser/releases/latest` endpoint as Windows PC CrBrowser,
 * selecting the `.apk` asset while cleanly ignoring `.exe` desktop assets.
 */
object AppUpdater {
    const val GITHUB_REPO = "stickmongus/CrBrowser"
    private const val LATEST_RELEASE_API = "https://api.github.com/repos/$GITHUB_REPO/releases/latest"
    private const val DEFAULT_RELEASE_PAGE = "https://github.com/$GITHUB_REPO/releases/latest"
    private const val MAX_JSON_BYTES = 2 * 1024 * 1024

    private val json = Json { ignoreUnknownKeys = true }

    fun parseSemver(raw: String): Triple<Int, Int, Int>? {
        val cleaned = raw.trim().trimStart('v', 'V')
        if (cleaned.isEmpty()) return null
        val parts = cleaned.split('.')
        if (parts.size < 2) return null
        val maj = parts[0].takeWhile { it.isDigit() }.toIntOrNull() ?: return null
        val min = parts[1].takeWhile { it.isDigit() }.toIntOrNull() ?: return null
        val pat = parts.getOrNull(2)?.takeWhile { it.isDigit() }?.toIntOrNull() ?: 0
        return Triple(maj, min, pat)
    }

    fun isNewer(latest: String, current: String): Boolean {
        val l = parseSemver(latest) ?: return false
        val c = parseSemver(current) ?: return false
        if (l.first != c.first) return l.first > c.first
        if (l.second != c.second) return l.second > c.second
        return l.third > c.third
    }

    fun isAllowedGithubUrl(rawUrl: String): Boolean {
        val trimmed = rawUrl.trim()
        if (!trimmed.startsWith("https://", ignoreCase = true)) return false
        val uri = runCatching { URI(trimmed) }.getOrNull() ?: return false
        if (!uri.scheme.equals("https", ignoreCase = true)) return false
        if (!uri.userInfo.isNullOrEmpty()) return false
        val host = uri.host?.trimEnd('.')?.lowercase() ?: return false
        return host == "github.com" ||
            host == "api.github.com" ||
            host.endsWith(".github.com") ||
            host.endsWith(".githubusercontent.com")
    }

    fun parseReleaseJson(jsonBody: String, currentVersion: String): MobileUpdateInfo? {
        val root = runCatching { json.parseToJsonElement(jsonBody).jsonObject }.getOrNull() ?: return null
        if (root["draft"]?.jsonPrimitive?.booleanOrNull == true) return null
        if (root["prerelease"]?.jsonPrimitive?.booleanOrNull == true) return null

        val tagName = root["tag_name"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
        val latestVersion = tagName.trimStart('v', 'V')
        if (latestVersion.isEmpty() || !isNewer(latestVersion, currentVersion)) return null

        val assets = root["assets"]?.jsonArray ?: return null
        var apkUrl: String? = null
        for (el in assets) {
            val obj = runCatching { el.jsonObject }.getOrNull() ?: continue
            val name = obj["name"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
            val dlUrl = obj["browser_download_url"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
            if (name.endsWith(".apk", ignoreCase = true) && isAllowedGithubUrl(dlUrl)) {
                apkUrl = dlUrl
                break
            }
        }
        val validApkUrl = apkUrl ?: return null

        val rawHtmlUrl = root["html_url"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
        val releasePageUrl = if (isAllowedGithubUrl(rawHtmlUrl)) rawHtmlUrl else DEFAULT_RELEASE_PAGE
        val notes = root["body"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()

        return MobileUpdateInfo(
            latestVersion = latestVersion,
            notes = notes,
            apkDownloadUrl = validApkUrl,
            releasePageUrl = releasePageUrl
        )
    }

    suspend fun checkLatestRelease(currentVersion: String): Result<MobileUpdateInfo?> =
        withContext(Dispatchers.IO) {
            runCatching {
                val conn = (URL(LATEST_RELEASE_API).openConnection() as HttpURLConnection).apply {
                    requestMethod = "GET"
                    connectTimeout = 10_000
                    readTimeout = 12_000
                    instanceFollowRedirects = true
                    setRequestProperty("User-Agent", "CrBrowser-Mobile/$currentVersion")
                    setRequestProperty("Accept", "application/vnd.github+json")
                }
                try {
                    val code = conn.responseCode
                    if (code !in 200..299) {
                        error("GitHub API HTTP $code")
                    }
                    val bytes = conn.inputStream.use { it.readBytes() }
                    if (bytes.size > MAX_JSON_BYTES) {
                        error("Release payload too large")
                    }
                    parseReleaseJson(String(bytes, Charsets.UTF_8), currentVersion)
                } finally {
                    conn.disconnect()
                }
            }
        }
}
