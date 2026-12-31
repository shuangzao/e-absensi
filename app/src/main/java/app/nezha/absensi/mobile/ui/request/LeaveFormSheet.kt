package app.nezha.absensi.mobile.ui.request
import android.app.DatePickerDialog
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
            onPickRequested = {
                picker.launch(arrayOf("image/*", "application/pdf",
                    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                    "application/msword"))
            }
            setOnLongClickListener { clear(); true }
        }
        binding.attachmentBox.addView(attachmentField)
        binding.startDate.setOnClickListener {
            Anim.press(it); pickDate(start) { cal ->
                start = cal; binding.startDateValue.text = Format.dateShort(Format.dateIso(cal))
                if (end == null || end!!.before(cal)) {
                    end = cal; binding.endDateValue.text = Format.dateShort(Format.dateIso(cal))
                }
            }
        }
        binding.endDate.setOnClickListener {
            Anim.press(it); pickDate(end) { cal ->
                end = cal; binding.endDateValue.text = Format.dateShort(Format.dateIso(cal))
            }
        }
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
                        "Tunggu bukti selesai disiapkan dulu ya", success = false)
                else -> {
                    // Sheet tetap terbuka (tidak bisa ditutup) sampai
                    // terkirim; sukses ditutup fragment, gagal tetap
                    // terbuka dengan error dan bisa coba lagi.
                    binding.errorLine.isVisible = false
                    setSubmitting(true)
                    onSubmit?.invoke(types[typeIndex].first,
                        Format.dateIso(start!!), Format.dateIso(end!!), reason,
                        attachmentField.attachment)
                }
            }
        }
    }
    private fun pickDate(current: Calendar?, onPicked: (Calendar) -> Unit) {
        val cal = current ?: Calendar.getInstance()
        DatePickerDialog(requireContext(), { _, year, month, day ->
            onPicked(Calendar.getInstance().apply { set(year, month, day) })
        }, cal.get(Calendar.YEAR), cal.get(Calendar.MONTH),
            cal.get(Calendar.DAY_OF_MONTH)).show()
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
