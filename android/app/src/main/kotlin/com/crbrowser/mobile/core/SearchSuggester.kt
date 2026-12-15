package com.crbrowser.mobile.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import java.net.HttpURLConnection
import java.net.URL

/**
 * Live remote search suggestions (Google / Naver) for Omnibox & New Tab search.
 */
object SearchSuggester {
    private val json = Json { ignoreUnknownKeys = true }

    suspend fun fetchSuggestions(query: String, engine: String): List<String> = withContext(Dispatchers.IO) {
        val q = query.trim()
        if (q.length < 2) return@withContext emptyList()
        val enc = OmniboxResolver.urlEncode(q)
        val url = when (engine.lowercase()) {
            "naver" -> "https://ac.search.naver.com/nx/ac?q=$enc&con=1&frm=nv&ans=2&r_format=json&r_enc=UTF-8&r_unicode=0&t_koreng=1&run=2&rev=4&q_enc=UTF-8&st=100"
            else -> "https://suggestqueries.google.com/complete/search?client=firefox&hl=ko&q=$enc"
        }
        runCatching {
            val conn = (URL(url).openConnection() as HttpURLConnection).apply {
                connectTimeout = 2500
                readTimeout = 2500
                setRequestProperty("User-Agent", "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 Chrome/134.0.0.0 Mobile Safari/537.36")
            }
            try {
                if (conn.responseCode !in 200..299) return@withContext emptyList()
                val body = conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
                if (engine.lowercase() == "naver") parseNaverSuggestions(body)
                else parseOpenSearchSuggestions(body)
            } finally {
                conn.disconnect()
            }
        }.getOrDefault(emptyList())
    }

    private fun parseOpenSearchSuggestions(body: String): List<String> {
        val root = json.parseToJsonElement(body).jsonArray
        if (root.size < 2) return emptyList()
        val arr = root[1] as? JsonArray ?: return emptyList()
        return arr.mapNotNull { (it as? JsonPrimitive)?.content }.take(6)
    }

    private fun parseNaverSuggestions(body: String): List<String> {
        val obj = json.parseToJsonElement(body)
        val items = (obj as? kotlinx.serialization.json.JsonObject)?.get("items") as? JsonArray ?: return emptyList()
        val out = ArrayList<String>(6)
        for (group in items) {
            val gArr = group as? JsonArray ?: continue
            for (entry in gArr) {
                val eArr = entry as? JsonArray ?: continue
                val text = eArr.firstOrNull()?.jsonPrimitive?.content ?: continue
                if (text.isNotBlank() && text !in out) out.add(text)
                if (out.size >= 6) return out
            }
        }
        return out
    }
}
