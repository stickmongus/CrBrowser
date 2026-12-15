package com.crbrowser.mobile

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.crbrowser.mobile.browser.BrowserViewModel
import com.crbrowser.mobile.browser.JsDialogRequest
import com.crbrowser.mobile.ui.BrowserScreen
import com.crbrowser.mobile.ui.theme.CrBrowserTheme

class MainActivity : ComponentActivity() {
    private val vm: BrowserViewModel by viewModels()

    private var pendingFileCallback: ValueCallback<Array<Uri>>? = null
    private var fullscreenView: View? = null
    private var fullscreenCallback: WebChromeClient.CustomViewCallback? = null
    private var jsDialogState by mutableStateOf<JsDialogRequest?>(null)

    private val fileChooserLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val uris = WebChromeClient.FileChooserParams.parseResult(result.resultCode, result.data)
        pendingFileCallback?.onReceiveValue(uris)
        pendingFileCallback = null
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        vm.webViewPool.onFileChooser = { callback, params ->
            pendingFileCallback?.onReceiveValue(null)
            pendingFileCallback = callback
            runCatching {
                fileChooserLauncher.launch(params.createIntent())
                true
            }.getOrElse {
                pendingFileCallback?.onReceiveValue(null)
                pendingFileCallback = null
                false
            }
        }

        vm.webViewPool.onShowFullscreen = { view, callback ->
            exitFullscreen()
            fullscreenView = view
            fullscreenCallback = callback
            val decor = window.decorView as ViewGroup
            decor.addView(
                view,
                FrameLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.MATCH_PARENT
                )
            )
            WindowInsetsControllerCompat(window, decor).apply {
                hide(WindowInsetsCompat.Type.systemBars())
                systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            }
        }

        vm.webViewPool.onHideFullscreen = {
            exitFullscreen()
        }

        vm.webViewPool.onJsDialog = { req ->
            runOnUiThread { jsDialogState = req }
        }

        handleIntent(intent)

        setContent {
            val state by vm.ui.collectAsStateWithLifecycle()
            val isLight = state.settings.theme.equals("light", ignoreCase = true)
            WindowCompat.getInsetsController(window, window.decorView).apply {
                isAppearanceLightStatusBars = isLight
                isAppearanceLightNavigationBars = isLight
            }

            CrBrowserTheme(
                themeMode = state.settings.theme,
                accentHex = state.settings.accentColor
            ) {
                BrowserScreen(
                    vm = vm,
                    jsDialog = jsDialogState,
                    onDismissJsDialog = { jsDialogState = null }
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIntent(intent)
    }

    override fun onPause() {
        super.onPause()
        vm.persistSession()
    }

    private fun handleIntent(intent: Intent?) {
        if (intent == null) return
        when (intent.action) {
            Intent.ACTION_VIEW -> vm.handleIncomingIntentUrl(intent.dataString)
            Intent.ACTION_WEB_SEARCH -> {
                val q = intent.getStringExtra("query")
                if (!q.isNullOrBlank()) vm.navigateActive(q)
            }
        }
    }

    private fun exitFullscreen() {
        val view = fullscreenView ?: return
        val decor = window.decorView as ViewGroup
        decor.removeView(view)
        fullscreenView = null
        fullscreenCallback?.onCustomViewHidden()
        fullscreenCallback = null
        WindowInsetsControllerCompat(window, decor).show(WindowInsetsCompat.Type.systemBars())
    }
}
