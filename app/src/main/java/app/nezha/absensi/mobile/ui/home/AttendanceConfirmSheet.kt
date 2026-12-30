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
import app.nezha.absensi.mobile.databinding.BottomSheetAttendanceBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import java.io.File

/** Konfirmasi absen: selfie + lokasi + status geofence + catatan,
 *  sebelum dikirim ke server. */
class AttendanceConfirmSheet : AppSheet() {
    var checkIn: Boolean = true
    var fix: Fix? = null
    var office: Office? = null
    var selfieFile: File? = null
    var onSubmit: ((note: String?) -> Unit)? = null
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
        binding.retake.setOnClickListener { Anim.press(it); dismiss(); onRetake?.invoke() }
        binding.submit.setOnClickListener {
            Anim.press(it)
            val note = binding.note.text.toString().trim().ifBlank { null }
            dismiss(); onSubmit?.invoke(note)
        }
    }
    fun setSubmitting(submitting: Boolean) {
        _binding?.submit?.isEnabled = !submitting
        _binding?.submit?.alpha = if (submitting) 0.5f else 1f
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
