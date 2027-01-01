package app.nezha.absensi.mobile.ui.history
import android.view.LayoutInflater
import android.view.ViewGroup
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.RecyclerView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.AttendanceRecord
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.databinding.ItemAttendanceBinding
import app.nezha.absensi.mobile.ui.common.Granular

class HistoryAdapter(
    private val onClick: (AttendanceRecord, android.view.View, Int) -> Unit = { _, _, _ -> }
) : RecyclerView.Adapter<HistoryAdapter.Holder>() {
    private var items: List<AttendanceRecord> = emptyList()
    /** Granular: DiffUtil — hanya baris berubah/baru yang di-bind ulang,
     *  baris lain diam (tidak ikut animasi saat refresh). */
    fun submit(list: List<AttendanceRecord>) {
        val diff = DiffUtil.calculateDiff(object : DiffUtil.Callback() {
            override fun getOldListSize() = items.size
            override fun getNewListSize() = list.size
            override fun areItemsTheSame(o: Int, n: Int) =
                items[o].id == list[n].id && items[o].id != 0L ||
                    items[o].date == list[n].date
            override fun areContentsTheSame(o: Int, n: Int) = items[o] == list[n]
        })
        items = list
        diff.dispatchUpdatesTo(this)
    }
    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = Holder(
        ItemAttendanceBinding.inflate(LayoutInflater.from(parent.context), parent, false))
    override fun getItemCount() = items.size
    override fun onBindViewHolder(holder: Holder, position: Int) {
        val item = items[position]
        val b = holder.binding
        b.date.text = Format.dateLong(item.date ?: item.checkIn)
        val times = "Masuk ${Format.timeOf(item.checkIn)} · Pulang ${Format.timeOf(item.checkOut)}" +
            (item.workMinutes?.let { " · ${Format.duration(it)}" } ?: "") +
            (item.lateMinutes?.takeIf { it > 0 }?.let { " · telat ${Format.duration(it)}" } ?: "")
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
        // Nama shared element deterministik per item: saat kembali dari
        // detail, baris yang sama ketemu lagi walau view dibuat ulang
        // atau posisi berubah karena filter.
        val transition = "detail_attendance_${item.id}_${item.date}"
        b.root.transitionName = transition
        b.root.tag = transition
        b.root.setOnClickListener { view ->
            onClick(item, view, position)
        }
        Granular.enterIfNew(b.root.parent as? android.view.View ?: b.root,
            "hist-${item.id}-${item.date}", b.root,
            (position.coerceAtMost(8) * 40).toLong())
    }
    class Holder(val binding: ItemAttendanceBinding) :
        RecyclerView.ViewHolder(binding.root)
}
