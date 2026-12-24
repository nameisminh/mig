package io.github.nameisminh.mig

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File
import java.io.IOException
import java.io.InterruptedIOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.util.concurrent.atomic.AtomicBoolean
import org.json.JSONObject

/** Sends one shared file to the computer (POST /up, raw body); it lands in Downloads\mig. */
object Upload {
    const val MAX = 4L shl 30

    class TooBig : IOException("too large")
    class Declined : IOException("declined")
    class RouteError(val code: Int) : IOException("HTTP $code")

    /**
     * Ask the computer first (like LocalSend): the island shows Accept / Decline and this waits
     * for it (up to a minute). Returns the token for the uploads; throws [Declined] on a no.
     */
    fun ask(base: String, first: String, count: Int, total: Long): String {
        val url = Pairing.endpoint(base, "/ask") + "&c=$count&s=$total&n=" + URLEncoder.encode(first, "UTF-8")
        val c = URL(url).openConnection() as HttpURLConnection
        try {
            c.connectTimeout = if (Pairing.isRelay(base)) 15_000 else 5000
            c.readTimeout = 75_000
            return when (c.responseCode) {
                200 -> JSONObject(c.inputStream.bufferedReader().readText()).getString("t")
                409 -> throw Declined()
                else -> throw RouteError(c.responseCode)
            }
        } finally {
            c.disconnect()
        }
    }

    data class ShelfFile(val id: Long, val name: String, val size: Long)

    fun listFiles(base: String): List<ShelfFile> {
        val c = URL(Pairing.endpoint(base, "/files")).openConnection() as HttpURLConnection
        c.connectTimeout = 10_000
        c.readTimeout = 15_000
        c.useCaches = false
        c.instanceFollowRedirects = false
        try {
            if (c.responseCode != 200) throw RouteError(c.responseCode)
            val data = org.json.JSONArray(c.inputStream.bufferedReader().use { it.readText() })
            return (0 until data.length()).map { index ->
                val row = data.getJSONObject(index)
                ShelfFile(row.getLong("id"), row.getString("name"), row.getLong("size"))
            }
        } finally {
            c.disconnect()
        }
    }

    /** Text or a link shared to mig: it goes on the computer's clipboard. */
    fun text(base: String, text: String) {
        val body = text.toByteArray(Charsets.UTF_8)
        val c = URL(Pairing.endpoint(base, "/text")).openConnection() as HttpURLConnection
        try {
            c.connectTimeout = if (Pairing.isRelay(base)) 15_000 else 5000
            c.readTimeout = 15_000
            c.doOutput = true
            c.requestMethod = "POST"
            c.setRequestProperty("Content-Type", "text/plain; charset=utf-8")
            c.setFixedLengthStreamingMode(body.size)
            c.outputStream.use { it.write(body) }
            if (c.responseCode != 200) throw IOException("HTTP ${c.responseCode}")
        } finally {
            c.disconnect()
        }
    }

    /** Name and size as the sharing app reports them (size -1 if it does not say). */
    fun describe(ctx: Context, uri: Uri): Pair<String, Long> {
        var name = uri.lastPathSegment?.substringAfterLast('/') ?: "file"
        var size = -1L
        if (uri.scheme == "file") {
            uri.path?.let { size = File(it).length() }
        } else {
            runCatching {
                ctx.contentResolver.query(
                    uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null
                )?.use { c ->
                    if (c.moveToFirst()) {
                        c.getString(0)?.takeIf { it.isNotBlank() }?.let { name = it }
                        if (!c.isNull(1)) size = c.getLong(1)
                    }
                }
            }
        }
        return name to size
    }

    /**
     * Blocking: call off the main thread. [progress] gets (bytes sent, total).
     * Throws on failure; [cancel] stops it between chunks.
     */
    fun send(
        ctx: Context, base: String, uri: Uri, token: String, cancel: AtomicBoolean,
        progress: (Long, Long) -> Unit,
    ) {
        val cr = ctx.contentResolver
        val (name, said) = describe(ctx, uri)
        // the open file knows best: some apps report an old size, and the file came out cut short
        val reported = runCatching { cr.openAssetFileDescriptor(uri, "r")?.use { it.length } }.getOrNull()
            ?.takeIf { it >= 0 } ?: said
        // the server needs the length up front; if the app does not say it, copy the file first
        var tmp: File? = null
        val size = if (reported >= 0) reported else {
            tmp = File.createTempFile("up", null, ctx.cacheDir)
            (cr.openInputStream(uri) ?: throw IOException("cannot open")).use { i ->
                tmp.outputStream().use { o -> i.copyTo(o) }
            }
            tmp.length()
        }
        try {
            if (size > MAX) throw TooBig()
            pieces(cr, uri, tmp, base, name, size, token, cancel, progress)
        } finally {
            tmp?.delete()
        }
    }

    /**
     * The file in pieces (1 MB through the relay, 16 MB on the Wi-Fi): a piece lost on a weak
     * line is sent again from where the computer says it got to, so a big file never starts over.
     */
    private fun pieces(
        cr: android.content.ContentResolver, uri: Uri, tmp: File?, base: String, name: String, size: Long,
        token: String, cancel: AtomicBoolean, progress: (Long, Long) -> Unit,
    ) {
        val id = (1..24).map { "0123456789abcdef"[java.security.SecureRandom().nextInt(16)] }.joinToString("")
        val piece = if (Pairing.isRelay(base)) 1L shl 20 else 16L shl 20
        val q = Pairing.endpoint(base, "/up") + "&t=$token&u=$id&z=$size&n=" + URLEncoder.encode(name, "UTF-8")
        val open = { tmp?.inputStream() ?: cr.openInputStream(uri) ?: throw IOException("cannot open") }
        var input = open()
        var pos = 0L
        var off = 0L
        var tries = 0
        try {
            while (true) {
                if (cancel.get()) throw InterruptedIOException("cancelled")
                // the stream only goes forward: reopen to go back
                if (off < pos) {
                    input.close()
                    input = open()
                    pos = 0
                }
                while (pos < off) {
                    val k = input.skip(off - pos)
                    if (k <= 0) throw IOException("cannot seek")
                    pos += k
                }
                val len = minOf(piece, size - off)
                val start = off
                val (code, body) = try {
                    post("$q&o=$off", input, len, cancel) { d -> pos = start + d; progress(start + d, size) }
                } catch (e: InterruptedIOException) {
                    if (cancel.get()) throw e
                    -1 to null
                } catch (e: IOException) {
                    -1 to null
                }
                when {
                    code == 200 && body != null -> {
                        if (body.optBoolean("ok")) return
                        off = body.optLong("o", off)
                        tries = 0
                    }
                    code == 413 -> throw TooBig()
                    code == 401 || code == 403 -> throw IOException("HTTP $code")
                    code == 409 && body != null -> off = body.optLong("o", 0)
                    else -> {
                        // the line dropped: wait a little longer each time, then ask how far it got
                        if (++tries > 12) throw IOException("gave up")
                        Thread.sleep(minOf(1000L shl tries, 15_000L))
                        runCatching {
                            val c = URL(Pairing.endpoint(base, "/up") + "&u=$id").openConnection() as HttpURLConnection
                            c.connectTimeout = 8000
                            c.readTimeout = 15_000
                            try { off = JSONObject(c.inputStream.bufferedReader().readText()).optLong("o", off) } finally { c.disconnect() }
                        }
                    }
                }
            }
        } finally {
            input.close()
        }
    }

    /** One piece: `len` bytes of `input`. The status and the computer's JSON answer. */
    private fun post(
        url: String, input: java.io.InputStream, len: Long, cancel: AtomicBoolean, sent: (Long) -> Unit,
    ): Pair<Int, JSONObject?> {
        val c = URL(url).openConnection() as HttpURLConnection
        try {
            c.connectTimeout = 10_000
            c.readTimeout = 60_000
            c.doOutput = true
            c.requestMethod = "POST"
            c.setRequestProperty("Content-Type", "application/octet-stream")
            c.setFixedLengthStreamingMode(len)
            c.outputStream.use { o ->
                val buf = ByteArray(64 * 1024)
                var done = 0L
                while (done < len) {
                    if (cancel.get()) throw InterruptedIOException("cancelled")
                    val n = input.read(buf, 0, minOf(buf.size.toLong(), len - done).toInt())
                    if (n < 0) throw IOException("file ended early")
                    o.write(buf, 0, n)
                    done += n
                    sent(done)
                }
            }
            val code = c.responseCode
            val text = runCatching { (if (code < 400) c.inputStream else c.errorStream)?.bufferedReader()?.readText() }.getOrNull()
            return code to text?.let { runCatching { JSONObject(it) }.getOrNull() }
        } finally {
            c.disconnect()
        }
    }
}
