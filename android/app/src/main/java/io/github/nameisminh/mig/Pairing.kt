package io.github.nameisminh.mig

import android.content.Context
import android.net.Uri

/**
 * The computer this phone is paired with: the address in the island's QR code. Two kinds:
 *  - Wi-Fi only: `http://<ip>:<port>/?k=<key>`
 *  - with the relay on: `https://<relay>/r/<room>/?k=<key>&l=<ip>:<port>`. That works from any
 *    network; the app still tries the Wi-Fi address first (faster), then the relay.
 * The island keeps its key across restarts, so one scan is enough until someone presses
 * "New code" there.
 *
 * A "base" below is one way in: a Wi-Fi address or the relay address (both `…/?k=<key>`).
 */
object Pairing {
    private val LAN = Regex("""^http://([0-9A-Za-z.\-\[\]:]+)/\?k=([0-9a-f]{24})$""")
    private val NET = Regex("""^(https?://[0-9A-Za-z.\-:]+/r/[0-9a-f]{24})/\?k=([0-9a-f]{24})(?:&l=([0-9A-Za-z.\-\[\]:]+))?$""")

    /** The scanned / typed text if it is a mig address, else null. */
    fun parse(text: String): String? = text.trim().takeIf { LAN.matches(it) || NET.matches(it) }

    fun url(ctx: Context): String? =
        prefs(ctx).getString("url", null)?.let(::parse)

    fun save(ctx: Context, url: String) = prefs(ctx).edit().apply {
        // another computer: forget the name shown on the home screen (Home asks for the new one)
        if (url(ctx)?.let(::key) != key(url)) remove("pc_name")
        putString("url", url)
    }.apply()

    /** The key in a mig address. */
    fun key(url: String): String? = (LAN.matchEntire(url) ?: NET.matchEntire(url))?.groupValues?.get(2)

    /** The Wi-Fi way in, if the address has one. */
    fun lan(url: String): String? {
        if (LAN.matches(url)) return url
        val m = NET.matchEntire(url) ?: return null
        val host = m.groupValues[3].ifEmpty { return null }
        return "http://$host/?k=${m.groupValues[2]}"
    }

    /** The relay way in, if the island had it on. */
    fun relay(url: String): String? = NET.matchEntire(url)?.let { "${it.groupValues[1]}/?k=${it.groupValues[2]}" }

    fun isRelay(base: String): Boolean = NET.matches(base)

    /** The saved address with the computer's new Wi-Fi address ("192.168.1.7:8765"). */
    fun at(url: String, host: String): String? {
        NET.matchEntire(url)?.let { return "${it.groupValues[1]}/?k=${it.groupValues[2]}&l=$host" }
        return key(url)?.let { "http://$host/?k=$it" }
    }

    /** What to remember after `base` worked: a new Wi-Fi address goes in, the rest stays. */
    fun merge(saved: String, base: String): String =
        if (LAN.matches(base)) at(saved, host(base)) ?: saved else saved

    /** For the screen: "192.168.1.5:8765", or the relay's host name. */
    fun host(url: String): String {
        LAN.matchEntire(url)?.let { return it.groupValues[1] }
        val m = NET.matchEntire(url) ?: return url
        return m.groupValues[3].ifEmpty { Uri.parse(m.groupValues[1]).host ?: url }
    }

    /** The same computer and key, another path: endpoint(base, "/up") = "…/up?k=…". */
    fun endpoint(base: String, path: String): String {
        LAN.matchEntire(base)?.let { return "http://${it.groupValues[1]}$path?k=${it.groupValues[2]}" }
        val m = NET.matchEntire(base) ?: error("not a mig address")
        return "${m.groupValues[1]}$path?k=${m.groupValues[2]}"
    }

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("mig", Context.MODE_PRIVATE)
}
