package io.github.nameisminh.mig

import android.app.Activity
import android.app.Dialog
import android.graphics.Color
import android.graphics.Typeface
import android.text.TextUtils
import android.text.format.Formatter
import android.view.Gravity
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView

/** The files on the computer's shelf, in a panel from the bottom: tap one, or take them all. */
class Sheet(private val a: Activity, private val take: (List<Upload.ShelfFile>) -> Unit) : Dialog(a, R.style.Mig_Sheet) {
    private val body = FrameLayout(a)

    init {
        val box = LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL
            isClickable = true // a tap on the panel is not a tap outside it
            setPadding(dp(20), dp(12), dp(20), dp(24))
            background = Ui.rounded(a, 0xFF17171F.toInt(), 28f, Ui.LINE)
            addView(android.view.View(a).apply { background = Ui.rounded(a, 0x33FFFFFF, 3f) },
                LinearLayout.LayoutParams(dp(40), dp(5)).apply { gravity = Gravity.CENTER_HORIZONTAL })
            addView(Ui.text(a, a.getString(R.string.receive_pc), 20f, bold = true), top(16))
            addView(body, top(14))
        }
        setContentView(FrameLayout(a).apply {
            setPadding(dp(8), dp(48), dp(8), dp(8))
            setOnClickListener { dismiss() }
            addView(box, FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM))
        })
        window?.setLayout(-1, -1)
        body.addView(ProgressBar(a).apply { indeterminateTintList = Ui.tint(Ui.ACCENT) },
            FrameLayout.LayoutParams(dp(36), dp(36), Gravity.CENTER).apply { topMargin = dp(20); bottomMargin = dp(28) })
    }

    fun message(text: String) {
        body.removeAllViews()
        body.addView(LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL
            addView(Ui.text(a, text, 15f, 0xBBFFFFFF.toInt()))
            addView(Ui.button(a, a.getString(R.string.close), false) { dismiss() }, top(20))
        })
    }

    fun files(items: List<Upload.ShelfFile>) {
        val rows = items.map { row(it) }
        val list = LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL
            rows.forEach { addView(it, top(8)) }
        }
        body.removeAllViews()
        body.addView(LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL
            // as tall as its rows, up to half the screen
            addView(object : ScrollView(a) {
                override fun onMeasure(w: Int, h: Int) = super.onMeasure(
                    w, MeasureSpec.makeMeasureSpec(a.resources.displayMetrics.heightPixels / 2, MeasureSpec.AT_MOST)
                )
            }.apply { addView(list, ViewGroup.LayoutParams(-1, -2)) })
            if (items.size > 1) addView(Ui.button(a, a.getString(R.string.take_all, items.size), true) {
                take(items)
                dismiss()
            }, top(16))
        })
    }

    private fun row(f: Upload.ShelfFile) = LinearLayout(a).apply {
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(12), dp(12), dp(14), dp(12))
        background = Ui.rounded(a, 0x0FFFFFFF, 18f)
        addView(TextView(a).apply {
            text = f.name.substringAfterLast('.', "").take(4).uppercase().ifEmpty { "?" }
            textSize = 11f
            gravity = Gravity.CENTER
            maxLines = 1
            setTextColor(0xFF5AB0FF.toInt())
            typeface = Typeface.DEFAULT_BOLD
            background = Ui.rounded(a, 0x2E5AB0FF, 13f)
        }, LinearLayout.LayoutParams(dp(42), dp(42)))
        addView(LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL
            addView(Ui.text(a, f.name, 15f).apply { maxLines = 1; ellipsize = TextUtils.TruncateAt.MIDDLE })
            addView(Ui.text(a, Formatter.formatFileSize(a, f.size), 12.5f, 0x88FFFFFF.toInt()))
        }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(12); rightMargin = dp(10) })
        val mark = ImageView(a).apply { setImageResource(R.drawable.ic_receive); imageTintList = Ui.tint(Color.WHITE) }
        addView(mark, LinearLayout.LayoutParams(dp(22), dp(22)))
        Ui.press(this)
        setOnClickListener {
            take(listOf(f))
            mark.setImageResource(R.drawable.ic_check)
            mark.imageTintList = Ui.tint(Ui.OK)
            isClickable = false
        }
    }

    private fun top(v: Int) = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(v) }
    private fun dp(v: Int) = Ui.dpi(a, v)
}
