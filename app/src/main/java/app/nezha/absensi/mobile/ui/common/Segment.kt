package app.nezha.absensi.mobile.ui.common
import android.animation.ArgbEvaluator
import android.animation.ValueAnimator
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.widget.TextView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim

/** Segmented control Threads: pill accent mengalir teranimasi ke pilihan
 *  aktif, teks bertransisi warna; hanya dua segmen ini yang bergerak. */
object Segment {
    fun render(left: TextView, right: TextView, leftSelected: Boolean) {
        listOf(left to leftSelected, right to !leftSelected).forEach { (view, selected) ->
            val bgTo = if (selected) view.themeColor(R.color.accent) else Color.TRANSPARENT
            val textTo = view.themeColor(if (selected) R.color.on_accent else R.color.muted)
            val drawable = (view.background as? GradientDrawable)?.mutate() as? GradientDrawable
                ?: GradientDrawable().apply {
                    cornerRadius = 999f * view.resources.displayMetrics.density
                }
            view.background = drawable
            val bgFrom = view.getTag(R.id.chip_bg_color) as? Int
            if (bgFrom == null) {
                drawable.setColor(bgTo); view.setTextColor(textTo)
            } else {
                ValueAnimator.ofObject(ArgbEvaluator(), bgFrom, bgTo).apply {
                    duration = 280
                    addUpdateListener { drawable.setColor(it.animatedValue as Int) }
                    start()
                }
                ValueAnimator.ofObject(ArgbEvaluator(), view.currentTextColor, textTo).apply {
                    duration = 280
                    addUpdateListener { view.setTextColor(it.animatedValue as Int) }
                    start()
                }
            }
            view.setTag(R.id.chip_bg_color, bgTo)
        }
    }
    fun select(left: TextView, right: TextView, leftSelected: Boolean) {
        render(left, right, leftSelected)
        Anim.press(if (leftSelected) left else right)
    }
}
