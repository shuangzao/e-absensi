package app.nezha.absensi.mobile.ui.common

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.os.Build
import android.util.AttributeSet
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.view.animation.OvershootInterpolator
import android.view.animation.PathInterpolator
import android.widget.Checkable
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.R
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Komponen kontrol custom gaya Threads (perintah Dadan): switch, checkbox,
 * radio, dan slider digambar sendiri dari token tema standar
 * (background/surface/surface2/surface3/hairline/accent/on_accent) sehingga
 * light/dark konsisten, full animated (thumb mengalir + squash-stretch,
 * centang tergambar, titik radio membesar, slider mengikuti jari), haptic
 * halus, dan granular — hanya view ini yang invalidate, elemen lain diam.
 * Ringan untuk HP 32-bit: canvas sederhana, tanpa alokasi di onDraw.
 */
private val easeOut = PathInterpolator(0.2f, 0f, 0f, 1f)

private fun View.dp(value: Float): Float = value * resources.displayMetrics.density

private fun lerpColor(from: Int, to: Int, fraction: Float): Int {
    val f = fraction.coerceIn(0f, 1f)
    fun channel(a: Int, b: Int) = (a + (b - a) * f).roundToInt()
    return Color.argb(
        channel(Color.alpha(from), Color.alpha(to)),
        channel(Color.red(from), Color.red(to)),
        channel(Color.green(from), Color.green(to)),
        channel(Color.blue(from), Color.blue(to)))
}

/** Basis Checkable teranimasi: progress 0..1 digerakkan animator. */
abstract class ThreadsCheckableView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : View(context, attrs), Checkable {

    protected var progress: Float = 0f
        private set
    private var checkedState = false
    private var animator: ValueAnimator? = null
    private var listener: ((View, Boolean) -> Unit)? = null

    init {
        isClickable = true
        isFocusable = true
    }

    fun setOnCheckedChangeListener(l: ((View, Boolean) -> Unit)?) { listener = l }

    override fun isChecked(): Boolean = checkedState

    override fun setChecked(checked: Boolean) = setChecked(checked, animate = true)

    fun setChecked(checked: Boolean, animate: Boolean) {
        if (checkedState == checked && progress == if (checked) 1f else 0f) return
        checkedState = checked
        refreshDrawableState()
        if (animate) animateTo(if (checked) 1f else 0f) else {
            animator?.cancel(); progress = if (checked) 1f else 0f; invalidate()
        }
        listener?.invoke(this, checked)
    }

    /** Ubah tanpa memicu listener (mis. revert validasi). */
    fun setCheckedSilently(checked: Boolean, animate: Boolean = true) {
        val saved = listener; listener = null
        setChecked(checked, animate); listener = saved
    }

    override fun toggle() = setChecked(!checkedState)

    protected fun animateTo(target: Float) {
        animator?.cancel()
        animator = ValueAnimator.ofFloat(progress, target).apply {
            duration = 280
            interpolator = OvershootInterpolator(1.1f)
            addUpdateListener { progress = it.animatedValue as Float; invalidate() }
            start()
        }
    }

    protected fun setProgressDirect(value: Float) {
        animator?.cancel(); progress = value.coerceIn(0f, 1f); invalidate()
    }

    override fun performClick(): Boolean {
        super.performClick()
        toggle()
        performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        return true
    }

    override fun onCreateAccessibilityNodeInfo(): AccessibilityNodeInfo {
        val info = super.onCreateAccessibilityNodeInfo()
        info.isCheckable = true
        info.isChecked = checkedState
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            info.stateDescription = if (checkedState) "Aktif" else "Nonaktif"
        }
        return info
    }

    override fun onDetachedFromWindow() {
        animator?.cancel(); super.onDetachedFromWindow()
    }
}

/**
 * Switch Threads 52x32dp: track surface3 -> accent, thumb on_accent yang
 * mengalir dengan squash-stretch seperti liquid; bisa digeser jari.
 */
class ThreadsSwitchView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : ThreadsCheckableView(context, attrs) {

    private val trackPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val thumbPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE; strokeWidth = dp(1f)
    }
    private val rect = RectF()
    private val offTrack = ContextCompat.getColor(context, R.color.surface3)
    private val onTrack = ContextCompat.getColor(context, R.color.accent)
    private val offThumb = ContextCompat.getColor(context, R.color.bg)
    private val onThumb = ContextCompat.getColor(context, R.color.on_accent)
    private val hairline = ContextCompat.getColor(context, R.color.hairline)
    private var downX = 0f
    private var dragging = false

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        setMeasuredDimension(
            resolveSize(dp(52f).roundToInt(), widthSpec),
            resolveSize(dp(32f).roundToInt(), heightSpec))
    }

    override fun onDraw(canvas: Canvas) {
        val p = progress.coerceIn(0f, 1f)
        val radius = height / 2f
        rect.set(0f, 0f, width.toFloat(), height.toFloat())
        trackPaint.color = lerpColor(offTrack, onTrack, p)
        if (!isEnabled) trackPaint.alpha = 90
        canvas.drawRoundRect(rect, radius, radius, trackPaint)
        strokePaint.color = lerpColor(hairline, onTrack, p)
        canvas.drawRoundRect(rect, radius, radius, strokePaint)
        // Thumb mengalir: memanjang di tengah perjalanan (liquid).
        val thumbR = radius - dp(3f)
        val travel = width - radius * 2f
        val cx = radius + travel * p
        val stretch = 1f + 0.35f * (1f - abs(p * 2f - 1f)) *
            if (progress < 0f || progress > 1f) 0.4f else 1f
        thumbPaint.color = lerpColor(offThumb, onThumb, p)
        if (!isEnabled) thumbPaint.alpha = 120
        canvas.save()
        canvas.translate(cx, radius)
        canvas.scale(stretch, 2f - stretch.coerceAtMost(1.15f))
        canvas.drawCircle(0f, 0f, thumbR, thumbPaint)
        canvas.restore()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!isEnabled) return false
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = event.x; dragging = false
                parent?.requestDisallowInterceptTouchEvent(true); return true
            }
            MotionEvent.ACTION_MOVE -> {
                if (abs(event.x - downX) > dp(4f)) dragging = true
                if (dragging) {
                    val radius = height / 2f
                    val travel = (width - radius * 2f).coerceAtLeast(1f)
                    setProgressDirect((event.x - radius) / travel)
                }
                return true
            }
            MotionEvent.ACTION_UP -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                if (dragging) {
                    val target = progress >= 0.5f
                    if (target == isChecked) animateTo(if (target) 1f else 0f)
                    else setChecked(target)
                    performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
                } else performClick()
                dragging = false; return true
            }
            MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                animateTo(if (isChecked) 1f else 0f); dragging = false; return true
            }
        }
        return super.onTouchEvent(event)
    }
}

/**
 * Checkbox Threads 26dp: kotak membulat surface -> accent, centang
 * on_accent tergambar mengikuti progress.
 */
class ThreadsCheckboxView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : ThreadsCheckableView(context, attrs) {

    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE; strokeWidth = dp(1.5f)
    }
    private val checkPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE; strokeWidth = dp(2.4f)
        strokeCap = Paint.Cap.ROUND; strokeJoin = Paint.Join.ROUND
    }
    private val rect = RectF()
    private val checkPath = Path()
    private val offFill = ContextCompat.getColor(context, R.color.surface)
    private val onFill = ContextCompat.getColor(context, R.color.accent)
    private val hairline = ContextCompat.getColor(context, R.color.hairline)
    private val checkColor = ContextCompat.getColor(context, R.color.on_accent)

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val size = dp(26f).roundToInt()
        setMeasuredDimension(resolveSize(size, widthSpec), resolveSize(size, heightSpec))
    }

    override fun onDraw(canvas: Canvas) {
        val p = progress.coerceIn(0f, 1f)
        val inset = dp(1f)
        rect.set(inset, inset, width - inset, height - inset)
        val radius = dp(8f)
        // Pop halus saat berubah.
        val scale = 1f - 0.12f * (1f - abs(p * 2f - 1f))
        canvas.save()
        canvas.translate(width / 2f, height / 2f); canvas.scale(scale, scale)
        canvas.translate(-width / 2f, -height / 2f)
        fillPaint.color = lerpColor(offFill, onFill, p)
        if (!isEnabled) fillPaint.alpha = 90
        canvas.drawRoundRect(rect, radius, radius, fillPaint)
        strokePaint.color = lerpColor(hairline, onFill, p)
        canvas.drawRoundRect(rect, radius, radius, strokePaint)
        if (p > 0.05f) {
            checkPaint.color = checkColor
            checkPaint.alpha = (255 * p).roundToInt()
            val w = width.toFloat(); val h = height.toFloat()
            checkPath.reset()
            checkPath.moveTo(w * 0.28f, h * 0.52f)
            // Dua segmen centang digambar berurutan mengikuti progress.
            val midX = w * 0.44f; val midY = h * 0.68f
            val endX = w * 0.74f; val endY = h * 0.34f
            if (p < 0.5f) {
                val t = p * 2f
                checkPath.lineTo(w * 0.28f + (midX - w * 0.28f) * t,
                    h * 0.52f + (midY - h * 0.52f) * t)
            } else {
                val t = (p - 0.5f) * 2f
                checkPath.lineTo(midX, midY)
                checkPath.lineTo(midX + (endX - midX) * t, midY + (endY - midY) * t)
            }
            canvas.drawPath(checkPath, checkPaint)
        }
        canvas.restore()
    }
}

/** Radio Threads 24dp: ring hairline -> accent, titik membesar overshoot. */
class ThreadsRadioView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : ThreadsCheckableView(context, attrs) {

    private val ringPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE; strokeWidth = dp(1.8f)
    }
    private val dotPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val hairline = ContextCompat.getColor(context, R.color.hairline)
    private val accent = ContextCompat.getColor(context, R.color.accent)

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val size = dp(24f).roundToInt()
        setMeasuredDimension(resolveSize(size, widthSpec), resolveSize(size, heightSpec))
    }

    override fun onDraw(canvas: Canvas) {
        val cx = width / 2f; val cy = height / 2f
        val ringR = width / 2f - dp(2f)
        ringPaint.color = lerpColor(hairline, accent, progress.coerceIn(0f, 1f))
        canvas.drawCircle(cx, cy, ringR, ringPaint)
        if (progress > 0.02f) {
            dotPaint.color = accent
            // Overshoot animator membuat titik sedikit membesar lalu menetap.
            canvas.drawCircle(cx, cy, ringR * 0.52f * progress, dotPaint)
        }
    }
}

/**
 * Slider Threads: track surface3, isi accent, thumb kaca accent-ring yang
 * membesar saat disentuh, tick langkah, haptic tiap langkah, nilai integer
 * dengan min/max/step. Hanya slider ini yang bergerak saat digeser.
 */
class ThreadsSliderView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : View(context, attrs) {

    var minValue: Int = 0
    var maxValue: Int = 100
    var stepValue: Int = 1
    var value: Int = 0
        private set
    var onValueChanged: ((Int, Boolean) -> Unit)? = null
    var onValueChangeFinished: ((Int) -> Unit)? = null

    private var fraction: Float = 0f
    private var thumbScale: Float = 1f
    private var animator: ValueAnimator? = null
    private val trackPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeCap = Paint.Cap.ROUND; strokeWidth = dp(5f)
    }
    private val thumbPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val thumbStroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE; strokeWidth = dp(2f)
    }
    private val tickPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val trackOff = ContextCompat.getColor(context, R.color.surface3)
    private val accent = ContextCompat.getColor(context, R.color.accent)
    private val thumbFill = ContextCompat.getColor(context, R.color.bg)
    private val tickColor = ContextCompat.getColor(context, R.color.hairline)

    init { isClickable = true; isFocusable = true }

    fun setValue(newValue: Int, animate: Boolean = true, fromUser: Boolean = false) {
        val snapped = snap(newValue)
        val changed = snapped != value
        value = snapped
        val target = fractionOf(snapped)
        if (animate) {
            animator?.cancel()
            animator = ValueAnimator.ofFloat(fraction, target).apply {
                duration = 260; interpolator = easeOut
                addUpdateListener { fraction = it.animatedValue as Float; invalidate() }
                start()
            }
        } else { animator?.cancel(); fraction = target; invalidate() }
        if (changed) onValueChanged?.invoke(value, fromUser)
    }

    private fun snap(raw: Int): Int {
        val clamped = raw.coerceIn(minValue, maxValue)
        if (stepValue <= 1) return clamped
        val steps = ((clamped - minValue).toFloat() / stepValue).roundToInt()
        return (minValue + steps * stepValue).coerceIn(minValue, maxValue)
    }

    private fun fractionOf(v: Int): Float =
        if (maxValue <= minValue) 0f
        else (v - minValue).toFloat() / (maxValue - minValue)

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        setMeasuredDimension(
            resolveSize(dp(200f).roundToInt(), widthSpec),
            resolveSize(dp(36f).roundToInt(), heightSpec))
    }

    override fun onDraw(canvas: Canvas) {
        val pad = dp(14f)
        val cy = height / 2f
        val startX = pad; val endX = width - pad
        val thumbX = startX + (endX - startX) * fraction.coerceIn(0f, 1f)
        trackPaint.color = trackOff
        canvas.drawLine(startX, cy, endX, cy, trackPaint)
        // Tick tiap langkah (bila tidak terlalu rapat).
        val steps = if (stepValue > 0) (maxValue - minValue) / stepValue else 0
        if (steps in 2..24) {
            tickPaint.color = tickColor
            for (i in 0..steps) {
                val x = startX + (endX - startX) * i / steps
                canvas.drawCircle(x, cy, dp(1.6f), tickPaint)
            }
        }
        trackPaint.color = accent
        if (!isEnabled) trackPaint.alpha = 90
        canvas.drawLine(startX, cy, thumbX, cy, trackPaint)
        thumbPaint.color = thumbFill
        thumbStroke.color = accent
        val r = dp(12f) * thumbScale
        canvas.drawCircle(thumbX, cy, r, thumbPaint)
        canvas.drawCircle(thumbX, cy, r, thumbStroke)
        canvas.drawCircle(thumbX, cy, dp(3.5f) * thumbScale, thumbStroke.apply {
            style = Paint.Style.FILL
        })
        thumbStroke.style = Paint.Style.STROKE
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!isEnabled) return false
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_MOVE -> {
                parent?.requestDisallowInterceptTouchEvent(true)
                animateThumbScale(1.18f)
                val pad = dp(14f)
                val f = ((event.x - pad) / (width - pad * 2f).coerceAtLeast(1f))
                    .coerceIn(0f, 1f)
                val raw = minValue + (f * (maxValue - minValue)).roundToInt()
                val before = value
                setValue(raw, animate = false, fromUser = true)
                if (value != before) {
                    performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                }
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                animateThumbScale(1f)
                setValue(value, animate = true, fromUser = true)
                onValueChangeFinished?.invoke(value)
                if (event.actionMasked == MotionEvent.ACTION_UP) performClick()
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    private fun animateThumbScale(target: Float) {
        ValueAnimator.ofFloat(thumbScale, target).apply {
            duration = 180; interpolator = OvershootInterpolator(1.6f)
            addUpdateListener { thumbScale = it.animatedValue as Float; invalidate() }
            start()
        }
    }

    override fun onCreateAccessibilityNodeInfo(): AccessibilityNodeInfo {
        val info = super.onCreateAccessibilityNodeInfo()
        info.className = "android.widget.SeekBar"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            info.stateDescription = value.toString()
        }
        return info
    }

    override fun onDetachedFromWindow() {
        animator?.cancel(); super.onDetachedFromWindow()
    }
}
