package com.crbrowser.mobile.ui

import android.content.Intent
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.KeyboardArrowUp
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.MoreVert
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.crbrowser.mobile.browser.BrowserOverlay
import com.crbrowser.mobile.browser.BrowserSheet
import com.crbrowser.mobile.browser.BrowserUiState
import com.crbrowser.mobile.browser.BrowserViewModel
import com.crbrowser.mobile.browser.JsDialogRequest
import com.crbrowser.mobile.core.AdblockEngine
import com.crbrowser.mobile.ui.theme.LocalCrColors

@Composable
fun BrowserScreen(
    vm: BrowserViewModel,
    jsDialog: JsDialogRequest?,
    onDismissJsDialog: () -> Unit
) {
    val state by vm.ui.collectAsStateWithLifecycle()
    val c = LocalCrColors.current
    val context = LocalContext.current
    val tab = state.activeTab

    BackHandler(
        enabled = state.omniboxOpen ||
            state.sheet != BrowserSheet.NONE ||
            state.overlay != BrowserOverlay.NONE ||
            state.findOpen ||
            (!tab.isNewTab && tab.canGoBack)
    ) {
        vm.goBack()
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(c.bg)
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
        ) {
            if (!state.settings.toolbarAtBottom) {
                AddressToolbar(state = state, vm = vm)
                if (tab.isLoading && !tab.isNewTab) {
                    LinearProgressIndicator(
                        progress = { (tab.progress / 100f).coerceIn(0.05f, 1f) },
                        color = c.accent,
                        trackColor = Color.Transparent,
                        modifier = Modifier.fillMaxWidth().height(2.5.dp)
                    )
                }
            }

            if (state.findOpen) {
                FindInPageBar(
                    query = state.findQuery,
                    current = state.findCurrent,
                    total = state.findTotal,
                    onQueryChange = { vm.updateFindQuery(it) },
                    onPrev = { vm.findNext(false) },
                    onNext = { vm.findNext(true) },
                    onClose = { vm.closeFindInPage() }
                )
            }

            // Main Web Content / Native New Tab View
            Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                if (tab.isNewTab) {
                    NewTabView(
                        state = state,
                        onOpenOmnibox = { vm.openOmnibox() },
                        onNavigate = { vm.navigateActive(it) },
                        onCycleEngine = {
                            val order = listOf("google", "naver", "bing", "duckduckgo")
                            val idx = order.indexOf(state.settings.searchEngine.lowercase())
                            val next = order[(idx + 1) % order.size]
                            vm.updateSettings { it.copy(searchEngine = next) }
                        },
                        onAddSpeedDial = { vm.setSheet(BrowserSheet.ADD_SPEED_DIAL) },
                        onRemoveSpeedDial = { vm.removeSpeedDial(it) },
                        onOpenOverlay = { vm.setOverlay(it) },
                        onOpenSheet = { vm.setSheet(it) }
                    )
                } else {
                    AndroidView(
                        factory = { ctx ->
                            FrameLayout(ctx).apply {
                                layoutParams = ViewGroup.LayoutParams(
                                    ViewGroup.LayoutParams.MATCH_PARENT,
                                    ViewGroup.LayoutParams.MATCH_PARENT
                                )
                            }
                        },
                        update = { container ->
                            val wv = vm.webViewPool.getOrCreate(tab, container.context)
                            if (container.childCount != 1 || container.getChildAt(0) !== wv) {
                                container.removeAllViews()
                                (wv.parent as? ViewGroup)?.removeView(wv)
                                container.addView(
                                    wv,
                                    FrameLayout.LayoutParams(
                                        ViewGroup.LayoutParams.MATCH_PARENT,
                                        ViewGroup.LayoutParams.MATCH_PARENT
                                    )
                                )
                            }
                        },
                        modifier = Modifier.fillMaxSize()
                    )
                }
            }

            if (state.settings.toolbarAtBottom) {
                if (tab.isLoading && !tab.isNewTab) {
                    LinearProgressIndicator(
                        progress = { (tab.progress / 100f).coerceIn(0.05f, 1f) },
                        color = c.accent,
                        trackColor = Color.Transparent,
                        modifier = Modifier.fillMaxWidth().height(2.5.dp)
                    )
                }
                AddressToolbar(state = state, vm = vm)
            }
        }

        // Full-Screen Overlays (Tab Switcher, Bookmarks, History, Downloads, Settings, UserScripts, Changelog)
        when (state.overlay) {
            BrowserOverlay.NONE -> Unit
            BrowserOverlay.TAB_SWITCHER -> TabSwitcherScreen(state, vm) { vm.setOverlay(BrowserOverlay.NONE) }
            BrowserOverlay.BOOKMARKS -> BookmarksScreen(state, vm) { vm.setOverlay(BrowserOverlay.NONE) }
            BrowserOverlay.HISTORY -> HistoryScreen(state, vm) { vm.setOverlay(BrowserOverlay.NONE) }
            BrowserOverlay.DOWNLOADS -> DownloadsScreen(state, vm) { vm.setOverlay(BrowserOverlay.NONE) }
            BrowserOverlay.SETTINGS -> SettingsScreen(state, vm) { vm.setOverlay(BrowserOverlay.NONE) }
            BrowserOverlay.USERSCRIPTS -> UserScriptsScreen(state, vm) { vm.setOverlay(BrowserOverlay.NONE) }
            BrowserOverlay.CHANGELOG -> ChangelogScreen { vm.setOverlay(BrowserOverlay.NONE) }
        }

        // Focused Omnibox Overlay
        if (state.omniboxOpen) {
            OmniboxOverlay(
                query = state.omniboxQuery,
                suggestions = state.suggestions,
                onQueryChange = { vm.updateOmniboxQuery(it) },
                onSubmit = { vm.navigateActive(it) },
                onSelectSuggestion = { sug -> vm.navigateActive(sug.url) },
                onCopiedResult = { msg ->
                    vm.closeOmnibox()
                    vm.showToast(msg)
                },
                onDismiss = { vm.closeOmnibox() }
            )
        }

        // Floating Toast Banner
        AnimatedVisibility(
            visible = state.toast != null,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(bottom = if (state.settings.toolbarAtBottom) 74.dp else 20.dp, start = 20.dp, end = 20.dp)
        ) {
            Surface(
                shape = RoundedCornerShape(999.dp),
                color = c.surfaceElevated,
                border = BorderStroke(1.dp, c.border),
                shadowElevation = 6.dp
            ) {
                Text(
                    text = state.toast.orEmpty(),
                    color = c.text,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                )
            }
        }
    }

    // Bottom Sheets & Dialogs
    when (state.sheet) {
        BrowserSheet.NONE -> Unit
        BrowserSheet.SHIELD -> AdblockShieldSheet(
            state = state,
            onDismiss = { vm.setSheet(BrowserSheet.NONE) },
            onToggleGlobal = { en -> vm.updateSettings { it.copy(adblockEnabled = en) } },
            onToggleSite = { h -> vm.toggleSiteAdblockWhitelist(h) },
            onRefreshLists = { vm.refreshAdblockListsNow() }
        )
        BrowserSheet.MENU -> MainMenuSheet(
            state = state,
            isBookmarked = vm.isCurrentBookmarked(),
            onDismiss = { vm.setSheet(BrowserSheet.NONE) },
            onForward = { vm.goForward(); vm.setSheet(BrowserSheet.NONE) },
            onReload = { vm.reloadOrStop(); vm.setSheet(BrowserSheet.NONE) },
            onToggleBookmark = { vm.toggleBookmarkCurrent() },
            onShare = {
                vm.setSheet(BrowserSheet.NONE)
                val share = Intent(Intent.ACTION_SEND).apply {
                    type = "text/plain"
                    putExtra(Intent.EXTRA_SUBJECT, tab.title)
                    putExtra(Intent.EXTRA_TEXT, tab.url)
                }
                context.startActivity(Intent.createChooser(share, "링크 공유"))
            },
            onFindInPage = { vm.openFindInPage() },
            onNewTab = { vm.openNewTab(incognito = false) },
            onNewIncognitoTab = { vm.openNewTab(incognito = true) },
            onToggleDesktop = { vm.toggleDesktopMode() },
            onToggleDarkWeb = {
                val next = !state.settings.extDarkWebPages
                vm.updateSettings { it.copy(extDarkWebPages = next) }
                vm.showToast(if (next) "웹페이지 다크 모드 켜짐" else "웹페이지 다크 모드 꺼짐")
            },
            onOpenOverlay = { vm.setOverlay(it) }
        )
        BrowserSheet.ADD_SPEED_DIAL -> AddSpeedDialDialog(
            onDismiss = { vm.setSheet(BrowserSheet.NONE) },
            onConfirm = { t, u -> vm.addSpeedDial(t, u) }
        )
    }

    if (jsDialog != null) {
        WebJsDialog(req = jsDialog, onDismissed = onDismissJsDialog)
    }
}

@Composable
private fun AddressToolbar(
    state: BrowserUiState,
    vm: BrowserViewModel
) {
    val c = LocalCrColors.current
    val tab = state.activeTab
    val siteWhitelisted = tab.host.isNotEmpty() &&
        AdblockEngine.isHostWhitelisted(tab.host, state.settings.adblockWhitelist)
    val shieldOn = state.settings.adblockEnabled && !siteWhitelisted

    Column(modifier = Modifier.fillMaxWidth().background(c.surface)) {
        HorizontalDivider(color = c.border)
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier
                .fillMaxWidth()
                .height(56.dp)
                .padding(horizontal = 6.dp)
        ) {
            // Back or Home button
            IconButton(
                onClick = { if (!tab.isNewTab && tab.canGoBack) vm.goBack() else vm.goHome() },
                modifier = Modifier.size(38.dp)
            ) {
                Icon(
                    imageVector = if (!tab.isNewTab && tab.canGoBack) Icons.AutoMirrored.Outlined.ArrowBack else Icons.Outlined.Home,
                    contentDescription = "뒤로/홈",
                    tint = c.text,
                    modifier = Modifier.size(20.dp)
                )
            }

            // Shield Button with live adblock counter badge
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(38.dp)
                    .clickable { vm.setSheet(BrowserSheet.SHIELD) }
            ) {
                Icon(
                    imageVector = Icons.Outlined.Shield,
                    contentDescription = "광고 차단 방패",
                    tint = if (shieldOn) c.accent else c.muted,
                    modifier = Modifier.size(20.dp)
                )
                if (tab.adsBlocked > 0) {
                    Surface(
                        shape = RoundedCornerShape(999.dp),
                        color = c.accent,
                        modifier = Modifier.align(Alignment.TopEnd).padding(top = 3.dp, end = 2.dp)
                    ) {
                        Text(
                            text = if (tab.adsBlocked > 99) "99+" else tab.adsBlocked.toString(),
                            color = Color.White,
                            fontSize = 8.5.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 4.dp, vertical = 0.5.dp)
                        )
                    }
                }
            }

            // Omnibox Pill
            Surface(
                onClick = { vm.openOmnibox() },
                shape = RoundedCornerShape(999.dp),
                color = c.surfaceElevated,
                border = BorderStroke(1.dp, c.border),
                modifier = Modifier.weight(1f).height(38.dp).padding(horizontal = 4.dp)
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.padding(horizontal = 11.dp)
                ) {
                    Icon(
                        imageVector = when {
                            tab.isIncognito -> Icons.Outlined.VisibilityOff
                            tab.isNewTab -> Icons.Outlined.Public
                            tab.isHttps -> Icons.Outlined.Lock
                            else -> Icons.Outlined.Public
                        },
                        contentDescription = null,
                        tint = when {
                            tab.isIncognito -> c.accent
                            tab.isHttps -> c.success
                            else -> c.muted
                        },
                        modifier = Modifier.size(14.dp)
                    )
                    Spacer(Modifier.width(7.dp))
                    Text(
                        text = if (tab.isNewTab) "검색 또는 주소 입력" else tab.host.ifBlank { tab.url },
                        color = if (tab.isNewTab) c.muted else c.text,
                        fontSize = 13.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f)
                    )
                    if (!tab.isNewTab) {
                        IconButton(
                            onClick = { vm.reloadOrStop() },
                            modifier = Modifier.size(26.dp)
                        ) {
                            Icon(
                                imageVector = if (tab.isLoading) Icons.Outlined.Close else Icons.Outlined.Refresh,
                                contentDescription = "새로고침",
                                tint = c.muted,
                                modifier = Modifier.size(16.dp)
                            )
                        }
                    }
                }
            }

            // Tab Count Square Button
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(38.dp)
                    .clickable { vm.setOverlay(BrowserOverlay.TAB_SWITCHER) }
            ) {
                Surface(
                    shape = RoundedCornerShape(7.dp),
                    color = Color.Transparent,
                    border = BorderStroke(1.7.dp, if (tab.isIncognito) c.accent else c.text),
                    modifier = Modifier.size(22.dp)
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Text(
                            text = if (state.tabs.size > 99) "99" else state.tabs.size.toString(),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            color = if (tab.isIncognito) c.accent else c.text
                        )
                    }
                }
            }

            // Main Menu Button
            IconButton(
                onClick = { vm.setSheet(BrowserSheet.MENU) },
                modifier = Modifier.size(38.dp)
            ) {
                Icon(Icons.Outlined.MoreVert, contentDescription = "메뉴", tint = c.text, modifier = Modifier.size(20.dp))
            }
        }
    }
}

@Composable
private fun FindInPageBar(
    query: String,
    current: Int,
    total: Int,
    onQueryChange: (String) -> Unit,
    onPrev: () -> Unit,
    onNext: () -> Unit,
    onClose: () -> Unit
) {
    val c = LocalCrColors.current
    Surface(
        color = c.surface,
        border = BorderStroke(1.dp, c.border),
        modifier = Modifier.fillMaxWidth()
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp)
        ) {
            BasicTextField(
                value = query,
                onValueChange = onQueryChange,
                singleLine = true,
                textStyle = TextStyle(color = c.text, fontSize = 14.sp),
                cursorBrush = SolidColor(c.accent),
                modifier = Modifier.weight(1f),
                decorationBox = { inner ->
                    if (query.isEmpty()) Text("페이지 내 찾기...", color = c.muted, fontSize = 14.sp)
                    inner()
                }
            )
            if (query.isNotEmpty()) {
                Text("$current/$total", color = c.muted, fontSize = 12.sp)
            }
            IconButton(onClick = onPrev, modifier = Modifier.size(32.dp)) {
                Icon(Icons.Outlined.KeyboardArrowUp, contentDescription = "이전", tint = c.text)
            }
            IconButton(onClick = onNext, modifier = Modifier.size(32.dp)) {
                Icon(Icons.Outlined.KeyboardArrowDown, contentDescription = "다음", tint = c.text)
            }
            IconButton(onClick = onClose, modifier = Modifier.size(32.dp)) {
                Icon(Icons.Outlined.Close, contentDescription = "닫기", tint = c.muted)
            }
        }
    }
}
