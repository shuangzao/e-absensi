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
import androidx.activity.result.contract.ActivityResultContracts
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.data.model.Attachment
import app.nezha.absensi.mobile.ui.common.AttachmentField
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
    var onSubmit: ((colleagueId: Long, date: String, reason: String, attachment: Attachment?) -> Unit)? = null
    private var _binding: BottomSheetShiftSwapBinding? = null
    private val binding get() = _binding!!
    private var selected: Colleague? = null
    private var date: Calendar? = null
    private lateinit var attachmentField: AttachmentField
    private val picker = registerForActivityResult(
        ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null && _binding != null) attachmentField.attach(uri)
    }
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = BottomSheetShiftSwapBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        binding.reason.clearErrorOnType()
        attachmentField = AttachmentField(requireContext()).apply {
            bindScope(viewLifecycleOwner.lifecycleScope)
            fieldLabel = "Lampiran pendukung"
            onPickRequested = { picker.launch(pickerMimes()) }
            setOnLongClickListener { clear(); true }
        }
        binding.attachmentBox.addView(attachmentField)
        attachmentField.restoreState(state)
        state?.let {
            val colleagueId = it.getLong("swap_colleague", -1)
            selected = colleagues.firstOrNull { c -> c.id == colleagueId }
            selected?.let { c -> binding.colleagueValue.text = c.name }
            date = it.getLong("swap_date", -1).takeIf { v -> v > 0 }
                ?.let { ms -> Calendar.getInstance()
                    .apply { timeInMillis = ms } }
            date?.let { cal -> binding.dateValue.text =
                Format.dateShort(Format.dateIso(cal)) }
        }
        binding.colleague.setOnClickListener {
            Anim.press(it)
            PickerSheet().apply {
                sheetTitle = "Pilih Rekan"
                items = colleagues.map { colleague ->
                    colleague.name to listOf(colleague.position,
                        colleague.division, colleague.shiftName)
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
                attachmentField.preparing ->
                    AppToast.show(binding.root,
                        "Tunggu lampiran selesai diperiksa dulu ya",
                        success = false)
                attachmentField.hasLostAttachment ->
                    AppToast.show(binding.root,
                        "Lampiran tidak bisa diakses lagi. Pilih ulang " +
                            "file-nya atau tekan lama untuk menghapus.",
                        success = false)
                else -> {
                    if (onSubmit == null) { callbackLost(); return@setOnClickListener }
                    if (onSubmit == null) { callbackLost(); return@setOnClickListener }
                    setSubmitting(true)
                    onSubmit?.invoke(selected!!.id, Format.dateIso(date!!), reason, attachmentField.attachment)
                }
            }
        }
    }
    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putLong("swap_colleague", selected?.id ?: -1)
        outState.putLong("swap_date", date?.timeInMillis ?: -1)
        if (::attachmentField.isInitialized)
            attachmentField.saveState(outState)
    }
    fun setSubmitting(submitting: Boolean) {
        isCancelable = !submitting
        _binding?.submit?.setLoading(submitting)
        if (::attachmentField.isInitialized)
            attachmentField.setSending(submitting)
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
