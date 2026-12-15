package com.crbrowser.mobile.data

import android.content.Context
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.File
import java.util.UUID

@Serializable
data class BrowserSettings(
    val theme: String = "dark", // "dark" | "midnight" | "light"
    val accentColor: String = "#4f8cff",
    val searchEngine: String = "google", // "google" | "naver" | "bing" | "duckduckgo" | "custom"
    val customSearchUrl: String = "",
    val toolbarAtBottom: Boolean = true,
    val adblockEnabled: Boolean = true,
    val adblockWhitelist: List<String> = emptyList(),
    val adblockCustomDomains: List<String> = emptyList(),
    val adblockAllowedDomains: List<String> = emptyList(),
    val extYoutubeEnhancer: Boolean = true,
    val extYoutubeHideShorts: Boolean = false,
    val extClearUrls: Boolean = true,
    val extCookieBanners: Boolean = true,
    val extDarkWebPages: Boolean = false,
    val httpsFirst: Boolean = true,
    val desktopModeDefault: Boolean = false,
    val restoreSession: Boolean = true,
    val totalAdsBlocked: Long = 0L
)

@Serializable
data class BookmarkItem(
    val id: String = newId(),
    val title: String,
    val url: String,
    val folder: String = "",
    val createdAt: Long = System.currentTimeMillis()
)

@Serializable
data class HistoryItem(
    val id: String = newId(),
    val title: String,
    val url: String,
    val visitedAt: Long = System.currentTimeMillis(),
    val visitCount: Int = 1
)

@Serializable
data class SpeedDialItem(
    val id: String = newId(),
    val title: String,
    val url: String,
    val color: String = "#4f8cff"
)

@Serializable
data class DownloadItem(
    val id: String = newId(),
    val filename: String,
    val url: String,
    val mimeType: String = "application/octet-stream",
    val downloadManagerId: Long = -1L,
    val savePath: String = "",
    val totalBytes: Long = 0L,
    val receivedBytes: Long = 0L,
    val state: String = "in_progress", // "in_progress" | "completed" | "failed"
    val startedAt: Long = System.currentTimeMillis()
)

@Serializable
data class UserScriptItem(
    val id: String = newId(),
    val name: String,
    val pattern: String,
    val kind: String = "js", // "js" | "css"
    val code: String,
    val enabled: Boolean = true
)

@Serializable
data class SavedTabState(
    val url: String,
    val title: String,
    val desktopMode: Boolean = false
)

@Serializable
data class SessionSnapshot(
    val tabs: List<SavedTabState> = emptyList(),
    val activeIndex: Int = 0
)

fun newId(): String = "${System.currentTimeMillis()}_${UUID.randomUUID().toString().take(6)}"

fun defaultSpeedDial(): List<SpeedDialItem> = listOf(
    SpeedDialItem("sd_google", "Google", "https://www.google.com", "#4285f4"),
    SpeedDialItem("sd_youtube", "YouTube", "https://m.youtube.com", "#ef4444"),
    SpeedDialItem("sd_naver", "Naver", "https://m.naver.com", "#03c75a"),
    SpeedDialItem("sd_github", "GitHub", "https://github.com", "#6e40c9"),
    SpeedDialItem("sd_gemini", "Gemini", "https://gemini.google.com", "#4f8cff"),
    SpeedDialItem("sd_drive", "Drive", "https://drive.google.com", "#f59e0b")
)

class BrowserStorage(context: Context) {
    private val dir = File(context.filesDir, "cbrowser").apply { mkdirs() }
    val adblockCacheDir = File(context.filesDir, "adblock_lists").apply { mkdirs() }

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = false
    }

    fun loadSettings(): BrowserSettings = readJson("settings.json") ?: BrowserSettings()
    fun saveSettings(s: BrowserSettings) = writeJsonAtomic("settings.json", s)

    fun loadBookmarks(): List<BookmarkItem> = readJson("bookmarks.json") ?: emptyList()
    fun saveBookmarks(list: List<BookmarkItem>) = writeJsonAtomic("bookmarks.json", list)

    fun loadHistory(): List<HistoryItem> = readJson("history.json") ?: emptyList()
    fun saveHistory(list: List<HistoryItem>) = writeJsonAtomic("history.json", list.take(1000))

    fun loadSpeedDial(): List<SpeedDialItem> = readJson("speed_dial.json") ?: defaultSpeedDial()
    fun saveSpeedDial(list: List<SpeedDialItem>) = writeJsonAtomic("speed_dial.json", list)

    fun loadDownloads(): List<DownloadItem> = readJson("downloads.json") ?: emptyList()
    fun saveDownloads(list: List<DownloadItem>) = writeJsonAtomic("downloads.json", list.take(200))

    fun loadUserScripts(): List<UserScriptItem> = readJson("userscripts.json") ?: emptyList()
    fun saveUserScripts(list: List<UserScriptItem>) = writeJsonAtomic("userscripts.json", list)

    fun loadSession(): SessionSnapshot = readJson("session.json") ?: SessionSnapshot()
    fun saveSession(snap: SessionSnapshot) = writeJsonAtomic("session.json", snap)

    private inline fun <reified T> readJson(name: String): T? {
        val file = File(dir, name)
        if (!file.exists()) return null
        return runCatching {
            json.decodeFromString<T>(file.readText(Charsets.UTF_8))
        }.onFailure {
            // Preserve corrupt file backup just like PC CrBrowser storage.rs
            runCatching {
                file.copyTo(File(dir, "$name.corrupt.${System.currentTimeMillis()}"), overwrite = true)
            }
        }.getOrNull()
    }

    private inline fun <reified T> writeJsonAtomic(name: String, value: T) {
        runCatching {
            val target = File(dir, name)
            val tmp = File(dir, "$name.tmp.${UUID.randomUUID().toString().take(8)}")
            tmp.writeText(json.encodeToString(value), Charsets.UTF_8)
            if (!tmp.renameTo(target)) {
                tmp.copyTo(target, overwrite = true)
                tmp.delete()
            }
        }
    }
}
