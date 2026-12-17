package io.github.nameisminh.mig

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.SystemClock
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.HttpURLConnection
import java.net.Inet4Address
import java.net.InetAddress
import java.net.SocketTimeoutException
import java.net.URL
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

/**
 * Finds the paired computer again when the Wi-Fi gave it a new address (the way LocalSend finds
 * devices): a UDP "mig?" to the island's multicast group and the broadcast address, answered with
 * "mig!<port>"; if nothing answers (some routers drop those), every address of this /24 is tried
 * on the remote's ports. A computer counts only when it accepts our key (/ping).
 */
object Discover {
    private const val GROUP = "239.255.77.73"
    private const val PORT = 8765
    private val PORTS = 8765..8768

    /**
     * Blocking. A way in that answers (see Pairing): the saved Wi-Fi address, the computer's new
     * one (UDP), the relay (any network), and last the slow sweep of the Wi-Fi. Null if none.
     * Save `Pairing.merge(saved, result)` after.
     */
    fun localNetwork(ctx: Context): Boolean = runCatching {
        val cm = ctx.getSystemService(ConnectivityManager::class.java) ?: return false
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
    }.getOrDefault(false)

    /** File transfers only need HTTP. Cellular goes straight to the paired relay. */
    fun fileRoute(ctx: Context, saved: String, cancelled: () -> Boolean): String? {
        if (cancelled()) return null
        return if (localNetwork(ctx)) find(ctx, saved, cancelled = cancelled) else Pairing.relay(saved)
    }

    fun findLan(ctx: Context, saved: String, checkSaved: Boolean = true, cancelled: () -> Boolean): String? {
        val key = Pairing.key(saved) ?: return null
        val lan = Pairing.lan(saved) ?: return null
        if (cancelled() || !localNetwork(ctx)) return null
        if (checkSaved && ping(Pairing.host(lan), key, 1500)) return lan
        if (cancelled()) return null
        return udp(ctx).firstOrNull { !cancelled() && ping(it, key, 1500) }?.let { Pairing.at(lan, it) }
    }

    fun find(ctx: Context, saved: String, checkSaved: Boolean = true, cancelled: () -> Boolean = { false }): String? {
        val key = Pairing.key(saved) ?: return null
        val lan = Pairing.lan(saved)
        findLan(ctx, saved, checkSaved, cancelled)?.let { return it }
        // the relay: a computer on a weak network may answer slowly, or be reconnecting its line
        // to the relay (it notices a dead one within ~25 s), so wait longer and try again
        Pairing.relay(saved)?.let { base ->
            // A fast 503 should not exhaust all retries before the PC reconnects.
            val until = SystemClock.elapsedRealtime() + 65_000
            var delay = 1000L
            while (!cancelled()) {
                val left = until - SystemClock.elapsedRealtime()
                if (left < 1000) break
                if (reachable(base, (left / 2).coerceAtMost(12_000).toInt())) return base
                if (cancelled()) return null
                Thread.sleep(delay.coerceAtMost((until - SystemClock.elapsedRealtime()).coerceAtLeast(0)))
                delay = (delay * 2).coerceAtMost(5000)
            }
        }
        if (lan == null || cancelled() || !localNetwork(ctx)) return null
        return scan(ctx, key)?.let { Pairing.at(lan, it) }
    }

    fun ping(host: String, key: String, timeout: Int): Boolean = get("http://$host/ping?k=$key", timeout)

    /** The relay passes /ping down to the computer: 200 only while it is online. */
    fun reachable(base: String, timeout: Int): Boolean = relayStatus(base, timeout) == 200

    fun relayStatus(base: String, timeout: Int): Int = probe(Pairing.endpoint(base, "/ping"), timeout)

    private fun get(url: String, timeout: Int): Boolean = probe(url, timeout) == 200

    private fun probe(url: String, timeout: Int): Int = runCatching {
        val c = URL(url).openConnection() as HttpURLConnection
        c.connectTimeout = timeout
        c.readTimeout = timeout
        c.instanceFollowRedirects = false
        c.useCaches = false
        try {
            val status = c.responseCode
            if (status != 200) status else if (c.inputStream.use { stream ->
                "mig".all { stream.read() == it.code } && stream.read() == -1
            }) 200 else 0
        } finally { c.disconnect() }
    }.getOrDefault(0)

    /** "ip:port" of every island that answered within ~1.5 s. */
    private fun udp(ctx: Context): List<String> {
        val found = LinkedHashSet<String>()
        runCatching {
            DatagramSocket().use { s ->
                s.broadcast = true
                s.soTimeout = 400
                val msg = "mig?".toByteArray()
                val targets = listOfNotNull(GROUP, "255.255.255.255", subnetBroadcast(ctx))
                repeat(2) {
                    for (t in targets) runCatching { s.send(DatagramPacket(msg, msg.size, InetAddress.getByName(t), PORT)) }
                    val until = System.currentTimeMillis() + 450
                    val buf = ByteArray(64)
                    while (System.currentTimeMillis() < until) {
                        val p = DatagramPacket(buf, buf.size)
                        try { s.receive(p) } catch (e: SocketTimeoutException) { continue }
                        val text = String(p.data, 0, p.length)
                        val port = text.removePrefix("mig!").toIntOrNull()
                        if (text.startsWith("mig!") && port != null) found += "${p.address.hostAddress}:$port"
                    }
                    if (found.isNotEmpty()) return found.toList()
                }
            }
        }
        return found.toList()
    }

    /** Try every address of the phone's /24 network, the remote's first port first. */
    private fun scan(ctx: Context, key: String): String? {
        val me = myIp(ctx) ?: return null
        val prefix = me.substringBeforeLast('.')
        val pool = Executors.newFixedThreadPool(128)
        val hit = AtomicReference<String?>(null)
        try {
            for (port in PORTS) {
                for (i in 1..254) {
                    val host = "$prefix.$i:$port"
                    pool.execute { if (hit.get() == null && ping(host, key, 450)) hit.compareAndSet(null, host) }
                }
            }
            pool.shutdown()
            // stop early once found
            val until = System.currentTimeMillis() + 10_000
            while (!pool.awaitTermination(100, TimeUnit.MILLISECONDS)) {
                if (hit.get() != null || System.currentTimeMillis() > until) break
            }
        } finally {
            pool.shutdownNow()
        }
        return hit.get()
    }

    private fun link(ctx: Context) = (ctx.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager)
        .let { cm -> cm.activeNetwork?.let(cm::getLinkProperties) }

    private fun myIp(ctx: Context): String? = runCatching {
        link(ctx)?.linkAddresses?.map { it.address }?.firstOrNull { it is Inet4Address && !it.isLoopbackAddress }?.hostAddress
    }.getOrNull()

    private fun subnetBroadcast(ctx: Context): String? = runCatching {
        val la = link(ctx)?.linkAddresses?.firstOrNull { it.address is Inet4Address } ?: return null
        val ip = la.address.address.fold(0L) { acc, b -> (acc shl 8) or (b.toLong() and 0xFF) }
        val mask = if (la.prefixLength == 0) 0L else (0xFFFFFFFFL shl (32 - la.prefixLength)) and 0xFFFFFFFFL
        val b = (ip and mask) or (mask.inv() and 0xFFFFFFFFL)
        "${(b shr 24) and 255}.${(b shr 16) and 255}.${(b shr 8) and 255}.${b and 255}"
    }.getOrNull()
}
