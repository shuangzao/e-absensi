package app.nezha.absensi.mobile.ui.request
import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.databinding.BottomSheetOvertimeBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.AppToast
import java.util.Calendar

/** Form sheet pengajuan lembur: tanggal, jam mulai/selesai, alasan. */
class OvertimeFormSheet : AppSheet() {
    var onSubmit: ((date: String, start: String, end: String, reason: String) -> Unit)? = null
    private var _binding: BottomSheetOvertimeBinding? = null
    private val binding get() = _binding!!
    private var date: Calendar? = null
    private var startTime: String? = null
    private var endTime: String? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = BottomSheetOvertimeBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        binding.date.setOnClickListener {
            Anim.press(it)
            val cal = date ?: Calendar.getInstance()
            DatePickerDialog(requireContext(), { _, year, month, day ->
                date = Calendar.getInstance().apply { set(year, month, day) }
                binding.dateValue.text = Format.dateShort(Format.dateIso(date!!))
            }, cal.get(Calendar.YEAR), cal.get(Calendar.MONTH),
                cal.get(Calendar.DAY_OF_MONTH)).show()
        }
        binding.startTime.setOnClickListener {
            Anim.press(it); pickTime(17, 0) { value ->
                startTime = value; binding.startTimeValue.text = value }
        }
        binding.endTime.setOnClickListener {
            Anim.press(it); pickTime(20, 0) { value ->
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
                reason.isBlank() ->
                    AppToast.show(binding.root, "Alasan wajib diisi", success = false)
                else -> {
                    setSubmitting(true)
                    onSubmit?.invoke(Format.dateIso(date!!), startTime!!, endTime!!, reason)
                }
            }
        }
    }
    private fun pickTime(hour: Int, minute: Int, onPicked: (String) -> Unit) {
        TimePickerDialog(requireContext(), { _, h, m ->
            onPicked(String.format("%02d:%02d", h, m))
        }, hour, minute, true).show()
    }
    fun setSubmitting(submitting: Boolean) {
        _binding?.submit?.setLoading(submitting)
        _binding?.root?.isEnabled = !submitting
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
