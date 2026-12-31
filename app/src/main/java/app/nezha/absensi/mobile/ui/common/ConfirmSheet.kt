package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import app.nezha.absensi.mobile.core.animation.Anim
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.databinding.BottomSheetConfirmBinding

/** Sheet konfirmasi modal (pengganti AlertDialog), mis. keluar akun. */
class ConfirmSheet : AppSheet() {
    var onConfirm: (() -> Unit)? = null
    private var _binding: BottomSheetConfirmBinding? = null
    private val binding get() = _binding!!
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = BottomSheetConfirmBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        val args = requireArguments()
        binding.title.text = args.getString("title")
        binding.message.text = args.getString("message")
        binding.confirm.text = args.getString("confirm") ?: "Ya"
        binding.confirm.setOnClickListener {
            Anim.press(it)
            if (onConfirm == null) { callbackLost(); return@setOnClickListener }
            setSubmitting(true); onConfirm?.invoke()
        }
        binding.cancel.setOnClickListener { Anim.press(it); dismiss() }
    }
    fun setSubmitting(submitting: Boolean) {
        isCancelable = !submitting
        _binding?.confirm?.setLoading(submitting, "Memproses…")
        _binding?.cancel?.isEnabled = !submitting
        if (!submitting && _binding != null)
            binding.confirm.text = arguments?.getString("confirm") ?: "Ya"
    }
    fun showError(message: String) {
        setSubmitting(false)
        _binding?.errorLine?.apply {
            text = "Gagal: $message Coba lagi ya."
            isVisible = true
        }
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
    companion object {
        fun newInstance(title: String, message: String, confirm: String) = ConfirmSheet().apply {
            arguments = Bundle().apply {
                putString("title", title); putString("message", message)
                putString("confirm", confirm)
            }
        }
    }
}
