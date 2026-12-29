package io.github.nameisminh.mig

import android.app.Activity
import android.app.AlertDialog
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.widget.ProgressBar
import android.widget.Toast
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * Update notice: asks GitHub for mig's latest release (at most twice a day). When it is newer
 * than this app and carries a mig.apk, a dialog offers it; "Update" downloads the APK with a
 * progress bar and installs it over this one (same signing key, so the pairing stays).
 */
object Updater {
    private const val LATEST = "https://api.github.com/repos/nameisminh/mig/releases/latest"
    private const val EVERY_MS = 12 * 3600 * 1000L

    /** [manual]: the user asked, so look now and say so when there is nothing new. */
    fun check(a: Activity, manual: Boolean = false) {
        val prefs = a.getSharedPreferences("mig", Context.MODE_PRIVATE)
        val now = System.currentTimeMillis()
        if (!manual && now - prefs.getLong("update_checked", 0) < EVERY_MS) return
        val mine = version(a)
        Thread {
            val new = latest()
            // (offline: asked again the next time the app opens)
            if (new != null) prefs.edit().putLong("update_checked", now).apply()
            // a release that ships the very APK installed here is no update, whatever its number
            val fresh = new != null && newer(new.tag, mine) && new.sha256 != installedHash(a)
            a.runOnUiThread {
                when {
                    a.isFinishing || a.isDestroyed -> {}
                    new != null && fresh -> offer(a, new.tag, new.apk, new.notes)
                    manual -> Toast.makeText(
                        a, if (new == null) a.getString(R.string.update_unknown) else a.getString(R.string.up_to_date, mine), Toast.LENGTH_LONG,
                    ).show()
                }
            }
        }.start()
    }

    /** [tag] without the "v"; [sha256] of mig.apk as GitHub reports it ("" if it does not). */
    private class Release(val tag: String, val apk: String, val notes: String, val sha256: String)

    private fun installedHash(ctx: Context): String? = runCatching {
        val sum = java.security.MessageDigest.getInstance("SHA-256")
        File(ctx.applicationInfo.sourceDir).inputStream().use { i ->
            val buf = ByteArray(64 * 1024)
            while (true) sum.update(buf, 0, i.read(buf).also { if (it < 0) return@use })
        }
        sum.digest().joinToString("") { "%02x".format(it) }
    }.getOrNull()

    private fun latest(): Release? = runCatching {
        val c = URL(LATEST).openConnection() as HttpURLConnection
        c.connectTimeout = 8000
        c.readTimeout = 8000
        c.setRequestProperty("Accept", "application/vnd.github+json")
        try {
            if (c.responseCode != 200) return null
            val j = JSONObject(c.inputStream.bufferedReader().readText())
            val assets = j.getJSONArray("assets")
            val apk = (0 until assets.length()).map { assets.getJSONObject(it) }
                .firstOrNull { it.getString("name").equals("mig.apk", true) }
                ?: return null
            Release(
                j.getString("tag_name").trimStart('v', 'V'), apk.getString("browser_download_url"),
                j.optString("body"), apk.optString("digest").removePrefix("sha256:"),
            )
        } finally {
            c.disconnect()
        }
    }.getOrNull()

    private fun offer(a: Activity, tag: String, apk: String, notes: String) {
        // the first lines of the changelog, without Markdown marks
        val summary = notes.lines().map { it.trim().trimStart('#', '-', '*', ' ').replace("**", "") }
            .filter { it.isNotBlank() }.take(6).joinToString("\n") { "• $it" }
        AlertDialog.Builder(a)
            .setTitle(a.getString(R.string.update_title, tag))
            .setMessage(summary.ifBlank { a.getString(R.string.update_text) })
            .setPositiveButton(R.string.update_now) { _, _ -> download(a, tag, apk) }
            .setNegativeButton(R.string.later, null)
            .show()
    }

    /** Download the APK here in the app (with a progress bar), then hand it to [install]. */
    private fun download(a: Activity, tag: String, link: String) {
        val bar = ProgressBar(a, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            val pad = (20 * a.resources.displayMetrics.density).toInt()
            setPadding(pad, pad / 2, pad, 0)
        }
        val dlg = AlertDialog.Builder(a)
            .setTitle(a.getString(R.string.downloading, "mig $tag"))
            .setView(bar)
            .setCancelable(false)
            .show()
        val file = File(a.cacheDir, "update/mig.apk")
        Thread {
            val ok = runCatching {
                file.parentFile?.mkdirs()
                val c = URL(link).openConnection() as HttpURLConnection // GitHub redirects: followed
                c.connectTimeout = 10000
                c.readTimeout = 20000
                try {
                    if (c.responseCode != 200) return@runCatching false
                    val total = c.contentLengthLong
                    var got = 0L
                    var shown = -1
                    c.inputStream.use { inp ->
                        file.outputStream().use { out ->
                            val buf = ByteArray(64 * 1024)
                            while (true) {
                                val n = inp.read(buf)
                                if (n < 0) break
                                out.write(buf, 0, n)
                                got += n
                                val pct = if (total > 0) (got * 100 / total).toInt() else 0
                                if (pct != shown) {
                                    shown = pct
                                    a.runOnUiThread { bar.progress = pct }
                                }
                            }
                        }
                    }
                    total <= 0 || got == total
                } finally {
                    c.disconnect()
                }
            }.getOrDefault(false)
            a.runOnUiThread {
                runCatching { dlg.dismiss() }
                if (ok) install(a, file)
                else Toast.makeText(a, a.getString(R.string.update_failed, ""), Toast.LENGTH_LONG).show()
            }
        }.start()
    }

    /**
     * Install the APK over this app through PackageInstaller. On Android 12+, once mig has
     * updated itself this way, later updates go in without asking; otherwise Android shows its
     * own "Update this app?" screen ([UpdateInstalled] opens it). The app closes when it is replaced.
     */
    private fun install(a: Activity, file: File) {
        runCatching {
            val pi = a.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            params.setAppPackageName(a.packageName)
            if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
            val id = pi.createSession(params)
            pi.openSession(id).use { s ->
                s.openWrite("mig.apk", 0, file.length()).use { out ->
                    file.inputStream().use { it.copyTo(out) }
                    s.fsync(out)
                }
                // the system fills in the result, so the intent must stay mutable
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
                val done = PendingIntent.getBroadcast(a, id, Intent(a, UpdateInstalled::class.java), flags)
                s.commit(done.intentSender)
            }
            Toast.makeText(a, R.string.update_installing, Toast.LENGTH_SHORT).show()
        }.onFailure {
            Toast.makeText(a, a.getString(R.string.update_failed, it.message ?: ""), Toast.LENGTH_LONG).show()
        }
    }

    fun version(ctx: Context): String =
        runCatching { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName }.getOrNull() ?: "0"

    /** "0.16.0" newer than "0.15.0"? */
    fun newer(a: String, b: String): Boolean {
        val pa = a.split('.', '-').map { it.toIntOrNull() ?: 0 }
        val pb = b.split('.', '-').map { it.toIntOrNull() ?: 0 }
        for (i in 0 until maxOf(pa.size, pb.size)) {
            val x = pa.getOrElse(i) { 0 }
            val y = pb.getOrElse(i) { 0 }
            if (x != y) return x > y
        }
        return false
    }
}

/** What PackageInstaller says about the update. */
class UpdateInstalled : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        when (val status = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            // Android wants the user to confirm (first update, or "install unknown apps" off)
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                @Suppress("DEPRECATION")
                val confirm = if (Build.VERSION.SDK_INT >= 33) i.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
                else i.getParcelableExtra(Intent.EXTRA_INTENT)
                confirm?.let { runCatching { c.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
            }
            PackageInstaller.STATUS_SUCCESS -> File(c.cacheDir, "update/mig.apk").delete()
            PackageInstaller.STATUS_FAILURE_ABORTED -> {} // the user said no
            else -> {
                val msg = i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: "$status"
                Toast.makeText(c, Look.wrap(c).getString(R.string.update_failed, msg), Toast.LENGTH_LONG).show()
            }
        }
    }
}
