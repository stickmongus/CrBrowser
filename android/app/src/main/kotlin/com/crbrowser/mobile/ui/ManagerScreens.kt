package com.crbrowser.mobile.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Restore
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.crbrowser.mobile.BuildConfig
import com.crbrowser.mobile.browser.BrowserUiState
import com.crbrowser.mobile.browser.BrowserViewModel
import com.crbrowser.mobile.data.UserScriptItem
import com.crbrowser.mobile.ui.theme.CrAccentPresets
import com.crbrowser.mobile.ui.theme.LocalCrColors
import com.crbrowser.mobile.ui.theme.parseHexColor
import java.text.NumberFormat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
private fun OverlayScaffold(
    title: String,
    onBack: () -> Unit,
    actions: @Composable () -> Unit = {},
    content: @Composable () -> Unit
) {
    val c = LocalCrColors.current
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.bg)
            .statusBarsPadding()
            .navigationBarsPadding()
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp)
                .padding(horizontal = 6.dp)
        ) {
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "뒤로", tint = c.text)
            }
            Text(
                text = title,
                fontSize = 17.sp,
                fontWeight = FontWeight.Bold,
                color = c.text,
                modifier = Modifier.weight(1f),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            actions()
        }
        HorizontalDivider(color = c.border)
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            content()
        }
    }
}

// ─── Tab Switcher Grid ───────────────────────────────────────────────────

@Composable
fun TabSwitcherScreen(
    state: BrowserUiState,
    vm: BrowserViewModel,
    onClose: () -> Unit
) {
    val c = LocalCrColors.current
    var showIncognito by remember { mutableStateOf(state.activeTab.isIncognito) }
    val filtered = state.tabs.filter { it.isIncognito == showIncognito }
    val normalCount = state.tabs.count { !it.isIncognito }
    val incogCount = state.tabs.count { it.isIncognito }

    OverlayScaffold(
        title = "열린 탭 (${state.tabs.size})",
        onBack = onClose,
        actions = {
            if (state.closedTabs.isNotEmpty()) {
                IconButton(onClick = { vm.reopenLastClosedTab() }) {
                    Icon(Icons.Outlined.Restore, contentDescription = "닫은 탭 복구", tint = c.text)
                }
            }
            TextButton(onClick = { vm.closeAllTabs(incognitoOnly = showIncognito) }) {
                Text("모두 닫기", color = c.danger, fontSize = 13.sp)
            }
        }
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
            ) {
                FilterChip(
                    selected = !showIncognito,
                    onClick = { showIncognito = false },
                    label = { Text("일반 탭 ($normalCount)") }
                )
                FilterChip(
                    selected = showIncognito,
                    onClick = { showIncognito = true },
                    leadingIcon = { Icon(Icons.Outlined.VisibilityOff, contentDescription = null, modifier = Modifier.size(16.dp)) },
                    label = { Text("시크릿 ($incogCount)") }
                )
            }

            if (filtered.isEmpty()) {
                Box(
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = if (showIncognito) "열린 시크릿 탭이 없습니다" else "열린 탭이 없습니다",
                        color = c.muted,
                        fontSize = 14.sp
                    )
                }
            } else {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(2),
                    contentPadding = PaddingValues(14.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier.weight(1f)
                ) {
                    items(filtered, key = { it.id }) { tab ->
                        val isActive = tab.id == state.activeTabId
                        Surface(
                            onClick = { vm.selectTab(tab.id) },
                            shape = RoundedCornerShape(16.dp),
                            color = c.surface,
                            border = BorderStroke(if (isActive) 2.dp else 1.dp, if (isActive) c.accent else c.border),
                            modifier = Modifier.fillMaxWidth().height(132.dp)
                        ) {
                            Column(modifier = Modifier.padding(12.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    if (tab.favicon != null) {
                                        Image(
                                            bitmap = tab.favicon.asImageBitmap(),
                                            contentDescription = null,
                                            modifier = Modifier.size(16.dp).clip(RoundedCornerShape(4.dp))
                                        )
                                    } else {
                                        Icon(
                                            imageVector = if (tab.isIncognito) Icons.Outlined.VisibilityOff else Icons.Outlined.Language,
                                            contentDescription = null,
                                            tint = if (isActive) c.accent else c.muted,
                                            modifier = Modifier.size(16.dp)
                                        )
                                    }
                                    Spacer(Modifier.width(6.dp))
                                    Text(
                                        text = tab.title,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        color = c.text,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f)
                                    )
                                    IconButton(
                                        onClick = { vm.closeTab(tab.id) },
                                        modifier = Modifier.size(24.dp)
                                    ) {
                                        Icon(Icons.Outlined.Close, contentDescription = "닫기", tint = c.muted, modifier = Modifier.size(16.dp))
                                    }
                                }
                                Spacer(Modifier.height(10.dp))
                                Text(
                                    text = if (tab.isNewTab) "crbrowser://newtab" else tab.url,
                                    fontSize = 11.5.sp,
                                    color = c.muted,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Spacer(Modifier.weight(1f))
                                if (tab.adsBlocked > 0) {
                                    Text(
                                        text = "광고 ${tab.adsBlocked}개 차단",
                                        fontSize = 11.sp,
                                        color = c.success
                                    )
                                }
                            }
                        }
                    }
                }
            }

            // Bottom New Tab Bar
            Row(
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.fillMaxWidth().padding(14.dp)
            ) {
                Button(
                    onClick = { vm.openNewTab(incognito = false) },
                    colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = Color.White),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.weight(1f).height(46.dp)
                ) {
                    Icon(Icons.Outlined.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("새 탭")
                }
                OutlinedButton(
                    onClick = { vm.openNewTab(incognito = true) },
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.weight(1f).height(46.dp)
                ) {
                    Icon(Icons.Outlined.VisibilityOff, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("시크릿 탭")
                }
            }
        }
    }
}

// ─── Bookmarks Screen ────────────────────────────────────────────────────

@Composable
fun BookmarksScreen(state: BrowserUiState, vm: BrowserViewModel, onClose: () -> Unit) {
    val c = LocalCrColors.current
    var query by remember { mutableStateOf("") }
    var showAdd by remember { mutableStateOf(false) }

    val list = state.bookmarks.filter {
        query.isBlank() || it.title.contains(query, true) || it.url.contains(query, true)
    }

    OverlayScaffold(
        title = "북마크 (${state.bookmarks.size})",
        onBack = onClose,
        actions = {
            IconButton(onClick = { showAdd = true }) {
                Icon(Icons.Outlined.Add, contentDescription = "추가", tint = c.text)
            }
        }
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text("북마크 검색...") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth().padding(12.dp)
            )
            if (list.isEmpty()) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text("저장된 북마크가 없습니다.", color = c.muted)
                }
            } else {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    items(list, key = { it.id }) { bm ->
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { vm.navigateActive(bm.url) }
                                .padding(horizontal = 16.dp, vertical = 12.dp)
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(bm.title, color = c.text, fontSize = 14.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(bm.url, color = c.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                            IconButton(onClick = { vm.deleteBookmark(bm.id) }) {
                                Icon(Icons.Outlined.DeleteOutline, contentDescription = "삭제", tint = c.muted)
                            }
                        }
                        HorizontalDivider(color = c.border)
                    }
                }
            }
        }
    }

    if (showAdd) {
        var t by remember { mutableStateOf("") }
        var u by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showAdd = false },
            title = { Text("북마크 추가") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(t, { t = it }, label = { Text("제목") }, singleLine = true)
                    OutlinedTextField(u, { u = it }, label = { Text("URL") }, singleLine = true)
                }
            },
            confirmButton = {
                TextButton(
                    onClick = { vm.addBookmark(t, u); showAdd = false },
                    enabled = u.isNotBlank()
                ) { Text("저장") }
            },
            dismissButton = { TextButton(onClick = { showAdd = false }) { Text("취소") } }
        )
    }
}

// ─── History Screen ──────────────────────────────────────────────────────

@Composable
fun HistoryScreen(state: BrowserUiState, vm: BrowserViewModel, onClose: () -> Unit) {
    val c = LocalCrColors.current
    var query by remember { mutableStateOf("") }
    val fmt = remember { SimpleDateFormat("M/d HH:mm", Locale.KOREA) }
    val list = state.history.filter {
        query.isBlank() || it.title.contains(query, true) || it.url.contains(query, true)
    }

    OverlayScaffold(
        title = "방문 기록 (${state.history.size})",
        onBack = onClose,
        actions = {
            if (state.history.isNotEmpty()) {
                TextButton(onClick = { vm.clearHistory() }) {
                    Text("전체 삭제", color = c.danger, fontSize = 13.sp)
                }
            }
        }
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text("방문 기록 검색...") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth().padding(12.dp)
            )
            if (list.isEmpty()) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text("방문 기록이 없습니다.", color = c.muted)
                }
            } else {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    items(list.take(300), key = { it.id }) { h ->
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { vm.navigateActive(h.url) }
                                .padding(horizontal = 16.dp, vertical = 12.dp)
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(h.title, color = c.text, fontSize = 14.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(
                                    "${h.url} · ${fmt.format(Date(h.visitedAt))}",
                                    color = c.muted,
                                    fontSize = 12.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            IconButton(onClick = { vm.deleteHistoryItem(h.id) }) {
                                Icon(Icons.Outlined.DeleteOutline, contentDescription = "삭제", tint = c.muted)
                            }
                        }
                        HorizontalDivider(color = c.border)
                    }
                }
            }
        }
    }
}

// ─── Downloads Screen ────────────────────────────────────────────────────

@Composable
fun DownloadsScreen(state: BrowserUiState, vm: BrowserViewModel, onClose: () -> Unit) {
    val c = LocalCrColors.current
    val fmt = remember { SimpleDateFormat("M/d HH:mm", Locale.KOREA) }

    OverlayScaffold(
        title = "다운로드 (${state.downloads.size})",
        onBack = onClose,
        actions = {
            if (state.downloads.isNotEmpty()) {
                TextButton(onClick = { vm.clearDownloads() }) {
                    Text("기록 정리", color = c.muted, fontSize = 13.sp)
                }
            }
        }
    ) {
        if (state.downloads.isEmpty()) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("다운로드 내역이 없습니다.", color = c.muted)
            }
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                items(state.downloads, key = { it.id }) { d ->
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { vm.openDownload(d) }
                            .padding(horizontal = 16.dp, vertical = 13.dp)
                    ) {
                        Icon(Icons.Outlined.Download, contentDescription = null, tint = c.accent, modifier = Modifier.size(22.dp))
                        Spacer(Modifier.width(12.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(d.filename, color = c.text, fontSize = 14.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text("${fmt.format(Date(d.startedAt))} · 탭하여 열기", color = c.muted, fontSize = 12.sp)
                        }
                    }
                    HorizontalDivider(color = c.border)
                }
            }
        }
    }
}

// ─── UserScripts Screen ──────────────────────────────────────────────────

@Composable
fun UserScriptsScreen(state: BrowserUiState, vm: BrowserViewModel, onClose: () -> Unit) {
    val c = LocalCrColors.current
    var showAdd by remember { mutableStateOf(false) }

    OverlayScaffold(
        title = "사용자 스크립트 (${state.userScripts.size})",
        onBack = onClose,
        actions = {
            IconButton(onClick = { showAdd = true }) {
                Icon(Icons.Outlined.Add, contentDescription = "추가", tint = c.text)
            }
        }
    ) {
        if (state.userScripts.isEmpty()) {
            Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                Text("특정 사이트에 자동 실행할 JS 또는 CSS를 추가해 보세요.", color = c.muted)
            }
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                items(state.userScripts, key = { it.id }) { us ->
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("[${us.kind.uppercase()}] ${us.name}", color = c.text, fontWeight = FontWeight.Medium)
                            Text("대상: ${us.pattern}", color = c.muted, fontSize = 12.sp)
                        }
                        Switch(checked = us.enabled, onCheckedChange = { vm.toggleUserScript(us.id) })
                        IconButton(onClick = { vm.deleteUserScript(us.id) }) {
                            Icon(Icons.Outlined.DeleteOutline, contentDescription = "삭제", tint = c.muted)
                        }
                    }
                    HorizontalDivider(color = c.border)
                }
            }
        }
    }

    if (showAdd) {
        var name by remember { mutableStateOf("") }
        var pattern by remember { mutableStateOf("*://*/*") }
        var kind by remember { mutableStateOf("js") }
        var code by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showAdd = false },
            title = { Text("사용자 스크립트 추가") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(name, { name = it }, label = { Text("이름") }, singleLine = true)
                    OutlinedTextField(pattern, { pattern = it }, label = { Text("URL 패턴 (예: *naver.com*)") }, singleLine = true)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(selected = kind == "js", onClick = { kind = "js" }, label = { Text("JS") })
                        FilterChip(selected = kind == "css", onClick = { kind = "css" }, label = { Text("CSS") })
                    }
                    OutlinedTextField(code, { code = it }, label = { Text("코드") }, minLines = 3, maxLines = 6)
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        vm.saveUserScript(UserScriptItem(name = name.ifBlank { "스크립트" }, pattern = pattern, kind = kind, code = code))
                        showAdd = false
                    },
                    enabled = code.isNotBlank()
                ) { Text("저장") }
            },
            dismissButton = { TextButton(onClick = { showAdd = false }) { Text("취소") } }
        )
    }
}

// ─── Settings Screen ─────────────────────────────────────────────────────

@Composable
fun SettingsScreen(state: BrowserUiState, vm: BrowserViewModel, onClose: () -> Unit) {
    val c = LocalCrColors.current
    val s = state.settings
    val nf = remember { NumberFormat.getNumberInstance(Locale.US) }

    OverlayScaffold(title = "CrBrowser 설정", onBack = onClose) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            SettingsCard("테마 및 강조 색상") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf("dark" to "다크", "midnight" to "미드나잇", "light" to "라이트").forEach { (id, label) ->
                        FilterChip(
                            selected = s.theme == id,
                            onClick = { vm.updateSettings { it.copy(theme = id) } },
                            label = { Text(label) }
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    for (hex in CrAccentPresets) {
                        val color = parseHexColor(hex)
                        val active = s.accentColor.equals(hex, ignoreCase = true)
                        Box(
                            modifier = Modifier
                                .size(30.dp)
                                .clip(CircleShape)
                                .background(color)
                                .then(if (active) Modifier.border(2.5.dp, c.text, CircleShape) else Modifier)
                                .clickable { vm.updateSettings { it.copy(accentColor = hex) } }
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))
                SettingToggle("주소창 하단 배치 (한 손 조작)", "끄면 상단에 표시됩니다", s.toolbarAtBottom) { v ->
                    vm.updateSettings { it.copy(toolbarAtBottom = v) }
                }
            }

            SettingsCard("검색 엔진") {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("google" to "Google", "naver" to "Naver", "bing" to "Bing", "duckduckgo" to "DDG").forEach { (id, label) ->
                        FilterChip(
                            selected = s.searchEngine == id,
                            onClick = { vm.updateSettings { it.copy(searchEngine = id) } },
                            label = { Text(label, fontSize = 12.sp) }
                        )
                    }
                }
            }

            SettingsCard("광고 차단 & 내장 확장 기능") {
                SettingToggle(
                    "6중 ABP 광고 차단 엔진",
                    "EasyList · EasyPrivacy · List-KR · HaGeZi · CookieList (${nf.format(state.adblockStats.totalRules)}개 규칙)",
                    s.adblockEnabled
                ) { v -> vm.updateSettings { it.copy(adblockEnabled = v) } }
                SettingToggle("YouTube 광고 자동 스킵", "모바일·데스크톱 유튜브 광고 및 오버레이 차단", s.extYoutubeEnhancer) { v ->
                    vm.updateSettings { it.copy(extYoutubeEnhancer = v) }
                }
                SettingToggle("YouTube Shorts 숨기기", "피드 및 탭에서 Shorts 영역 숨김", s.extYoutubeHideShorts) { v ->
                    vm.updateSettings { it.copy(extYoutubeHideShorts = v) }
                }
                SettingToggle("ClearURLs 추적 파라미터 제거", "utm_*, fbclid, gclid, si 등 추적 태그 자동 정리", s.extClearUrls) { v ->
                    vm.updateSettings { it.copy(extClearUrls = v) }
                }
                SettingToggle("쿠키 배너 자동 닫기", "유럽/글로벌 사이트 쿠키 동의 팝업 자동 거부", s.extCookieBanners) { v ->
                    vm.updateSettings { it.copy(extCookieBanners = v) }
                }
                SettingToggle("웹페이지 자동 다크 모드", "밝은 웹사이트도 어둡게 자동 변환", s.extDarkWebPages) { v ->
                    vm.updateSettings { it.copy(extDarkWebPages = v) }
                }
                Spacer(Modifier.height(6.dp))
                OutlinedButton(
                    onClick = { vm.refreshAdblockListsNow() },
                    enabled = !state.adblockUpdating,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Icon(Icons.Outlined.Sync, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(if (state.adblockUpdating) "필터 업데이트 중..." else "광고 차단 필터 지금 업데이트")
                }
            }

            SettingsCard("보안 및 세션") {
                SettingToggle("HTTPS 우선 연결 (HTTPS-First)", "로컬/사설 IP 제외 자동 HTTPS 업그레이드", s.httpsFirst) { v ->
                    vm.updateSettings { it.copy(httpsFirst = v) }
                }
                SettingToggle("시작 시 이전 탭 복원", "앱을 다시 열 때 마지막 일반 탭 유지", s.restoreSession) { v ->
                    vm.updateSettings { it.copy(restoreSession = v) }
                }
                SettingToggle("기본 데스크톱 모드", "새 탭을 PC 버전으로 열기", s.desktopModeDefault) { v ->
                    vm.updateSettings { it.copy(desktopModeDefault = v) }
                }
                Spacer(Modifier.height(6.dp))
                OutlinedButton(
                    onClick = { vm.clearAllBrowsingData() },
                    colors = ButtonDefaults.outlinedButtonColors(contentColor = c.danger),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("캐시 · 쿠키 · 방문 기록 모두 삭제")
                }
            }

            SettingsCard("버전 및 업데이트") {
                Text(
                    text = "현재 버전: v${BuildConfig.VERSION_NAME} (Windows · Android 통합 버전)",
                    fontSize = 13.5.sp,
                    color = c.text
                )
                Spacer(Modifier.height(10.dp))
                state.availableUpdate?.let { upd ->
                    Button(
                        onClick = { vm.downloadAvailableUpdate() },
                        colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = Color.White),
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Icon(Icons.Outlined.Download, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("v${upd.latestVersion} 업데이트 APK 다운로드")
                    }
                    Spacer(Modifier.height(8.dp))
                }
                OutlinedButton(
                    onClick = { vm.checkAppUpdate(manual = true) },
                    enabled = !state.checkingUpdate,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Icon(Icons.Outlined.Sync, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(if (state.checkingUpdate) "업데이트 확인 중..." else "업데이트 확인 (GitHub Releases)")
                }
            }

            Text(
                text = "CrBrowser v${BuildConfig.VERSION_NAME} · Windows & Android 통합 버전 체계",
                fontSize = 12.sp,
                color = c.muted,
                modifier = Modifier.padding(vertical = 8.dp)
            )
        }
    }
}

@Composable
private fun SettingsCard(title: String, content: @Composable () -> Unit) {
    val c = LocalCrColors.current
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = c.surface,
        border = BorderStroke(1.dp, c.border),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(modifier = Modifier.padding(16.dp)) {
            Text(title, fontSize = 14.sp, fontWeight = FontWeight.Bold, color = c.accent)
            Spacer(Modifier.height(10.dp))
            content()
        }
    }
}

@Composable
private fun SettingToggle(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit
) {
    val c = LocalCrColors.current
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp)
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
            Text(title, fontSize = 14.sp, fontWeight = FontWeight.Medium, color = c.text)
            Text(subtitle, fontSize = 12.sp, color = c.muted)
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

// ─── Changelog Screen ────────────────────────────────────────────────────

@Composable
fun ChangelogScreen(onClose: () -> Unit) {
    val c = LocalCrColors.current
    OverlayScaffold(title = "CrBrowser Mobile 업데이트 로그", onBack = onClose) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            SettingsCard("v2.12.0 (최신 · Windows & Android 통합 버전 및 자동 업데이트)") {
                Text(
                    text = "• Windows & Android 단일 통합 버전 체계 전환 (루트 Cargo.toml 기준 자동 동기화)\n" +
                        "• GitHub Releases 인앱 업데이트 확인 및 최신 .apk 원클릭 다운로드 추가\n" +
                        "• PC v2.11.6 유튜브 282054944 재생 오류 안전화 동기화 (유튜브 필수 검증 요청 보호, 안전한 광고 음소거/스킵 유지, 16배속/강제 점프 제거)",
                    fontSize = 13.5.sp,
                    lineHeight = 22.sp,
                    color = c.text
                )
            }
            SettingsCard("v1.0.0 (Android 첫 정식 출시)") {
                Text(
                    text = "• PC CrBrowser v2.10.7 핵심 엔진 Android 네이티브 이식\n" +
                        "• 6중 ABP 광고 차단 (EasyList · EasyPrivacy · List-KR · Peter Lowe · HaGeZi · Fanboy CookieList) + YouTube 광고 스킵/Shorts 숨김 + Spotify 무음 MP4 치환\n" +
                        "• IANA 공식 1,441개 TLD 도메인 판별 · 실시간 자동완성 · 인라인 계산기 · !n/!yt/!gh 빠른 검색\n" +
                        "• 무재로드 멀티 탭 풀 · 시크릿 탭 · 닫은 탭 복구 · 데스크톱 모드 · 전체화면 동영상\n" +
                        "• 하단/상단 전환 주소창 · 다크/미드나잇/라이트 테마 + 6종 강조 색상 · 사용자 스크립트(JS/CSS) · DownloadManager 다운로드",
                    fontSize = 13.5.sp,
                    lineHeight = 22.sp,
                    color = c.text
                )
            }
        }
    }
}
