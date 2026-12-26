package io.github.nameisminh.mig

import android.animation.ValueAnimator
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.TextView

/** The app's look, shared by every screen: the same cards as the remote page, dark or light. */
object Ui {
    /** Set by each screen as it is built (LookActivity). */
    var light = false
    private fun pick(dark: Long, bright: Long) = (if (light) bright else dark).toInt()
    val BG get() = pick(0xFF0B0B10, 0xFFF3F4F8)
    private val TOP get() = pick(0xFF1C2747, 0xFFCFE0FF)
    val CARD get() = pick(0xFF15151C, 0xFFFFFFFF)
    val INK get() = pick(0xFFFFFFFF, 0xFF15151C)
    val LINE get() = veil(if (light) 0x14 else 0x12)
    const val ACCENT = 0xFF0A84FF.toInt()
    val OK get() = pick(0xFF30D158, 0xFF1C9A43)
    val WARN get() = pick(0xFFFF9F0A, 0xFFA85800)

    /** Fainter words (dark on light needs a little more of it), and a film over what is behind. */
    fun ink(alpha: Int) = veil(if (light) alpha + (255 - alpha) / 5 else alpha)
    fun veil(alpha: Int) = (INK and 0xFFFFFF) or (alpha shl 24)

    /** A bright colour, dark enough to be seen on white. */
    fun deep(color: Int) = if (light) androidx.core.graphics.ColorUtils.blendARGB(color, Color.BLACK, 0.24f) else color

    fun dp(ctx: Context, v: Float) = v * ctx.resources.displayMetrics.density
    fun dpi(ctx: Context, v: Int) = dp(ctx, v.toFloat()).toInt()

    /** The page background: a blue glow at the top fading into near-black. */
    fun screen(ctx: Context) = GradientDrawable(
        GradientDrawable.Orientation.TOP_BOTTOM, intArrayOf(TOP, BG, BG, BG)
    )

    fun rounded(ctx: Context, color: Int, radius: Float, stroke: Int = 0) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = dp(ctx, radius)
        if (stroke != 0) setStroke(dpi(ctx, 1), stroke)
    }

    fun text(ctx: Context, s: CharSequence, size: Float, color: Int = INK, bold: Boolean = false) =
        TextView(ctx).apply {
            text = s
            textSize = size
            setTextColor(color)
            if (bold) typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            setLineSpacing(0f, 1.15f)
        }

    /** A big rounded button: white with black text (primary; the other way round when light) or a quiet glass one. */
    fun button(ctx: Context, label: String, primary: Boolean, onClick: () -> Unit) = TextView(ctx).apply {
        text = label
        textSize = 16f
        gravity = Gravity.CENTER
        typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
        setPadding(dpi(ctx, 18), dpi(ctx, 15), dpi(ctx, 18), dpi(ctx, 15))
        setTextColor(if (primary) BG else INK)
        background = rounded(ctx, if (primary) INK else veil(0x14), 28f, if (primary) 0 else LINE)
        isClickable = true
        isFocusable = true
        stateListAnimator = null
        press(this)
        setOnClickListener { onClick() }
    }

    /** Shrinks a little under the finger. */
    @android.annotation.SuppressLint("ClickableViewAccessibility") // the click itself is left to the view
    fun press(view: View) = view.setOnTouchListener { v, e ->
        when (e.actionMasked) {
            android.view.MotionEvent.ACTION_DOWN -> v.animate().scaleX(0.96f).scaleY(0.96f).setDuration(90).start()
            android.view.MotionEvent.ACTION_UP, android.view.MotionEvent.ACTION_CANCEL ->
                v.animate().scaleX(1f).scaleY(1f).setDuration(140).start()
        }
        false
    }

    /** One numbered step of the pairing guide. */
    fun step(ctx: Context, n: Int, s: String) = LinearLayout(ctx).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dpi(ctx, 14), dpi(ctx, 12), dpi(ctx, 16), dpi(ctx, 12))
        background = rounded(ctx, CARD, 18f, LINE)
        addView(TextView(ctx).apply {
            text = n.toString()
            textSize = 13f
            gravity = Gravity.CENTER
            setTextColor(Color.WHITE)
            typeface = Typeface.DEFAULT_BOLD
            background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(ACCENT) }
        }, LinearLayout.LayoutParams(dpi(ctx, 26), dpi(ctx, 26)))
        addView(text(ctx, s, 14.5f, ink(0xDD)), LinearLayout.LayoutParams(0, -2, 1f).apply {
            leftMargin = dpi(ctx, 14)
        })
    }

    /** The two buttons for the look: light or dark, and the language. */
    fun look(a: LookActivity) = LinearLayout(a).apply {
        gravity = Gravity.CENTER_VERTICAL
        addView(TextView(a).apply {
            text = Look.lang(a).uppercase()
            textSize = 13f
            gravity = Gravity.CENTER
            setTextColor(INK)
            typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
            background = android.graphics.drawable.InsetDrawable(rounded(a, veil(0x14), 16f), 0, dpi(a, 8), 0, dpi(a, 8))
            contentDescription = a.getString(R.string.language)
            press(this)
            setOnClickListener { Look.menu(a, it) }
        }, LinearLayout.LayoutParams(dpi(a, 44), dpi(a, 48)))
        addView(android.widget.ImageView(a).apply {
            setImageResource(if (light) R.drawable.ic_moon else R.drawable.ic_sun)
            imageTintList = tint(INK)
            scaleType = android.widget.ImageView.ScaleType.CENTER_INSIDE
            setPadding(dpi(a, 11), dpi(a, 12), dpi(a, 11), dpi(a, 12))
            contentDescription = a.getString(if (light) R.string.go_dark else R.string.go_light)
            press(this)
            setOnClickListener { Look.set(a, !light); a.fresh(sure = true) }
        }, LinearLayout.LayoutParams(dpi(a, 46), dpi(a, 48)))
    }

    fun tint(color: Int): ColorStateList = ColorStateList.valueOf(color)
}

/**
 * The mig logo: the island's black pill with two eyes that blink now and then
 * (or lie shut as two lines when [asleep]).
 */
class EyesLogo(ctx: Context, private val asleep: Boolean = false) : View(ctx) {
    private val pill = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.BLACK }
    private val rim = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        color = 0x30FFFFFF
        strokeWidth = Ui.dp(ctx, 1f)
    }
    private val eye = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFD2E8FF.toInt() }
    private val glow = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x22D2E8FF }
    private var shut = 0f
    private val blink = ValueAnimator.ofFloat(0f, 1f, 0f).apply {
        duration = 240
        addUpdateListener { shut = it.animatedValue as Float; invalidate() }
    }
    // one blink every 2.5-5 s, now and then a double one
    private val next: Runnable = object : Runnable {
        override fun run() {
            blink.start()
            val r = Math.random()
            postDelayed(this, if (r < 0.2) 380L else (2500 + r * 2500).toLong())
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (!asleep) postDelayed(next, 1200)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(next)
        blink.cancel()
        super.onDetachedFromWindow()
    }

    override fun onDraw(c: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        val r = RectF(0f, 0f, w, h)
        c.drawRoundRect(r, h / 2, h / 2, pill)
        r.inset(rim.strokeWidth / 2, rim.strokeWidth / 2)
        c.drawRoundRect(r, h / 2, h / 2, rim)
        val ew = h * 0.2f
        val eh = h * 0.42f
        for (side in intArrayOf(-1, 1)) {
            val cx = w / 2 + side * h * 0.32f
            c.drawCircle(cx, h / 2, eh * 0.75f, glow)
            if (asleep) {
                c.drawRoundRect(RectF(cx - ew, h / 2, cx + ew, h / 2 + ew * 0.6f), ew, ew, eye)
            } else {
                val eh2 = (eh * (1 - shut)).coerceAtLeast(ew * 0.5f)
                val top = h / 2 - eh / 2 + (eh - eh2) * 0.6f
                c.drawRoundRect(RectF(cx - ew / 2, top, cx + ew / 2, top + eh2), ew / 2, ew / 2, eye)
            }
        }
    }
}
