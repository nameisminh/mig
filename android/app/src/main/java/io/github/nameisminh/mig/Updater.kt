package io.github.nameisminh.mig

import android.app.Activity
import android.app.AlertDialog
import android.app.DownloadManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.widget.Toast
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Update notice: asks GitHub for mig's latest release (at most twice a day). When it is newer
 * than this app and carries a mig.apk, a dialog offers it; "Update" downloads the APK and opens
 * the system installer (same signing key, so it installs over this one and keeps the pairing).
 */
object Updater {
    private const val LATEST = "https://api.github.com/repos/nameisminh/mig/releases/latest"
    private const val EVERY_MS = 12 * 3600 * 1000L

    fun check(a: Activity) {
        val prefs = a.getSharedPreferences("mig", Context.MODE_PRIVATE)
        val now = System.currentTimeMillis()
        if (now - prefs.getLong("update_checked", 0) < EVERY_MS) return
        prefs.edit().putLong("update_checked", now).apply()
        val mine = version(a)
        Thread {
            val (tag, apk, notes) = latest() ?: return@Thread
            if (!newer(tag, mine)) return@Thread
            a.runOnUiThread { if (!a.isFinishing) offer(a, tag, apk, notes) }
        }.start()
    }

    /** (version without "v", mig.apk link, release notes) */
    private fun latest(): Triple<String, String, String>? = runCatching {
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
                ?.getString("browser_download_url") ?: return null
            Triple(j.getString("tag_name").trimStart('v', 'V'), apk, j.optString("body"))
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

    private fun download(a: Activity, tag: String, link: String) {
        val dm = a.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
        val name = "mig-$tag.apk"
        // the app's own folder: no storage permission needed, and an older file can't get in the way
        a.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)?.resolve(name)?.delete()
        val id = dm.enqueue(
            DownloadManager.Request(Uri.parse(link))
                .setTitle("mig $tag")
                .setMimeType(APK)
                .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                .setDestinationInExternalFilesDir(a, Environment.DIRECTORY_DOWNLOADS, name)
        )
        Toast.makeText(a, a.getString(R.string.downloading, name), Toast.LENGTH_SHORT).show()
        val ctx = a.applicationContext
        val done = object : BroadcastReceiver() {
            override fun onReceive(c: Context, i: Intent) {
                if (i.getLongExtra(DownloadManager.EXTRA_DOWNLOAD_ID, -1) != id) return
                runCatching { ctx.unregisterReceiver(this) }
                val uri = dm.getUriForDownloadedFile(id) ?: return
                runCatching {
                    ctx.startActivity(
                        Intent(Intent.ACTION_VIEW).setDataAndType(uri, APK)
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                    )
                }
            }
        }
        val filter = IntentFilter(DownloadManager.ACTION_DOWNLOAD_COMPLETE)
        if (Build.VERSION.SDK_INT >= 33) ctx.registerReceiver(done, filter, Context.RECEIVER_EXPORTED)
        else @Suppress("UnspecifiedRegisterReceiverFlag") ctx.registerReceiver(done, filter)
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

    private const val APK = "application/vnd.android.package-archive"
}
