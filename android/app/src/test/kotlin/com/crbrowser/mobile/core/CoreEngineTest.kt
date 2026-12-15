package com.crbrowser.mobile.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreEngineTest {

    @Test
    fun domainRecognitionRejectsFalsePositivesAndAcceptsRealDomains() {
        assertTrue(OmniboxResolver.looksLikeUrl("naver.com"))
        assertTrue(OmniboxResolver.looksLikeUrl("naver.com."))
        assertTrue(OmniboxResolver.looksLikeUrl("https://github.com/stickmongus/CrBrowser"))
        assertTrue(OmniboxResolver.looksLikeUrl("localhost:3000"))
        assertTrue(OmniboxResolver.looksLikeUrl("[::1]:3000"))
        assertTrue(OmniboxResolver.looksLikeUrl("myserver:8080"))
        assertTrue(OmniboxResolver.looksLikeUrl("printer.local"))
        assertTrue(OmniboxResolver.looksLikeUrl("예시.한국"))

        assertFalse(OmniboxResolver.looksLikeUrl("react/index.html"))
        assertFalse(OmniboxResolver.looksLikeUrl("React.useState"))
        assertFalse(OmniboxResolver.looksLikeUrl("app.config.json"))
        assertFalse(OmniboxResolver.looksLikeUrl("user@gmail.com"))
        assertFalse(OmniboxResolver.looksLikeUrl("hello world"))
    }

    @Test
    fun mathEvaluatorAndBangsWork() {
        assertEquals("14", OmniboxResolver.evalMathExpression("2 + 3 * 4"))
        assertEquals("20", OmniboxResolver.evalMathExpression("(2 + 3) * 4"))
        assertEquals("1024", OmniboxResolver.evalMathExpression("2^10"))
        assertNull(OmniboxResolver.evalMathExpression("1 / 0"))
        assertNull(OmniboxResolver.evalMathExpression("2026"))

        val naver = OmniboxResolver.resolveBangSearch("!n 날씨")
        assertTrue(naver?.url?.startsWith("https://search.naver.com/") == true)
        val yt = OmniboxResolver.resolveBangSearch("!yt lofi")
        assertTrue(yt?.url?.startsWith("https://www.youtube.com/results") == true)
    }

    @Test
    fun clearUrlsStripsTrackersWithoutBreakingNormalParams() {
        val cleaned = ClearUrls.clean("https://example.com/post?id=42&utm_source=x&fbclid=abc123#top")
        assertEquals("https://example.com/post?id=42#top", cleaned)
        val unchanged = ClearUrls.clean("https://example.com/search?q=kotlin&page=2")
        assertEquals("https://example.com/search?q=kotlin&page=2", unchanged)
    }

    @Test
    fun adblockBlocksKnownTrackersAndAllowsMainFrameAndYoutubeVideo() {
        assertEquals(
            BlockAction.BLOCK,
            AdblockEngine.shouldBlockRequest("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js", "example.com", false)
        )
        assertEquals(
            BlockAction.ALLOW,
            AdblockEngine.shouldBlockRequest("https://pagead2.googlesyndication.com/", "example.com", true)
        )
        assertEquals(
            BlockAction.SILENT_AUDIO,
            AdblockEngine.shouldBlockRequest("https://adstudio-assets.scdn.co/ad/123.mp4", "open.spotify.com", false)
        )
        assertEquals(
            BlockAction.ALLOW,
            AdblockEngine.shouldBlockRequest("https://rr1---sn.googlevideo.com/videoplayback?id=1", "m.youtube.com", false)
        )
    }
}
