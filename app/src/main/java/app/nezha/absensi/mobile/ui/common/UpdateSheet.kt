package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.isVisible
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.update.Updater
import app.nezha.absensi.mobile.databinding.BottomSheetUpdateBinding
import java.io.File
import kotlinx.coroutines.launch

/** Sheet pembaruan: unduh dengan progres, lalu pasang. File dihapus
 *  Updater setelah versi baru terpasang. */
class UpdateSheet : AppSheet() {
    private var _binding: BottomSheetUpdateBinding? = null
    private val binding get() = _binding!!
    private var downloadedFile: File? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = BottomSheetUpdateBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        val code = requireArguments().getInt("code")
        val name = requireArguments().getString("name").orEmpty()
        val apkUrl = requireArguments().getString("apkUrl").orEmpty()
        binding.title.text = "Versi baru $name"
        binding.message.text =
            "E-ABSENSI $name sudah tersedia (kamu memakai ${BuildConfig.VERSION_NAME}). Unduh dan pasang sekarang?"
        binding.download.setOnClickListener {
            Anim.press(it)
            val file = downloadedFile
            if (file != null && file.exists()) {
                install(file)
            } else {
                startDownload(code, name, apkUrl)
            }
        }
        binding.later.setOnClickListener { Anim.press(it); dismiss() }
    }
    private fun startDownload(code: Int, name: String, apkUrl: String) {
        binding.download.isEnabled = false
        binding.download.alpha = 0.5f
        binding.later.isVisible = false
        binding.progress.isVisible = true
        binding.progressText.isVisible = true
        binding.progressText.text = "Mengunduh E-ABSENSI $name…"
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching {
                Updater.download(requireContext(), code, name, apkUrl) { percent, done, total ->
                    if (_binding == null) return@download
                    if (percent >= 0) binding.progress.progress = percent
                    binding.progressText.text = if (total > 0)
                        "Mengunduh… $percent% (${mb(done)} / ${mb(total)} MB)"
                    else "Mengunduh… ${mb(done)} MB"
                }
            }.onSuccess { file ->
                if (_binding == null) return@onSuccess
                downloadedFile = file
                binding.progress.progress = 100
                binding.progressText.text = "Unduhan selesai. Siap dipasang."
                binding.download.isEnabled = true
                binding.download.alpha = 1f
                binding.download.text = "Pasang Sekarang"
                binding.later.isVisible = true
                binding.later.text = "Nanti"
                Anim.pop(binding.download)
            }.onFailure { e ->
                if (_binding == null) return@onFailure
                binding.progress.isVisible = false
                binding.progressText.text = "Unduhan gagal. Periksa koneksi lalu coba lagi."
                binding.download.isEnabled = true
                binding.download.alpha = 1f
                binding.download.text = "Coba Unduh Lagi"
                binding.later.isVisible = true
                AppToast.show(binding.root, e.userMessage(), success = false)
            }
        }
    }
    private fun install(file: File) {
        if (Updater.install(requireContext(), file)) {
            AppToast.show(binding.root, "Memasang pembaruan…")
            dismiss()
        } else {
            AppToast.show(binding.root,
                "Izinkan pemasangan aplikasi, lalu ketuk Pasang lagi", success = false)
        }
    }
    private fun mb(bytes: Long): String =
        String.format(java.util.Locale("id", "ID"), "%.1f", bytes / 1_000_000.0)
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
    companion object {
        fun newInstance(code: Int, name: String, apkUrl: String) = UpdateSheet().apply {
            arguments = Bundle().apply {
                putInt("code", code); putString("name", name); putString("apkUrl", apkUrl)
            }
        }
    }
}
