package io.github.nameisminh.mig

import android.app.Activity
import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.View
import android.widget.PopupMenu
import java.net.HttpURLConnection
import java.net.URL
import java.util.Locale

/** Light or dark, Vietnamese or English. Not chosen: dark, and by the country the network is in. */
object Look {
    private var asked = false

    fun light(ctx: Context) = prefs(ctx).getBoolean("light", false)

    /** "vi" or "en"; empty: by the network. */
    private fun chosen(ctx: Context) = prefs(ctx).getString("lang", "").orEmpty()

    fun lang(ctx: Context) = chosen(ctx).ifEmpty {
        by(prefs(ctx).getString("land", "").orEmpty(), Resources.getSystem().configuration.locales[0].language)
    }

    /** The language for a country; for none (not known yet) the phone's own. */
    fun by(land: String, phone: String) = if (land == "VN" || land.isEmpty() && phone == "vi") "vi" else "en"

    /** Two of these differ: the screen has to be built anew. */
    fun now(ctx: Context) = lang(ctx) + light(ctx)

    fun set(ctx: Context, light: Boolean) = prefs(ctx).edit().putBoolean("light", light).apply()

    fun set(ctx: Context, lang: String) = prefs(ctx).edit().putString("lang", lang).apply()

    fun words(ctx: Context) = Configuration().apply {
        fontScale = 0f // (the phone's; Android 7 fills in 1)
        setLocale(Locale(lang(ctx)))
        uiMode = if (light(ctx)) Configuration.UI_MODE_NIGHT_NO else Configuration.UI_MODE_NIGHT_YES
    }

    /** The same context, in the app's language (for what is no screen). */
    fun wrap(ctx: Context): Context = ctx.createConfigurationContext(words(ctx))

    /**
     * Which country the network is in, once per start of the app: the love page's own server says
     * so to anyone who asks. Nothing about the phone is sent or kept but those two letters.
     */
    fun locate(a: LookActivity, again: Boolean = false) {
        if (chosen(a).isNotEmpty() || asked && !again) return
        asked = true
        val app = a.applicationContext
        Thread {
            val land = runCatching {
                val c = URL(Love.HOME + "cdn-cgi/trace").openConnection() as HttpURLConnection
                try {
                    c.connectTimeout = 5000
                    c.readTimeout = 5000
                    c.instanceFollowRedirects = false
                    if (c.responseCode == 200) land(c.inputStream.bufferedReader().use { it.readText() }) else null
                } finally {
                    c.disconnect()
                }
            }.getOrNull() ?: return@Thread
            prefs(app).edit().putString("land", land).apply()
            a.runOnUiThread { a.fresh() }
        }.start()
    }

    /** "VN" of the line "loc=VN"; XX and T1 are no country. */
    fun land(trace: String) = Regex("(?m)^loc=([A-Z]{2})\\s*$").find(trace)?.groupValues?.get(1)?.takeIf { it != "XX" }

    /** The languages, under the button that opens them. */
    fun menu(a: LookActivity, anchor: View) = PopupMenu(a, anchor).apply {
        for ((id, label) in listOf("" to a.getString(R.string.lang_auto), "vi" to "Tiếng Việt", "en" to "English")) {
            menu.add(label).setCheckable(true).setChecked(chosen(a) == id).setOnMenuItemClickListener {
                set(a, id)
                locate(a, again = true)
                a.fresh(sure = true)
                true
            }
        }
        show()
    }

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("mig", Context.MODE_PRIVATE)
}

/** A screen in the app's own language and light, whatever the phone's are; [bright]: its theme when light. */
abstract class LookActivity(private val bright: Int = R.style.Mig_Light) : Activity() {
    private var look = ""

    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(base)
        look = Look.now(base)
        Ui.light = Look.light(base)
        applyOverrideConfiguration(Look.words(base))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        if (Ui.light) setTheme(bright)
        super.onCreate(savedInstanceState)
        bars(null, null)
    }

    /** The colours of the two bars; before Android 8.1 the lower one's buttons are always white. */
    protected fun bars(top: Int?, bottom: Int?) {
        if (top != null) window.statusBarColor = top
        if (bottom != null) window.navigationBarColor = bottom
        if (Ui.light && Build.VERSION.SDK_INT < 27) window.navigationBarColor = Color.BLACK
    }

    /** Built anew when the look has changed; not under a dialog (it would go): once that is closed. */
    fun fresh(sure: Boolean = false) {
        if (look != Look.now(this) && !isFinishing && !isDestroyed && (sure || hasWindowFocus())) recreate()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) fresh()
    }
}
