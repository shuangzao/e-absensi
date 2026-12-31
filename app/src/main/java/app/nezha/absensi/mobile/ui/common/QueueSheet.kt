package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.OfflineQueue
import app.nezha.absensi.mobile.databinding.BottomSheetQueueBinding
import com.google.gson.Gson
import com.google.gson.JsonArray
import com.google.gson.JsonObject
import com.google.gson.JsonParser

/** Sheet antrean offline: daftar menunggu + yang ditolak beserta
 *  alasannya, tombol sinkron sekarang dan hapus yang ditolak. */
class QueueSheet : AppSheet() {
    /** Antrean di arguments (JSON) agar recreate tidak kosong. */
    var events: List<JsonObject>
        get() = runCatching {
            JsonParser.parseString(args().getString("events") ?: "[]")
                .asJsonArray.map { it.asJsonObject }
        }.getOrDefault(emptyList())
        set(v) {
            val array = JsonArray()
            v.forEach { array.add(it) }
            args().putString("events", Gson().toJson(array))
        }
    var onSync: (() -> Unit)? = null
    var onClearRejected: (() -> Unit)? = null
    private var _binding: BottomSheetQueueBinding? = null
    private val binding get() = _binding!!
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = BottomSheetQueueBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        val pending = events.filter { OfflineQueue.stateOf(it) == OfflineQueue.STATE_PENDING }
        val rejected = events.filter { OfflineQueue.stateOf(it) == OfflineQueue.STATE_REJECTED }
        binding.message.text = when {
            events.isEmpty() -> "Tidak ada antrean. Semua absen sudah terkirim."
            rejected.isEmpty() ->
                "${pending.size} absen menunggu koneksi untuk dikirim ke server."
            pending.isEmpty() ->
                "${rejected.size} absen ditolak server. Periksa alasannya di bawah."
            else -> "${pending.size} menunggu terkirim · ${rejected.size} ditolak server."
        }
        pending.forEach { event -> addRow(event, rejected = false) }
        rejected.forEach { event -> addRow(event, rejected = true) }
        binding.syncNow.isVisible = pending.isNotEmpty()
        binding.syncNow.setOnClickListener {
            Anim.press(it)
            if (onSync == null) { callbackLost(); return@setOnClickListener }
            setSubmitting(true); onSync?.invoke()
        }
        binding.clearRejected.isVisible = rejected.isNotEmpty()
        binding.clearRejected.setOnClickListener {
            Anim.press(it)
            if (onClearRejected == null) { callbackLost(); return@setOnClickListener }
            setSubmitting(true); onClearRejected?.invoke()
        }
    }
    private var wasSubmitting = false
    fun setSubmitting(submitting: Boolean) {
        if (submitting) wasSubmitting = true
        _binding?.syncNow?.setLoading(submitting, "Menyinkronkan…")
        _binding?.clearRejected?.isEnabled = !submitting
        // Selesai sinkron/hapus: tutup sheet, data di beranda sudah segar.
        if (!submitting && wasSubmitting) { wasSubmitting = false; dismiss() }
    }
    private fun addRow(event: JsonObject, rejected: Boolean) {
        fun str(key: String) = event.get(key)
            ?.takeIf { it.isJsonPrimitive }?.asString
        val recorded = str("recorded_at")
        val subtitle = listOf(
            recorded?.let { "${Format.dateShort(it)} · ${Format.timeOf(it)}" },
            if (rejected) str("reject_message") else "Menunggu koneksi"
        ).filter { !it.isNullOrBlank() }.joinToString(" · ")
        ActionRows.add(
            binding.rows,
            if (rejected) R.drawable.ic3d_absent else R.drawable.ic3d_clock,
            OfflineQueue.typeLabel(str("type")), subtitle,
            status = if (rejected) "Ditolak" else "Menunggu")
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
