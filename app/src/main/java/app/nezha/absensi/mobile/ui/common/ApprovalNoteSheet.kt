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
    var sheetTitle: String = ""
    var sheetMessage: String = ""
    var confirmLabel: String = "Setujui"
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
        binding.confirm.setOnClickListener {
            Anim.press(it)
            val note = binding.note.text.toString().trim().ifBlank { null }
            setSubmitting(true); onConfirm?.invoke(note)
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
