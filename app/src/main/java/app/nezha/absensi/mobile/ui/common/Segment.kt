package app.nezha.absensi.mobile.ui.common
import android.graphics.Color
import android.widget.TextView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim

/** Segmented control Threads: pill hitam untuk pilihan aktif. */
object Segment {
    fun render(left: TextView, right: TextView, leftSelected: Boolean) {
        listOf(left to leftSelected, right to !leftSelected).forEach { (view, selected) ->
            view.setBackgroundResource(if (selected) R.drawable.bg_chip_active else 0)
            view.setTextColor(Color.parseColor(if (selected) "#FFFFFF" else "#737373"))
        }
    }
    fun select(left: TextView, right: TextView, leftSelected: Boolean) {
        render(left, right, leftSelected)
        Anim.press(if (leftSelected) left else right)
    }
}
