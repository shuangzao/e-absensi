package app.nezha.absensi.mobile.ui.history
import android.view.LayoutInflater
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.AttendanceRecord
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.databinding.ItemAttendanceBinding

class HistoryAdapter(
    private val onClick: (AttendanceRecord, android.view.View, Int) -> Unit = { _, _, _ -> }
) : RecyclerView.Adapter<HistoryAdapter.Holder>() {
    private var items: List<AttendanceRecord> = emptyList()
    fun submit(list: List<AttendanceRecord>) { items = list; notifyDataSetChanged() }
    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = Holder(
        ItemAttendanceBinding.inflate(LayoutInflater.from(parent.context), parent, false))
    override fun getItemCount() = items.size
    override fun onBindViewHolder(holder: Holder, position: Int) {
        val item = items[position]
        val b = holder.binding
        b.date.text = Format.dateLong(item.date ?: item.checkIn)
        val times = "Masuk ${Format.timeOf(item.checkIn)} · Pulang ${Format.timeOf(item.checkOut)}" +
            (item.workMinutes?.let { " · ${Format.duration(it)}" } ?: "") +
            (item.lateMinutes?.takeIf { it > 0 }?.let { " · telat $it mnt" } ?: "")
        b.times.text = times
        val breakMinutes = item.breakMinutes
            ?: Format.minutesBetween(item.breakStart, item.breakEnd)
        b.breakLine.isVisible = !item.breakStart.isNullOrBlank()
        b.breakLine.text = when {
            item.breakStart.isNullOrBlank() -> ""
            item.breakEnd.isNullOrBlank() ->
                "Istirahat mulai ${Format.timeOf(item.breakStart)} · belum selesai"
            else -> "Istirahat ${Format.timeOf(item.breakStart)}–" +
                "${Format.timeOf(item.breakEnd)}" +
                (breakMinutes?.let { " · ${Format.duration(it)}" } ?: "")
        }
        b.status.text = Format.statusLabel(item.status ?: when {
            !item.checkOut.isNullOrBlank() -> "present"
            !item.checkIn.isNullOrBlank() -> "checked_in"
            else -> null
        })
        b.icon.setImageResource(when (item.status?.lowercase()) {
            "late", "telat", "terlambat" -> R.drawable.ic3d_late
            "leave", "izin", "cuti", "sick", "sakit" -> R.drawable.ic3d_leave
            "absent", "alpha" -> R.drawable.ic3d_absent
            else -> R.drawable.ic3d_check
        })
        val badge = Format.approvalBadgeShort(item.approvalStatus)
        b.approvalBadge.isVisible = badge != null
        b.approvalBadge.text = badge
        (b.breakLine.layoutParams as? android.widget.LinearLayout.LayoutParams)
            ?.marginStart = if (badge != null)
                (8 * b.root.resources.displayMetrics.density).toInt() else 0
        // Durasi istirahat selalu berteks jujur, tidak kosong.
        if (!item.breakStart.isNullOrBlank() && !item.breakEnd.isNullOrBlank()) {
            b.breakLine.text = "Istirahat ${Format.timeOf(item.breakStart)}–" +
                "${Format.timeOf(item.breakEnd)} · " +
                Format.breakDurationText(breakMinutes, item.breakStart, item.breakEnd)
        }
        b.root.setOnClickListener { view ->
            Anim.press(view); onClick(item, view, position)
        }
        Anim.enter(b.root, (position.coerceAtMost(8) * 40).toLong())
    }
    class Holder(val binding: ItemAttendanceBinding) :
        RecyclerView.ViewHolder(binding.root)
}
