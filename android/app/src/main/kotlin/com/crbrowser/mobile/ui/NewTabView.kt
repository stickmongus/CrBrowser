package com.crbrowser.mobile.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.BookmarkBorder
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.crbrowser.mobile.browser.BrowserOverlay
import com.crbrowser.mobile.browser.BrowserSheet
import com.crbrowser.mobile.browser.BrowserUiState
import com.crbrowser.mobile.data.SpeedDialItem
import com.crbrowser.mobile.ui.theme.LocalCrColors
import com.crbrowser.mobile.ui.theme.parseHexColor
import kotlinx.coroutines.delay
import java.text.NumberFormat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@OptIn(ExperimentalFoundationApi::class, ExperimentalLayoutApi::class)
@Composable
fun NewTabView(
    state: BrowserUiState,
    onOpenOmnibox: () -> Unit,
    onNavigate: (String) -> Unit,
    onCycleEngine: () -> Unit,
    onAddSpeedDial: () -> Unit,
    onRemoveSpeedDial: (String) -> Unit,
    onOpenOverlay: (BrowserOverlay) -> Unit,
    onOpenSheet: (BrowserSheet) -> Unit
) {
    val c = LocalCrColors.current
    val isIncognito = state.activeTab.isIncognito

    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(15_000)
            nowMs = System.currentTimeMillis()
        }
    }
    val timeStr = remember(nowMs) { SimpleDateFormat("HH:mm", Locale.KOREA).format(Date(nowMs)) }
    val dateStr = remember(nowMs) { SimpleDateFormat("yyyy년 M월 d일 (E)", Locale.KOREA).format(Date(nowMs)) }
    val blockedFmt = remember(state.settings.totalAdsBlocked) {
        NumberFormat.getNumberInstance(Locale.US).format(state.settings.totalAdsBlocked)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.bg)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 28.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Spacer(Modifier.height(18.dp))

        if (isIncognito) {
            Surface(
                shape = CircleShape,
                color = c.surface,
                border = BorderStroke(1.dp, c.border)
            ) {
                Icon(
                    imageVector = Icons.Outlined.VisibilityOff,
                    contentDescription = "시크릿 모드",
                    tint = c.accent,
                    modifier = Modifier.padding(14.dp).size(30.dp)
                )
            }
            Spacer(Modifier.height(10.dp))
            Text("시크릿 모드", fontSize = 22.sp, fontWeight = FontWeight.Bold, color = c.text)
            Spacer(Modifier.height(4.dp))
            Text(
                "방문 기록과 캐시가 저장되지 않습니다",
                fontSize = 13.sp,
                color = c.muted
            )
        } else {
            Text(
                text = timeStr,
                fontSize = 52.sp,
                fontWeight = FontWeight.Light,
                color = c.text,
                letterSpacing = (-1).sp
            )
            Text(
                text = dateStr,
                fontSize = 14.sp,
                color = c.muted
            )
        }

        Spacer(Modifier.height(26.dp))

        // Search pill (matches PC CrBrowser New Tab search bar!)
        Surface(
            onClick = onOpenOmnibox,
            shape = RoundedCornerShape(999.dp),
            color = c.surface,
            border = BorderStroke(1.dp, c.border),
            modifier = Modifier.fillMaxWidth().height(52.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.padding(horizontal = 10.dp)
            ) {
                Surface(
                    onClick = onCycleEngine,
                    shape = RoundedCornerShape(999.dp),
                    color = c.surfaceElevated
                ) {
                    Text(
                        text = when (state.settings.searchEngine.lowercase()) {
                            "naver" -> "Naver"
                            "bing" -> "Bing"
                            "duckduckgo" -> "DDG"
                            "custom" -> "Custom"
                            else -> "Google"
                        },
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = c.text,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp)
                    )
                }
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "검색어 또는 URL 입력...",
                    color = c.muted,
                    fontSize = 14.5.sp,
                    modifier = Modifier.weight(1f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Icon(
                    imageVector = Icons.Outlined.Search,
                    contentDescription = "검색",
                    tint = c.accent,
                    modifier = Modifier.padding(end = 6.dp).size(20.dp)
                )
            }
        }

        Spacer(Modifier.height(26.dp))

        // 3-column Speed Dial Grid
        val rows = (state.speedDial + listOf<SpeedDialItem?>(null)).chunked(3)
        Column(
            verticalArrangement = Arrangement.spacedBy(12.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            for (row in rows) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    for (item in row) {
                        if (item != null) {
                            SpeedDialCard(
                                item = item,
                                modifier = Modifier.weight(1f),
                                onClick = { onNavigate(item.url) },
                                onLongClick = { onRemoveSpeedDial(item.id) }
                            )
                        } else {
                            Surface(
                                onClick = onAddSpeedDial,
                                shape = RoundedCornerShape(16.dp),
                                color = c.surface,
                                border = BorderStroke(1.dp, c.border),
                                modifier = Modifier.weight(1f).height(94.dp)
                            ) {
                                Column(
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.Center,
                                    modifier = Modifier.padding(8.dp)
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(40.dp)
                                            .clip(RoundedCornerShape(12.dp))
                                            .background(c.surfaceElevated),
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Icon(
                                            imageVector = Icons.Outlined.Add,
                                            contentDescription = "추가",
                                            tint = c.muted,
                                            modifier = Modifier.size(20.dp)
                                        )
                                    }
                                    Spacer(Modifier.height(7.dp))
                                    Text(
                                        text = "추가",
                                        fontSize = 12.sp,
                                        color = c.muted,
                                        maxLines = 1
                                    )
                                }
                            }
                        }
                    }
                    repeat(3 - row.size) {
                        Spacer(Modifier.weight(1f))
                    }
                }
            }
        }

        Spacer(Modifier.height(24.dp))

        // Stats + Quick Links Pill Bar (matches PC CrBrowser bottom pill!)
        Surface(
            shape = RoundedCornerShape(18.dp),
            color = c.surface,
            border = BorderStroke(1.dp, c.border),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            imageVector = Icons.Outlined.Shield,
                            contentDescription = null,
                            tint = if (state.settings.adblockEnabled) c.success else c.muted,
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(Modifier.width(7.dp))
                        Text(
                            text = "누적 광고 차단 ${blockedFmt}개",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = c.text
                        )
                    }
                    Surface(
                        onClick = { onOpenSheet(BrowserSheet.SHIELD) },
                        shape = RoundedCornerShape(999.dp),
                        color = c.surfaceElevated
                    ) {
                        Text(
                            text = if (state.adblockStats.totalRules > 0) {
                                "${NumberFormat.getNumberInstance(Locale.US).format(state.adblockStats.totalRules)} 규칙"
                            } else "방패",
                            fontSize = 11.sp,
                            color = c.muted,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                        )
                    }
                }

                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    QuickPill(Icons.Outlined.BookmarkBorder, "북마크 (${state.bookmarks.size})") {
                        onOpenOverlay(BrowserOverlay.BOOKMARKS)
                    }
                    QuickPill(Icons.Outlined.History, "방문 기록") {
                        onOpenOverlay(BrowserOverlay.HISTORY)
                    }
                    QuickPill(Icons.Outlined.Download, "다운로드") {
                        onOpenOverlay(BrowserOverlay.DOWNLOADS)
                    }
                    QuickPill(Icons.Outlined.Settings, "설정") {
                        onOpenOverlay(BrowserOverlay.SETTINGS)
                    }
                }
            }
        }

        Spacer(Modifier.height(14.dp))
        Text(
            text = "바로가기 길게 눌러 삭제 · !n !yt !gh 빠른 검색 지원",
            fontSize = 11.5.sp,
            color = c.muted,
            textAlign = TextAlign.Center
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun SpeedDialCard(
    item: SpeedDialItem,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
    onLongClick: () -> Unit
) {
    val c = LocalCrColors.current
    val badgeBg = parseHexColor(item.color, c.accent)
    val initial = item.title.trim().firstOrNull()?.uppercase() ?: "W"

    Surface(
        shape = RoundedCornerShape(16.dp),
        color = c.surface,
        border = BorderStroke(1.dp, c.border),
        modifier = modifier
            .height(94.dp)
            .clip(RoundedCornerShape(16.dp))
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
            modifier = Modifier.padding(8.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(badgeBg.copy(alpha = 0.2f)),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = initial,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                    color = badgeBg
                )
            }
            Spacer(Modifier.height(7.dp))
            Text(
                text = item.title,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
                color = c.text,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun QuickPill(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit
) {
    val c = LocalCrColors.current
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(999.dp),
        color = c.surfaceElevated
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp)
        ) {
            Icon(icon, contentDescription = null, tint = c.muted, modifier = Modifier.size(15.dp))
            Spacer(Modifier.width(5.dp))
            Text(label, fontSize = 12.sp, color = c.text)
        }
    }
}
