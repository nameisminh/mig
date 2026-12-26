package io.github.nameisminh.mig

import android.Manifest
import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.webkit.JavascriptInterface
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.core.app.NotificationCompat
import com.google.zxing.integration.android.IntentIntegrator
import java.net.HttpURLConnection
import java.net.URL
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec
import org.json.JSONObject

/**
 * Two people's love pages, joined (see love/src/index.js). The page itself does the account, the
 * joining and the keys; here is what a page cannot do: look for news now and then while it is
 * closed, and tell of it. Nothing is taken from the server by looking: the page gets it all once
 * it opens.
 */
object Love {
    const val HOME = "https://mig-love.mingprofiles.workers.dev/"
    private const val ID = 7301
    private val INVITE = Regex("mig-([0-9a-f]{8}-){3}[0-9a-f]{8}(?![0-9a-f-])", RegexOption.IGNORE_CASE)

    private val SONG = Regex(" https://youtu\\.be/[\\w-]{11}$")

    /** The invitation in a scanned or typed text, if there is one. */
    fun invite(text: String?): String? = text?.let { INVITE.find(it) }?.value?.lowercase()

    fun open(ctx: Context, invite: String? = null) =
        ctx.startActivity(Intent(ctx, LoveActivity::class.java).apply { if (invite != null) data = Uri.parse("$HOME#$invite") })

    /** Joined with someone. */
    fun on(ctx: Context) = !prefs(ctx).getString("keep", "").isNullOrEmpty()

    /** What the page says is needed to look for news: the room, its proof and key, who is who here, how far it has read. */
    fun keep(ctx: Context, json: String) {
        val old = prefs(ctx).getString("keep", "").orEmpty()
        if (json == old) return
        val room = { s: String -> if (s.isEmpty()) "" else JSONObject(s).getString("room") }
        prefs(ctx).edit().putString("keep", json).apply { if (room(json) != room(old)) remove("told") }.apply()
        val jobs = ctx.getSystemService(JobScheduler::class.java)
        if (json.isEmpty()) jobs.cancel(ID) else if (jobs.getPendingJob(ID) == null) jobs.schedule(
            // (every 15 minutes is as often as Android lets a job run)
            JobInfo.Builder(ID, ComponentName(ctx, LoveJob::class.java))
                .setPeriodic(15 * 60_000L)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(true)
                .build()
        )
    }

    fun look(ctx: Context) {
        val k = JSONObject(prefs(ctx).getString("keep", "").orEmpty().ifEmpty { return })
        val c = URL(HOME + "l/" + k.getString("room") + "?t=" + k.getString("proof") + "&after=" + k.getLong("after"))
            .openConnection() as HttpURLConnection
        val answer = try {
            c.connectTimeout = 10_000
            c.readTimeout = 15_000
            c.instanceFollowRedirects = false
            if (c.responseCode != 200) return
            JSONObject(c.inputStream.bufferedReader().use { it.readText() })
        } finally {
            c.disconnect()
        }
        val old = answer.optJSONArray("old") ?: return
        val key = bytes(k.getString("key"))
        var last = 0L
        val lines = ArrayList<Pair<Int, String>>()
        for (i in 0 until old.length()) {
            val o = old.getJSONArray(i)
            val kiss = runCatching { JSONObject(unseal(key, "msg", o.getString(2))) }.getOrNull() ?: continue
            if (kiss.optString("by") == k.getString("me")) continue
            last = o.getLong(0)
            lines += kiss.optInt("w") to kiss.optString("x").take(200)
        }
        // told already, and the page not opened since
        if (last <= prefs(ctx).getLong("told", 0)) return
        prefs(ctx).edit().putLong("told", last).apply()
        val names = runCatching { JSONObject(unseal(key, "doc", answer.getString("d"))).getJSONObject("names") }.getOrNull()
        val who = names?.keys()?.asSequence()?.firstOrNull { it != k.getString("me") }?.let { names.getString(it) }
        tell(ctx, who?.ifBlank { null } ?: ctx.getString(R.string.love_mate), lines)
    }

    private fun tell(ctx: Context, who: String, lines: List<Pair<Int, String>>) {
        val texts = ArrayList<String>()
        var at = 0
        while (at < lines.size) {
            val (what, words) = lines[at]
            var n = 1
            // three kisses in a row are one line
            while (what < 4 && at + n < lines.size && lines[at + n].first == what) n++
            at += n
            texts += when (what) {
                0 -> ctx.getString(R.string.love_heart)
                1 -> ctx.getString(R.string.love_kiss)
                2 -> ctx.getString(R.string.love_hug)
                3 -> ctx.getString(R.string.love_miss)
                5 -> ctx.getString(R.string.love_idea, words)
                // (a song: its name is enough here)
                else -> words.replace(SONG, "")
            } + if (n > 1) " ×$n" else ""
        }
        val all = ctx.getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) {
            all.createNotificationChannel(NotificationChannel("love", ctx.getString(R.string.love), NotificationManager.IMPORTANCE_DEFAULT))
        }
        val open = PendingIntent.getActivity(ctx, ID, Intent(ctx, LoveActivity::class.java), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        all.notify(ID, NotificationCompat.Builder(ctx, "love")
            .setSmallIcon(R.drawable.ic_heart)
            .setColor(0xFFFF6086.toInt())
            .setContentTitle(who)
            .setContentText(texts.last())
            .setStyle(NotificationCompat.BigTextStyle().bigText(texts.takeLast(6).joinToString("\n")))
            .setContentIntent(open)
            .setAutoCancel(true)
            .build())
    }

    fun read(ctx: Context) = ctx.getSystemService(NotificationManager::class.java).cancel(ID)

    internal fun bytes(hex: String) = ByteArray(hex.length / 2) { hex.substring(it * 2, it * 2 + 2).toInt(16).toByte() }

    /** AES-256-GCM as the page seals it: hex of nonce (12), tag (16), text. */
    private fun unseal(key: ByteArray, what: String, sealed: String): String {
        val a = bytes(sealed)
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, a, 0, 12))
        c.updateAAD("mig love $what".toByteArray())
        c.update(a, 28, a.size - 28).let { head -> return String((head ?: ByteArray(0)) + c.doFinal(a, 12, 16), Charsets.UTF_8) }
    }

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("love", Context.MODE_PRIVATE)
}

/** Every now and then, with the page closed. */
class LoveJob : JobService() {
    override fun attachBaseContext(base: Context) = super.attachBaseContext(Look.wrap(base))

    override fun onStartJob(p: JobParameters): Boolean {
        if (LoveActivity.shown) return false
        Thread {
            runCatching { Love.look(this) }
            jobFinished(p, false)
        }.start()
        return true
    }

    override fun onStopJob(p: JobParameters) = false
}

/** The page, from the APK: it opens with no network too, and nobody can put another in its place. */
class LoveActivity : LookActivity() {
    private lateinit var web: WebView
    private var asked = false
    private var chooser: ValueCallback<Array<Uri>>? = null

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val back = (if (Ui.light) 0xFFFFF5F7 else 0xFF0C0508).toInt()
        bars((if (Ui.light) 0xFFFFDDE6 else 0xFF14070B).toInt(), back)
        Look.locate(this)
        val home = Uri.parse(Love.HOME).host
        web = WebView(this).apply {
            setBackgroundColor(back)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            addJavascriptInterface(Bridge(), "MigLove")
            webChromeClient = object : WebChromeClient() {
                // a picture to send
                override fun onShowFileChooser(view: WebView, callback: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean {
                    chooser?.onReceiveValue(null)
                    chooser = callback
                    return runCatching { startActivityForResult(params.createIntent(), PICK) }.onFailure { chooser = null }.isSuccess
                }
            }
            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(view: WebView, req: WebResourceRequest): WebResourceResponse? =
                    if (!req.isForMainFrame || req.url.host != home) null
                    else WebResourceResponse("text/html", "utf-8", 200, "OK", mapOf("Content-Security-Policy" to RULES), assets.open("love.html"))

                override fun shouldOverrideUrlLoading(view: WebView, req: WebResourceRequest): Boolean {
                    if (req.url.host == home) return false
                    // a song they sent: in YouTube's app, or the browser
                    if (req.hasGesture() && req.url.scheme == "https" && req.url.host == "www.youtube.com") {
                        runCatching { startActivity(Intent(Intent.ACTION_VIEW, req.url)) }
                    }
                    return true
                }
            }
        }
        setContentView(web)
        // (built anew for another look: an invitation answered is not asked about again)
        savedInstanceState?.getString("at")?.let(web::loadUrl) ?: load(intent)
    }

    override fun onSaveInstanceState(out: Bundle) {
        super.onSaveInstanceState(out)
        web.url?.let { out.putString("at", it) }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (Love.invite(intent.dataString) != null) load(intent)
    }

    private fun load(i: Intent?) = web.loadUrl(Love.HOME + (Love.invite(i?.dataString)?.let { "#$it" } ?: ""))

    override fun onStart() {
        super.onStart()
        shown = true
        Love.read(this)
        web.onResume()
    }

    // (the page lets go of its line then: what comes waits on the server, for LoveJob to tell of)
    override fun onStop() {
        shown = false
        web.onPause()
        super.onStop()
    }

    override fun onDestroy() {
        web.destroy()
        super.onDestroy()
    }

    @Deprecated("Activity result API needs AndroidX; this app stays framework-only")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == PICK) {
            chooser?.onReceiveValue(if (resultCode == RESULT_OK) data?.data?.let { arrayOf(it) } else null)
            chooser = null
            return
        }
        val text = IntentIntegrator.parseActivityResult(requestCode, resultCode, data)?.contents ?: return
        val invite = Love.invite(text)
        if (invite == null) android.widget.Toast.makeText(this, R.string.bad_qr, android.widget.Toast.LENGTH_LONG).show()
        else web.loadUrl(Love.HOME + "#" + invite)
    }

    /** What the page may ask of the app (no other page loads here). */
    private inner class Bridge {
        @JavascriptInterface
        fun keep(json: String) {
            Love.keep(applicationContext, json)
            if (json.isEmpty() || asked || Build.VERSION.SDK_INT < 33) return
            asked = true
            runOnUiThread {
                if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                    requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
                }
            }
        }

        @JavascriptInterface
        fun share(link: String) = runOnUiThread {
            val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, link)
            startActivity(Intent.createChooser(send, null))
        }

        @JavascriptInterface
        fun lang() = Look.lang(this@LoveActivity)

        @JavascriptInterface
        fun light() = Look.light(this@LoveActivity)

        /** The page's own two buttons for it. */
        @JavascriptInterface
        fun look(lang: String, light: Boolean) = runOnUiThread {
            if (lang != Look.lang(this@LoveActivity)) Look.set(this@LoveActivity, if (lang == "vi") "vi" else "en")
            Look.set(this@LoveActivity, light)
            fresh(sure = true)
        }

        @JavascriptInterface
        fun scan() = runOnUiThread { scanQr(this@LoveActivity) }

        /** A picture (a JPEG, in hex) into the phone's own pictures. */
        @JavascriptInterface
        fun save(hex: String): Boolean {
            if (Build.VERSION.SDK_INT < 29 && checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
                runOnUiThread { requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), 2) }
                return false
            }
            return runCatching {
                val about = ContentValues().apply {
                    put(MediaStore.Images.Media.DISPLAY_NAME, "mig-${System.currentTimeMillis()}.jpg")
                    put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
                    if (Build.VERSION.SDK_INT >= 29) put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/mig")
                }
                val at = contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, about)!!
                contentResolver.openOutputStream(at)!!.use { it.write(Love.bytes(hex)) }
            }.isSuccess
        }
    }

    companion object {
        @Volatile var shown = false
        private const val PICK = 3
        /** The same rules the server sends with the page. */
        private const val RULES = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; connect-src 'self' ws: wss:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    }
}
