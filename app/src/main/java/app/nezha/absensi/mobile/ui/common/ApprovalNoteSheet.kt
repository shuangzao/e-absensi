package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import app.nezha.absensi.mobile.core.animation.Anim
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.databinding.BottomSheetApprovalNoteBinding

/** Sheet konfirmasi persetujuan/penolakan dengan catatan opsional. */
class ApprovalNoteSheet : AppSheet() {
    var sheetTitle: String
        get() = args().getString("title") ?: ""
        set(v) { args().putString("title", v) }
    var sheetMessage: String
        get() = args().getString("message") ?: ""
        set(v) { args().putString("message", v) }
    var confirmLabel: String
        get() = args().getString("confirm") ?: "Setujui"
        set(v) { args().putString("confirm", v) }
    var onConfirm: ((note: String?) -> Unit)? = null
    private var _binding: BottomSheetApprovalNoteBinding? = null
    private val binding get() = _binding!!
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = BottomSheetApprovalNoteBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        binding.title.text = sheetTitle
        binding.message.text = sheetMessage
        binding.confirm.text = confirmLabel
        binding.note.clearErrorOnType()
        val rejecting = confirmLabel.contains("Tolak", ignoreCase = true)
        if (rejecting) binding.note.hint = "Alasan penolakan (wajib)"
        binding.confirm.setOnClickListener {
            Anim.press(it)
            val raw = binding.note.text.toString().trim()
            val valid = if (rejecting)
                binding.note.check(Validate.reason(raw, "Alasan penolakan"))
            else binding.note.check(Validate.note(raw))
            if (!valid) return@setOnClickListener
            if (onConfirm == null) { callbackLost(); return@setOnClickListener }
            setSubmitting(true); onConfirm?.invoke(raw.ifBlank { null })
        }
        binding.cancel.setOnClickListener { Anim.press(it); dismiss() }
    }
    fun setSubmitting(submitting: Boolean) {
        isCancelable = !submitting
        _binding?.confirm?.setLoading(submitting, "Memproses…")
        _binding?.cancel?.isEnabled = !submitting
        _binding?.note?.isEnabled = !submitting
        if (!submitting) _binding?.confirm?.text = confirmLabel
    }
    fun showError(message: String) {
        setSubmitting(false)
        _binding?.errorLine?.apply {
            text = "Gagal terkirim: $message Coba lagi ya."
            isVisible = true
        }
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
