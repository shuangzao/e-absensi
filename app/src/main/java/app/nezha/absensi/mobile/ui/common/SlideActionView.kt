package app.nezha.absensi.mobile.ui.common

import android.animation.ObjectAnimator
import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.util.AttributeSet
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.animation.DecelerateInterpolator
import android.view.animation.LinearInterpolator
import android.view.animation.OvershootInterpolator
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.R
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/**
 * Slide reusable "geser untuk aksi" (istirahat mulai/selesai).
 *
 * Aksi HANYA berjalan bila thumb digeser jauh ke kanan lalu dilepas.
 * Ketuk track/label/thumb tidak pernah menjalankan aksi; ketukan hanya
 * memberi petunjuk gerak kecil pada thumb. Ini mencegah istirahat
 * terpicu tidak sengaja saat halaman disentuh atau di-scroll.
 */
class SlideActionView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : FrameLayout(context, attrs) {
    var onSlideComplete: (() -> Unit)? = null

    private val label: TextView
    private val thumb: FrameLayout
    private val thumbIcon: ImageView
    private val track = GradientDrawable()
    private val fillDrawable = GradientDrawable()
    private val fill: View
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop

    private var loading = false
    private var active = false
    private var completing = false
    private var spinner: ObjectAnimator? = null
    private var downX = 0f
    private var downY = 0f
    private var startThumbX = 0f
    private var dragging = false
    private var horizontalLocked = false
    private var lastTick = 0
    private var activePointerId = MotionEvent.INVALID_POINTER_ID

    init {
        track.cornerRadius = dp(999).toFloat()
        background = track

        fillDrawable.cornerRadius = dp(999).toFloat()
        fill = View(context).apply {
            background = fillDrawable
            layoutParams = LayoutParams(LayoutParams.MATCH_PARENT,
                LayoutParams.MATCH_PARENT)
            pivotX = 0f; scaleX = 0f
        }
        addView(fill)

        label = TextView(context).apply {
            gravity = Gravity.CENTER
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTypeface(typeface, Typeface.BOLD)
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            setPadding(dp(64), 0, dp(20), 0)
            layoutParams = LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT)
        }
        addView(label)

        thumbIcon = ImageView(context).apply {
            setImageResource(R.drawable.ic_chevron_right)
            setPadding(dp(13), dp(13), dp(13), dp(13))
            layoutParams = LayoutParams(
                LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT)
        }
        thumb = FrameLayout(context).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
            }
            elevation = dp(2).toFloat()
            layoutParams = LayoutParams(dp(48), dp(48)).apply {
                gravity = Gravity.CENTER_VERTICAL or Gravity.START
                marginStart = dp(4)
            }
            addView(thumbIcon)
        }
        addView(thumb)

        isFocusable = true
        // Bukan tombol klik. Sentuhan ditangani gestur geser di bawah.
        isClickable = false
        paintState()
    }

    /** Sedang istirahat: aksen hijau. Belum: aksen Threads hitam/putih. */
    fun setActive(value: Boolean) {
        if (active == value) return
        active = value
        paintState()
    }

    private fun paintState() {
        val enabledNow = isEnabled && !loading
        val green = context.themeColor(R.color.green)
        val accent = if (active) green else context.themeColor(R.color.accent)
        // Track memakai bg (putih di light, hitam di dark), sedangkan
        // card induk memakai surface. Keduanya selalu terpisah jelas.
        val trackColor = when {
            !enabledNow -> context.themeColor(R.color.surface2)
            active -> blend(green, context.themeColor(R.color.bg), 0.14f)
            else -> context.themeColor(R.color.bg)
        }
        track.setColor(trackColor)
        track.setStroke(dp(1), when {
            !enabledNow -> context.themeColor(R.color.hairline)
            active -> blend(green, context.themeColor(R.color.hairline), 0.55f)
            else -> context.themeColor(R.color.hairline)
        })
        fillDrawable.setColor(green)
        (thumb.background as? GradientDrawable)?.setColor(
            if (enabledNow) accent else context.themeColor(R.color.surface3))
        if (!loading) {
            thumbIcon.setImageResource(
                if (active) R.drawable.ic_coffee else R.drawable.ic_chevron_right)
        }
        thumbIcon.setColorFilter(
            if (enabledNow) context.themeColor(R.color.on_accent)
            else context.themeColor(R.color.muted))
        // Label tetap terbaca saat nonaktif, tidak ikut memudar bersama
        // seluruh kontrol seperti sebelumnya.
        label.setTextColor(when {
            !enabledNow -> context.themeColor(R.color.muted)
            active -> green
            else -> context.themeColor(R.color.text)
        })
        alpha = 1f
    }

    private fun blend(fg: Int, bg: Int, ratio: Float): Int {
        fun ch(a: Int, b: Int) = (a * ratio + b * (1 - ratio)).toInt()
        return Color.rgb(
            ch(Color.red(fg), Color.red(bg)),
            ch(Color.green(fg), Color.green(bg)),
            ch(Color.blue(fg), Color.blue(bg)))
    }

    private fun maxThumbX(): Float =
        max(dp(4).toFloat(), width - thumb.width - dp(4).toFloat())

    private fun fractionFor(x: Float): Float =
        ((x - dp(4)) / max(1f, maxThumbX() - dp(4))).coerceIn(0f, 1f)

    private fun setProgress(fraction: Float) {
        val f = fraction.coerceIn(0f, 1f)
        // Fill via scaleX (tanpa relayout tiap gerakan jari = tanpa lag).
        fill.scaleX = if (width > 0)
            ((dp(56) + (width - dp(56)) * f) / width).coerceIn(0f, 1f)
            else 0f
        fill.alpha = if (f == 0f) 0f else 0.16f + 0.34f * f
        thumbIcon.translationX = dp(3) * f
        label.alpha = 1f - 0.72f * f
        label.translationX = dp(10) * f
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
        contentDescription = "$text. Geser tombol ke kanan sampai ujung."
    }

    fun setSlideLoading(value: Boolean, loadingText: String = "Memproses…") {
        loading = value
        completing = false
        if (value) {
            label.text = loadingText
            val drawable = ContextCompat.getDrawable(
                context, R.drawable.ic_loading_spinner)
            thumbIcon.setImageDrawable(drawable)
            spinner?.cancel()
            if (drawable != null) spinner = ObjectAnimator.ofInt(
                drawable, "level", 0, 10000).apply {
                duration = 800
                repeatCount = ValueAnimator.INFINITE
                interpolator = LinearInterpolator()
                start()
            }
        } else {
            spinner?.cancel(); spinner = null
        }
        paintState()
        animateThumbTo(dp(4).toFloat(), 180)
    }

    override fun setEnabled(enabled: Boolean) {
        super.setEnabled(enabled)
        if (!enabled) {
            dragging = false
            horizontalLocked = false
            parent?.requestDisallowInterceptTouchEvent(false)
            animateThumbTo(dp(4).toFloat(), 160)
        }
        paintState()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!isEnabled || loading || completing) return false
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                // Hanya area thumb yang bisa memulai geseran. Sentuhan
                // di track/label tidak menjalankan apa pun.
                val thumbLeft = thumb.x - dp(8)
                val thumbRight = thumb.x + thumb.width + dp(16)
                if (event.x !in thumbLeft..thumbRight) {
                    hintNudge()
                    return true
                }
                thumb.animate().cancel()
                activePointerId = event.getPointerId(0)
                downX = event.x
                downY = event.y
                startThumbX = thumb.x
                dragging = false
                horizontalLocked = false
                lastTick = 0
                thumb.animate().scaleX(1.08f).scaleY(1.08f)
                    .setDuration(110).start()
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val idx = event.findPointerIndex(activePointerId)
                if (idx < 0) return true
                val dx = event.getX(idx) - downX
                val dy = event.getY(idx) - downY
                if (!horizontalLocked) {
                    if (abs(dx) <= touchSlop && abs(dy) <= touchSlop) return true
                    if (abs(dy) > abs(dx)) {
                        // Gerakan vertikal: batalkan, jangan picu aksi.
                        resetThumb()
                        return true
                    }
                    horizontalLocked = true
                    dragging = true
                    parent?.requestDisallowInterceptTouchEvent(true)
                }
                if (dragging) {
                    thumb.x = min(maxThumbX(),
                        max(dp(4).toFloat(), startThumbX + dx))
                    setProgress(fractionFor(thumb.x))
                }
                return true
            }
            MotionEvent.ACTION_POINTER_UP -> {
                // Jari kedua lepas tidak mengganggu geseran jari utama.
                if (event.getPointerId(event.actionIndex) == activePointerId)
                    return onTouchEvent(MotionEvent.obtain(event).apply {
                        action = MotionEvent.ACTION_CANCEL })
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                activePointerId = MotionEvent.INVALID_POINTER_ID
                parent?.requestDisallowInterceptTouchEvent(false)
                thumb.animate().scaleX(1f).scaleY(1f).setDuration(140).start()
                val fraction = fractionFor(thumb.x)
                when {
                    event.actionMasked == MotionEvent.ACTION_UP &&
                        dragging && SlideLogic.shouldComplete(fraction) -> complete()
                    dragging -> resetThumb()
                    else -> {
                        // Ketuk thumb saja: petunjuk, bukan aksi.
                        setProgress(0f)
                        hintNudge()
                    }
                }
                dragging = false
                horizontalLocked = false
                return true
            }
        }
        return false
    }

    private fun hintNudge() {
        if (loading || completing) return
        performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        thumb.animate().cancel()
        thumb.animate().x(dp(18).toFloat()).setDuration(110)
            .setInterpolator(DecelerateInterpolator())
            .withEndAction {
                thumb.animate().x(dp(4).toFloat()).setDuration(220)
                    .setInterpolator(OvershootInterpolator(1.4f)).start()
            }.start()
    }

    private fun resetThumb() = animateThumbTo(dp(4).toFloat(), 240)

    private fun animateThumbTo(target: Float, duration: Long) {
        val from = fractionFor(thumb.x)
        val to = fractionFor(target)
        thumb.animate().cancel()
        thumb.animate().x(target).setDuration(if (reducedMotion()) 0 else duration)
            .setInterpolator(OvershootInterpolator(0.9f))
            .setUpdateListener {
                val f = from + (to - from) * it.animatedFraction
                setProgress(f)
            }
            .withEndAction {
                if (target == dp(4).toFloat()) setProgress(0f)
            }.start()
    }

    private fun complete() {
        if (completing) return
        completing = true
        performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        val from = fractionFor(thumb.x)
        thumb.animate().cancel()
        thumb.animate().x(maxThumbX()).setDuration(130)
            .setInterpolator(DecelerateInterpolator())
            .setUpdateListener {
                setProgress(from + (1f - from) * it.animatedFraction)
            }
            .withEndAction {
                setProgress(1f)
                onSlideComplete?.invoke()
                // Bila pemanggil tidak masuk loading (mis. gagal validasi),
                // kontrol tidak terkunci selamanya.
                postDelayed({
                    if (!loading) {
                        completing = false
                        resetThumb()
                    }
                }, 450)
            }.start()
    }

    override fun onDetachedFromWindow() {
        spinner?.cancel(); spinner = null
        super.onDetachedFromWindow()
    }

    private fun reducedMotion(): Boolean = try {
        android.provider.Settings.Global.getFloat(
            context.contentResolver,
            android.provider.Settings.Global.ANIMATOR_DURATION_SCALE,
            1f) == 0f
    } catch (e: Exception) { false }
    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()
}

/** Logika ambang murni, teruji unit: sukses hanya >=86%. */
object SlideLogic {
    const val THRESHOLD = 0.86f
    fun shouldComplete(fraction: Float): Boolean = fraction >= THRESHOLD
}
