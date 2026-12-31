package app.nezha.absensi.mobile.ui.common

import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.util.AttributeSet
import android.view.View
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.R

/**
 * Indikator menu aktif bottom nav bergaya liquid glass: kapsul kaca
 * translusen (gradien terang ke gelap, kilau specular di atas, tepi
 * terang, bayangan lembut). Gerakan mengalirnya (squash-stretch +
 * overshoot seperti air) diatur MainActivity saat berpindah tab.
 * Ringan: hanya beberapa draw sederhana, aman di HP 32-bit.
 */
class LiquidPillView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : View(context, attrs) {

    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = resources.displayMetrics.density
        color = ContextCompat.getColor(context, R.color.glass_stroke)
    }
    private val gloss = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = ContextCompat.getColor(context, R.color.glass_stroke)
        alpha = 42
    }
    private val rect = RectF()
    private val glossRect = RectF()

    init {
        // TANPA LAYER_TYPE_SOFTWARE + shadowLayer: kapsul ini bergerak
        // dan melar tiap frame saat pindah tab; layer software membuat
        // kapsul digambar ulang CPU tiap frame (patah di HP 32-bit).
        // Bayangan cukup dari elevation + outline kapsul (GPU).
        elevation = 3f * resources.displayMetrics.density
        outlineProvider = object : android.view.ViewOutlineProvider() {
            override fun getOutline(view: View, outline: android.graphics.Outline) {
                outline.setRoundRect(0, 0, view.width, view.height,
                    view.height / 2f)
            }
        }
        clipToOutline = false
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        val inset = stroke.strokeWidth
        rect.set(inset, inset, w - inset, h - inset)
        fill.shader = LinearGradient(
            0f, 0f, 0f, h.toFloat(),
            ContextCompat.getColor(context, R.color.glass_top),
            ContextCompat.getColor(context, R.color.glass_bottom),
            Shader.TileMode.CLAMP)
        // Kilau specular: elips tipis di separuh atas kapsul.
        glossRect.set(w * 0.22f, h * 0.08f, w * 0.78f, h * 0.30f)
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val radius = height / 2f
        canvas.drawRoundRect(rect, radius, radius, fill)
        canvas.drawOval(glossRect, gloss)
        canvas.drawRoundRect(rect, radius, radius, stroke)
    }
}
