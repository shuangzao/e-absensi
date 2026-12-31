package app.nezha.absensi.mobile.ui.swap
import app.nezha.absensi.mobile.ui.common.showSafe
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.Colleague
import app.nezha.absensi.mobile.databinding.BottomSheetShiftSwapBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.AppToast
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.ui.common.DatePickerSheet
import app.nezha.absensi.mobile.ui.common.PickerSheet
import app.nezha.absensi.mobile.ui.common.Validate
import app.nezha.absensi.mobile.ui.common.check
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import java.util.Calendar

/** Form ajukan tukar shift: pilih rekan, tanggal, alasan. */
class ShiftSwapFormSheet : AppSheet() {
    var colleagues: List<Colleague>
        get() = runCatching {
            com.google.gson.Gson().fromJson(
                args().getString("colleagues") ?: "[]",
                Array<Colleague>::class.java).toList()
        }.getOrDefault(emptyList())
        set(v) { args().putString("colleagues",
            com.google.gson.Gson().toJson(v)) }
    var onSubmit: ((colleagueId: Long, date: String, reason: String) -> Unit)? = null
    private var _binding: BottomSheetShiftSwapBinding? = null
    private val binding get() = _binding!!
    private var selected: Colleague? = null
    private var date: Calendar? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = BottomSheetShiftSwapBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        binding.reason.clearErrorOnType()
        binding.colleague.setOnClickListener {
            Anim.press(it)
            PickerSheet().apply {
                sheetTitle = "Pilih Rekan"
                items = colleagues.map { colleague ->
                    colleague.name to listOf(colleague.position, colleague.shiftName)
                        .filter { !it.isNullOrBlank() }.joinToString(" · ")
                }
                emptyMessage = "Daftar rekan belum tersedia dari server."
                onPick = { index ->
                    selected = colleagues.getOrNull(index)
                    binding.colleagueValue.text = selected?.name ?: "Pilih"
                }
            }.showSafe(parentFragmentManager, "colleague-picker")
        }
        binding.date.setOnClickListener {
            Anim.press(it)
            DatePickerSheet().apply {
                sheetTitle = "Tanggal Tukar Shift"
                initial = date
                // Tanggal lewat tidak bisa dipilih sama sekali.
                minDate = Calendar.getInstance()
                onPick = { picked ->
                    date = picked
                    binding.dateValue.text = Format.dateShort(Format.dateIso(picked))
                }
            }.showSafe(parentFragmentManager, "swap-date-picker")
        }
        binding.submit.setOnClickListener {
            Anim.press(it)
            val reason = binding.reason.text.toString().trim()
            when {
                selected == null -> AppToast.show(binding.root,
                    "Pilih rekan tukar shift dulu", success = false)
                date == null -> AppToast.show(binding.root,
                    "Pilih tanggal tukar shift", success = false)
                date!!.before(Calendar.getInstance().apply {
                    set(Calendar.HOUR_OF_DAY, 0); set(Calendar.MINUTE, 0)
                    set(Calendar.SECOND, 0); set(Calendar.MILLISECOND, 0) }) ->
                    AppToast.show(binding.root,
                        "Tanggal tukar shift sudah lewat", success = false)
                !binding.reason.check(
                    Validate.reason(reason, "Alasan tukar shift")) -> Unit
                else -> {
                    if (onSubmit == null) { callbackLost(); return@setOnClickListener }
                    if (onSubmit == null) { callbackLost(); return@setOnClickListener }
                    setSubmitting(true)
                    onSubmit?.invoke(selected!!.id, Format.dateIso(date!!), reason)
                }
            }
        }
    }
    fun setSubmitting(submitting: Boolean) {
        isCancelable = !submitting
        _binding?.submit?.setLoading(submitting)
        if (!submitting) _binding?.submit?.text = "Kirim Permintaan"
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
