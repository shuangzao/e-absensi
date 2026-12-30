package app.nezha.absensi.mobile.ui.common
import android.graphics.Color
import android.view.LayoutInflater
import android.widget.LinearLayout
import android.widget.TextView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.databinding.ItemChipBinding

/** Baris chip pilihan (filter riwayat, jenis izin) gaya Threads. */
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
                if (selected != index) { selected = index; render(); onSelect(index) }
                Anim.press(chip)
            }
            views.add(chip); container.addView(chip)
        }
        render()
    }
    fun select(index: Int) { selected = index; render() }
    private fun render() {
        views.forEachIndexed { index, chip ->
            val active = index == selected
            chip.setBackgroundResource(if (active) R.drawable.bg_chip_active else R.drawable.bg_chip)
            chip.setTextColor(Color.parseColor(if (active) "#FFFFFF" else "#000000"))
        }
    }
}
