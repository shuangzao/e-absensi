package app.nezha.absensi.mobile.ui.common
import android.animation.ObjectAnimator
import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Typeface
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
 * Slide reusable "geser untuk aksi" (istirahat mulai/selesai):
 * thumb digeser ke kanan sampai ujung untuk memicu, lepas di tengah
 * kembali ke awal. Loading state di dalam komponen (spinner di thumb
 * + teks proses, geser dikunci), haptic saat mulai/selesai geser,
 * dan aksesibel: ketuk/klik aksesibilitas juga memicu aksi.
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

    init {
        background = GradientDrawable().apply {
            cornerRadius = dp(999).toFloat()
            setColor(context.themeColor(R.color.surface))
            setStroke(dp(1), context.themeColor(R.color.hairline))
        }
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
            thumbIcon.setImageResource(R.drawable.ic_chevron_right)
            thumbIcon.setColorFilter(context.themeColor(R.color.on_accent))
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
                parent?.requestDisallowInterceptTouchEvent(true)
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val dx = event.x - downX
                if (kotlin.math.abs(dx) > dp(8)) dragged = true
                thumb.x = min(maxX, max(dp(3).toFloat(), startThumbX + dx))
                label.alpha = 1f - 0.65f *
                    ((thumb.x - dp(3)) / max(1f, maxX - dp(3)))
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                label.alpha = 1f
                val reached = thumb.x >= maxX - dp(6)
                when {
                    reached -> complete()
                    !dragged -> performClick()
                    else -> thumb.animate().x(dp(3).toFloat())
                        .setDuration(200).start()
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
