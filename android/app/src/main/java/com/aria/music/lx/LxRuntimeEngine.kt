package com.aria.music.lx

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
import android.webkit.WebView
import android.webkit.WebViewClient
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONObject
import uniffi.aria_uniffi.FfiLyricData
import uniffi.aria_uniffi.FfiTrack
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong

data class LxInitResult(
    val id: String,
    val ok: Boolean,
    val error: String?,
    val platforms: List<String>,
    val updateAlertLog: String?
)

data class LxResolvedUrl(
    val url: String,
    val quality: String
)

/**
 * Headless background WebView JS sandbox running `lx-runtime.js` (`window.lx`) with zero UI overhead,
 * routing HTTP requests through Rust `AriaCore.httpProxyRequest` for full CORS/header parity.
 */
@SuppressLint("SetJavaScriptEnabled")
class LxRuntimeEngine(
    private val context: Context,
    private val httpProxyExecutor: suspend (String) -> String
) {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val ioScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val callSeq = AtomicLong(1)
    private val pendingTasks = ConcurrentHashMap<String, CompletableDeferred<String>>()
    private val readyDeferred = CompletableDeferred<Unit>()
    private var webView: WebView? = null

    init {
        mainHandler.post {
            val wv = WebView(context.applicationContext).apply {
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = false
                settings.allowFileAccess = true
                @Suppress("DEPRECATION")
                settings.allowFileAccessFromFileURLs = true
                @Suppress("DEPRECATION")
                settings.allowUniversalAccessFromFileURLs = true
                addJavascriptInterface(JsBridge(), "AriaAndroidBridge")
                webViewClient = object : WebViewClient() {
                    override fun onPageFinished(view: WebView?, url: String?) {
                        if (!readyDeferred.isCompleted) {
                            readyDeferred.complete(Unit)
                        }
                    }
                }
                resumeTimers()
                loadUrl("file:///android_asset/lx-sandbox.html")
            }
            webView = wv
        }
    }

    private inner class JsBridge {
        @JavascriptInterface
        fun onTaskResult(callId: String, resultJson: String) {
            pendingTasks.remove(callId)?.complete(resultJson)
        }

        @JavascriptInterface
        fun httpProxyRequestAsync(callId: String, reqJson: String) {
            ioScope.launch {
                val respJson = try {
                    httpProxyExecutor(reqJson)
                } catch (e: Throwable) {
                    JSONObject().put("error", e.message ?: "HTTP proxy error").toString()
                }
                val callIdQuoted = JSONObject.quote(callId)
                val respQuoted = JSONObject.quote(respJson)
                mainHandler.post {
                    webView?.evaluateJavascript(
                        "window.__ariaAndroidHttpResolve($callIdQuoted, JSON.parse($respQuoted));",
                        null
                    )
                }
            }
        }
    }

    suspend fun awaitReady() {
        readyDeferred.await()
    }

    private suspend fun evalAsyncTask(jsInvocation: (callId: String) -> String, timeoutMs: Long = 16_000): JSONObject {
        readyDeferred.await()
        val callId = "task_${callSeq.getAndIncrement()}"
        val deferred = CompletableDeferred<String>()
        pendingTasks[callId] = deferred
        val js = jsInvocation(callId)
        mainHandler.post {
            webView?.evaluateJavascript(js, null)
        }
        return try {
            val raw = withTimeoutOrNull(timeoutMs) { deferred.await() }
            if (raw == null) {
                JSONObject().put("ok", false).put("error", "音源脚本执行超时")
            } else {
                JSONObject(raw)
            }
        } finally {
            pendingTasks.remove(callId)
        }
    }

    suspend fun loadSource(id: String, scriptText: String): LxInitResult {
        val obj = evalAsyncTask({ callId ->
            "window.AriaAndroidLx.loadSource(${JSONObject.quote(callId)}, ${JSONObject.quote(id)}, ${JSONObject.quote(scriptText)});"
        }, timeoutMs = 16_000)

        val platformsArr = obj.optJSONArray("platforms")
        val platforms = buildList {
            if (platformsArr != null) {
                for (i in 0 until platformsArr.length()) {
                    add(platformsArr.optString(i))
                }
            }
        }
        return LxInitResult(
            id = obj.optString("id", id),
            ok = obj.optBoolean("ok", false),
            error = obj.optString("error").takeIf { it.isNotEmpty() && it != "null" },
            platforms = platforms,
            updateAlertLog = obj.optString("updateAlertLog").takeIf { it.isNotEmpty() && it != "null" }
        )
    }

    suspend fun requestMusicUrl(source: String, track: FfiTrack, quality: String, sourceId: String): LxResolvedUrl? {
        val trackJson = trackToJsonString(track)
        val obj = evalAsyncTask({ callId ->
            "window.AriaAndroidLx.requestMusicUrl(${JSONObject.quote(callId)}, ${JSONObject.quote(source)}, ${JSONObject.quote(trackJson)}, ${JSONObject.quote(quality)}, ${JSONObject.quote(sourceId)});"
        }, timeoutMs = 16_000)

        if (!obj.optBoolean("ok", false)) return null
        val url = obj.optString("url")
        if (!url.startsWith("http://") && !url.startsWith("https://")) return null
        return LxResolvedUrl(url = url, quality = obj.optString("quality", quality))
    }

    suspend fun requestLyric(source: String, track: FfiTrack, sourceId: String): FfiLyricData? {
        val trackJson = trackToJsonString(track)
        val obj = evalAsyncTask({ callId ->
            "window.AriaAndroidLx.requestLyric(${JSONObject.quote(callId)}, ${JSONObject.quote(source)}, ${JSONObject.quote(trackJson)}, ${JSONObject.quote(sourceId)});"
        }, timeoutMs = 9_000)
        if (!obj.optBoolean("ok", false)) return null
        val data = obj.optJSONObject("data") ?: return null
        val lrc = data.optString("lyric", "")
        if (lrc.isBlank()) return null
        return FfiLyricData(
            lyric = lrc,
            tlyric = data.optString("tlyric").takeIf { it.isNotBlank() && it != "null" },
            rlyric = data.optString("rlyric").takeIf { it.isNotBlank() && it != "null" }
        )
    }

    fun unloadSource(id: String) {
        mainHandler.post {
            webView?.evaluateJavascript("window.AriaLxRuntime && window.AriaLxRuntime.unloadSource(${JSONObject.quote(id)});", null)
        }
    }

    fun unloadAll() {
        mainHandler.post {
            webView?.evaluateJavascript("window.AriaLxRuntime && window.AriaLxRuntime.unloadAll();", null)
        }
    }

    private fun trackToJsonString(t: FfiTrack): String {
        val extraObj = runCatching { JSONObject(t.extraJson) }.getOrElse { JSONObject() }
        val qArr = org.json.JSONArray().apply { t.qualities.forEach { put(it) } }
        return JSONObject()
            .put("id", t.id)
            .put("source", t.source)
            .put("name", t.name)
            .put("artist", t.artist)
            .put("album", t.album)
            .put("durationMs", t.durationMs.toLong())
            .put("coverUrl", t.coverUrl)
            .put("qualities", qArr)
            .put("extra", extraObj)
            .toString()
    }
}
