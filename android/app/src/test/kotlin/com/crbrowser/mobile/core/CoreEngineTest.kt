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

    @Test
    fun youtubePlaybackEssentialAllowsOnYoutubeButBlocksOnOtherSites() {
        val ytDoubleClick = "https://googleads.g.doubleclick.net/pagead/viewthroughconversion/"
        assertEquals(
            BlockAction.ALLOW,
            AdblockEngine.shouldBlockRequest(ytDoubleClick, "m.youtube.com", false)
        )
        assertEquals(
            BlockAction.ALLOW,
            AdblockEngine.shouldBlockRequest(ytDoubleClick, "www.youtube.com", false)
        )
        assertEquals(
            BlockAction.BLOCK,
            AdblockEngine.shouldBlockRequest(ytDoubleClick, "namu.wiki", false)
        )
        val ytCosmetic = AdblockEngine.cosmeticCssForHost("m.youtube.com")
        assertFalse(ytCosmetic.contains(".adsbox"))
        assertFalse(ytCosmetic.contains("ins.adsbygoogle"))
    }

    @Test
    fun appUpdaterParsesSemverValidatesGithubUrlsAndPicksApkAsset() {
        assertEquals(Triple(2, 12, 0), AppUpdater.parseSemver("v2.12.0"))
        assertEquals(Triple(1, 0, 0), AppUpdater.parseSemver("1.0.0"))
        assertTrue(AppUpdater.isNewer("v2.12.0", "1.0.0"))
        assertTrue(AppUpdater.isNewer("2.12.1", "2.12.0"))
        assertFalse(AppUpdater.isNewer("2.12.0", "2.12.0"))
        assertFalse(AppUpdater.isNewer("2.11.6", "2.12.0"))

        assertTrue(AppUpdater.isAllowedGithubUrl("https://github.com/stickmongus/CrBrowser/releases/download/v2.12.0/CrBrowser_mobile_2.12.0.apk"))
        assertTrue(AppUpdater.isAllowedGithubUrl("https://objects.githubusercontent.com/github-production-release-asset/123"))
        assertFalse(AppUpdater.isAllowedGithubUrl("http://github.com/stickmongus/CrBrowser/releases/latest"))
        assertFalse(AppUpdater.isAllowedGithubUrl("https://evil.example/github.com/test.apk"))

        val dualAssetJson = """
            {
              "tag_name": "v2.12.0",
              "draft": false,
              "prerelease": false,
              "html_url": "https://github.com/stickmongus/CrBrowser/releases/tag/v2.12.0",
              "body": "Unified Windows and Android release",
              "assets": [
                {
                  "name": "CrBrowser_setup2.12.0.exe",
                  "browser_download_url": "https://github.com/stickmongus/CrBrowser/releases/download/v2.12.0/CrBrowser_setup2.12.0.exe"
                },
                {
                  "name": "CrBrowser_mobile_2.12.0.apk",
                  "browser_download_url": "https://github.com/stickmongus/CrBrowser/releases/download/v2.12.0/CrBrowser_mobile_2.12.0.apk"
                }
              ]
            }
        """.trimIndent()

        val update = AppUpdater.parseReleaseJson(dualAssetJson, "1.0.0")
        assertEquals("2.12.0", update?.latestVersion)
        assertEquals(
            "https://github.com/stickmongus/CrBrowser/releases/download/v2.12.0/CrBrowser_mobile_2.12.0.apk",
            update?.apkDownloadUrl
        )
        assertNull(AppUpdater.parseReleaseJson(dualAssetJson, "2.12.0"))

        val exeOnlyJson = """
            {
              "tag_name": "v2.12.0",
              "draft": false,
              "prerelease": false,
              "assets": [
                {
                  "name": "CrBrowser_setup2.12.0.exe",
                  "browser_download_url": "https://github.com/stickmongus/CrBrowser/releases/download/v2.12.0/CrBrowser_setup2.12.0.exe"
                }
              ]
            }
        """.trimIndent()
        assertNull(AppUpdater.parseReleaseJson(exeOnlyJson, "1.0.0"))
    }
}
