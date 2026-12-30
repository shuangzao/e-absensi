package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.update.UpdateDownloadService
import app.nezha.absensi.mobile.core.update.Updater
import app.nezha.absensi.mobile.databinding.BottomSheetUpdateBinding
import java.io.File

/**
 * Sheet pembaruan: unduhan berjalan di background (foreground service
 * + notifikasi progres), sheet boleh ditutup dan unduhan tetap jalan.
 * Selesai -> notifikasi diketuk langsung install; bila file sudah ada,
 * tombol langsung "Pasang Sekarang".
 */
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
        downloadedFile = Updater.downloadedFile(requireContext())
        if (downloadedFile != null) {
            binding.message.text =
                "E-ABSENSI $name sudah selesai diunduh " +
                    "(kamu memakai ${BuildConfig.VERSION_NAME}). Pasang sekarang?"
            binding.download.text = "Pasang Sekarang"
        } else {
            binding.message.text =
                "E-ABSENSI $name sudah tersedia (kamu memakai " +
                    "${BuildConfig.VERSION_NAME}). Unduhan berjalan di " +
                    "latar belakang; sheet ini boleh ditutup dan progresnya " +
                    "terlihat di notifikasi."
        }
        binding.download.setOnClickListener {
            Anim.press(it)
            val file = downloadedFile ?: Updater.downloadedFile(requireContext())
            if (file != null && file.exists()) {
                install(file)
            } else {
                startBackgroundDownload(code, name, apkUrl)
            }
        }
        binding.later.setOnClickListener { Anim.press(it); dismiss() }
    }
    private fun startBackgroundDownload(code: Int, name: String, apkUrl: String) {
        runCatching {
            UpdateDownloadService.start(requireContext(), code, name, apkUrl)
        }.onSuccess {
            binding.progress.isVisible = true
            binding.progress.isIndeterminate = true
            binding.progressText.isVisible = true
            binding.progressText.text =
                "Mengunduh di latar belakang. Lihat progres di notifikasi; " +
                    "ketuk notifikasi selesai untuk langsung memasang."
            binding.download.text = "Unduhan Berjalan"
            binding.download.isEnabled = false
            binding.later.text = "Tutup (unduhan tetap jalan)"
            AppToast.show(binding.root,
                "Unduhan pembaruan berjalan di latar belakang")
        }.onFailure { e ->
            binding.progressText.isVisible = true
            binding.progressText.text =
                "Unduhan tidak bisa dimulai. Periksa izin notifikasi/koneksi lalu coba lagi."
            AppToast.show(binding.root, e.userMessage(), success = false)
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
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
    companion object {
        fun newInstance(code: Int, name: String, apkUrl: String) = UpdateSheet().apply {
            arguments = Bundle().apply {
                putInt("code", code); putString("name", name); putString("apkUrl", apkUrl)
            }
        }
    }
}
