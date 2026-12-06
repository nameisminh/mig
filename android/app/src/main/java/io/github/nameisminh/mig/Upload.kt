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

    /**
     * Ask the computer first (like LocalSend): the island shows Accept / Decline and this waits
     * for it (up to a minute). Returns the token for the uploads; throws [Declined] on a no.
     */
    fun ask(base: String, first: String, count: Int, total: Long): String {
        val url = Pairing.endpoint(base, "/ask") + "&c=$count&s=$total&n=" + URLEncoder.encode(first, "UTF-8")
        val c = URL(url).openConnection() as HttpURLConnection
        try {
            c.connectTimeout = 5000
            c.readTimeout = 75_000
            return when (c.responseCode) {
                200 -> JSONObject(c.inputStream.bufferedReader().readText()).getString("t")
                409 -> throw Declined()
                else -> throw IOException("HTTP ${c.responseCode}")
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
            c.connectTimeout = 5000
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
        val (name, reported) = describe(ctx, uri)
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
            val url = Pairing.endpoint(base, "/up") + "&t=$token&n=" + URLEncoder.encode(name, "UTF-8")
            val c = URL(url).openConnection() as HttpURLConnection
            try {
                c.connectTimeout = 5000
                c.readTimeout = 60_000
                c.doOutput = true
                c.requestMethod = "POST"
                c.setRequestProperty("Content-Type", "application/octet-stream")
                c.setFixedLengthStreamingMode(size)
                val input = tmp?.inputStream() ?: cr.openInputStream(uri) ?: throw IOException("cannot open")
                input.use { i ->
                    c.outputStream.use { o ->
                        val buf = ByteArray(64 * 1024)
                        var sent = 0L
                        while (true) {
                            if (cancel.get()) throw InterruptedIOException("cancelled")
                            val n = i.read(buf)
                            if (n < 0) break
                            o.write(buf, 0, n)
                            sent += n
                            progress(sent, size)
                        }
                    }
                }
                when (c.responseCode) {
                    200 -> {}
                    413 -> throw TooBig()
                    else -> throw IOException("HTTP ${c.responseCode}")
                }
            } finally {
                c.disconnect()
            }
        } finally {
            tmp?.delete()
        }
    }
}
