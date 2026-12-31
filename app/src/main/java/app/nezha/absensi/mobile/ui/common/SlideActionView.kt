package app.nezha.absensi.mobile.ui.common
import android.animation.ObjectAnimator
import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Typeface
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.util.AttributeSet
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.animation.LinearInterpolator
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.R
import kotlin.math.max
import kotlin.math.min

/**
 * Slide reusable "geser untuk aksi" (istirahat mulai/selesai), besar
 * dan mudah dipakai karyawan: fill warna mengikuti jari, haptic
 * bertingkat di 25/50/75/100%, thumb membesar saat digeser, lepas di
 * tengah kembali halus. Keadaan aktif (sedang istirahat) hijau dengan
 * ikon kopi; loading spinner di thumb + geser dikunci. Aksesibel:
 * ketuk/klik aksesibilitas juga memicu aksi.
 */
class SlideActionView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : FrameLayout(context, attrs) {
    var onSlideComplete: (() -> Unit)? = null
    private val label: TextView
    private val thumb: FrameLayout
    private val thumbIcon: ImageView
    private var loading = false
    private var spinner: ObjectAnimator? = null
    private var downX = 0f
    private var startThumbX = 0f
    private var dragged = false
    private var active = false
    private var lastTick = 0
    private val track: GradientDrawable
    private val fill: View
    private val fillDrawable: GradientDrawable

    init {
        track = GradientDrawable().apply {
            cornerRadius = dp(999).toFloat()
            setColor(context.themeColor(R.color.surface))
            setStroke(dp(1), context.themeColor(R.color.hairline))
        }
        background = track
        // Fill progres: lebar mengikuti thumb saat digeser.
        fillDrawable = GradientDrawable().apply {
            cornerRadius = dp(999).toFloat()
            setColor(context.themeColor(R.color.green))
        }
        fill = View(context).apply {
            background = fillDrawable
            alpha = 0.22f
            layoutParams = LayoutParams(dp(54), LayoutParams.MATCH_PARENT)
        }
        addView(fill)
        label = TextView(context).apply {
            gravity = Gravity.CENTER; setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(context.themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            layoutParams = LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT)
        }
        addView(label)
        thumbIcon = ImageView(context).apply {
            setImageResource(R.drawable.ic_chevron_right)
            setColorFilter(context.themeColor(R.color.on_accent))
            setPadding(dp(12), dp(12), dp(12), dp(12))
            layoutParams = LayoutParams(LayoutParams.MATCH_PARENT,
                LayoutParams.MATCH_PARENT)
        }
        thumb = FrameLayout(context).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL; setColor(context.themeColor(R.color.accent))
            }
            layoutParams = LayoutParams(dp(48), dp(48)).apply {
                gravity = Gravity.CENTER_VERTICAL or Gravity.START
                marginStart = dp(3)
            }
            addView(thumbIcon)
        }
        addView(thumb)
        isFocusable = true
        isClickable = true
        // Aksesibilitas / ketuk tanpa geser tetap bisa memicu.
        setOnClickListener { if (!loading && isEnabled) complete() }
    }

    /** Sedang istirahat: track hijau muda, thumb hijau, ikon kopi.
     *  Belum istirahat: track permukaan, thumb aksen, ikon chevron. */
    fun setActive(value: Boolean) {
        if (active == value) return
        active = value
        paintState()
    }
    private fun paintState() {
        val green = context.themeColor(R.color.green)
        track.setColor(if (active) blend(green,
            context.themeColor(R.color.surface), 0.16f)
            else context.themeColor(R.color.surface))
        track.setStroke(dp(1), if (active) green
            else context.themeColor(R.color.hairline))
        (thumb.background as? GradientDrawable)?.setColor(
            if (active) green else context.themeColor(R.color.accent))
        if (!loading) {
            thumbIcon.setImageResource(
                if (active) R.drawable.ic_coffee else R.drawable.ic_chevron_right)
            thumbIcon.setColorFilter(context.themeColor(R.color.on_accent))
        }
        label.setTextColor(if (active) green
            else context.themeColor(R.color.text))
    }
    private fun blend(fg: Int, bg: Int, ratio: Float): Int {
        fun ch(a: Int, b: Int) = (a * ratio + b * (1 - ratio)).toInt()
        return Color.rgb(ch(Color.red(fg), Color.red(bg)),
            ch(Color.green(fg), Color.green(bg)),
            ch(Color.blue(fg), Color.blue(bg)))
    }
    private fun setProgress(fraction: Float) {
        val f = fraction.coerceIn(0f, 1f)
        fill.layoutParams = LayoutParams(
            (dp(54) + (width - dp(54)) * f).toInt(),
            LayoutParams.MATCH_PARENT)
        fill.alpha = 0.22f + 0.35f * f
        val tick = (f * 4).toInt().coerceAtMost(4)
        if (tick > lastTick && f > 0f) {
            lastTick = tick
            performHapticFeedback(
                if (tick >= 4) HapticFeedbackConstants.LONG_PRESS
                else HapticFeedbackConstants.CLOCK_TICK)
        }
        if (f == 0f) lastTick = 0
    }

    fun setLabel(text: String) {
        if (!loading) label.text = text
        contentDescription = "$text. Geser ke kanan atau ketuk untuk menjalankan."
    }

    fun setSlideLoading(value: Boolean, loadingText: String = "Memproses…") {
        loading = value
        if (value) {
            label.text = loadingText
            thumb.animate().x(dp(3).toFloat()).setDuration(160).start()
            val drawable = ContextCompat.getDrawable(
                context, R.drawable.ic_loading_spinner)
            thumbIcon.setImageDrawable(drawable)
            thumbIcon.setColorFilter(context.themeColor(R.color.on_accent))
            spinner?.cancel()
            if (drawable != null) spinner = ObjectAnimator.ofInt(
                drawable, "level", 0, 10000).apply {
                duration = 800; repeatCount = ValueAnimator.INFINITE
                interpolator = LinearInterpolator(); start()
            }
        } else {
            spinner?.cancel(); spinner = null
            paintState()
            setProgress(0f)
            thumb.animate().x(dp(3).toFloat()).setDuration(160).start()
        }
        alpha = if (isEnabled || value) 1f else 0.45f
    }

    override fun setEnabled(enabled: Boolean) {
        super.setEnabled(enabled)
        alpha = if (enabled || loading) 1f else 0.45f
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!isEnabled || loading) return super.onTouchEvent(event)
        val maxX = max(dp(3).toFloat(), width - thumb.width - dp(3).toFloat())
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = event.x; startThumbX = thumb.x; dragged = false
                lastTick = 0
                parent?.requestDisallowInterceptTouchEvent(true)
                performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                thumb.animate().scaleX(1.12f).scaleY(1.12f)
                    .setDuration(120).start()
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val dx = event.x - downX
                if (kotlin.math.abs(dx) > dp(8)) dragged = true
                thumb.x = min(maxX, max(dp(3).toFloat(), startThumbX + dx))
                val fraction = (thumb.x - dp(3)) / max(1f, maxX - dp(3))
                label.alpha = 1f - 0.65f * fraction
                setProgress(fraction)
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                label.alpha = 1f
                thumb.animate().scaleX(1f).scaleY(1f).setDuration(160).start()
                val reached = thumb.x >= maxX - dp(6)
                when {
                    reached -> complete()
                    !dragged -> { setProgress(0f); performClick() }
                    else -> {
                        // Kembali halus; fill ikut menyusut.
                        val from = (thumb.x - dp(3)) /
                            max(1f, maxX - dp(3))
                        thumb.animate().x(dp(3).toFloat())
                            .setDuration(220)
                            .setUpdateListener {
                                setProgress(from *
                                    (1f - it.animatedFraction))
                            }.start()
                    }
                }
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    private fun complete() {
        performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        onSlideComplete?.invoke()
    }

    override fun onDetachedFromWindow() {
        spinner?.cancel(); spinner = null
        super.onDetachedFromWindow()
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()
}
