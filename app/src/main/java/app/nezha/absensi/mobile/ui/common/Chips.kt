package app.nezha.absensi.mobile.ui.common
import android.animation.ArgbEvaluator
import android.animation.ValueAnimator
import android.graphics.drawable.GradientDrawable
import android.view.LayoutInflater
import android.widget.LinearLayout
import android.widget.TextView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.databinding.ItemChipBinding

/** Baris chip pilihan gaya Threads: warna aktif mengalir teranimasi,
 *  hanya chip yang berubah yang bergerak (granular). */
class Chips(
    private val container: LinearLayout,
    private val labels: List<String>,
    private val onSelect: (Int) -> Unit
) {
    var selected: Int = 0
        private set
    private val views = mutableListOf<TextView>()
    init {
        labels.forEachIndexed { index, label ->
            val chip = ItemChipBinding.inflate(
                LayoutInflater.from(container.context), container, false).chip
            chip.text = label
            chip.setOnClickListener {
                if (selected != index) { selected = index; render(animate = true); onSelect(index) }
                Anim.press(chip)
            }
            views.add(chip); container.addView(chip)
        }
        render(animate = false)
    }
    fun select(index: Int) { selected = index; render(animate = true) }
    private fun render(animate: Boolean) {
        views.forEachIndexed { index, chip ->
            val active = index == selected
            val bgTo = chip.themeColor(if (active) R.color.accent else R.color.surface)
            val textTo = chip.themeColor(if (active) R.color.on_accent else R.color.text)
            val strokeTo = chip.themeColor(if (active) R.color.accent else R.color.hairline)
            val drawable = (chip.background as? GradientDrawable)?.mutate() as? GradientDrawable
                ?: GradientDrawable().apply {
                    cornerRadius = 999f * chip.resources.displayMetrics.density
                }
            chip.background = drawable
            if (!animate) {
                drawable.setColor(bgTo)
                drawable.setStroke((1 * chip.resources.displayMetrics.density).toInt(), strokeTo)
                chip.setTextColor(textTo)
            } else {
                val bgFrom = chip.getTag(R.id.chip_bg_color) as? Int ?: bgTo
                val textFrom = chip.currentTextColor
                ValueAnimator.ofObject(ArgbEvaluator(), bgFrom, bgTo).apply {
                    duration = 260
                    addUpdateListener { drawable.setColor(it.animatedValue as Int) }
                    start()
                }
                ValueAnimator.ofObject(ArgbEvaluator(), textFrom, textTo).apply {
                    duration = 260
                    addUpdateListener { chip.setTextColor(it.animatedValue as Int) }
                    start()
                }
                drawable.setStroke((1 * chip.resources.displayMetrics.density).toInt(), strokeTo)
            }
            chip.setTag(R.id.chip_bg_color, bgTo)
        }
    }
}

/** Chip multi-pilih (survei multiple_choice): ketuk = toggle,
 *  beberapa chip bisa aktif sekaligus, granular per chip. */
class MultiChips(
    container: LinearLayout,
    labels: List<String>,
    initial: Set<Int> = emptySet(),
    private val onChange: (Set<Int>) -> Unit
) {
    val selected: MutableSet<Int> = initial.toMutableSet()
    private val views = mutableListOf<TextView>()
    init {
        labels.forEachIndexed { index, label ->
            val chip = ItemChipBinding.inflate(
                LayoutInflater.from(container.context), container, false).chip
            chip.text = label
            chip.setOnClickListener {
                if (index in selected) selected.remove(index)
                else selected.add(index)
                renderChip(index)
                onChange(selected.toSet())
                Anim.press(chip)
            }
            views.add(chip); container.addView(chip)
            renderChip(index)
        }
    }
    private fun renderChip(index: Int) {
        val chip = views[index]
        val active = index in selected
        val density = chip.resources.displayMetrics.density
        val drawable = (chip.background as? GradientDrawable)?.mutate()
            as? GradientDrawable ?: GradientDrawable().apply {
                cornerRadius = 999f * density
            }
        chip.background = drawable
        drawable.setColor(chip.themeColor(
            if (active) R.color.accent else R.color.surface))
        drawable.setStroke(density.toInt(), chip.themeColor(
            if (active) R.color.accent else R.color.hairline))
        chip.setTextColor(chip.themeColor(
            if (active) R.color.on_accent else R.color.text))
    }
}
