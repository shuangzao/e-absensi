package app.nezha.absensi.mobile.ui.face
import android.Manifest
import android.annotation.SuppressLint
import android.content.pm.PackageManager
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ExperimentalGetImage
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.core.content.ContextCompat
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.fragment.app.viewModels
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.camera.SelfieCapture
import app.nezha.absensi.mobile.core.face.FaceTemplate
import app.nezha.absensi.mobile.databinding.FragmentFaceCameraBinding
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.setLoading
import com.google.gson.JsonArray
import com.google.gson.JsonObject
import com.google.mlkit.vision.common.InputImage
import com.google.mlkit.vision.face.FaceDetection
import com.google.mlkit.vision.face.FaceDetector
import com.google.mlkit.vision.face.FaceDetectorOptions
import dagger.hilt.android.AndroidEntryPoint
import java.io.File
import java.util.concurrent.Executors
import kotlinx.coroutines.launch

/**
 * Kamera depan + deteksi wajah real-time ML Kit (on-device).
 *
 * Mode ENROLL: daftar wajah (template dikirim ke api/face/enroll).
 * Mode CAPTURE: selfie absen; foto + template diserahkan ke pemanggil
 * untuk diverifikasi server saat check-in/check-out.
 * Tombol ambil hanya aktif bila tepat satu wajah terbaca jelas.
 */
@OptIn(ExperimentalGetImage::class)
@AndroidEntryPoint class FaceCameraFragment : Fragment() {
    enum class Mode { ENROLL, CAPTURE }
    var mode: Mode = Mode.ENROLL
    var captureTitle: String = "Absen Masuk"
    /** Tampilkan tombol keluar (layar daftar wajah dari auth gate). */
    var showLogout: Boolean = false
    var onEnrolled: (() -> Unit)? = null
    var onLogout: (() -> Unit)? = null
    var onCaptured: ((selfie: File, template: JsonArray, detail: JsonObject?) -> Unit)? = null

    private var _binding: FragmentFaceCameraBinding? = null
    private val binding get() = _binding!!
    private val viewModel: FaceViewModel by viewModels()
    private var analysisExecutor = Executors.newSingleThreadExecutor()
    private var detector: FaceDetector? = null
    private var imageCapture: ImageCapture? = null
    @Volatile private var latest: FaceTemplate.Assessment? = null
    @Volatile private var capturing = false
    private var enrollHandled = false
    /** true = wajah sudah terdaftar (ganti wajah wajib PIN lama). */
    private var isChange = false
    private var pendingChange = false

    private val cameraPermission = registerForActivityResult(
        ActivityResultContracts.RequestPermission()) { granted ->
        if (_binding == null) return@registerForActivityResult
        if (granted) startCamera()
        else {
            binding.status.text = "Izin kamera ditolak"
            binding.hint.text =
                "Aktifkan izin kamera untuk E-ABSENSI di Pengaturan HP, lalu kembali ke layar ini."
            AppToast.show(binding.root,
                "Izin kamera diperlukan untuk verifikasi wajah", success = false)
        }
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentFaceCameraBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        if (analysisExecutor.isShutdown)
            analysisExecutor = Executors.newSingleThreadExecutor()
        Anim.enter(binding.root)
        when (mode) {
            Mode.ENROLL -> {
                binding.title.text = "Daftar Wajah"
                binding.subtitle.text = "Sekali saja, untuk verifikasi absenmu"
                binding.hint.text =
                    "Wajahmu dipindai di HP ini (ML Kit). Yang dikirim ke server " +
                    "hanya template titik wajah, supaya absen tidak bisa dititipkan."
                binding.capture.text = "Daftarkan Wajah Saya"
                binding.pinBox.isVisible = true
                renderPinUi()
                viewModel.loadStatus()
                observeStatus()
            }
            Mode.CAPTURE -> {
                binding.title.text = captureTitle
                binding.subtitle.text = "Selfie + verifikasi wajah"
                binding.hint.text =
                    "Posisikan wajah di dalam bingkai. Absen hanya terkirim " +
                    "bila wajah terdeteksi dan cocok dengan wajah terdaftar."
                binding.capture.text = "Ambil Selfie"
            }
        }
        binding.logout.isVisible = showLogout
        binding.logout.setOnClickListener { Anim.press(it); onLogout?.invoke() }
        binding.back.setOnClickListener {
            Anim.press(it)
            if (showLogout) onLogout?.invoke()
            else parentFragmentManager.popBackStack()
        }
        binding.capture.setOnClickListener { Anim.press(it); capture() }
        observeEnroll()
        ensureCameraPermission()
    }

    /** PIN: enroll pertama buat PIN 6 digit; ganti wajah wajib PIN lama
     *  dan hasilnya menunggu persetujuan admin. */
    private fun renderPinUi() {
        if (_binding == null) return
        when {
            pendingChange -> {
                binding.title.text = "Ganti Wajah"
                binding.subtitle.text = "Menunggu persetujuan admin"
                binding.pinLabel.text = "Permintaan ganti wajah sedang ditinjau"
                binding.pinHint.text =
                    "Wajah lama tetap aktif sampai admin menyetujui. " +
                    "Kamu tidak perlu mengirim ulang."
                binding.pinInput.isVisible = false
                binding.pinConfirm.isVisible = false
                binding.capture.text = "Menunggu Persetujuan Admin"
            }
            isChange -> {
                binding.title.text = "Ganti Wajah"
                binding.subtitle.text = "Wajib PIN + persetujuan admin"
                binding.pinLabel.text = "Masukkan PIN wajahmu"
                binding.pinHint.text =
                    "Ganti wajah wajib PIN 6 digit dan menunggu persetujuan " +
                    "admin. Wajah lama tetap aktif sampai disetujui."
                binding.pinInput.isVisible = true
                binding.pinConfirm.isVisible = false
                binding.capture.text = "Kirim Ganti Wajah"
            }
            else -> {
                binding.pinLabel.text = "Buat PIN wajah 6 digit"
                binding.pinHint.text =
                    "PIN ini wajib dipakai bila nanti kamu mengganti wajah. " +
                    "Simpan baik-baik, jangan dibagikan."
                binding.pinInput.isVisible = true
                binding.pinConfirm.isVisible = true
                binding.capture.text = "Daftarkan Wajah Saya"
            }
        }
        refreshCaptureButton()
    }
    private fun observeStatus() {
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                viewModel.status.collect { status ->
                    if (_binding == null || status == null) return@collect
                    isChange = status.enrolled
                    pendingChange = status.pendingChange
                    renderPinUi()
                }
            }
        }
    }
    /** PIN valid yang akan dikirim, atau null + pesan bila belum benar. */
    private fun validPin(): String? {
        if (mode != Mode.ENROLL) return null
        val pin = binding.pinInput.text.toString().trim()
        if (pin.length != 6 || !pin.all { it.isDigit() }) {
            AppToast.show(binding.root,
                if (isChange) "Masukkan PIN wajah 6 digit dulu"
                else "Buat PIN 6 digit dulu ya", success = false)
            return null
        }
        if (!isChange && pin != binding.pinConfirm.text.toString().trim()) {
            AppToast.show(binding.root,
                "PIN dan ulangannya tidak sama", success = false)
            return null
        }
        return pin
    }
    private fun observeEnroll() {
        if (mode != Mode.ENROLL) return
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                viewModel.enroll.collect { state ->
                    if (_binding == null) return@collect
                    when (state) {
                        FaceViewModel.EnrollState.Sending -> {
                            binding.capture.setLoading(true,
                                if (isChange) "Mengirim…" else "Mendaftarkan…")
                        }
                        FaceViewModel.EnrollState.Done -> {
                            if (!enrollHandled) {
                                enrollHandled = true
                                AppToast.show(binding.root,
                                    if (isChange) "Wajah berhasil diganti."
                                    else "Wajah terdaftar. Selamat bekerja!")
                                onEnrolled?.invoke()
                            }
                        }
                        is FaceViewModel.EnrollState.Pending -> {
                            if (!enrollHandled) {
                                enrollHandled = true
                                // Jujur: belum terganti, menunggu admin.
                                AppToast.show(binding.root, state.message,
                                    success = false)
                                onEnrolled?.invoke()
                            }
                        }
                        is FaceViewModel.EnrollState.Error -> {
                            capturing = false
                            binding.capture.setLoading(false)
                            AppToast.show(binding.root, state.message, success = false)
                            renderPinUi()
                            viewModel.resetEnroll()
                        }
                        FaceViewModel.EnrollState.Idle -> Unit
                    }
                }
            }
        }
    }

    private fun ensureCameraPermission() {
        val granted = ContextCompat.checkSelfPermission(
            requireContext(), Manifest.permission.CAMERA) ==
            PackageManager.PERMISSION_GRANTED
        if (granted) startCamera()
        else cameraPermission.launch(Manifest.permission.CAMERA)
    }

    private fun startCamera() {
        val future = ProcessCameraProvider.getInstance(requireContext())
        future.addListener({
            if (_binding == null) return@addListener
            runCatching {
                val provider = future.get()
                val preview = Preview.Builder().build().also {
                    it.setSurfaceProvider(binding.preview.surfaceProvider)
                }
                imageCapture = ImageCapture.Builder()
                    .setCaptureMode(ImageCapture.CAPTURE_MODE_MINIMIZE_LATENCY)
                    .build()
                val analysis = ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .build()
                    .also { it.setAnalyzer(analysisExecutor, ::analyze) }
                provider.unbindAll()
                provider.bindToLifecycle(
                    viewLifecycleOwner, CameraSelector.DEFAULT_FRONT_CAMERA,
                    preview, imageCapture, analysis)
            }.onFailure {
                if (_binding != null) {
                    binding.status.text = "Kamera tidak tersedia"
                    binding.hint.text =
                        "Kamera depan tidak bisa dibuka di perangkat ini."
                }
            }
        }, ContextCompat.getMainExecutor(requireContext()))
    }

    /** Deteksi real-time tiap frame analisis (ML Kit on-device).
     *  ImageProxy.image memang API eksperimental CameraX; pemakaiannya
     *  di sini standar untuk ML Kit, jadi lint opt-in disuppress lokal. */
    @SuppressLint("UnsafeOptInUsageError")
    private fun analyze(proxy: ImageProxy) {
        val media = proxy.image
        if (media == null) { proxy.close(); return }
        val detector = detector ?: FaceDetection.getClient(
            FaceDetectorOptions.Builder()
                .setPerformanceMode(FaceDetectorOptions.PERFORMANCE_MODE_FAST)
                .setLandmarkMode(FaceDetectorOptions.LANDMARK_MODE_ALL)
                .setContourMode(FaceDetectorOptions.CONTOUR_MODE_ALL)
                .setClassificationMode(FaceDetectorOptions.CLASSIFICATION_MODE_ALL)
                .build()
        ).also { this.detector = it }
        val rotation = proxy.imageInfo.rotationDegrees
        val image = InputImage.fromMediaImage(media, rotation)
        // Ukuran frame setelah rotasi, untuk menilai besar wajah.
        val swapped = rotation == 90 || rotation == 270
        val frameW = if (swapped) proxy.height else proxy.width
        val frameH = if (swapped) proxy.width else proxy.height
        detector.process(image)
            .addOnSuccessListener { faces ->
                val result = FaceTemplate.assess(faces, frameW, frameH)
                latest = result
                activity?.runOnUiThread {
                    if (_binding == null || capturing) return@runOnUiThread
                    binding.status.text = result.message
                    binding.statusDot.setBackgroundResource(
                        if (result.ok) R.drawable.bg_dot_green
                        else R.drawable.bg_dot_gray)
                    binding.guide.alpha = if (result.ok) 1f else 0.55f
                    refreshCaptureButton()
                }
            }
            .addOnFailureListener {
                latest = FaceTemplate.Assessment(false,
                    "Deteksi wajah gagal. Coba cahaya yang lebih terang.")
            }
            .addOnCompleteListener { proxy.close() }
    }

    private fun refreshCaptureButton() {
        if (_binding == null) return
        val ready = latest?.ok == true && !capturing && !pendingChange
        binding.capture.isEnabled = ready
    }

    private fun capture() {
        if (mode == Mode.ENROLL && pendingChange) {
            AppToast.show(binding.root,
                "Ganti wajahmu masih menunggu persetujuan admin.",
                success = false)
            return
        }
        val pin = if (mode == Mode.ENROLL) validPin() ?: return else null
        val assessment = latest
        val template = assessment?.template
        if (assessment?.ok != true || template == null) {
            AppToast.show(binding.root,
                assessment?.message ?: "Wajah belum terdeteksi", success = false)
            return
        }
        val capture = imageCapture ?: return
        capturing = true
        binding.capture.setLoading(true, "Mengambil foto…")
        refreshCaptureButton()
        val (file, _) = SelfieCapture.newPhotoUri(requireContext())
        val options = ImageCapture.OutputFileOptions.Builder(file).build()
        capture.takePicture(options,
            ContextCompat.getMainExecutor(requireContext()),
            object : ImageCapture.OnImageSavedCallback {
                override fun onImageSaved(output: ImageCapture.OutputFileResults) {
                    if (_binding == null) return
                    when (mode) {
                        Mode.ENROLL -> viewModel.enroll(
                            template, assessment.detail,
                            SelfieCapture.encodeBase64(file), pin)
                        Mode.CAPTURE -> {
                            capturing = false
                            binding.capture.setLoading(false)
                            onCaptured?.invoke(file, template, assessment.detail)
                        }
                    }
                }
                override fun onError(exception: ImageCaptureException) {
                    capturing = false
                    if (_binding == null) return
                    binding.capture.setLoading(false)
                    if (mode == Mode.ENROLL) renderPinUi()
                    else binding.capture.text = "Ambil Selfie"
                    refreshCaptureButton()
                    AppToast.show(binding.root,
                        "Gagal mengambil foto. Coba lagi.", success = false)
                }
            })
    }

    override fun onDestroyView() {
        detector?.close(); detector = null
        analysisExecutor.shutdown()
        super.onDestroyView(); _binding = null
    }
}
