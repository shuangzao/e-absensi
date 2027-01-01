package app.nezha.absensi.mobile.ui.common
import android.view.LayoutInflater
import android.view.ViewGroup
import android.widget.LinearLayout
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.databinding.ItemActionBinding

/** Kartu daftar bersama (persetujuan, tukar shift, libur, antrean):
 *  ikon 3D + judul + subjudul + chip status + tombol aksi opsional. */
object ActionRows {
    fun add(
        container: LinearLayout, icon: Int, title: String, subtitle: String,
        status: String? = null,
        approveLabel: String? = null, rejectLabel: String? = null,
        onApprove: (() -> Unit)? = null, onReject: (() -> Unit)? = null,
        onClick: (() -> Unit)? = null, selected: Boolean? = null, compact: Boolean = false
    ) {
        val row = ItemActionBinding.inflate(
            LayoutInflater.from(container.context), container, false)
        row.icon.setImageResource(icon)
        if (compact) {
            val d = container.resources.displayMetrics.density
            row.icon.layoutParams = row.icon.layoutParams.apply {
                width = (28 * d).toInt(); height = (28 * d).toInt()
            }
            row.icon.setPadding((5*d).toInt(), (5*d).toInt(), (5*d).toInt(), (5*d).toInt())
            row.root.setPadding((12*d).toInt(), (10*d).toInt(), (12*d).toInt(), (10*d).toInt())
            (row.root.layoutParams as? ViewGroup.MarginLayoutParams)?.topMargin = (6*d).toInt()
        }
        row.title.text = title
        row.subtitle.text = subtitle
        row.subtitle.isVisible = subtitle.isNotBlank()
        if (selected != null) {
            row.radio.isVisible = true
            row.radio.setChecked(selected, animate = true)
        }
        row.status.isVisible = !status.isNullOrBlank()
        row.status.text = status
        if (!status.isNullOrBlank()) ListCards.applyStatusPill(row.status, status)
        val hasActions = onApprove != null || onReject != null
        row.actions.isVisible = hasActions
        if (hasActions) {
            row.approveButton.text = approveLabel ?: "Setujui"
            row.rejectButton.text = rejectLabel ?: "Tolak"
            row.approveButton.isVisible = onApprove != null
            row.rejectButton.isVisible = onReject != null
            row.approveButton.setOnClickListener { Anim.press(it); onApprove?.invoke() }
            row.rejectButton.setOnClickListener { Anim.press(it); onReject?.invoke() }
        }
        if (onClick != null) row.root.setOnClickListener { Anim.press(it); onClick() }
        container.addView(row.root)
        Granular.enterIfNew(container, "row-$title|$subtitle|$status",
            row.root, (container.childCount.coerceAtMost(8) * 40).toLong())
    }
    fun sectionTitle(container: LinearLayout, text: String) {
        val view = android.widget.TextView(container.context).apply {
            this.text = text
            setTextAppearance(app.nezha.absensi.mobile.R.style.Text_Absensi_Headline)
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(themeColor(app.nezha.absensi.mobile.R.color.text))
            layoutParams = ViewGroup.MarginLayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(16) }
        }
        container.addView(view)
    }
    private fun android.view.View.dp(value: Int): Int =
        (value * resources.displayMetrics.density).toInt()
}
