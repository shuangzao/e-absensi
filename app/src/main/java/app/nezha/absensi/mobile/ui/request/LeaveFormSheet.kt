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
import app.nezha.absensi.mobile.ui.common.Chips
import java.util.Calendar

/** Form sheet pengajuan izin/cuti: jenis, tanggal, alasan. */
class LeaveFormSheet : AppSheet() {
    var onSubmit: ((type: String, start: String, end: String, reason: String) -> Unit)? = null
    private var _binding: BottomSheetLeaveBinding? = null
    private val binding get() = _binding!!
    private val types = listOf("sakit" to "Sakit", "cuti" to "Cuti", "izin" to "Izin")
    private var typeIndex = 0
    private var start: Calendar? = null
    private var end: Calendar? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = BottomSheetLeaveBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        Chips(binding.typeChips, types.map { it.second }) { typeIndex = it }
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
                reason.isBlank() ->
                    AppToast.show(binding.root, "Alasan wajib diisi", success = false)
                else -> {
                    // Sheet tetap terbuka dengan spinner sampai server
                    // menjawab; sukses ditutup fragment, gagal bisa coba lagi.
                    setSubmitting(true)
                    onSubmit?.invoke(types[typeIndex].first,
                        Format.dateIso(start!!), Format.dateIso(end!!), reason)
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
        _binding?.submit?.setLoading(submitting)
        _binding?.root?.isEnabled = !submitting
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
