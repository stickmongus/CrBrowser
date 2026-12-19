package com.crbrowser.mobile.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowForward
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Bookmark
import androidx.compose.material.icons.outlined.BookmarkBorder
import androidx.compose.material.icons.outlined.Code
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.DesktopWindows
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.FindInPage
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.crbrowser.mobile.BuildConfig
import com.crbrowser.mobile.browser.BrowserOverlay
import com.crbrowser.mobile.browser.BrowserUiState
import com.crbrowser.mobile.browser.JsDialogRequest
import com.crbrowser.mobile.core.AdblockEngine
import com.crbrowser.mobile.ui.theme.LocalCrColors
import java.text.NumberFormat
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AdblockShieldSheet(
    state: BrowserUiState,
    onDismiss: () -> Unit,
    onToggleGlobal: (Boolean) -> Unit,
    onToggleSite: (String) -> Unit,
    onRefreshLists: () -> Unit
) {
    val c = LocalCrColors.current
    val tab = state.activeTab
    val host = tab.host
    val siteWhitelisted = host.isNotEmpty() && AdblockEngine.isHostWhitelisted(host, state.settings.adblockWhitelist)
    val nf = remember { NumberFormat.getNumberInstance(Locale.US) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = c.surface,
        contentColor = c.text
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    Icons.Outlined.Shield,
                    contentDescription = null,
                    tint = if (state.settings.adblockEnabled && !siteWhitelisted) c.success else c.muted,
                    modifier = Modifier.size(24.dp)
                )
                Spacer(Modifier.width(10.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text("CrBrowser 광고 차단 방패", fontSize = 16.sp, fontWeight = FontWeight.Bold, color = c.text)
                    Text(
                        text = if (host.isNotEmpty()) host else "새 탭",
                        fontSize = 12.sp,
                        color = c.muted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Switch(
                    checked = state.settings.adblockEnabled,
                    onCheckedChange = onToggleGlobal
                )
            }

            if (host.isNotEmpty() && state.settings.adblockEnabled) {
                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = c.surfaceElevated,
                    border = BorderStroke(1.dp, c.border),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp)
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("이 사이트에서 차단", fontSize = 14.sp, fontWeight = FontWeight.Medium, color = c.text)
                            Text(
                                text = if (siteWhitelisted) "예외 허용됨 (새로고침 시 적용)" else "현재 페이지에서 ${tab.adsBlocked}개 차단됨",
                                fontSize = 12.sp,
                                color = c.muted
                            )
                        }
                        Switch(
                            checked = !siteWhitelisted,
                            onCheckedChange = { onToggleSite(host) }
                        )
                    }
                }
            }

            // Stats Card
            Row(
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                StatCard("이 페이지", "${tab.adsBlocked}", Modifier.weight(1f))
                StatCard("누적 차단", nf.format(state.settings.totalAdsBlocked), Modifier.weight(1f))
                StatCard("활성 규칙", nf.format(state.adblockStats.totalRules), Modifier.weight(1f))
            }

            if (tab.blockedDomains.isNotEmpty()) {
                Text("이 페이지에서 차단된 도메인", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = c.muted)
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = c.bg,
                    border = BorderStroke(1.dp, c.border),
                    modifier = Modifier.fillMaxWidth().heightIn(max = 130.dp)
                ) {
                    Column(
                        modifier = Modifier.verticalScroll(rememberScrollState()).padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        for (dom in tab.blockedDomains) {
                            Text("• $dom", fontSize = 12.sp, color = c.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }

            Button(
                onClick = onRefreshLists,
                enabled = !state.adblockUpdating,
                colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = Color.White),
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier.fillMaxWidth().height(46.dp)
            ) {
                if (state.adblockUpdating) {
                    CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp, color = Color.White)
                    Spacer(Modifier.width(8.dp))
                    Text("6중 필터 업데이트 중...")
                } else {
                    Icon(Icons.Outlined.Sync, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("6중 필터 지금 업데이트 (${state.adblockStats.loadedLists}/6)")
                }
            }
        }
    }
}

@Composable
private fun StatCard(label: String, value: String, modifier: Modifier = Modifier) {
    val c = LocalCrColors.current
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = c.bg,
        border = BorderStroke(1.dp, c.border),
        modifier = modifier
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier.padding(vertical = 10.dp, horizontal = 6.dp)
        ) {
            Text(value, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = c.text, maxLines = 1)
            Spacer(Modifier.height(2.dp))
            Text(label, fontSize = 11.sp, color = c.muted)
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainMenuSheet(
    state: BrowserUiState,
    isBookmarked: Boolean,
    onDismiss: () -> Unit,
    onForward: () -> Unit,
    onReload: () -> Unit,
    onToggleBookmark: () -> Unit,
    onShare: () -> Unit,
    onFindInPage: () -> Unit,
    onNewTab: () -> Unit,
    onNewIncognitoTab: () -> Unit,
    onToggleDesktop: () -> Unit,
    onToggleDarkWeb: () -> Unit,
    onOpenOverlay: (BrowserOverlay) -> Unit
) {
    val c = LocalCrColors.current
    val tab = state.activeTab

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = c.surface,
        contentColor = c.text
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(bottom = 18.dp)
        ) {
            // Top quick action icon row (Chrome/CrBrowser style)
            Row(
                horizontalArrangement = Arrangement.SpaceEvenly,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp)
            ) {
                QuickMenuIcon(Icons.AutoMirrored.Outlined.ArrowForward, "앞으로", tab.canGoForward, onForward)
                QuickMenuIcon(Icons.Outlined.Refresh, "새로고침", !tab.isNewTab, onReload)
                QuickMenuIcon(
                    if (isBookmarked) Icons.Outlined.Bookmark else Icons.Outlined.BookmarkBorder,
                    if (isBookmarked) "북마크됨" else "북마크",
                    !tab.isNewTab,
                    onToggleBookmark
                )
                QuickMenuIcon(Icons.Outlined.Share, "공유", !tab.isNewTab, onShare)
                QuickMenuIcon(Icons.Outlined.FindInPage, "찾기", !tab.isNewTab, onFindInPage)
            }

            HorizontalDivider(color = c.border, modifier = Modifier.padding(vertical = 8.dp))

            MenuRow(Icons.Outlined.Add, "새 탭", onClick = onNewTab)
            MenuRow(Icons.Outlined.VisibilityOff, "새 시크릿 탭", onClick = onNewIncognitoTab)

            HorizontalDivider(color = c.border, modifier = Modifier.padding(vertical = 4.dp))

            MenuToggleRow(
                icon = Icons.Outlined.DesktopWindows,
                label = "데스크톱 사이트",
                checked = tab.desktopMode,
                onToggle = { onToggleDesktop() }
            )
            MenuToggleRow(
                icon = Icons.Outlined.DarkMode,
                label = "웹페이지 자동 다크 모드",
                checked = state.settings.extDarkWebPages,
                onToggle = { onToggleDarkWeb() }
            )

            HorizontalDivider(color = c.border, modifier = Modifier.padding(vertical = 4.dp))

            MenuRow(Icons.Outlined.BookmarkBorder, "북마크 (${state.bookmarks.size})") {
                onOpenOverlay(BrowserOverlay.BOOKMARKS)
            }
            MenuRow(Icons.Outlined.History, "방문 기록") {
                onOpenOverlay(BrowserOverlay.HISTORY)
            }
            MenuRow(Icons.Outlined.Download, "다운로드") {
                onOpenOverlay(BrowserOverlay.DOWNLOADS)
            }
            MenuRow(Icons.Outlined.Code, "사용자 스크립트 (JS / CSS)") {
                onOpenOverlay(BrowserOverlay.USERSCRIPTS)
            }
            state.availableUpdate?.let { upd ->
                MenuRow(Icons.Outlined.Download, "새 버전 업데이트 가능 (v${upd.latestVersion})") {
                    onOpenOverlay(BrowserOverlay.SETTINGS)
                }
            }
            MenuRow(Icons.Outlined.Settings, "설정") {
                onOpenOverlay(BrowserOverlay.SETTINGS)
            }
            MenuRow(Icons.Outlined.Info, "업데이트 로그 (v${BuildConfig.VERSION_NAME})") {
                onOpenOverlay(BrowserOverlay.CHANGELOG)
            }
        }
    }
}

@Composable
private fun QuickMenuIcon(
    icon: ImageVector,
    label: String,
    enabled: Boolean,
    onClick: () -> Unit
) {
    val c = LocalCrColors.current
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 6.dp)
    ) {
        Box(
            modifier = Modifier
                .size(42.dp)
                .background(c.surfaceElevated, RoundedCornerShape(12.dp)),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = if (enabled) c.text else c.muted.copy(alpha = 0.4f),
                modifier = Modifier.size(20.dp)
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            text = label,
            fontSize = 11.sp,
            color = if (enabled) c.text else c.muted.copy(alpha = 0.45f)
        )
    }
}

@Composable
private fun MenuRow(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit
) {
    val c = LocalCrColors.current
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 13.dp)
    ) {
        Icon(icon, contentDescription = null, tint = c.muted, modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(14.dp))
        Text(label, fontSize = 14.5.sp, color = c.text)
    }
}

@Composable
private fun MenuToggleRow(
    icon: ImageVector,
    label: String,
    checked: Boolean,
    onToggle: (Boolean) -> Unit
) {
    val c = LocalCrColors.current
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .fillMaxWidth()
            .clickable { onToggle(!checked) }
            .padding(horizontal = 20.dp, vertical = 8.dp)
    ) {
        Icon(icon, contentDescription = null, tint = c.muted, modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(14.dp))
        Text(label, fontSize = 14.5.sp, color = c.text, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = onToggle)
    }
}

@Composable
fun AddSpeedDialDialog(
    onDismiss: () -> Unit,
    onConfirm: (title: String, url: String) -> Unit
) {
    var title by remember { mutableStateOf("") }
    var url by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("바로가기 추가") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    label = { Text("이름 (예: 네이버)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = url,
                    onValueChange = { url = it },
                    label = { Text("URL (예: naver.com)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
            }
        },
        confirmButton = {
            TextButton(
                onClick = { if (url.isNotBlank()) onConfirm(title, url) },
                enabled = url.isNotBlank()
            ) { Text("추가") }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("취소") }
        }
    )
}

@Composable
fun WebJsDialog(
    req: JsDialogRequest,
    onDismissed: () -> Unit
) {
    var input by remember(req) { mutableStateOf(req.defaultValue) }
    AlertDialog(
        onDismissRequest = {
            req.onCancel()
            onDismissed()
        },
        title = { Text(req.title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(req.message)
                if (req.isPrompt) {
                    OutlinedTextField(
                        value = input,
                        onValueChange = { input = it },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = {
                req.onConfirm(if (req.isPrompt) input else null)
                onDismissed()
            }) { Text("확인") }
        },
        dismissButton = if (req.isConfirm) {
            {
                TextButton(onClick = {
                    req.onCancel()
                    onDismissed()
                }) { Text("취소") }
            }
        } else null
    )
}
