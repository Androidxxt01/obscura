package sh.obscura.android

internal object ObscuraNative {
    init {
        System.loadLibrary("obscura_android")
    }

    external fun nativeCreateBrowser(
        stealth: Boolean,
        proxy: String?,
        userAgent: String?,
        storageDir: String?,
    ): Long

    external fun nativeDestroyBrowser(handle: Long)

    external fun nativeNewPage(handle: Long): String

    external fun nativeClosePage(handle: Long, pageId: Long): String

    external fun nativeGoto(handle: Long, pageId: Long, url: String): String

    external fun nativeEvaluate(handle: Long, pageId: Long, script: String): String

    external fun nativeSettle(handle: Long, pageId: Long, maxMs: Long): String

    external fun nativeGetContent(handle: Long, pageId: Long): String

    external fun nativeGetUrl(handle: Long, pageId: Long): String

    external fun nativeGetCookies(handle: Long): String
}
