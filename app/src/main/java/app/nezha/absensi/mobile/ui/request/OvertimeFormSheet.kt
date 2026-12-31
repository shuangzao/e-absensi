package app.nezha.absensi.mobile.ui.request
import app.nezha.absensi.mobile.ui.common.showSafe
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.databinding.BottomSheetOvertimeBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.setLoading
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.isVisible
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.data.model.Attachment
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.AttachmentField
import app.nezha.absensi.mobile.ui.common.DatePickerSheet
import app.nezha.absensi.mobile.ui.common.TimePickerSheet
import app.nezha.absensi.mobile.ui.common.Validate
import app.nezha.absensi.mobile.ui.common.check
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import java.util.Calendar

/** Form sheet pengajuan lembur: tanggal, jam mulai/selesai, alasan. */
class OvertimeFormSheet : AppSheet() {
    var onSubmit: ((date: String, start: String, end: String, reason: String, attachment: Attachment?) -> Unit)? = null
    private var _binding: BottomSheetOvertimeBinding? = null
    private val binding get() = _binding!!
    private var date: Calendar? = null
    private var startTime: String? = null
    private var endTime: String? = null
    private lateinit var attachmentField: AttachmentField
    private val picker = registerForActivityResult(
        ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null && _binding != null) attachmentField.attach(uri)
    }
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = BottomSheetOvertimeBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        attachmentField = AttachmentField(requireContext()).apply {
            bindScope(viewLifecycleOwner.lifecycleScope)
            fieldLabel = "Bukti lembur"
            onPickRequested = { picker.launch(pickerMimes()) }
            setOnLongClickListener { clear(); true }
        }
        binding.reason.clearErrorOnType()
        binding.attachmentBox.addView(attachmentField)
        attachmentField.restoreState(state)
        state?.let {
            date = it.getLong("overtime_date", -1).takeIf { v -> v > 0 }
                ?.let { ms -> Calendar.getInstance()
                    .apply { timeInMillis = ms } }
            startTime = it.getString("overtime_start")
            endTime = it.getString("overtime_end")
            date?.let { cal -> binding.dateValue.text =
                Format.dateShort(Format.dateIso(cal)) }
            startTime?.let { binding.startTimeValue.text = it }
            endTime?.let { binding.endTimeValue.text = it }
        }
        binding.date.setOnClickListener {
            Anim.press(it)
            DatePickerSheet().apply {
                sheetTitle = "Tanggal Lembur"
                initial = date
                onPick = { picked ->
                    date = picked
                    binding.dateValue.text = Format.dateShort(Format.dateIso(picked))
                }
            }.showSafe(parentFragmentManager, "overtime-date-picker")
        }
        binding.startTime.setOnClickListener {
            Anim.press(it); pickTime("Jam Mulai Lembur", startTime, 17) { value ->
                startTime = value; binding.startTimeValue.text = value }
        }
        binding.endTime.setOnClickListener {
            Anim.press(it); pickTime("Jam Selesai Lembur", endTime, 20) { value ->
                endTime = value; binding.endTimeValue.text = value }
        }
        binding.submit.setOnClickListener {
            Anim.press(it)
            val reason = binding.reason.text.toString().trim()
            when {
                date == null ->
                    AppToast.show(binding.root, "Pilih tanggal lembur", success = false)
                startTime == null || endTime == null ->
                    AppToast.show(binding.root, "Pilih jam mulai dan selesai", success = false)
                overtimeMinutes() <= 0 ->
                    AppToast.show(binding.root,
                        "Jam selesai harus setelah jam mulai", success = false)
                overtimeMinutes() > 12 * 60 ->
                    AppToast.show(binding.root,
                        "Lembur maksimal 12 jam sehari", success = false)
                !binding.reason.check(Validate.reason(reason, "Alasan lembur")) -> Unit
                attachmentField.preparing ->
                    AppToast.show(binding.root,
                        "Tunggu bukti selesai diperiksa dulu ya", success = false)
                attachmentField.hasLostAttachment ->
                    AppToast.show(binding.root,
                        "Bukti tidak bisa diakses lagi. Pilih ulang " +
                            "file-nya atau tekan lama untuk menghapus.",
                        success = false)
                else -> {
                    binding.errorLine.isVisible = false
                    if (onSubmit == null) { callbackLost(); return@setOnClickListener }
                    if (onSubmit == null) { callbackLost(); return@setOnClickListener }
                    setSubmitting(true)
                    onSubmit?.invoke(Format.dateIso(date!!), startTime!!,
                        endTime!!, reason, attachmentField.attachment)
                }
            }
        }
    }
    private fun overtimeMinutes(): Int {
        val s = startTime ?: return 0
        val e = endTime ?: return 0
        fun mins(v: String) = v.substring(0, 2).toInt() * 60 + v.substring(3).toInt()
        return mins(e) - mins(s)
    }
    private fun pickTime(title: String, current: String?, defaultHour: Int,
                         onPicked: (String) -> Unit) {
        TimePickerSheet().apply {
            sheetTitle = title
            initialHour = current?.substring(0, 2)?.toIntOrNull() ?: defaultHour
            initialMinute = current?.substring(3, 5)?.toIntOrNull() ?: 0
            onPick = onPicked
        }.showSafe(parentFragmentManager, "overtime-time-picker")
    }
    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putLong("overtime_date", date?.timeInMillis ?: -1)
        outState.putString("overtime_start", startTime)
        outState.putString("overtime_end", endTime)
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
