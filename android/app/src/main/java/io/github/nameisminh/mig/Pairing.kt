package io.github.nameisminh.mig

import android.content.Context

/**
 * The computer this phone is paired with: the address in the island's QR code,
 * `http://<ip>:<port>/?k=<key>`. The island keeps its key across restarts, so one scan is enough
 * until someone presses "New code" there (or the computer gets a new address on the Wi-Fi).
 */
object Pairing {
    private val RE = Regex("""^http://([0-9A-Za-z.\-\[\]:]+)/\?k=([0-9a-f]{24})$""")

    /** The scanned / typed text if it is a mig address, else null. */
    fun parse(text: String): String? = RE.matchEntire(text.trim())?.value

    fun url(ctx: Context): String? =
        prefs(ctx).getString("url", null)?.let(::parse)

    fun save(ctx: Context, url: String) = prefs(ctx).edit().putString("url", url).apply()

    /** The key in a mig address. */
    fun key(url: String): String? = RE.matchEntire(url)?.groupValues?.get(2)

    /** The same key at another address (the computer got a new IP): "http://<host>/?k=…". */
    fun at(url: String, host: String): String? = key(url)?.let { "http://$host/?k=$it" }

    /** "192.168.1.5:8765" */
    fun host(url: String): String = RE.matchEntire(url)?.groupValues?.get(1) ?: url

    /** The same computer and key, another path: endpoint(url, "/up") = "http://…/up?k=…". */
    fun endpoint(url: String, path: String): String {
        val m = RE.matchEntire(url) ?: error("not a mig address")
        return "http://${m.groupValues[1]}$path?k=${m.groupValues[2]}"
    }

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("mig", Context.MODE_PRIVATE)
}
