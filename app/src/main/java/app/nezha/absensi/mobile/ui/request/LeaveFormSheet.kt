package app.nezha.absensi.mobile.ui.request
import app.nezha.absensi.mobile.ui.common.showSafe
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.databinding.BottomSheetLeaveBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.AppToast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.isVisible
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.data.model.Attachment
import app.nezha.absensi.mobile.ui.common.AttachmentField
import app.nezha.absensi.mobile.ui.common.Chips
import app.nezha.absensi.mobile.ui.common.DateRangePickerSheet
import app.nezha.absensi.mobile.ui.common.Validate
import app.nezha.absensi.mobile.ui.common.check
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import java.util.Calendar

/** Form sheet pengajuan izin/cuti: jenis, tanggal, alasan. */
class LeaveFormSheet : AppSheet() {
    var onSubmit: ((type: String, start: String, end: String, reason: String, attachment: Attachment?) -> Unit)? = null
    private var _binding: BottomSheetLeaveBinding? = null
    private val binding get() = _binding!!
    private val types = listOf("sakit" to "Sakit", "cuti" to "Cuti", "izin" to "Izin")
    private var typeIndex = 0
    private var start: Calendar? = null
    private var end: Calendar? = null
    private lateinit var attachmentField: AttachmentField
    private val picker = registerForActivityResult(
        ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null && _binding != null) attachmentField.attach(uri)
    }
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = BottomSheetLeaveBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        binding.reason.clearErrorOnType()
        Chips(binding.typeChips, types.map { it.second }) { typeIndex = it }
        attachmentField = AttachmentField(requireContext()).apply {
            bindScope(viewLifecycleOwner.lifecycleScope)
            fieldLabel = "Bukti izin/cuti"
            onPickRequested = { picker.launch(pickerMimes()) }
            setOnLongClickListener { clear(); true }
        }
        binding.attachmentBox.addView(attachmentField)
        attachmentField.restoreState(state)
        state?.let {
            typeIndex = it.getInt("leave_type", 0)
            start = it.getLong("leave_start", -1).takeIf { v -> v > 0 }
                ?.let { ms -> Calendar.getInstance()
                    .apply { timeInMillis = ms } }
            end = it.getLong("leave_end", -1).takeIf { v -> v > 0 }
                ?.let { ms -> Calendar.getInstance()
                    .apply { timeInMillis = ms } }
            start?.let { cal -> binding.startDateValue.text =
                Format.dateShort(Format.dateIso(cal)) }
            end?.let { cal -> binding.endDateValue.text =
                Format.dateShort(Format.dateIso(cal)) }
        }
        // Kedua kolom tanggal membuka date range picker custom yang
        // sama: awal dan selesai dipilih dalam satu kalender.
        val openRange = { view: View ->
            Anim.press(view)
            DateRangePickerSheet().apply {
                sheetTitle = "Rentang Izin / Cuti"
                initialStart = start
                initialEnd = end
                onPick = { pickedStart, pickedEnd ->
                    start = pickedStart; end = pickedEnd
                    binding.startDateValue.text =
                        Format.dateShort(Format.dateIso(pickedStart))
                    binding.endDateValue.text =
                        Format.dateShort(Format.dateIso(pickedEnd))
                }
            }.showSafe(parentFragmentManager, "leave-range-picker")
        }
        binding.startDate.setOnClickListener(openRange)
        binding.endDate.setOnClickListener(openRange)
        binding.submit.setOnClickListener {
            Anim.press(it)
            val reason = binding.reason.text.toString().trim()
            when {
                start == null || end == null ->
                    AppToast.show(binding.root, "Pilih tanggal mulai dan selesai", success = false)
                end!!.before(start) ->
                    AppToast.show(binding.root, "Tanggal selesai sebelum tanggal mulai", success = false)
                (end!!.timeInMillis - start!!.timeInMillis) >
                    366L * 24 * 60 * 60 * 1000 ->
                    AppToast.show(binding.root, "Rentang izin maksimal 1 tahun", success = false)
                !binding.reason.check(Validate.reason(reason)) -> Unit
                attachmentField.preparing ->
                    AppToast.show(binding.root,
                        "Tunggu bukti selesai diperiksa dulu ya", success = false)
                attachmentField.hasLostAttachment ->
                    AppToast.show(binding.root,
                        "Bukti tidak bisa diakses lagi. Pilih ulang " +
                            "file-nya atau tekan lama untuk menghapus.",
                        success = false)
                else -> {
                    // Sheet tetap terbuka (tidak bisa ditutup) sampai
                    // terkirim; sukses ditutup fragment, gagal tetap
                    // terbuka dengan error dan bisa coba lagi.
                    binding.errorLine.isVisible = false
                    if (onSubmit == null) { callbackLost(); return@setOnClickListener }
                    if (onSubmit == null) { callbackLost(); return@setOnClickListener }
                    setSubmitting(true)
                    onSubmit?.invoke(types[typeIndex].first,
                        Format.dateIso(start!!), Format.dateIso(end!!), reason,
                        attachmentField.attachment)
                }
            }
        }
    }
    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putInt("leave_type", typeIndex)
        outState.putLong("leave_start", start?.timeInMillis ?: -1)
        outState.putLong("leave_end", end?.timeInMillis ?: -1)
        if (::attachmentField.isInitialized)
            attachmentField.saveState(outState)
    }
    fun setSubmitting(submitting: Boolean) {
        isCancelable = !submitting
        _binding?.submit?.setLoading(submitting)
        if (::attachmentField.isInitialized)
            attachmentField.setSending(submitting)
        if (!submitting) _binding?.submit?.text = "Kirim Pengajuan"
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
