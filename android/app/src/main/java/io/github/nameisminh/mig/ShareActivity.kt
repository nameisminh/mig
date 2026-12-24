package io.github.nameisminh.mig

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Parcelable
import android.view.Gravity
import android.graphics.Color
import android.graphics.Typeface
import android.text.TextUtils
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import java.util.concurrent.atomic.AtomicBoolean

/** "Share → Send to PC": uploads the shared files to the paired computer, then closes. */
class ShareActivity : Activity() {
    private val cancel = AtomicBoolean(false)
    private lateinit var title: TextView
    private lateinit var name: TextView
    private lateinit var icon: TextView
    private lateinit var bar: ProgressBar
    private lateinit var status: TextView
    private lateinit var button: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // a floating dark card, like the remote page's
        icon = TextView(this).apply {
            text = "↑"
            textSize = 22f
            gravity = Gravity.CENTER
            setTextColor(Color.WHITE)
            typeface = Typeface.DEFAULT_BOLD
            background = Ui.rounded(context, 0x330A84FF, 16f)
        }
        title = Ui.text(this, getString(R.string.sending_title), 17f, bold = true)
        name = Ui.text(this, "", 13.5f, 0x99FFFFFF.toInt()).apply { maxLines = 1; ellipsize = TextUtils.TruncateAt.MIDDLE }
        val head = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(icon, LinearLayout.LayoutParams(dp(48), dp(48)))
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                addView(title)
                addView(name)
            }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(14) })
        }
        bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 1000
            progressTintList = Ui.tint(Ui.ACCENT)
            progressBackgroundTintList = Ui.tint(0x33FFFFFF)
        }
        status = Ui.text(this, "", 13f, 0x88FFFFFF.toInt())
        button = TextView(this).apply {
            text = getString(R.string.cancel)
            textSize = 15f
            setTextColor(Ui.ACCENT)
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setPadding(dp(14), dp(10), dp(14), dp(10))
            background = Ui.rounded(context, 0x140A84FF, 14f)
            setOnClickListener { cancel.set(true); finish() }
        }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(20), dp(20), dp(16))
            minimumWidth = dp(320)
            background = Ui.rounded(context, Ui.CARD, 28f, 0x1AFFFFFF)
            addView(head)
            addView(bar, LinearLayout.LayoutParams(-1, dp(14)).apply { topMargin = dp(18) })
            addView(status, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) })
            addView(button, LinearLayout.LayoutParams(-2, -2).apply { gravity = Gravity.END; topMargin = dp(10) })
        })

        val base = Pairing.url(this)
        val uris = sharedUris(intent)
        val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()?.takeIf { it.isNotBlank() }
        when {
            base == null -> stop(getString(R.string.not_paired)) {
                startActivity(Intent(this, MainActivity::class.java))
                finish()
            }.also { button.text = getString(R.string.open_app) }
            uris.isNotEmpty() -> send(base, uris, null)
            text != null -> send(base, emptyList(), text)
            else -> stop(getString(R.string.nothing_to_send))
        }
    }

    /** Built anew by Android (another font size, say): the new card sends, this one must not too. */
    override fun onDestroy() {
        if (isChangingConfigurations) cancel.set(true)
        super.onDestroy()
    }

    private fun send(saved: String, uris: List<Uri>, text: String?) {
        if (text != null) {
            title.text = getString(R.string.copy_title)
            name.text = text.lineSequence().first()
        }
        status.text = getString(R.string.finding)
        Thread {
            // the computer may have a new address on the Wi-Fi: find it again (Discover)
            val base = Discover.fileRoute(this, saved) { cancel.get() }
            if (cancel.get()) return@Thread
            if (base == null) {
                runOnUiThread { stop(getString(if (Pairing.relay(saved) == null) R.string.need_relay else R.string.send_failed)) }
                return@Thread
            }
            Pairing.merge(saved, base).let { if (it != saved) Pairing.save(this, it) }
            if (text != null) {
                val ok = runCatching { Upload.text(base, text) }.isSuccess
                runOnUiThread { if (ok) done(getString(R.string.copied)) else stop(getString(R.string.send_failed)) }
                return@Thread
            }
            // the island asks first (Accept / Decline), like LocalSend
            val described = uris.map { Upload.describe(this, it) }
            runOnUiThread {
                name.text = if (uris.size > 1) "${described[0].first} +${uris.size - 1}" else described[0].first
                status.text = getString(R.string.waiting_ok)
            }
            val token = try {
                Upload.ask(base, described[0].first, uris.size, described.sumOf { maxOf(it.second, 0L) })
            } catch (e: Upload.RouteError) {
                val why = when (e.code) {
                    403 -> R.string.key_changed
                    502, 503, 504 -> R.string.pc_offline
                    else -> R.string.send_failed
                }
                if (!cancel.get()) runOnUiThread { stop(getString(why)) }
                return@Thread
            } catch (e: Upload.Declined) {
                runOnUiThread { stop(getString(R.string.declined)) }
                return@Thread
            } catch (e: Exception) {
                if (!cancel.get()) runOnUiThread { stop(getString(R.string.send_failed)) }
                return@Thread
            }
            var failed: String? = null
            for ((i, uri) in uris.withIndex()) {
                if (cancel.get()) return@Thread
                val label = Upload.describe(this, uri).first
                runOnUiThread {
                    name.text = label
                    status.text = getString(R.string.sending, i + 1, uris.size)
                    bar.progress = 0
                }
                var last = 0L
                try {
                    Upload.send(this, base, uri, token, cancel) { sent, total ->
                        val now = System.currentTimeMillis()
                        if (now - last > 100 || sent == total) {
                            last = now
                            runOnUiThread { bar.progress = if (total > 0) (sent * 1000 / total).toInt() else 0 }
                        }
                    }
                } catch (e: Upload.TooBig) {
                    failed = getString(R.string.too_big)
                } catch (e: Exception) {
                    if (cancel.get()) return@Thread
                    failed = getString(R.string.send_failed)
                    break
                }
            }
            runOnUiThread {
                if (failed != null) stop(failed!!) else done(getString(R.string.sent, uris.size))
            }
        }.start()
    }

    /** The green tick, then close. */
    private fun done(message: String) {
        bar.progress = 1000
        bar.progressTintList = Ui.tint(Ui.OK)
        icon.text = "✓"
        icon.background = Ui.rounded(this, 0x3330D158, 16f)
        icon.scaleX = 0.6f
        icon.scaleY = 0.6f
        icon.animate().scaleX(1f).scaleY(1f).setDuration(260)
            .setInterpolator(android.view.animation.OvershootInterpolator(2.5f)).start()
        status.text = message
        button.text = getString(R.string.close)
        button.setOnClickListener { finish() }
        window.decorView.postDelayed({ if (!isFinishing) finish() }, 1400)
    }

    /** Show a message and turn the button into "Close" (or [action]). */
    private fun stop(message: String, action: (() -> Unit)? = null) {
        status.text = message
        status.setTextColor(0xEEFFFFFF.toInt())
        bar.visibility = android.view.View.GONE
        icon.text = "!"
        icon.setTextColor(Ui.WARN)
        icon.background = Ui.rounded(this, 0x33FF9F0A, 16f)
        button.text = getString(R.string.close)
        button.setOnClickListener { action?.invoke() ?: finish() }
    }

    private fun sharedUris(i: Intent): List<Uri> = when (i.action) {
        Intent.ACTION_SEND -> listOfNotNull(extra(i))
        Intent.ACTION_SEND_MULTIPLE -> extras(i)
        else -> emptyList()
    }

    @Suppress("DEPRECATION")
    private fun extra(i: Intent): Uri? =
        if (Build.VERSION.SDK_INT >= 33) i.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
        else i.getParcelableExtra<Parcelable>(Intent.EXTRA_STREAM) as? Uri

    @Suppress("DEPRECATION")
    private fun extras(i: Intent): List<Uri> =
        if (Build.VERSION.SDK_INT >= 33) i.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java) ?: emptyList()
        else i.getParcelableArrayListExtra<Parcelable>(Intent.EXTRA_STREAM)?.filterIsInstance<Uri>() ?: emptyList()

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
}
