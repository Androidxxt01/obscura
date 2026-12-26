package sh.obscura.android

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.Closeable
import java.util.concurrent.atomic.AtomicBoolean

data class ObscuraConfig(
    val stealth: Boolean = true,
    val proxy: String? = null,
    val userAgent: String? = null,
    val storageDir: String? = null,
)

class ObscuraException(message: String) : RuntimeException(message)

class ObscuraBrowser private constructor(
    private val handle: Long,
) : Closeable {
    private val closed = AtomicBoolean(false)

    suspend fun newPage(): ObscuraPage = withContext(Dispatchers.IO) {
        ensureOpen()
        val raw = ObscuraNative.nativeNewPage(handle)
        val json = parseEnvelope(raw)
        val pageId = json.getLong("data")
        ObscuraPage(handle, pageId)
    }

    suspend fun cookiesJson(): String = withContext(Dispatchers.IO) {
        ensureOpen()
        val raw = ObscuraNative.nativeGetCookies(handle)
        val json = parseEnvelope(raw)
        json.getJSONArray("data").toString()
    }

    override fun close() {
        if (closed.compareAndSet(false, true)) {
            ObscuraNative.nativeDestroyBrowser(handle)
        }
    }

    private fun ensureOpen() {
        if (closed.get()) throw ObscuraException("ObscuraBrowser is closed")
    }

    companion object {
        fun create(config: ObscuraConfig = ObscuraConfig()): ObscuraBrowser {
            val handle = ObscuraNative.nativeCreateBrowser(
                stealth = config.stealth,
                proxy = config.proxy,
                userAgent = config.userAgent,
                storageDir = config.storageDir,
            )
            if (handle == 0L) {
                throw ObscuraException("Failed to initialize native Obscura browser")
            }
            return ObscuraBrowser(handle)
        }

        internal fun parseEnvelope(raw: String): JSONObject {
            val json = JSONObject(raw)
            if (!json.optBoolean("ok", false)) {
                throw ObscuraException(json.optString("error", "Unknown Obscura error"))
            }
            return json
        }
    }
}

class ObscuraPage internal constructor(
    private val browserHandle: Long,
    private val pageId: Long,
) : Closeable {
    private val closed = AtomicBoolean(false)

    suspend fun goto(url: String): String = withContext(Dispatchers.IO) {
        ensureOpen()
        val json = ObscuraBrowser.parseEnvelope(
            ObscuraNative.nativeGoto(browserHandle, pageId, url),
        )
        json.getString("data")
    }

    suspend fun evaluate(script: String): Any? = withContext(Dispatchers.IO) {
        ensureOpen()
        val json = ObscuraBrowser.parseEnvelope(
            ObscuraNative.nativeEvaluate(browserHandle, pageId, script),
        )
        if (json.isNull("data")) null else json.get("data")
    }

    suspend fun settle(maxMs: Long = 1000L) = withContext(Dispatchers.IO) {
        ensureOpen()
        ObscuraBrowser.parseEnvelope(
            ObscuraNative.nativeSettle(browserHandle, pageId, maxMs),
        )
    }

    suspend fun content(): String = withContext(Dispatchers.IO) {
        ensureOpen()
        val json = ObscuraBrowser.parseEnvelope(
            ObscuraNative.nativeGetContent(browserHandle, pageId),
        )
        json.getString("data")
    }

    suspend fun url(): String = withContext(Dispatchers.IO) {
        ensureOpen()
        val json = ObscuraBrowser.parseEnvelope(
            ObscuraNative.nativeGetUrl(browserHandle, pageId),
        )
        json.getString("data")
    }

    override fun close() {
        if (closed.compareAndSet(false, true)) {
            ObscuraNative.nativeClosePage(browserHandle, pageId)
        }
    }

    private fun ensureOpen() {
        if (closed.get()) throw ObscuraException("ObscuraPage is closed")
    }
}
