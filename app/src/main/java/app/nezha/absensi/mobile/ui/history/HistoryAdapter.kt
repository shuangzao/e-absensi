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

class HistoryAdapter : RecyclerView.Adapter<HistoryAdapter.Holder>() {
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
            "late", "telat", "terlambat" -> R.drawable.ic_timer
            "leave", "izin", "cuti", "sick", "sakit" -> R.drawable.ic_calendar
            "absent", "alpha" -> R.drawable.ic_x
            else -> R.drawable.ic_calendar_check
        })
        Anim.enter(b.root, (position.coerceAtMost(8) * 40).toLong())
    }
    class Holder(val binding: ItemAttendanceBinding) :
        RecyclerView.ViewHolder(binding.root)
}
