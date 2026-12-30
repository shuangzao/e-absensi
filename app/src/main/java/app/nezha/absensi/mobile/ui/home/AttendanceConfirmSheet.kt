package app.nezha.absensi.mobile.ui.home
import android.graphics.BitmapFactory
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.location.Fix
import app.nezha.absensi.mobile.core.location.LocationHelper
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.Office
import app.nezha.absensi.mobile.data.model.Shift
import app.nezha.absensi.mobile.ui.common.AppToast
import androidx.core.view.isVisible
import java.util.Calendar
import app.nezha.absensi.mobile.databinding.BottomSheetAttendanceBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.setLoading
import java.io.File

/** Konfirmasi absen: selfie + lokasi + status geofence + catatan,
 *  sebelum dikirim ke server. */
class AttendanceConfirmSheet : AppSheet() {
    var checkIn: Boolean = true
    var fix: Fix? = null
    var office: Office? = null
    var shift: Shift? = null
    var isHoliday: Boolean = false
    var holidayName: String? = null
    var selfieFile: File? = null
    var onSubmit: ((note: String?, outsideReason: String?) -> Unit)? = null
    var onRetake: (() -> Unit)? = null
    private var _binding: BottomSheetAttendanceBinding? = null
    private val binding get() = _binding!!
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = BottomSheetAttendanceBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        binding.title.text = if (checkIn) "Absen Masuk" else "Absen Pulang"
        binding.timeLine.text = "${Format.todayLong()} · ${Format.timeNow()}"
        binding.submit.text = if (checkIn) "Kirim Absen Masuk" else "Kirim Absen Pulang"
        selfieFile?.takeIf { it.exists() }?.let { file ->
            BitmapFactory.decodeFile(file.absolutePath)?.let { bmp ->
                binding.selfie.setImageBitmap(bmp); Anim.pop(binding.selfie)
            }
        }
        val f = fix
        if (f != null) {
            binding.locationLine.text =
                "GPS ${String.format(java.util.Locale.US, "%.5f, %.5f", f.lat, f.lng)} · akurasi ±${f.accuracy.toInt()} m"
            val o = office
            if (o?.lat != null && o.lng != null) {
                val distance = LocationHelper.distanceMeters(f.lat, f.lng, o.lat, o.lng)
                val radius = o.radius ?: 100.0
                val inside = distance <= radius
                binding.geofenceLine.text = if (inside)
                    "Di dalam area ${o.name} (${Format.distance(distance)} dari titik kantor)"
                else
                    "Di luar area ${o.name}: ${Format.distance(distance)} (radius ${radius.toInt()} m)"
                binding.geofenceLine.setTextColor(ContextCompat.getColor(requireContext(),
                    if (inside) R.color.green else R.color.live))
                binding.geofenceIcon.setImageResource(
                    if (inside) R.drawable.ic_shield_check else R.drawable.ic_shield_alert)
            } else {
                binding.geofenceLine.text = "Titik kantor belum tersedia dari server"
            }
            if (f.isMock) {
                binding.geofenceLine.text =
                    "Lokasi palsu terdeteksi (mock). Absensi ditandai is_mock untuk ditinjau."
                binding.geofenceLine.setTextColor(
                    ContextCompat.getColor(requireContext(), R.color.live))
                binding.geofenceIcon.setImageResource(R.drawable.ic_shield_alert)
            }
        } else {
            binding.locationLine.text = "Lokasi belum didapat"
            binding.geofenceLine.text = "Aktifkan GPS lalu coba lagi"
        }
        renderOutsideWarning()
        binding.retake.setOnClickListener { Anim.press(it); dismiss(); onRetake?.invoke() }
        binding.submit.setOnClickListener {
            Anim.press(it)
            val note = binding.note.text.toString().trim().ifBlank { null }
            val outsideReason = binding.outsideReason.text.toString()
                .trim().ifBlank { null }
            if (outsideReasonRequired() && outsideReason == null) {
                AppToast.show(binding.root,
                    "Isi alasan absen di luar jam dulu ya", success = false)
                return@setOnClickListener
            }
            setSubmitting(true); onSubmit?.invoke(note, outsideReason)
        }
    }
    /**
     * Absen di luar jam: hari libur, atau jam sekarang jauh di luar
     * jendela shift. Masuk normal boleh lebih awal (maks 2 jam) dan
     * pulang normal boleh lembur (maks 3 jam); pulang >1 jam sebelum
     * jam pulang juga di luar jam. Shift malam (pulang <= masuk)
     * tidak dihitung lokal, hanya libur yang memicu.
     */
    fun outsideReasonRequired(now: Calendar = Calendar.getInstance()): Boolean {
        if (isHoliday) return true
        val start = minutesOf(shift?.startTime) ?: return false
        val end = minutesOf(shift?.endTime) ?: return false
        if (end <= start) return false
        val current = now.get(Calendar.HOUR_OF_DAY) * 60 + now.get(Calendar.MINUTE)
        return if (checkIn) current < start - 120 || current > end
        else current < end - 60 || current > end + 180
    }
    private fun minutesOf(time: String?): Int? {
        val match = Regex("(\\d{1,2}):(\\d{2})").find(time.orEmpty()) ?: return null
        return match.groupValues[1].toInt() * 60 + match.groupValues[2].toInt()
    }
    private fun renderOutsideWarning() {
        val required = outsideReasonRequired()
        binding.outsideBox.isVisible = required
        binding.outsideReason.isVisible = required
        if (!required) return
        val shiftText = if (shift?.startTime != null && shift?.endTime != null)
            " Jam shift ${Format.timeOf(shift?.startTime)}–${Format.timeOf(shift?.endTime)}."
        else ""
        binding.outsideText.text = if (isHoliday)
            "Hari ini libur" + (holidayName?.let { " ($it)" } ?: "") +
                ".$shiftText Absen tetap bisa, tapi alasan wajib diisi."
        else
            "Kamu absen di luar jam shift.$shiftText Alasan wajib diisi " +
                "supaya bisa ditinjau atasan."
    }
    fun setSubmitting(submitting: Boolean) {
        _binding?.submit?.setLoading(submitting)
        _binding?.retake?.isEnabled = !submitting
        _binding?.note?.isEnabled = !submitting
        _binding?.outsideReason?.isEnabled = !submitting
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
