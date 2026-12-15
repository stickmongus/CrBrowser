package com.crbrowser.mobile.browser

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Message
import android.view.View
import android.webkit.CookieManager
import android.webkit.JsPromptResult
import android.webkit.JsResult
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature
import com.crbrowser.mobile.core.AdblockEngine
import com.crbrowser.mobile.core.BlockAction
import com.crbrowser.mobile.core.ClearUrls
import com.crbrowser.mobile.core.OmniboxResolver
import com.crbrowser.mobile.core.TldRegistry
import java.io.ByteArrayInputStream
import java.util.concurrent.ConcurrentHashMap

data class JsDialogRequest(
    val title: String,
    val message: String,
    val isConfirm: Boolean,
    val isPrompt: Boolean = false,
    val defaultValue: String = "",
    val onConfirm: (String?) -> Unit,
    val onCancel: () -> Unit
)

/**
 * Keeps live Android WebView instances per tab ID so tab switching is instant with zero reload,
 * and enforces CrBrowser's 6-list ABP network + cosmetic + YouTube/Spotify adblock & ClearURLs.
 */
class CrWebViewPool(
    private val appContext: Context,
    private val vm: BrowserViewModel
) {
    companion object {
        const val DESKTOP_USER_AGENT =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36"
    }

    private val pool = ConcurrentHashMap<String, WebView>()
    private val tabHostMap = ConcurrentHashMap<String, String>()
    private val defaultUa: String by lazy {
        runCatching { WebSettings.getDefaultUserAgent(appContext) }.getOrDefault("")
    }

    var onFileChooser: ((ValueCallback<Array<Uri>>, WebChromeClient.FileChooserParams) -> Boolean)? = null
    var onShowFullscreen: ((View, WebChromeClient.CustomViewCallback) -> Unit)? = null
    var onHideFullscreen: (() -> Unit)? = null
    var onJsDialog: ((JsDialogRequest) -> Unit)? = null

    @SuppressLint("SetJavaScriptEnabled")
    fun getOrCreate(tab: TabModel, activityContext: Context): WebView {
        pool[tab.id]?.let { return it }

        val wv = WebView(activityContext).apply {
            isFocusable = true
            isFocusableInTouchMode = true
            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = !tab.isIncognito
                useWideViewPort = true
                loadWithOverviewMode = true
                builtInZoomControls = true
                displayZoomControls = false
                setSupportZoom(true)
                mediaPlaybackRequiresUserGesture = false
                setSupportMultipleWindows(true)
                javaScriptCanOpenWindowsAutomatically = false
                mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
                cacheMode = if (tab.isIncognito) WebSettings.LOAD_NO_CACHE else WebSettings.LOAD_DEFAULT
                if (tab.desktopMode) {
                    userAgentString = DESKTOP_USER_AGENT
                }
            }
            applyDarkMode(this, vm.ui.value.settings.extDarkWebPages)
            CookieManager.getInstance().setAcceptThirdPartyCookies(this, !tab.isIncognito)

            webViewClient = createWebViewClient(tab.id)
            webChromeClient = createWebChromeClient(tab.id)
            setDownloadListener { url, userAgent, contentDisposition, mimeType, _ ->
                vm.enqueueDownload(url, userAgent, contentDisposition, mimeType)
            }
        }

        pool[tab.id] = wv
        if (!tab.isNewTab) {
            tabHostMap[tab.id] = OmniboxResolver.extractHost(tab.url)
            wv.loadUrl(tab.url)
        }
        return wv
    }

    private fun createWebViewClient(tabId: String): WebViewClient = object : WebViewClient() {
        override fun shouldInterceptRequest(
            view: WebView?,
            request: WebResourceRequest?
        ): WebResourceResponse? {
            if (request == null) return null
            if (!vm.isAdblockActiveForTab(tabId)) return null
            val urlStr = request.url?.toString() ?: return null
            val pageHost = tabHostMap[tabId].orEmpty()

            return when (AdblockEngine.shouldBlockRequest(urlStr, pageHost, request.isForMainFrame)) {
                BlockAction.ALLOW -> null
                BlockAction.BLOCK -> {
                    val reqHost = OmniboxResolver.extractHost(urlStr)
                    vm.onAdBlocked(tabId, reqHost)
                    WebResourceResponse(
                        "text/plain",
                        "utf-8",
                        403,
                        "Blocked by CrBrowser",
                        mapOf("Cache-Control" to "no-store"),
                        ByteArrayInputStream(ByteArray(0))
                    )
                }
                BlockAction.SILENT_AUDIO -> {
                    val reqHost = OmniboxResolver.extractHost(urlStr)
                    vm.onAdBlocked(tabId, reqHost)
                    runCatching {
                        val stream = appContext.assets.open("silent_1s.mp4")
                        WebResourceResponse(
                            "audio/mp4",
                            null,
                            200,
                            "OK",
                            mapOf(
                                "Access-Control-Allow-Origin" to "*",
                                "Cache-Control" to "no-store"
                            ),
                            stream
                        )
                    }.getOrNull()
                }
            }
        }

        override fun shouldOverrideUrlLoading(
            view: WebView?,
            request: WebResourceRequest?
        ): Boolean {
            val uri = request?.url ?: return false
            val urlStr = uri.toString()
            val scheme = uri.scheme?.lowercase().orEmpty()

            // Handle Android deep links / intent:// / tel: / mailto: cleanly
            if (scheme !in setOf("http", "https", "about", "javascript", "data", "blob")) {
                return handleExternalScheme(view?.context ?: appContext, urlStr, scheme)
            }

            if (request.isForMainFrame && (scheme == "http" || scheme == "https")) {
                val settings = vm.ui.value.settings
                var target = urlStr
                if (settings.extClearUrls) {
                    target = ClearUrls.clean(target)
                }
                if (settings.httpsFirst && target.startsWith("http://", ignoreCase = true)) {
                    val host = OmniboxResolver.extractHost(target)
                    if (!TldRegistry.isLocalOrPrivateHost(host)) {
                        target = "https://" + target.substring(7)
                    }
                }
                if (target != urlStr) {
                    tabHostMap[tabId] = OmniboxResolver.extractHost(target)
                    view?.loadUrl(target)
                    return true
                }
                tabHostMap[tabId] = OmniboxResolver.extractHost(urlStr)
            }
            return false
        }

        override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
            val u = url ?: return
            tabHostMap[tabId] = OmniboxResolver.extractHost(u)
            vm.onTabPageStarted(tabId, u)
            injectScripts(view, tabId, u)
        }

        override fun onPageFinished(view: WebView?, url: String?) {
            val u = url ?: return
            tabHostMap[tabId] = OmniboxResolver.extractHost(u)
            vm.onTabPageFinished(
                tabId = tabId,
                url = u,
                title = view?.title,
                canBack = view?.canGoBack() == true,
                canForward = view?.canGoForward() == true
            )
            injectScripts(view, tabId, u)
        }
    }

    private fun createWebChromeClient(tabId: String): WebChromeClient = object : WebChromeClient() {
        override fun onProgressChanged(view: WebView?, newProgress: Int) {
            vm.onTabProgress(
                tabId = tabId,
                progress = newProgress,
                canBack = view?.canGoBack() == true,
                canForward = view?.canGoForward() == true
            )
        }

        override fun onReceivedTitle(view: WebView?, title: String?) {
            if (!title.isNullOrBlank()) vm.onTabTitleReceived(tabId, title)
        }

        override fun onReceivedIcon(view: WebView?, icon: Bitmap?) {
            vm.onTabFaviconReceived(tabId, icon)
        }

        override fun onCreateWindow(
            view: WebView?,
            isDialog: Boolean,
            isUserGesture: Boolean,
            resultMsg: Message?
        ): Boolean {
            if (!isUserGesture) return false
            val href = view?.hitTestResult?.extra
            if (!href.isNullOrBlank() && (href.startsWith("http://") || href.startsWith("https://"))) {
                val curIncog = vm.ui.value.tabs.firstOrNull { it.id == tabId }?.isIncognito ?: false
                vm.openNewTab(url = href, incognito = curIncog, activate = true)
                return true
            }
            val curIncog = vm.ui.value.tabs.firstOrNull { it.id == tabId }?.isIncognito ?: false
            val newTabId = vm.openNewTab(url = "about:blank", incognito = curIncog, activate = true)
            val newTab = vm.ui.value.tabs.firstOrNull { it.id == newTabId } ?: return false
            val ctx = view?.context ?: appContext
            val newWv = getOrCreate(newTab, ctx)
            val transport = resultMsg?.obj as? WebView.WebViewTransport ?: return false
            transport.webView = newWv
            resultMsg.sendToTarget()
            return true
        }

        override fun onShowFileChooser(
            webView: WebView?,
            filePathCallback: ValueCallback<Array<Uri>>?,
            fileChooserParams: FileChooserParams?
        ): Boolean {
            if (filePathCallback == null || fileChooserParams == null) return false
            return onFileChooser?.invoke(filePathCallback, fileChooserParams) ?: false
        }

        override fun onShowCustomView(view: View?, callback: CustomViewCallback?) {
            if (view != null && callback != null) {
                onShowFullscreen?.invoke(view, callback)
            }
        }

        override fun onHideCustomView() {
            onHideFullscreen?.invoke()
        }

        override fun onJsAlert(
            view: WebView?,
            url: String?,
            message: String?,
            result: JsResult?
        ): Boolean {
            val cb = onJsDialog ?: return false
            cb(
                JsDialogRequest(
                    title = OmniboxResolver.extractHost(url.orEmpty()).ifBlank { "알림" },
                    message = message.orEmpty(),
                    isConfirm = false,
                    onConfirm = { result?.confirm() },
                    onCancel = { result?.cancel() }
                )
            )
            return true
        }

        override fun onJsConfirm(
            view: WebView?,
            url: String?,
            message: String?,
            result: JsResult?
        ): Boolean {
            val cb = onJsDialog ?: return false
            cb(
                JsDialogRequest(
                    title = OmniboxResolver.extractHost(url.orEmpty()).ifBlank { "확인" },
                    message = message.orEmpty(),
                    isConfirm = true,
                    onConfirm = { result?.confirm() },
                    onCancel = { result?.cancel() }
                )
            )
            return true
        }

        override fun onJsPrompt(
            view: WebView?,
            url: String?,
            message: String?,
            defaultValue: String?,
            result: JsPromptResult?
        ): Boolean {
            val cb = onJsDialog ?: return false
            cb(
                JsDialogRequest(
                    title = OmniboxResolver.extractHost(url.orEmpty()).ifBlank { "입력" },
                    message = message.orEmpty(),
                    isConfirm = true,
                    isPrompt = true,
                    defaultValue = defaultValue.orEmpty(),
                    onConfirm = { result?.confirm(it ?: "") },
                    onCancel = { result?.cancel() }
                )
            )
            return true
        }
    }

    private fun handleExternalScheme(context: Context, url: String, scheme: String): Boolean {
        return runCatching {
            val intent = if (scheme == "intent") {
                Intent.parseUri(url, Intent.URI_INTENT_SCHEME)
            } else {
                Intent(Intent.ACTION_VIEW, Uri.parse(url))
            }
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            if (intent.resolveActivity(context.packageManager) != null) {
                context.startActivity(intent)
                true
            } else {
                val fallback = intent.getStringExtra("browser_fallback_url")
                if (!fallback.isNullOrBlank()) {
                    vm.navigateActive(fallback)
                    true
                } else {
                    vm.showToast("외부 앱을 찾을 수 없습니다 ($scheme)")
                    true
                }
            }
        }.getOrDefault(true)
    }

    private fun injectScripts(view: WebView?, tabId: String, url: String) {
        if (view == null || OmniboxResolver.isInternalUrl(url)) return
        val st = vm.ui.value
        val host = OmniboxResolver.extractHost(url)
        val adblockActive = vm.isAdblockActiveForTab(tabId)
        val script = AdblockEngine.buildInjectedScript(
            pageHost = host,
            adblockActive = adblockActive,
            youtubeEnhancer = st.settings.extYoutubeEnhancer,
            youtubeHideShorts = st.settings.extYoutubeHideShorts,
            cookieBannerBlocker = st.settings.extCookieBanners
        )
        view.evaluateJavascript(script, null)

        // Inject matching UserScripts (JS / CSS)
        for (us in st.userScripts) {
            if (!us.enabled) continue
            if (!matchesUserScriptPattern(url, us.pattern)) continue
            if (us.kind == "css") {
                val escaped = us.code.replace("\\", "\\\\").replace("'", "\\'").replace("\n", " ")
                view.evaluateJavascript(
                    "(function(){var s=document.createElement('style');s.textContent='$escaped';(document.head||document.documentElement).appendChild(s);})();",
                    null
                )
            } else {
                view.evaluateJavascript(us.code, null)
            }
        }
    }

    private fun matchesUserScriptPattern(url: String, pattern: String): Boolean {
        val p = pattern.trim().lowercase()
        if (p.isEmpty()) return false
        if (p == "*" || p == "*://*/*") return true
        val u = url.lowercase()
        val parts = p.split('*').filter { it.isNotEmpty() }
        var pos = 0
        for (part in parts) {
            val found = u.indexOf(part, pos)
            if (found < 0) return false
            pos = found + part.length
        }
        return true
    }

    fun loadUrl(tabId: String, url: String) {
        tabHostMap[tabId] = OmniboxResolver.extractHost(url)
        pool[tabId]?.loadUrl(url)
    }

    fun goBack(tabId: String): Boolean {
        val wv = pool[tabId] ?: return false
        if (wv.canGoBack()) {
            wv.goBack()
            return true
        }
        return false
    }

    fun goForward(tabId: String) {
        pool[tabId]?.takeIf { it.canGoForward() }?.goForward()
    }

    fun reload(tabId: String) {
        pool[tabId]?.reload()
    }

    fun stopLoading(tabId: String) {
        pool[tabId]?.stopLoading()
    }

    fun setDesktopMode(tabId: String, desktop: Boolean) {
        val wv = pool[tabId] ?: return
        wv.settings.userAgentString = if (desktop) DESKTOP_USER_AGENT else defaultUa
        wv.settings.useWideViewPort = true
        wv.settings.loadWithOverviewMode = true
        wv.reload()
    }

    fun findAll(tabId: String, query: String, onResult: (Int, Int) -> Unit) {
        val wv = pool[tabId] ?: return
        wv.setFindListener { activeMatchOrdinal, numberOfMatches, isDoneCounting ->
            if (isDoneCounting) onResult(activeMatchOrdinal, numberOfMatches)
        }
        if (query.isEmpty()) {
            wv.clearMatches()
            onResult(0, 0)
        } else {
            wv.findAllAsync(query)
        }
    }

    fun findNext(tabId: String, forward: Boolean) {
        pool[tabId]?.findNext(forward)
    }

    fun clearMatches(tabId: String) {
        pool[tabId]?.clearMatches()
    }

    fun applyDarkModeAll(enabled: Boolean) {
        pool.values.forEach { applyDarkMode(it, enabled) }
    }

    private fun applyDarkMode(wv: WebView, enabled: Boolean) {
        if (WebViewFeature.isFeatureSupported(WebViewFeature.ALGORITHMIC_DARKENING)) {
            WebSettingsCompat.setAlgorithmicDarkeningAllowed(wv.settings, enabled)
        }
    }

    fun clearCacheAndCookies() {
        pool.values.forEach { it.clearCache(true) }
        CookieManager.getInstance().removeAllCookies(null)
        CookieManager.getInstance().flush()
        WebStorage.getInstance().deleteAllData()
    }

    fun destroyTab(tabId: String, wasIncognito: Boolean) {
        tabHostMap.remove(tabId)
        val wv = pool.remove(tabId) ?: return
        wv.stopLoading()
        if (wasIncognito) {
            wv.clearCache(true)
            wv.clearHistory()
            wv.clearFormData()
        }
        wv.destroy()
    }

    fun destroyAll() {
        pool.values.forEach {
            it.stopLoading()
            it.destroy()
        }
        pool.clear()
        tabHostMap.clear()
    }
}
