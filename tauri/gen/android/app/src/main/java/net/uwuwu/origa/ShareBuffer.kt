package net.uwuwu.origa

// In-memory buffer for pending shares: Kotlin writes, the Rust
// `get_pending_share` command drains it over JNI. Take-once semantics —
// a newer share overwrites an unconsumed older one.
object ShareBuffer {
    private var pendingJson: String? = null

    @Synchronized
    fun setPending(text: String) {
        pendingJson = buildString {
            append("{\"kind\":\"text\",\"text\":")
            append(jsonEscape(text))
            append("}")
        }
    }

    @Synchronized
    fun setPending(fileName: String, mime: String, cachePath: String) {
        pendingJson = buildString {
            append("{\"kind\":\"file\",\"fileName\":")
            append(jsonEscape(fileName))
            append(",\"mime\":")
            append(jsonEscape(mime))
            append(",\"cachePath\":")
            append(jsonEscape(cachePath))
            append("}")
        }
    }

    @Synchronized
    fun setError(message: String) {
        pendingJson = buildString {
            append("{\"kind\":\"error\",\"message\":")
            append(jsonEscape(message))
            append("}")
        }
    }

    /// Drains and clears the pending share (null when empty).
    @JvmStatic
    fun takePending(): String? = pendingJson.also { pendingJson = null }

    private fun jsonEscape(value: String): String {
        val sb = StringBuilder("\"")
        for (ch in value) {
            when (ch) {
                '"' -> sb.append("\\\"")
                '\\' -> sb.append("\\\\")
                '\n' -> sb.append("\\n")
                '\r' -> sb.append("\\r")
                '\t' -> sb.append("\\t")
                else -> if (ch < ' ') sb.append("\\u%04x".format(ch.code)) else sb.append(ch)
            }
        }
        sb.append("\"")
        return sb.toString()
    }
}
