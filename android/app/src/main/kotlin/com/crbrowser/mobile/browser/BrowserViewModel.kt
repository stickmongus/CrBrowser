package com.crbrowser.mobile.browser

import android.app.Application
import android.app.DownloadManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Environment
import android.webkit.CookieManager
import android.webkit.URLUtil
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.crbrowser.mobile.BuildConfig
import com.crbrowser.mobile.core.AdblockEngine
import com.crbrowser.mobile.core.AdblockStats
import com.crbrowser.mobile.core.AppUpdater
import com.crbrowser.mobile.core.MobileUpdateInfo
import com.crbrowser.mobile.core.OmniboxResolver
import com.crbrowser.mobile.core.OmniboxSuggestion
import com.crbrowser.mobile.core.SearchSuggester
import com.crbrowser.mobile.core.TldRegistry
import com.crbrowser.mobile.data.BookmarkItem
import com.crbrowser.mobile.data.BrowserSettings
import com.crbrowser.mobile.data.BrowserStorage
import com.crbrowser.mobile.data.DownloadItem
import com.crbrowser.mobile.data.HistoryItem
import com.crbrowser.mobile.data.SavedTabState
import com.crbrowser.mobile.data.SessionSnapshot
import com.crbrowser.mobile.data.SpeedDialItem
import com.crbrowser.mobile.data.UserScriptItem
import com.crbrowser.mobile.data.newId
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

enum class BrowserOverlay {
    NONE,
    TAB_SWITCHER,
    BOOKMARKS,
    HISTORY,
    DOWNLOADS,
    SETTINGS,
    USERSCRIPTS,
    CHANGELOG
}

enum class BrowserSheet {
    NONE,
    MENU,
    SHIELD,
    ADD_SPEED_DIAL
}

data class TabModel(
    val id: String = newId(),
    val url: String = OmniboxResolver.NEWTAB_URL,
    val title: String = "새 탭",
    val isIncognito: Boolean = false,
    val desktopMode: Boolean = false,
    val isLoading: Boolean = false,
    val progress: Int = 0,
    val canGoBack: Boolean = false,
    val canGoForward: Boolean = false,
    val adsBlocked: Int = 0,
    val blockedDomains: List<String> = emptyList(),
    val favicon: Bitmap? = null
) {
    val isNewTab: Boolean get() = OmniboxResolver.isInternalUrl(url)
    val host: String get() = if (isNewTab) "" else OmniboxResolver.extractHost(url)
    val isHttps: Boolean get() = url.startsWith("https://", ignoreCase = true)
}

data class BrowserUiState(
    val tabs: List<TabModel> = listOf(TabModel()),
    val activeTabId: String = "",
    val closedTabs: List<SavedTabState> = emptyList(),
    val settings: BrowserSettings = BrowserSettings(),
    val bookmarks: List<BookmarkItem> = emptyList(),
    val history: List<HistoryItem> = emptyList(),
    val speedDial: List<SpeedDialItem> = emptyList(),
    val downloads: List<DownloadItem> = emptyList(),
    val userScripts: List<UserScriptItem> = emptyList(),
    val adblockStats: AdblockStats = AdblockStats(),
    val adblockUpdating: Boolean = false,
    val availableUpdate: MobileUpdateInfo? = null,
    val checkingUpdate: Boolean = false,
    val omniboxOpen: Boolean = false,
    val omniboxQuery: String = "",
    val suggestions: List<OmniboxSuggestion> = emptyList(),
    val findOpen: Boolean = false,
    val findQuery: String = "",
    val findCurrent: Int = 0,
    val findTotal: Int = 0,
    val overlay: BrowserOverlay = BrowserOverlay.NONE,
    val sheet: BrowserSheet = BrowserSheet.NONE,
    val toast: String? = null
) {
    val activeTab: TabModel
        get() = tabs.firstOrNull { it.id == activeTabId } ?: tabs.first()
}

class BrowserViewModel(application: Application) : AndroidViewModel(application) {
    val storage = BrowserStorage(application)
    val webViewPool = CrWebViewPool(application, this)

    private val _ui = MutableStateFlow(BrowserUiState())
    val ui: StateFlow<BrowserUiState> = _ui.asStateFlow()

    private var suggestJob: Job? = null
    private var toastJob: Job? = null
    private var adsBlockedDeltaSinceSave = 0

    init {
        TldRegistry.init(application)

        val settings = storage.loadSettings()
        val bookmarks = storage.loadBookmarks()
        val history = storage.loadHistory()
        val speedDial = storage.loadSpeedDial()
        val downloads = storage.loadDownloads()
        val userScripts = storage.loadUserScripts()

        val initialTabs = if (settings.restoreSession) {
            val snap = storage.loadSession()
            if (snap.tabs.isNotEmpty()) {
                snap.tabs.map {
                    TabModel(
                        url = it.url,
                        title = it.title.ifBlank { "새 탭" },
                        desktopMode = it.desktopMode
                    )
                }
            } else listOf(TabModel(desktopMode = settings.desktopModeDefault))
        } else {
            listOf(TabModel(desktopMode = settings.desktopModeDefault))
        }
        val activeIdx = if (settings.restoreSession) {
            storage.loadSession().activeIndex.coerceIn(0, initialTabs.lastIndex)
        } else 0

        _ui.value = BrowserUiState(
            tabs = initialTabs,
            activeTabId = initialTabs[activeIdx].id,
            settings = settings,
            bookmarks = bookmarks,
            history = history,
            speedDial = speedDial,
            downloads = downloads,
            userScripts = userScripts,
            adblockStats = AdblockEngine.stats()
        )

        // Load cached 6-list adblock filters on IO, then refresh stale lists in background
        viewModelScope.launch(Dispatchers.IO) {
            val cachedStats = AdblockEngine.reloadFromCache(
                storage.adblockCacheDir,
                settings.adblockCustomDomains,
                settings.adblockAllowedDomains
            )
            _ui.update { it.copy(adblockStats = cachedStats) }

            val updatedStats = AdblockEngine.downloadAndReloadLists(
                storage.adblockCacheDir,
                settings.adblockCustomDomains,
                settings.adblockAllowedDomains,
                forceRefresh = false
            )
            _ui.update { it.copy(adblockStats = updatedStats) }
        }

        // Background GitHub Releases update check (non-blocking)
        viewModelScope.launch {
            delay(3000)
            checkAppUpdate(manual = false)
        }
    }

    override fun onCleared() {
        super.onCleared()
        persistSession()
        webViewPool.destroyAll()
    }

    fun showToast(msg: String) {
        toastJob?.cancel()
        _ui.update { it.copy(toast = msg) }
        toastJob = viewModelScope.launch {
            delay(2600)
            _ui.update { it.copy(toast = null) }
        }
    }

    fun handleIncomingIntentUrl(url: String?) {
        val u = url?.trim().orEmpty()
        if (u.startsWith("http://", ignoreCase = true) || u.startsWith("https://", ignoreCase = true)) {
            openNewTab(url = u, incognito = false, activate = true)
        }
    }

    // ─── Navigation & Tabs ───────────────────────────────────────────────

    fun navigateActive(rawInput: String) {
        val st = _ui.value
        val tab = st.activeTab
        val resolved = OmniboxResolver.resolveNavigationUrl(
            rawInput = rawInput,
            engine = st.settings.searchEngine,
            customTemplate = st.settings.customSearchUrl,
            httpsFirst = st.settings.httpsFirst
        )
        _ui.update {
            it.copy(
                omniboxOpen = false,
                overlay = BrowserOverlay.NONE,
                sheet = BrowserSheet.NONE,
                findOpen = false
            )
        }
        loadUrlInTab(tab.id, resolved)
    }

    fun loadUrlInTab(tabId: String, url: String) {
        val isNewTab = OmniboxResolver.isInternalUrl(url)
        _ui.update { st ->
            st.copy(
                tabs = st.tabs.map { t ->
                    if (t.id == tabId) {
                        t.copy(
                            url = url,
                            title = if (isNewTab) "새 탭" else t.title,
                            isLoading = !isNewTab,
                            progress = if (isNewTab) 0 else 15,
                            adsBlocked = 0,
                            blockedDomains = emptyList()
                        )
                    } else t
                }
            )
        }
        if (!isNewTab) {
            webViewPool.loadUrl(tabId, url)
        }
        persistSession()
    }

    fun openNewTab(
        url: String = OmniboxResolver.NEWTAB_URL,
        incognito: Boolean = false,
        activate: Boolean = true
    ): String {
        val tab = TabModel(
            url = url,
            title = if (OmniboxResolver.isInternalUrl(url)) {
                if (incognito) "시크릿 탭" else "새 탭"
            } else OmniboxResolver.extractHost(url).ifBlank { "로딩 중..." },
            isIncognito = incognito,
            desktopMode = _ui.value.settings.desktopModeDefault,
            isLoading = !OmniboxResolver.isInternalUrl(url)
        )
        _ui.update { st ->
            st.copy(
                tabs = st.tabs + tab,
                activeTabId = if (activate) tab.id else st.activeTabId,
                overlay = BrowserOverlay.NONE,
                sheet = BrowserSheet.NONE,
                omniboxOpen = false,
                findOpen = false
            )
        }
        if (!tab.isNewTab) {
            webViewPool.loadUrl(tab.id, url)
        }
        persistSession()
        return tab.id
    }

    fun selectTab(tabId: String) {
        _ui.update {
            it.copy(
                activeTabId = tabId,
                overlay = BrowserOverlay.NONE,
                sheet = BrowserSheet.NONE,
                omniboxOpen = false,
                findOpen = false
            )
        }
        persistSession()
    }

    fun closeTab(tabId: String) {
        val current = _ui.value
        val target = current.tabs.firstOrNull { it.id == tabId } ?: return
        webViewPool.destroyTab(tabId, target.isIncognito)

        val nextClosed = if (!target.isIncognito && !target.isNewTab) {
            (listOf(SavedTabState(target.url, target.title, target.desktopMode)) + current.closedTabs).take(15)
        } else current.closedTabs

        val remaining = current.tabs.filterNot { it.id == tabId }
        if (remaining.isEmpty()) {
            val fresh = TabModel(desktopMode = current.settings.desktopModeDefault)
            _ui.update {
                it.copy(
                    tabs = listOf(fresh),
                    activeTabId = fresh.id,
                    closedTabs = nextClosed
                )
            }
        } else {
            val nextActive = if (current.activeTabId == tabId) {
                val oldIdx = current.tabs.indexOfFirst { it.id == tabId }
                remaining[(oldIdx - 1).coerceIn(0, remaining.lastIndex)].id
            } else current.activeTabId
            _ui.update {
                it.copy(
                    tabs = remaining,
                    activeTabId = nextActive,
                    closedTabs = nextClosed
                )
            }
        }
        persistSession()
    }

    fun closeAllTabs(incognitoOnly: Boolean = false) {
        val current = _ui.value
        val toClose = if (incognitoOnly) current.tabs.filter { it.isIncognito } else current.tabs
        for (t in toClose) {
            webViewPool.destroyTab(t.id, t.isIncognito)
        }
        val remaining = if (incognitoOnly) current.tabs.filterNot { it.isIncognito } else emptyList()
        if (remaining.isEmpty()) {
            val fresh = TabModel(desktopMode = current.settings.desktopModeDefault)
            _ui.update { it.copy(tabs = listOf(fresh), activeTabId = fresh.id, overlay = BrowserOverlay.NONE) }
        } else {
            val active = if (remaining.any { it.id == current.activeTabId }) current.activeTabId else remaining.last().id
            _ui.update { it.copy(tabs = remaining, activeTabId = active) }
        }
        persistSession()
    }

    fun reopenLastClosedTab() {
        val last = _ui.value.closedTabs.firstOrNull() ?: return
        _ui.update { it.copy(closedTabs = it.closedTabs.drop(1)) }
        openNewTab(url = last.url, incognito = false, activate = true)
    }

    fun goBack(): Boolean {
        val st = _ui.value
        if (st.omniboxOpen) {
            closeOmnibox()
            return true
        }
        if (st.sheet != BrowserSheet.NONE) {
            setSheet(BrowserSheet.NONE)
            return true
        }
        if (st.overlay != BrowserOverlay.NONE) {
            setOverlay(BrowserOverlay.NONE)
            return true
        }
        if (st.findOpen) {
            closeFindInPage()
            return true
        }
        val tab = st.activeTab
        if (!tab.isNewTab && webViewPool.goBack(tab.id)) {
            return true
        }
        return false
    }

    fun goForward() {
        val tab = _ui.value.activeTab
        if (!tab.isNewTab) webViewPool.goForward(tab.id)
    }

    fun reloadOrStop() {
        val tab = _ui.value.activeTab
        if (tab.isNewTab) return
        if (tab.isLoading) webViewPool.stopLoading(tab.id) else webViewPool.reload(tab.id)
    }

    fun goHome() {
        loadUrlInTab(_ui.value.activeTab.id, OmniboxResolver.NEWTAB_URL)
    }

    fun toggleDesktopMode() {
        val tab = _ui.value.activeTab
        val next = !tab.desktopMode
        _ui.update { st ->
            st.copy(
                tabs = st.tabs.map { if (it.id == tab.id) it.copy(desktopMode = next) else it },
                sheet = BrowserSheet.NONE
            )
        }
        webViewPool.setDesktopMode(tab.id, next)
        showToast(if (next) "데스크톱 사이트 모드 켜짐" else "모바일 사이트 모드 켜짐")
    }

    // ─── WebView Callbacks ───────────────────────────────────────────────

    fun onTabPageStarted(tabId: String, url: String) {
        _ui.update { st ->
            st.copy(
                tabs = st.tabs.map { t ->
                    if (t.id == tabId) {
                        t.copy(
                            url = url,
                            isLoading = true,
                            progress = 15,
                            adsBlocked = 0,
                            blockedDomains = emptyList()
                        )
                    } else t
                }
            )
        }
    }

    fun onTabProgress(tabId: String, progress: Int, canBack: Boolean, canForward: Boolean) {
        _ui.update { st ->
            st.copy(
                tabs = st.tabs.map { t ->
                    if (t.id == tabId) {
                        t.copy(
                            progress = progress,
                            isLoading = progress < 100,
                            canGoBack = canBack,
                            canGoForward = canForward
                        )
                    } else t
                }
            )
        }
    }

    fun onTabPageFinished(tabId: String, url: String, title: String?, canBack: Boolean, canForward: Boolean) {
        val cleanTitle = title?.takeIf { it.isNotBlank() } ?: OmniboxResolver.extractHost(url).ifBlank { url }
        var isIncog = false
        _ui.update { st ->
            st.copy(
                tabs = st.tabs.map { t ->
                    if (t.id == tabId) {
                        isIncog = t.isIncognito
                        t.copy(
                            url = url,
                            title = cleanTitle,
                            isLoading = false,
                            progress = 100,
                            canGoBack = canBack,
                            canGoForward = canForward
                        )
                    } else t
                }
            )
        }
        if (!isIncog && !OmniboxResolver.isInternalUrl(url)) {
            recordHistory(cleanTitle, url)
        }
        persistSession()
    }

    fun onTabTitleReceived(tabId: String, title: String) {
        if (title.isBlank()) return
        _ui.update { st ->
            st.copy(tabs = st.tabs.map { if (it.id == tabId) it.copy(title = title) else it })
        }
    }

    fun onTabFaviconReceived(tabId: String, icon: Bitmap?) {
        if (icon == null) return
        _ui.update { st ->
            st.copy(tabs = st.tabs.map { if (it.id == tabId) it.copy(favicon = icon) else it })
        }
    }

    fun onAdBlocked(tabId: String, reqHost: String) {
        adsBlockedDeltaSinceSave++
        _ui.update { st ->
            val nextTotal = st.settings.totalAdsBlocked + 1
            val nextSettings = st.settings.copy(totalAdsBlocked = nextTotal)
            st.copy(
                settings = nextSettings,
                tabs = st.tabs.map { t ->
                    if (t.id == tabId) {
                        val doms = if (reqHost.isNotEmpty() && reqHost !in t.blockedDomains && t.blockedDomains.size < 40) {
                            t.blockedDomains + reqHost
                        } else t.blockedDomains
                        t.copy(adsBlocked = t.adsBlocked + 1, blockedDomains = doms)
                    } else t
                }
            )
        }
        if (adsBlockedDeltaSinceSave >= 15) {
            adsBlockedDeltaSinceSave = 0
            val s = _ui.value.settings
            viewModelScope.launch(Dispatchers.IO) { storage.saveSettings(s) }
        }
    }

    fun isAdblockActiveForTab(tabId: String): Boolean {
        val st = _ui.value
        if (!st.settings.adblockEnabled) return false
        val tab = st.tabs.firstOrNull { it.id == tabId } ?: return true
        if (tab.isNewTab) return false
        return !AdblockEngine.isHostWhitelisted(tab.host, st.settings.adblockWhitelist)
    }

    // ─── Omnibox & Live Suggestions ──────────────────────────────────────

    fun openOmnibox() {
        val tab = _ui.value.activeTab
        val initial = if (tab.isNewTab) "" else tab.url
        _ui.update {
            it.copy(
                omniboxOpen = true,
                omniboxQuery = initial,
                sheet = BrowserSheet.NONE,
                findOpen = false
            )
        }
        updateOmniboxQuery(initial)
    }

    fun closeOmnibox() {
        suggestJob?.cancel()
        _ui.update { it.copy(omniboxOpen = false, suggestions = emptyList()) }
    }

    fun updateOmniboxQuery(query: String) {
        _ui.update { it.copy(omniboxQuery = query) }
        val local = buildLocalSuggestions(query)
        _ui.update { it.copy(suggestions = local) }

        suggestJob?.cancel()
        val trimmed = query.trim()
        if (trimmed.length >= 2 && !OmniboxResolver.looksLikeUrl(trimmed) &&
            OmniboxResolver.evalMathExpression(trimmed) == null &&
            OmniboxResolver.resolveBangSearch(trimmed) == null
        ) {
            val engine = _ui.value.settings.searchEngine
            suggestJob = viewModelScope.launch {
                delay(140)
                val remote = SearchSuggester.fetchSuggestions(trimmed, engine)
                if (_ui.value.omniboxQuery == query && remote.isNotEmpty()) {
                    val existingTitles = local.map { it.title.lowercase() }.toSet()
                    val remoteItems = remote.filter { it.lowercase() !in existingTitles }.map { term ->
                        OmniboxSuggestion(
                            kind = "search",
                            title = term,
                            subtitle = "${engineDisplayName(engine)} 검색",
                            url = OmniboxResolver.buildSearchUrl(term, engine, _ui.value.settings.customSearchUrl)
                        )
                    }
                    _ui.update { it.copy(suggestions = (local + remoteItems).take(10)) }
                }
            }
        }
    }

    private fun buildLocalSuggestions(query: String): List<OmniboxSuggestion> {
        val st = _ui.value
        val trimmed = query.trim()
        if (trimmed.isEmpty()) {
            // Show top bookmarks + recent history when focused empty
            val out = ArrayList<OmniboxSuggestion>(8)
            st.bookmarks.take(4).forEach {
                out.add(OmniboxSuggestion("bookmark", it.title, it.url, it.url))
            }
            st.history.take(4).forEach { h ->
                if (out.none { it.url == h.url }) {
                    out.add(OmniboxSuggestion("history", h.title, h.url, h.url))
                }
            }
            return out
        }

        val out = ArrayList<OmniboxSuggestion>(10)
        // 0. Direct URL or Bang or Inline Calculator
        OmniboxResolver.evalMathExpression(trimmed)?.let { ans ->
            out.add(OmniboxSuggestion("calc", "= $ans", "$trimmed (탭하여 복사)", "calc:$ans"))
        }
        OmniboxResolver.resolveBangSearch(trimmed)?.let { bang ->
            out.add(OmniboxSuggestion("bang", "${bang.engineName}에서 검색", trimmed, bang.url))
        }
        if (OmniboxResolver.looksLikeUrl(trimmed)) {
            val resolved = OmniboxResolver.resolveNavigationUrl(
                trimmed,
                st.settings.searchEngine,
                st.settings.customSearchUrl,
                st.settings.httpsFirst
            )
            out.add(OmniboxSuggestion("url", trimmed, resolved, resolved))
        } else if (out.none { it.kind == "bang" }) {
            val searchUrl = OmniboxResolver.buildSearchUrl(
                trimmed,
                st.settings.searchEngine,
                st.settings.customSearchUrl
            )
            out.add(OmniboxSuggestion("search", trimmed, "${engineDisplayName(st.settings.searchEngine)} 검색", searchUrl))
        }

        val qLower = trimmed.lowercase()
        st.bookmarks.filter {
            it.title.lowercase().contains(qLower) || it.url.lowercase().contains(qLower)
        }.take(3).forEach { b ->
            if (out.none { it.url == b.url }) {
                out.add(OmniboxSuggestion("bookmark", b.title, b.url, b.url))
            }
        }
        st.history.filter {
            it.title.lowercase().contains(qLower) || it.url.lowercase().contains(qLower)
        }.take(4).forEach { h ->
            if (out.none { it.url == h.url }) {
                out.add(OmniboxSuggestion("history", h.title, h.url, h.url))
            }
        }
        return out
    }

    // ─── Find in Page ────────────────────────────────────────────────────

    fun openFindInPage() {
        _ui.update { it.copy(findOpen = true, findQuery = "", findCurrent = 0, findTotal = 0, sheet = BrowserSheet.NONE) }
    }

    fun closeFindInPage() {
        webViewPool.clearMatches(_ui.value.activeTab.id)
        _ui.update { it.copy(findOpen = false, findQuery = "", findCurrent = 0, findTotal = 0) }
    }

    fun updateFindQuery(q: String) {
        _ui.update { it.copy(findQuery = q) }
        webViewPool.findAll(_ui.value.activeTab.id, q) { active, total ->
            _ui.update { it.copy(findCurrent = if (total > 0) active + 1 else 0, findTotal = total) }
        }
    }

    fun findNext(forward: Boolean) {
        webViewPool.findNext(_ui.value.activeTab.id, forward)
    }

    // ─── Bookmarks, History, Speed Dial, Downloads, UserScripts ──────────

    fun isCurrentBookmarked(): Boolean {
        val tab = _ui.value.activeTab
        if (tab.isNewTab) return false
        return _ui.value.bookmarks.any { it.url == tab.url }
    }

    fun toggleBookmarkCurrent() {
        val tab = _ui.value.activeTab
        if (tab.isNewTab) return
        val existing = _ui.value.bookmarks.firstOrNull { it.url == tab.url }
        val next = if (existing != null) {
            showToast("북마크에서 삭제했습니다")
            _ui.value.bookmarks.filterNot { it.id == existing.id }
        } else {
            showToast("북마크에 추가했습니다")
            listOf(BookmarkItem(title = tab.title, url = tab.url)) + _ui.value.bookmarks
        }
        _ui.update { it.copy(bookmarks = next, sheet = BrowserSheet.NONE) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveBookmarks(next) }
    }

    fun addBookmark(title: String, url: String, folder: String = "") {
        val resolved = OmniboxResolver.resolveNavigationUrl(url, _ui.value.settings.searchEngine)
        val item = BookmarkItem(title = title.ifBlank { resolved }, url = resolved, folder = folder.trim())
        val next = listOf(item) + _ui.value.bookmarks.filterNot { it.url == resolved }
        _ui.update { it.copy(bookmarks = next) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveBookmarks(next) }
        showToast("북마크 저장됨")
    }

    fun deleteBookmark(id: String) {
        val next = _ui.value.bookmarks.filterNot { it.id == id }
        _ui.update { it.copy(bookmarks = next) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveBookmarks(next) }
    }

    private fun recordHistory(title: String, url: String) {
        val now = System.currentTimeMillis()
        val cur = _ui.value.history
        val existing = cur.firstOrNull { it.url == url }
        val updated = if (existing != null) {
            listOf(existing.copy(title = title, visitedAt = now, visitCount = existing.visitCount + 1)) +
                cur.filterNot { it.id == existing.id }
        } else {
            listOf(HistoryItem(title = title, url = url, visitedAt = now)) + cur
        }.take(1000)
        _ui.update { it.copy(history = updated) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveHistory(updated) }
    }

    fun deleteHistoryItem(id: String) {
        val next = _ui.value.history.filterNot { it.id == id }
        _ui.update { it.copy(history = next) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveHistory(next) }
    }

    fun clearHistory() {
        _ui.update { it.copy(history = emptyList()) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveHistory(emptyList()) }
        showToast("방문 기록을 모두 삭제했습니다")
    }

    fun addSpeedDial(title: String, rawUrl: String) {
        val url = OmniboxResolver.resolveNavigationUrl(rawUrl, _ui.value.settings.searchEngine)
        val palette = listOf("#4f8cff", "#10b981", "#f59e0b", "#ef4444", "#7c5cff", "#ec4899")
        val item = SpeedDialItem(
            title = title.ifBlank { OmniboxResolver.extractHost(url) },
            url = url,
            color = palette[_ui.value.speedDial.size % palette.size]
        )
        val next = _ui.value.speedDial + item
        _ui.update { it.copy(speedDial = next, sheet = BrowserSheet.NONE) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveSpeedDial(next) }
    }

    fun removeSpeedDial(id: String) {
        val next = _ui.value.speedDial.filterNot { it.id == id }
        _ui.update { it.copy(speedDial = next) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveSpeedDial(next) }
    }

    fun enqueueDownload(
        url: String,
        userAgent: String?,
        contentDisposition: String?,
        mimeType: String?
    ) {
        if (!url.startsWith("http://", ignoreCase = true) && !url.startsWith("https://", ignoreCase = true)) {
            showToast("지원하지 않는 다운로드 주소입니다")
            return
        }
        val app = getApplication<Application>()
        val guessed = URLUtil.guessFileName(url, contentDisposition, mimeType)
            .ifBlank { "download.bin" }
        val safeMime = mimeType?.takeIf { it.isNotBlank() } ?: "application/octet-stream"
        runCatching {
            val dm = app.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
            val req = DownloadManager.Request(Uri.parse(url)).apply {
                setTitle(guessed)
                setDescription("CrBrowser 다운로드")
                setMimeType(safeMime)
                setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, guessed)
                val cookies = CookieManager.getInstance().getCookie(url)
                if (!cookies.isNullOrEmpty()) addRequestHeader("Cookie", cookies)
                if (!userAgent.isNullOrEmpty()) addRequestHeader("User-Agent", userAgent)
            }
            val dmId = dm.enqueue(req)
            val record = DownloadItem(
                filename = guessed,
                url = url,
                mimeType = safeMime,
                downloadManagerId = dmId,
                savePath = "${Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)}/$guessed",
                state = "completed"
            )
            val next = (listOf(record) + _ui.value.downloads).take(200)
            _ui.update { it.copy(downloads = next) }
            viewModelScope.launch(Dispatchers.IO) { storage.saveDownloads(next) }
            showToast("다운로드 시작: $guessed")
        }.onFailure {
            showToast("다운로드 실패: ${it.message ?: "오류"}")
        }
    }

    fun openDownload(item: DownloadItem) {
        val app = getApplication<Application>()
        runCatching {
            val dm = app.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
            val uri = if (item.downloadManagerId > 0) dm.getUriForDownloadedFile(item.downloadManagerId) else null
            val intent = if (uri != null) {
                Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, item.mimeType)
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_GRANT_READ_URI_PERMISSION)
                }
            } else {
                Intent(DownloadManager.ACTION_VIEW_DOWNLOADS).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
            }
            app.startActivity(intent)
        }.onFailure {
            showToast("파일을 열 수 있는 앱이 없습니다")
        }
    }

    fun clearDownloads() {
        _ui.update { it.copy(downloads = emptyList()) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveDownloads(emptyList()) }
        showToast("다운로드 기록을 정리했습니다")
    }

    fun saveUserScript(script: UserScriptItem) {
        val cur = _ui.value.userScripts
        val next = if (cur.any { it.id == script.id }) {
            cur.map { if (it.id == script.id) script else it }
        } else {
            listOf(script) + cur
        }
        _ui.update { it.copy(userScripts = next) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveUserScripts(next) }
        showToast("사용자 스크립트 저장됨")
    }

    fun toggleUserScript(id: String) {
        val next = _ui.value.userScripts.map { if (it.id == id) it.copy(enabled = !it.enabled) else it }
        _ui.update { it.copy(userScripts = next) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveUserScripts(next) }
    }

    fun deleteUserScript(id: String) {
        val next = _ui.value.userScripts.filterNot { it.id == id }
        _ui.update { it.copy(userScripts = next) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveUserScripts(next) }
    }

    // ─── Settings & Adblock Controls ─────────────────────────────────────

    fun updateSettings(transform: (BrowserSettings) -> BrowserSettings) {
        val prev = _ui.value.settings
        val next = transform(prev)
        _ui.update { it.copy(settings = next) }
        viewModelScope.launch(Dispatchers.IO) {
            storage.saveSettings(next)
            if (prev.adblockCustomDomains != next.adblockCustomDomains ||
                prev.adblockAllowedDomains != next.adblockAllowedDomains
            ) {
                val stats = AdblockEngine.updateUserDomains(
                    storage.adblockCacheDir,
                    next.adblockCustomDomains,
                    next.adblockAllowedDomains
                )
                _ui.update { it.copy(adblockStats = stats) }
            }
        }
        if (prev.extDarkWebPages != next.extDarkWebPages) {
            webViewPool.applyDarkModeAll(next.extDarkWebPages)
        }
    }

    fun toggleSiteAdblockWhitelist(host: String) {
        val clean = host.trim().trimEnd('.').lowercase()
        if (clean.isEmpty()) return
        val cur = _ui.value.settings.adblockWhitelist
        val isWl = AdblockEngine.isHostWhitelisted(clean, cur)
        val nextWl = if (isWl) {
            cur.filterNot { it.equals(clean, ignoreCase = true) || clean.endsWith(".${it.lowercase()}") }
        } else {
            cur + clean
        }
        updateSettings { it.copy(adblockWhitelist = nextWl) }
        webViewPool.reload(_ui.value.activeTab.id)
        showToast(if (isWl) "$clean 광고 차단 다시 켜짐" else "$clean 광고 차단 예외 추가됨")
    }

    fun refreshAdblockListsNow() {
        if (_ui.value.adblockUpdating) return
        _ui.update { it.copy(adblockUpdating = true) }
        viewModelScope.launch {
            val s = _ui.value.settings
            val stats = AdblockEngine.downloadAndReloadLists(
                storage.adblockCacheDir,
                s.adblockCustomDomains,
                s.adblockAllowedDomains,
                forceRefresh = true
            )
            _ui.update { it.copy(adblockStats = stats, adblockUpdating = false) }
            showToast("광고 차단 필터 업데이트 완료 (${stats.totalRules}개 규칙)")
        }
    }

    fun checkAppUpdate(manual: Boolean = true) {
        if (_ui.value.checkingUpdate) return
        _ui.update { it.copy(checkingUpdate = true) }
        viewModelScope.launch {
            val res = AppUpdater.checkLatestRelease(BuildConfig.VERSION_NAME)
            res.onSuccess { info ->
                _ui.update { it.copy(availableUpdate = info, checkingUpdate = false) }
                if (manual) {
                    if (info != null) {
                        showToast("새 버전 v${info.latestVersion} 업데이트 가능")
                    } else {
                        showToast("최신 버전(v${BuildConfig.VERSION_NAME})을 사용 중입니다")
                    }
                }
            }.onFailure {
                _ui.update { it.copy(checkingUpdate = false) }
                if (manual) {
                    showToast("업데이트 확인에 실패했습니다")
                }
            }
        }
    }

    fun downloadAvailableUpdate() {
        val info = _ui.value.availableUpdate ?: return
        enqueueDownload(
            url = info.apkDownloadUrl,
            userAgent = "CrBrowser-Mobile/${BuildConfig.VERSION_NAME}",
            contentDisposition = "attachment; filename=\"CrBrowser_mobile_${info.latestVersion}.apk\"",
            mimeType = "application/vnd.android.package-archive"
        )
    }

    fun clearAllBrowsingData() {
        webViewPool.clearCacheAndCookies()
        _ui.update { it.copy(history = emptyList()) }
        viewModelScope.launch(Dispatchers.IO) { storage.saveHistory(emptyList()) }
        showToast("캐시, 쿠키 및 방문 기록을 삭제했습니다")
    }

    // ─── Overlays & Sheets ───────────────────────────────────────────────

    fun setOverlay(overlay: BrowserOverlay) {
        _ui.update { it.copy(overlay = overlay, sheet = BrowserSheet.NONE, omniboxOpen = false) }
    }

    fun setSheet(sheet: BrowserSheet) {
        _ui.update { it.copy(sheet = sheet) }
    }

    fun persistSession() {
        val st = _ui.value
        val normalTabs = st.tabs.filterNot { it.isIncognito }
        val activeIdx = normalTabs.indexOfFirst { it.id == st.activeTabId }.coerceAtLeast(0)
        val snap = SessionSnapshot(
            tabs = normalTabs.map { SavedTabState(it.url, it.title, it.desktopMode) },
            activeIndex = activeIdx
        )
        viewModelScope.launch(Dispatchers.IO) { storage.saveSession(snap) }
    }

    fun engineDisplayName(engine: String): String = when (engine.lowercase()) {
        "naver" -> "Naver"
        "bing" -> "Bing"
        "duckduckgo" -> "DuckDuckGo"
        "custom" -> "Custom"
        else -> "Google"
    }
}
