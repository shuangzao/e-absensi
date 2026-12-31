package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.isVisible
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.update.UpdateDownloadService
import app.nezha.absensi.mobile.core.update.Updater
import app.nezha.absensi.mobile.databinding.BottomSheetUpdateBinding
import java.io.File
import java.util.Locale
import kotlinx.coroutines.launch

/**
 * Sheet pembaruan: progres persen terlihat langsung di app (bar +
 * angka besar + MB), unduhan berjalan di background service sehingga
 * sheet boleh ditutup. Selesai 100% -> installer sistem dibuka
 * otomatis oleh service; tombol berubah "Pasang Sekarang" sebagai
 * jalan masuk bila layar pasang belum muncul / izin belum diberikan.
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
            showDone(name, downloadedFile!!)
        } else {
            binding.message.text =
                "E-ABSENSI $name sudah tersedia (kamu memakai " +
                    "${BuildConfig.VERSION_NAME}). Setelah selesai diunduh, " +
                    "layar pasang dibuka otomatis."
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
        // Amati progres service: persen/bar/MB diperbarui granular,
        // hanya elemen progres yang bergerak.
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                Updater.downloadState.collect { state ->
                    if (_binding == null || state.versionCode != code) return@collect
                    when (state.phase) {
                        Updater.Phase.DOWNLOADING -> showProgress(state)
                        Updater.Phase.DONE -> {
                            val file = state.filePath?.let { File(it) }
                                ?: Updater.downloadedFile(requireContext())
                            if (file != null && file.exists()) showDone(name, file)
                        }
                        Updater.Phase.FAILED -> showFailed(state)
                        Updater.Phase.IDLE -> Unit
                    }
                }
            }
        }
    }
    private fun showProgress(state: Updater.DownloadState) {
        binding.progress.isVisible = true
        binding.percent.isVisible = true
        binding.progressText.isVisible = true
        if (state.percent >= 0) {
            binding.progress.isIndeterminate = false
            binding.progress.setProgress(state.percent.coerceIn(0, 100), true)
            binding.percent.text = "${state.percent.coerceIn(0, 100)}%"
        } else {
            binding.progress.isIndeterminate = true
            binding.percent.text = "…"
        }
        binding.progressText.text = when {
            state.total > 0 ->
                "Mengunduh ${mb(state.downloaded)} / ${mb(state.total)} MB · " +
                    "selesai 100% langsung dibuka layar pasang"
            state.downloaded > 0 ->
                "Mengunduh ${mb(state.downloaded)} MB · " +
                    "selesai langsung dibuka layar pasang"
            else -> "Menyiapkan unduhan…"
        }
        binding.download.text = "Mengunduh ${state.percent.coerceIn(0, 100)}%"
        binding.download.isEnabled = false
        binding.later.text = "Tutup (unduhan tetap jalan)"
    }
    private fun showDone(name: String, file: File) {
        downloadedFile = file
        binding.progress.isVisible = true
        binding.progress.isIndeterminate = false
        binding.progress.setProgress(100, true)
        binding.percent.isVisible = true
        binding.percent.text = "100%"
        binding.progressText.isVisible = true
        binding.progressText.text =
            "Selesai diunduh (${mb(file.length())} MB). Layar pasang dibuka " +
                "otomatis — bila belum muncul, ketuk Pasang Sekarang."
        binding.message.text =
            "E-ABSENSI $name sudah selesai diunduh " +
                "(kamu memakai ${BuildConfig.VERSION_NAME})."
        binding.download.text = "Pasang Sekarang"
        binding.download.isEnabled = true
        binding.later.text = "Nanti"
    }
    private fun showFailed(state: Updater.DownloadState) {
        binding.progress.isVisible = false
        binding.percent.isVisible = false
        binding.progressText.isVisible = true
        binding.progressText.text =
            "Unduhan gagal. ${state.message ?: "Periksa koneksi lalu coba lagi."}"
        binding.download.text = "Coba Unduh Lagi"
        binding.download.isEnabled = true
        binding.later.text = "Nanti"
    }
    private fun startBackgroundDownload(code: Int, name: String, apkUrl: String) {
        runCatching {
            UpdateDownloadService.start(requireContext(), code, name, apkUrl)
        }.onSuccess {
            showProgress(Updater.DownloadState(
                phase = Updater.Phase.DOWNLOADING,
                versionCode = code, versionName = name, percent = 0))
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
    private fun mb(bytes: Long): String =
        String.format(Locale("id", "ID"), "%.1f", bytes / 1_000_000.0)
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
    companion object {
        fun newInstance(code: Int, name: String, apkUrl: String) = UpdateSheet().apply {
            arguments = Bundle().apply {
                putInt("code", code); putString("name", name); putString("apkUrl", apkUrl)
            }
        }
    }
}
