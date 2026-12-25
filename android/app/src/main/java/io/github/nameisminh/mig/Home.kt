package io.github.nameisminh.mig

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.TextUtils
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import android.widget.Toast
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors
import org.json.JSONObject

/**
 * The screen of a paired computer: how it is reached, what it plays, its volume, and the things
 * done most (send, receive, copy, lock). [MainActivity] finds the way in and calls [connected];
 * from then on this asks the computer for its state (GET /state) while it is on screen.
 */
class Home(private val a: MainActivity) {
    private val ui = Handler(Looper.getMainLooper())
    /** Commands go out one after the other, apart from the questions (a slow one must not hold them). */
    private val commands = Executors.newSingleThreadExecutor()
    private val questions = Executors.newSingleThreadExecutor()
    private var base: String? = null
    /** Null until the computer answered; false: its mig is older than /state. */
    private var modern: Boolean? = null
    private var visible = false
    private var asking = false
    private var misses = 0
    /** The search ended without the computer: look again when the app comes back (MainActivity). */
    var lost = false
        private set
    private var volumeTouched = 0L
    private var volumeSent = -1
    private var volumeWaits = false
    private var playing = false

    private val name = Ui.text(a, a.getSharedPreferences("mig", Context.MODE_PRIVATE).getString("pc_name", null)
        ?: a.getString(R.string.pc_windows), 20f, bold = true).apply { oneLine() }
    private val dot = View(a)
    private val status = Ui.text(a, "", 13.5f, 0x99FFFFFF.toInt())
    private val title = Ui.text(a, "", 16f, bold = true).apply { oneLine() }
    private val artist = Ui.text(a, "", 13.5f, 0x99FFFFFF.toInt()).apply { oneLine() }
    private val play = iconButton(R.drawable.ic_play, R.string.play, 52, 0xFFFFFFFF.toInt(), Color.BLACK) {
        send("play")
        showPlaying(!playing)
    }
    private val speaker = iconButton(R.drawable.ic_vol, R.string.mute, 44, 0, Color.WHITE) { send("mute") }
    private val volume = a.layoutInflater.inflate(R.layout.volume, null) as SeekBar
    private val percent = Ui.text(a, "", 13f, 0x99FFFFFF.toInt()).apply { gravity = Gravity.END }
    private val music = card()
    private val oldPc = Ui.text(a, a.getString(R.string.old_pc), 13f, 0x99FFFFFF.toInt()).apply {
        gravity = Gravity.CENTER
        visibility = View.GONE
    }
    private val notifState = Ui.text(a, "", 13.5f, 0x99FFFFFF.toInt())
    private lateinit var lockLabel: TextView
    private var lockArmed = false

    val view: View = build()

    private val ask = object : Runnable {
        override fun run() {
            val at = base ?: return
            if (!visible || asking || modern == false) return
            asking = true
            questions.execute {
                val (code, state) = question(at)
                ui.post {
                    asking = false
                    if (at != base) return@post
                    when {
                        state != null -> { misses = 0; modern = true; show(state) }
                        code == 404 -> { modern = false; oldPc.visibility = View.VISIBLE }
                        // the computer went away: look for it again (it may have a new address)
                        ++misses >= 3 -> { if (visible) a.show(); return@post }
                    }
                    again(if (Pairing.isRelay(at)) 5000 else 2000)
                }
            }
        }
    }

    // ------------------------------------------------------------------ from the activity

    /** What the search for the computer says. */
    fun say(text: String, color: Int) {
        lost = color == Ui.WARN
        status.text = text
        dot.background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(color) }
    }

    /** A way in that answers: start asking for the state. */
    fun connected(way: String) {
        base = way
        again(0)
    }

    fun resume() {
        visible = true
        notifState.text = a.getString(if (Notifs.allowed(a)) R.string.on else R.string.off)
        again(0)
    }

    fun pause() {
        visible = false
        ui.removeCallbacks(ask)
    }

    fun close() {
        base = null
        visible = false
        ui.removeCallbacksAndMessages(null)
        commands.shutdown()
        questions.shutdownNow()
    }

    // ------------------------------------------------------------------ the computer

    private fun again(ms: Long) {
        ui.removeCallbacks(ask)
        ui.postDelayed(ask, ms)
    }

    private fun question(at: String): Pair<Int, JSONObject?> = runCatching {
        val c = open(at, "/state", "")
        try {
            val code = c.responseCode
            code to if (code == 200) JSONObject(c.inputStream.bufferedReader().use { it.readText() }) else null
        } finally {
            c.disconnect()
        }
    }.getOrDefault(0 to null)

    private fun open(at: String, path: String, extra: String): HttpURLConnection {
        val slow = Pairing.isRelay(at)
        return (URL(Pairing.endpoint(at, path) + extra).openConnection() as HttpURLConnection).apply {
            connectTimeout = if (slow) 10_000 else 2500
            readTimeout = if (slow) 12_000 else 4000
            useCaches = false
            instanceFollowRedirects = false
        }
    }

    /** One command (POST /do); [then] hears on the main thread whether the computer took it. */
    private fun send(what: String, value: Int? = null, then: ((Boolean) -> Unit)? = null) {
        val at = base
        if (at == null || modern != true) {
            toast(if (modern == false) R.string.old_pc else R.string.cant_reach)
            return
        }
        commands.execute {
            val ok = runCatching {
                val c = open(at, "/do", "&a=$what" + if (value != null) "&v=$value" else "")
                try {
                    c.requestMethod = "POST"
                    c.doOutput = true
                    c.setFixedLengthStreamingMode(0)
                    c.outputStream.close()
                    c.responseCode == 200
                } finally {
                    c.disconnect()
                }
            }.getOrDefault(false)
            ui.post {
                if (base == null) return@post
                if (then != null) then(ok) else if (!ok) toast(R.string.cant_reach)
                again(350) // the song or the volume has changed by now
            }
        }
    }

    private fun show(s: JSONObject) {
        val pc = s.optString("name")
        if (pc.isNotBlank() && pc != name.text.toString()) {
            name.text = pc
            a.getSharedPreferences("mig", Context.MODE_PRIVATE).edit().putString("pc_name", pc).apply()
        }
        music.visibility = View.VISIBLE
        val np = s.optJSONObject("np")
        val song = np?.optString("ti").orEmpty()
        title.text = song.ifBlank { a.getString(R.string.no_music) }
        artist.text = np?.optString("ar").orEmpty()
        artist.visibility = if (artist.text.isBlank()) View.GONE else View.VISIBLE
        showPlaying(np?.optBoolean("pl") == true)
        val muted = s.optBoolean("mute")
        speaker.setImageResource(if (muted) R.drawable.ic_mute else R.drawable.ic_vol)
        speaker.contentDescription = a.getString(if (muted) R.string.unmute else R.string.mute)
        volume.alpha = if (muted) 0.45f else 1f
        // an answer from before the finger moved must not pull the bar back
        if (SystemClock.elapsedRealtime() - volumeTouched > 1500) volume.progress = s.optInt("vol")
        percent.text = a.getString(R.string.percent, volume.progress)
    }

    private fun showPlaying(on: Boolean) {
        playing = on
        play.setImageResource(if (on) R.drawable.ic_pause else R.drawable.ic_play)
        play.contentDescription = a.getString(if (on) R.string.pause else R.string.play)
    }

    /** At most one volume step on the line per 120 ms, and always the last one. */
    private val pushVolume = Runnable {
        volumeWaits = false
        if (volume.progress != volumeSent) {
            volumeSent = volume.progress
            send("vol", volumeSent)
        }
    }

    private fun copy() {
        val at = base ?: return toast(R.string.cant_reach)
        val text = a.plainCopy() ?: return toast(R.string.nothing_copied)
        commands.execute {
            val ok = runCatching { Upload.text(at, text) }.isSuccess
            ui.post { toast(if (ok) R.string.copied else R.string.send_failed) }
        }
    }

    /** Two taps: one by accident must not lock the computer in the middle of something. */
    private fun lock() {
        if (!lockArmed) {
            lockArmed = true
            lockLabel.text = a.getString(R.string.lock_again)
            ui.postDelayed({ disarm() }, 3000)
            return
        }
        disarm()
        send("lock") { ok -> toast(if (ok) R.string.locked else R.string.cant_reach) }
    }

    private fun disarm() {
        lockArmed = false
        lockLabel.text = a.getString(R.string.lock_pc)
    }

    private fun menu(anchor: View) = PopupMenu(a, anchor).apply {
        menu.add(R.string.rescan).setOnMenuItemClickListener { a.scan(); true }
        menu.add(R.string.check_update).setOnMenuItemClickListener { Updater.check(a, manual = true); true }
        menu.add("mig " + Updater.version(a)).isEnabled = false
        show()
    }

    private fun toast(s: Int) = Toast.makeText(a, s, Toast.LENGTH_LONG).show()

    // ------------------------------------------------------------------ views

    private fun build(): View {
        val box = column().apply { setPadding(dp(18), dp(18), dp(18), dp(28)) }
        box.addView(row().apply {
            addView(EyesLogo(a), LinearLayout.LayoutParams(dp(52), dp(30)))
            addView(Ui.text(a, a.getString(R.string.app_name), 24f, bold = true), grow(12))
            addView(iconButton(R.drawable.ic_more, R.string.more, 44, 0, Color.WHITE) { menu(this) })
        })

        // the computer
        box.addView(card().apply {
            addView(row().apply {
                isClickable = true
                addView(badge(R.drawable.ic_pc, BLUE, 52))
                addView(column().apply {
                    addView(name)
                    addView(row().apply {
                        addView(dot, LinearLayout.LayoutParams(dp(8), dp(8)))
                        addView(status, grow(8))
                    }, top(4))
                }, grow(14))
                setOnClickListener { a.show() }
                contentDescription = null
            })
            addView(Ui.button(a, a.getString(R.string.open_remote), true) { a.control() }, top(18))
        }, top(18))

        // what it plays, and how loud
        music.visibility = View.GONE
        music.addView(row().apply {
            addView(badge(R.drawable.ic_note, PINK, 48))
            addView(column().apply { addView(title); addView(artist, top(2)) }, grow(14))
        })
        music.addView(row().apply {
            gravity = Gravity.CENTER
            addView(iconButton(R.drawable.ic_prev, R.string.previous, 48, 0x14FFFFFF, Color.WHITE) { send("prev") })
            addView(play, LinearLayout.LayoutParams(dp(52), dp(52)).apply { leftMargin = dp(18); rightMargin = dp(18) })
            addView(iconButton(R.drawable.ic_next, R.string.next, 48, 0x14FFFFFF, Color.WHITE) { send("next") })
        }, top(14))
        music.addView(row().apply {
            addView(speaker)
            addView(FrameLayout(a).apply { addView(volume, FrameLayout.LayoutParams(-1, dp(48))) }, grow(4))
            addView(percent, LinearLayout.LayoutParams(dp(48), -2))
        }, top(8))
        volume.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(b: SeekBar, v: Int, user: Boolean) {
                percent.text = a.getString(R.string.percent, v)
                if (!user) return
                volumeTouched = SystemClock.elapsedRealtime()
                if (volumeWaits) return
                volumeWaits = true
                ui.postDelayed(pushVolume, 120)
            }
            override fun onStartTrackingTouch(b: SeekBar) { volumeSent = -1 }
            override fun onStopTrackingTouch(b: SeekBar) {}
        })
        box.addView(music, top(12))
        box.addView(oldPc, top(14))

        // the things done most
        box.addView(row().apply {
            addView(tile(R.drawable.ic_send, BLUE, R.string.send_file) { a.pickFiles() }.first, grow(0))
            addView(tile(R.drawable.ic_receive, GREEN, R.string.receive_file) { a.receiveFiles() }.first, grow(12))
        }, top(12))
        val (lockTile, label) = tile(R.drawable.ic_lock, ORANGE, R.string.lock_pc) { lock() }
        lockLabel = label
        box.addView(row().apply {
            addView(tile(R.drawable.ic_clip, PURPLE, R.string.send_copy) { copy() }.first, grow(0))
            addView(lockTile, grow(12))
        }, top(12))

        box.addView(line(R.drawable.ic_heart, PINK, R.string.love) { Love.open(a) }, top(12))
        box.addView(line(R.drawable.ic_bell, RED, R.string.notifs_row) { Notifs.openSettings(a) }.apply { addView(notifState) }, top(12))

        return ScrollView(a).apply {
            isFillViewport = true
            background = Ui.screen(a)
            addView(box, ViewGroup.LayoutParams(-1, -2))
        }
    }

    /** A card of one line, to somewhere else. */
    private fun line(icon: Int, color: Int, label: Int, click: () -> Unit) = card().apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(16), dp(14), dp(16), dp(14))
        addView(badge(icon, color, 40))
        addView(Ui.text(a, a.getString(label), 15f), grow(14))
        Ui.press(this)
        setOnClickListener { click() }
    }

    private fun tile(icon: Int, color: Int, label: Int, click: () -> Unit): Pair<View, TextView> {
        val text = Ui.text(a, a.getString(label), 15f, bold = true)
        return card().apply {
            setPadding(dp(16), dp(16), dp(16), dp(16))
            addView(badge(icon, color, 42))
            addView(text, top(14))
            Ui.press(this)
            setOnClickListener { tick(it); click() }
        } to text
    }

    /** An icon in its colour on a rounded square of the same, much fainter. */
    private fun badge(icon: Int, color: Int, size: Int) = ImageView(a).apply {
        setImageResource(icon)
        imageTintList = Ui.tint(color)
        scaleType = ImageView.ScaleType.FIT_CENTER
        val pad = dp(size) / 4
        setPadding(pad, pad, pad, pad)
        background = Ui.rounded(a, (color and 0xFFFFFF) or 0x2E000000, size * 0.32f)
        layoutParams = LinearLayout.LayoutParams(dp(size), dp(size))
    }

    private fun iconButton(icon: Int, label: Int, size: Int, back: Int, color: Int, click: ImageView.() -> Unit) =
        ImageView(a).apply {
            setImageResource(icon)
            imageTintList = Ui.tint(color)
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            val pad = (dp(size) - dp(24)) / 2
            setPadding(pad, pad, pad, pad)
            background = Ui.rounded(a, back, size / 2f)
            contentDescription = a.getString(label)
            layoutParams = LinearLayout.LayoutParams(dp(size), dp(size))
            Ui.press(this)
            setOnClickListener { tick(it); click() }
        }

    private fun tick(v: View) = v.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)

    private fun card() = column().apply {
        setPadding(dp(18), dp(18), dp(18), dp(18))
        background = Ui.rounded(a, Ui.CARD, 24f, Ui.LINE)
    }

    private fun column() = LinearLayout(a).apply { orientation = LinearLayout.VERTICAL }
    private fun row() = LinearLayout(a).apply { gravity = Gravity.CENTER_VERTICAL }
    private fun top(v: Int) = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(v) }
    private fun grow(left: Int) = LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(left) }
    private fun dp(v: Int) = Ui.dpi(a, v)

    private fun TextView.oneLine() {
        maxLines = 1
        ellipsize = TextUtils.TruncateAt.END
    }

    private companion object {
        const val BLUE = 0xFF5AB0FF.toInt()
        const val GREEN = 0xFF3DDC74.toInt()
        const val PURPLE = 0xFFC58BFF.toInt()
        const val ORANGE = 0xFFFFB340.toInt()
        const val PINK = 0xFFFF7AA8.toInt()
        const val RED = 0xFFFF7A70.toInt()
    }
}
