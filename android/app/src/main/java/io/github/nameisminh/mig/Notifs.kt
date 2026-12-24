package io.github.nameisminh.mig

import android.app.Notification
import android.app.RemoteInput
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.SystemClock
import android.provider.Settings
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors
import org.json.JSONObject

/**
 * The phone's notifications on the computer's island (POST /notif). One with a reply box
 * (Zalo, Messenger, SMS…) waits for an answer typed on the island, then answers it here through
 * the notification's own reply action. Works only once the user gives mig notification access.
 */
class Notifs : NotificationListenerService() {
    private val pool = Executors.newCachedThreadPool()
    /** The last text sent per notification: an update with the same text is not sent again. */
    private val last = HashMap<String, String>()
    @Volatile private var offlineUntil = 0L

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        val n = sbn.notification
        if (sbn.packageName == packageName || sbn.isOngoing || n.flags and Notification.FLAG_GROUP_SUMMARY != 0) return
        val ex = n.extras
        val title = ex.getCharSequence(Notification.EXTRA_TITLE)?.toString() ?: return
        val text = ex.getCharSequence(Notification.EXTRA_TEXT)?.toString() ?: ""
        if (last.put(sbn.key, title + "\n" + text) == title + "\n" + text) return
        if (last.size > 200) last.clear()
        val app = runCatching {
            packageManager.getApplicationLabel(packageManager.getApplicationInfo(sbn.packageName, 0)).toString()
        }.getOrDefault(sbn.packageName)
        val action = n.actions?.firstOrNull { a -> a.remoteInputs?.any { it.allowFreeFormInput } == true }
        val saved = Pairing.url(this) ?: return
        // the computer was not found a moment ago (off, or another network): don't look again per message
        if (SystemClock.elapsedRealtime() < offlineUntil) return
        pool.execute {
            // the same Wi-Fi only: messages and codes never go through the relay, and with the
            // computer off this gives up within seconds instead of retrying for a minute
            val base = Discover.findLan(this, saved) { false }
            if (base == null) {
                offlineUntil = SystemClock.elapsedRealtime() + 60_000
                return@execute
            }
            Pairing.merge(saved, base).let { if (it != saved) Pairing.save(this, it) }
            val body = JSONObject().put("app", app).put("ti", title).put("tx", text).put("re", action != null)
            val answer = runCatching { post(base, body.toString(), action != null) }.getOrNull() ?: return@execute
            if (action != null && answer.isNotBlank()) reply(action, answer)
        }
    }

    /** Gone from the phone: the same words again are a new message (a second missed call). */
    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        last.remove(sbn.key)
    }

    private fun post(base: String, json: String, wait: Boolean): String {
        val bytes = json.toByteArray(Charsets.UTF_8)
        val c = URL(Pairing.endpoint(base, "/notif")).openConnection() as HttpURLConnection
        try {
            c.connectTimeout = 5000
            // the computer holds a request with a reply box open for up to 75 s
            c.readTimeout = if (wait) 85_000 else 15_000
            c.doOutput = true
            c.requestMethod = "POST"
            c.setRequestProperty("Content-Type", "application/json; charset=utf-8")
            c.setFixedLengthStreamingMode(bytes.size)
            c.outputStream.use { it.write(bytes) }
            if (c.responseCode != 200) return ""
            return JSONObject(c.inputStream.bufferedReader().use { it.readText() }).optString("r", "")
        } finally {
            c.disconnect()
        }
    }

    private fun reply(action: Notification.Action, text: String) {
        val inputs = action.remoteInputs ?: return
        val input = inputs.first { it.allowFreeFormInput }
        val intent = Intent()
        RemoteInput.addResultsToIntent(inputs, intent, Bundle().apply { putCharSequence(input.resultKey, text) })
        runCatching { action.actionIntent.send(this, 0, intent) }
    }

    companion object {
        fun allowed(ctx: Context): Boolean =
            Settings.Secure.getString(ctx.contentResolver, "enabled_notification_listeners")
                ?.contains(ComponentName(ctx, Notifs::class.java).flattenToString()) == true

        /** Android's own page where the user turns notification access on or off. */
        fun openSettings(ctx: Context) {
            // (a few phones have no such page)
            runCatching { ctx.startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
        }
    }
}
