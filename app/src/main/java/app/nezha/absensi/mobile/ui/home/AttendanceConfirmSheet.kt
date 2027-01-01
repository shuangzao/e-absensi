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
import app.nezha.absensi.mobile.core.util.OutsideHours
import app.nezha.absensi.mobile.data.model.Office
import app.nezha.absensi.mobile.data.model.Shift
import app.nezha.absensi.mobile.ui.common.AppToast
import androidx.core.view.isVisible
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch
import java.util.Calendar
import app.nezha.absensi.mobile.databinding.BottomSheetAttendanceBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.Validate
import app.nezha.absensi.mobile.ui.common.check
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import app.nezha.absensi.mobile.ui.common.setLoading
import java.io.File

/** Konfirmasi absen: selfie + lokasi + status geofence + catatan,
 *  sebelum dikirim ke server. */
class AttendanceConfirmSheet : AppSheet() {
    // Konfigurasi di arguments: recreate tidak mengubah mode absen.
    var checkIn: Boolean
        get() = args().getBoolean("check_in", true)
        set(v) { args().putBoolean("check_in", v) }
    var fix: Fix?
        get() = args().getString("fix")?.let {
            runCatching { com.google.gson.Gson().fromJson(it, Fix::class.java) }
                .getOrNull() }
        set(v) { args().putString("fix",
            v?.let { com.google.gson.Gson().toJson(it) }) }
    var office: Office?
        get() = args().getString("office")?.let {
            runCatching { com.google.gson.Gson().fromJson(it, Office::class.java) }
                .getOrNull() }
        set(v) { args().putString("office",
            v?.let { com.google.gson.Gson().toJson(it) }) }
    var shift: Shift?
        get() = args().getString("shift")?.let {
            runCatching { com.google.gson.Gson().fromJson(it, Shift::class.java) }
                .getOrNull() }
        set(v) { args().putString("shift",
            v?.let { com.google.gson.Gson().toJson(it) }) }
    var isHoliday: Boolean
        get() = args().getBoolean("holiday")
        set(v) { args().putBoolean("holiday", v) }
    var holidayName: String?
        get() = args().getString("holiday_name")
        set(v) { args().putString("holiday_name", v) }
    var selfieFile: File?
        get() = args().getString("selfie")?.let { File(it) }
        set(v) { args().putString("selfie", v?.absolutePath) }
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
            // Decode foto di background agar sheet mulus di Infinix.
            viewLifecycleOwner.lifecycleScope.launch {
                val bmp = kotlinx.coroutines.withContext(
                    kotlinx.coroutines.Dispatchers.IO) {
                    val bounds = BitmapFactory.Options()
                        .apply { inJustDecodeBounds = true }
                    BitmapFactory.decodeFile(file.absolutePath, bounds)
                    var sample = 1
                    while (bounds.outWidth / (sample * 2) >= 480 &&
                        bounds.outHeight / (sample * 2) >= 480) sample *= 2
                    BitmapFactory.decodeFile(file.absolutePath,
                        BitmapFactory.Options()
                            .apply { inSampleSize = sample })
                }
                if (_binding != null && bmp != null) {
                    binding.selfie.setImageBitmap(bmp)
                    Anim.pop(binding.selfie)
                }
            }
        }
        // Status wajah selalu terisi sesuai keadaan; ikon tanpa teks
        // tidak boleh muncul di state mana pun.
        binding.faceLine.text = if (selfieFile?.exists() == true)
            "Wajah terverifikasi · selfie terkunci"
        else "Wajah belum terdeteksi"
        val f = fix
        if (f != null) {
            binding.locationLine.text =
                "GPS aktif · akurasi ±${f.accuracy.toInt()} m"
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
        binding.note.clearErrorOnType()
        binding.outsideReason.clearErrorOnType()
        renderOutsideWarning()
        binding.retake.setOnClickListener {
            Anim.press(it)
            if (onRetake == null) callbackLost()
            else { dismiss(); onRetake?.invoke() }
        }
        binding.submit.setOnClickListener {
            Anim.press(it)
            val note = binding.note.text.toString().trim().ifBlank { null }
            val outsideReason = binding.outsideReason.text.toString()
                .trim().ifBlank { null }
            if (outsideReasonRequired() && !binding.outsideReason.check(
                    Validate.reason(outsideReason.orEmpty(),
                        "Alasan absen di luar jam"))) return@setOnClickListener
            if (!binding.note.check(Validate.note(note.orEmpty())))
                return@setOnClickListener
            if (onSubmit == null) { callbackLost(); return@setOnClickListener }
            setSubmitting(true); onSubmit?.invoke(note, outsideReason)
        }
    }
    /**
     * Absen di luar jam (termasuk shift malam 22:00-06:00 yang lewat
     * tengah malam) wajib alasan dan masuk validasi atasan.
     */
    fun outsideReasonRequired(now: Calendar = Calendar.getInstance()): Boolean =
        OutsideHours.reasonRequired(checkIn, shift?.startTime, shift?.endTime,
            isHoliday, now)
    private fun renderOutsideWarning() {
        val kind = OutsideHours.classify(checkIn, shift?.startTime,
            shift?.endTime, isHoliday)
        val shiftText = if (shift?.startTime != null && shift?.endTime != null)
            " Jam shift ${Format.timeOf(shift?.startTime)}–${Format.timeOf(shift?.endTime)}."
        else ""
        when (kind) {
            OutsideHours.Kind.NORMAL -> {
                binding.outsideBox.isVisible = false
                binding.outsideReason.isVisible = false
            }
            OutsideHours.Kind.EARLY_LEAVE -> {
                binding.outsideBox.isVisible = true
                binding.outsideReason.isVisible = false
                binding.outsideText.text =
                    "Kamu pulang lebih awal dari jam selesai shift.$shiftText " +
                    "Absen pulang tetap tercatat normal; tambahkan catatan " +
                    "di bawah bila perlu."
            }
            OutsideHours.Kind.OUTSIDE -> {
                binding.outsideBox.isVisible = true
                binding.outsideReason.isVisible = true
                binding.outsideText.text = (if (isHoliday && checkIn)
                    "Hari ini libur" +
                        (holidayName?.let { " ($it)" } ?: "") + ".$shiftText "
                else "Absen ini di luar jam shift.$shiftText ") +
                    "Isi alasan di bawah ya. Absen akan menunggu " +
                    "persetujuan atasan dan belum final sampai disetujui."
            }
        }
    }
    fun setSubmitting(submitting: Boolean) {
        // Sheet menunggu sampai terkirim; gagal tetap terbuka.
        isCancelable = !submitting
        _binding?.submit?.setLoading(submitting)
        _binding?.retake?.isEnabled = !submitting
        _binding?.note?.isEnabled = !submitting
        _binding?.outsideReason?.isEnabled = !submitting
        if (!submitting && _binding != null)
            binding.submit.text =
                if (checkIn) "Kirim Absen Masuk" else "Kirim Absen Pulang"
    }
    fun showError(message: String) {
        setSubmitting(false)
        _binding?.errorLine?.apply {
            text = "Gagal terkirim: $message Periksa lalu ketuk Kirim lagi."
            isVisible = true
        }
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
