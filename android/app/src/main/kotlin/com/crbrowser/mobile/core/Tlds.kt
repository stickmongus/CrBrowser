package com.crbrowser.mobile.core

import android.content.Context
import java.net.IDN

/**
 * Official IANA 1,441 TLD + RFC local TLD registry (synced directly with PC CrBrowser `src/tlds.rs`).
 */
object TldRegistry {
    private val DEFAULT_FALLBACK_TLDS = setOf(
        "com", "net", "org", "edu", "gov", "mil", "int", "io", "dev", "app", "ai", "co", "me",
        "kr", "jp", "cn", "uk", "de", "fr", "ca", "au", "in", "br", "ru", "tv", "gg", "xyz",
        "info", "biz", "site", "online", "store", "tech", "cloud", "page", "link", "news",
        "blog", "pro", "live", "shop", "top", "cc", "to", "ly", "so", "sh", "is", "it", "es",
        "nl", "se", "no", "fi", "dk", "ch", "at", "be", "pl", "cz", "sg", "hk", "tw", "vn",
        "xn--3e0b707e" // .한국
    )

    @Volatile
    private var ianaTlds: Set<String> = DEFAULT_FALLBACK_TLDS

    private val LOCAL_TLDS = setOf(
        "local", "localhost", "internal", "lan", "home", "arpa",
        "corp", "intranet", "private", "test", "example", "invalid"
    )

    // Non-domain file extensions that commonly appear in developer queries (e.g. `app.config.json`)
    private val NON_DOMAIN_FILE_EXTS = setOf(
        "html", "htm", "css", "js", "mjs", "cjs", "ts", "tsx", "jsx", "json", "yaml", "yml",
        "toml", "xml", "txt", "md", "rs", "kt", "kts", "java", "py", "cpp", "hpp", "c", "h",
        "go", "rb", "php", "sh", "bat", "cmd", "ps1", "exe", "dll", "so", "apk", "aab", "zip",
        "tar", "gz", "7z", "rar", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "png",
        "jpg", "jpeg", "gif", "webp", "svg", "ico", "mp3", "mp4", "mkv", "wav", "flac", "ogg",
        "mov", "avi", "ini", "cfg", "conf", "log", "env", "lock", "gradle", "properties", "sql",
        "db", "sqlite", "csv", "tsv", "wasm", "class", "jar"
    )

    fun init(context: Context) {
        runCatching {
            context.assets.open("tlds.txt").bufferedReader(Charsets.UTF_8).use { reader ->
                val loaded = HashSet<String>(2048)
                reader.forEachLine { line ->
                    val t = line.trim().lowercase()
                    if (t.isNotEmpty()) loaded.add(t)
                }
                if (loaded.size > 100) {
                    ianaTlds = loaded
                }
            }
        }
    }

    /** For JVM unit tests without Android Context */
    fun initFromSet(tlds: Set<String>) {
        if (tlds.isNotEmpty()) ianaTlds = tlds
    }

    fun isKnownTld(rawTld: String): Boolean {
        val clean = rawTld.trim().trimEnd('.').lowercase()
        if (clean.isEmpty()) return false
        if (clean in LOCAL_TLDS) return true
        val ascii = runCatching { IDN.toASCII(clean).lowercase() }.getOrDefault(clean)
        return ascii in ianaTlds || ascii in LOCAL_TLDS
    }

    fun isLikelyFileExtension(ext: String): Boolean = ext.lowercase() in NON_DOMAIN_FILE_EXTS

    fun isLocalOrPrivateHost(host: String): Boolean {
        val h = host.trim().trimEnd('.').lowercase()
        if (h.isEmpty()) return false
        if (h == "localhost" || h == "::1" || h == "[::1]" || h.endsWith(".localhost")) return true
        val lastDot = h.lastIndexOf('.')
        if (lastDot < 0) return true // single-label intranet host (e.g. `myserver`)
        val tld = h.substring(lastDot + 1)
        if (tld in LOCAL_TLDS) return true
        // IPv4 RFC1918 / loopback / link-local
        val parts = h.split('.')
        if (parts.size == 4 && parts.all { it.toIntOrNull() in 0..255 }) {
            val a = parts[0].toInt()
            val b = parts[1].toInt()
            return a == 10 || a == 127 || a == 0 ||
                (a == 192 && b == 168) ||
                (a == 172 && b in 16..31) ||
                (a == 169 && b == 254)
        }
        return false
    }
}
