package app.nezha.absensi.mobile.ui.face
import app.nezha.absensi.mobile.ui.common.showSafe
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
import app.nezha.absensi.mobile.ui.common.PinSheet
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
    /** Mode di arguments: ganti tema/process-death tidak mengubah
     *  CAPTURE menjadi Daftar Wajah (audit v0.2.0). */
    var mode: Mode
        get() = runCatching {
            Mode.valueOf(arguments?.getString("face_mode") ?: "ENROLL")
        }.getOrDefault(Mode.ENROLL)
        set(v) {
            arguments = (arguments ?: Bundle()).apply {
                putString("face_mode", v.name)
            }
        }
    var captureTitle: String
        get() = arguments?.getString("face_title") ?: "Absen Masuk"
        set(v) {
            arguments = (arguments ?: Bundle()).apply {
                putString("face_title", v)
            }
        }
    /** Tampilkan tombol keluar (layar daftar wajah dari auth gate). */
    var showLogout: Boolean
        get() = arguments?.getBoolean("face_logout") ?: false
        set(v) {
            arguments = (arguments ?: Bundle()).apply {
                putBoolean("face_logout", v)
            }
        }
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
    /** Throttle ML Kit: analisis maks ~8 frame/detik agar HP
     *  32-bit tidak panas/lag; liveness kedip tetap terbaca. */
    @Volatile private var lastAnalyzeAt = 0L
    @Volatile private var analyzing = false
    @Volatile private var capturing = false
    private var enrollHandled = false
    /** true = wajah sudah terdaftar (ganti wajah wajib PIN lama). */
    private var isChange = false
    private var pendingChange = false
    /** PIN dari PinSheet (tidak lagi inline); null = belum diisi. */
    private var pin: String? = null
    private var ringAnimator: android.animation.ObjectAnimator? = null
    /** Liveness daftar/ganti wajah (bank-style): mata terbuka ->
     *  kedip -> terbuka lagi membuktikan manusia hidup, bukan foto. */
    private enum class Liveness { WAIT_OPEN, WAIT_BLINK, WAIT_REOPEN, DONE }
    private var liveness = Liveness.WAIT_OPEN
    /** Wajah sukses terkunci: foto berhenti di frame yang lolos,
     *  tombol tetap diklik manual dan foto+template terkunci inilah
     *  yang dikirim ke server (bukan ambil ulang saat tombol ditekan). */
    private var lockedFile: File? = null
    private var lockedTemplate: JsonArray? = null
    private var lockedDetail: JsonObject? = null
    @Volatile private var locking = false

    private val cameraPermission = registerForActivityResult(
        ActivityResultContracts.RequestPermission()) { granted ->
        if (_binding == null) return@registerForActivityResult
        if (granted) startCamera()
        else {
            binding.status.text = "Izin kamera ditolak"
            binding.statusDot.setBackgroundResource(R.drawable.bg_dot_red)
            binding.ring.setBackgroundResource(R.drawable.bg_face_ring_red)
            binding.hint.text = "Aktifkan izin kamera untuk verifikasi wajah"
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
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition.apply(this, binding.root)) Anim.enter(binding.root)
        // Kamera hanya di lingkaran: clip oval, sisanya putih bersih.
        binding.previewClip.outlineProvider =
            object : android.view.ViewOutlineProvider() {
                override fun getOutline(view: View,
                                        outline: android.graphics.Outline) {
                    outline.setOval(0, 0, view.width, view.height)
                }
            }
        binding.previewClip.clipToOutline = true
        when (mode) {
            Mode.ENROLL -> {
                binding.title.text = "Daftar Wajah"
                binding.subtitle.isVisible = false
                // Foto formal: lurus, mata terbuka, mulut tertutup.
                binding.hint.text =
                    "Wajah lurus, mata terbuka, mulut tertutup, lalu kedipkan mata"
                binding.capture.text = "Daftarkan Wajah Saya"
                binding.pinBox.isVisible = true
                binding.pinDivider.isVisible = true
                renderPinUi()
                viewModel.loadStatus()
                observeStatus()
            }
            Mode.CAPTURE -> {
                binding.title.text = captureTitle
                binding.subtitle.isVisible = false
                binding.hint.text = "Posisikan wajah di dalam lingkaran, lalu kedipkan mata"
                binding.capture.text = "Gunakan Foto Ini"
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
        binding.retake.setOnClickListener { Anim.press(it); retake() }
        binding.pinBox.setOnClickListener {
            if (mode == Mode.ENROLL && !pendingChange) openPinSheet()
        }
        startRingAnimation()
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
                binding.subtitle.isVisible = false
                binding.pinLabel.text = "Permintaan ganti wajah sedang ditinjau"
                binding.pinHint.isVisible = false
                binding.pinAction.isVisible = false
                binding.capture.text = "Menunggu Persetujuan Admin"
            }
            isChange -> {
                binding.title.text = "Ganti Wajah"
                binding.subtitle.isVisible = false
                binding.pinLabel.text = "Masukkan PIN wajahmu"
                binding.pinHint.isVisible = false
                binding.pinAction.isVisible = true
                binding.pinAction.text = if (pin == null)
                    "Masukkan PIN 6 digit ›" else "PIN terisi · ketuk untuk ubah ›"
                binding.capture.text = "Kirim Ganti Wajah"
            }
            else -> {
                binding.pinLabel.text = "Buat PIN wajah 6 digit"
                binding.pinHint.isVisible = false
                binding.pinAction.isVisible = true
                binding.pinAction.text = if (pin == null)
                    "Buat PIN 6 digit ›" else "PIN terisi · ketuk untuk ubah ›"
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
    /**
     * Sheet PIN reusable: buat+konfirmasi untuk daftar pertama,
     * masukkan PIN lama untuk ganti wajah. Salah/tidak sama shake
     * di dalam sheet; PIN ditolak server membuka sheet lagi dgn shake.
     */
    private fun openPinSheet(initialError: String? = null,
                             thenCapture: Boolean = false) {
        if (!isAdded) return
        PinSheet().apply {
            createMode = !isChange
            sheetTitle = if (isChange) "PIN Wajah" else "Buat PIN Wajah"
            sheetSubtitle = ""
            this.initialError = initialError
            onPinConfirmed = { confirmed ->
                pin = confirmed
                renderPinUi()
                if (thenCapture) capture()
            }
        }.showSafe(parentFragmentManager, "pin-sheet")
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
                            refreshCaptureButton()
                            AppToast.show(binding.root, state.message, success = false)
                            val pinWrong = state.message.contains("pin", true)
                            if (pinWrong) pin = null
                            renderPinUi()
                            viewModel.resetEnroll()
                            if (pinWrong && _binding != null)
                                openPinSheet(initialError =
                                    "PIN salah. Coba masukkan lagi ya.")
                        }
                        FaceViewModel.EnrollState.Idle -> Unit
                    }
                }
            }
        }
    }

    private fun ensureCameraPermission() {
        val ctx = context ?: return
        val granted = ContextCompat.checkSelfPermission(
            ctx, Manifest.permission.CAMERA) ==
            PackageManager.PERMISSION_GRANTED
        if (granted) startCamera()
        else cameraPermission.launch(Manifest.permission.CAMERA)
    }

    private fun startCamera() {
        val ctx = context ?: return
        val future = ProcessCameraProvider.getInstance(ctx)
        future.addListener({
            // View bisa sudah hancur saat future selesai: akses
            // viewLifecycleOwner di titik itu melempar
            // IllegalStateException (Sentry ABSENSI-ANDROID-4/-1).
            if (_binding == null || !isAdded || view == null)
                return@addListener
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
                    binding.statusDot.setBackgroundResource(R.drawable.bg_dot_red)
            binding.ring.setBackgroundResource(R.drawable.bg_face_ring_red)
                }
            }
        }, ContextCompat.getMainExecutor(ctx))
    }

    /** Deteksi real-time tiap frame analisis (ML Kit on-device).
     *  ImageProxy.image memang API eksperimental CameraX; pemakaiannya
     *  di sini standar untuk ML Kit, jadi lint opt-in disuppress lokal. */
    @SuppressLint("UnsafeOptInUsageError")
    private fun analyze(proxy: ImageProxy) {
        val now = android.os.SystemClock.uptimeMillis()
        if (analyzing || capturing || lockedFile != null ||
            now - lastAnalyzeAt < 120) {
            proxy.close(); return
        }
        lastAnalyzeAt = now
        val media = proxy.image
        if (media == null) { proxy.close(); return }
        analyzing = true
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
                // Daftar/ganti wajah wajib formal; selfie absen tidak.
                val result = FaceTemplate.assess(faces, frameW, frameH,
                    formal = mode == Mode.ENROLL)
                latest = result
                activity?.runOnUiThread {
                    if (_binding == null || capturing || locking || lockedFile != null) return@runOnUiThread
                    renderFaceState(result)
                }
            }
            .addOnFailureListener {
                latest = FaceTemplate.Assessment(false,
                    "Deteksi wajah gagal, coba cahaya lebih terang")
                activity?.runOnUiThread {
                    if (_binding != null && !capturing && !locking && lockedFile == null)
                        renderFaceState(latest!!)
                }
            }
            .addOnCompleteListener { analyzing = false; proxy.close() }
    }

    private fun refreshCaptureButton() {
        if (_binding == null) return
        // Tombol hanya aktif setelah wajah terkunci otomatis.
        binding.capture.isEnabled =
            lockedFile != null && !capturing && !pendingChange
        binding.retake.isVisible = lockedFile != null && !capturing
    }

    /** Ambil ulang: buang foto terkunci, ulangi liveness dari awal. */
    private fun retake() {
        if (capturing || locking) return
        lockedFile?.delete()
        lockedFile = null; lockedTemplate = null; lockedDetail = null
        liveness = Liveness.WAIT_OPEN
        binding.lockedImage.isVisible = false
        binding.lockedImage.setImageDrawable(null)
        binding.status.text = "Posisikan wajah di dalam lingkaran"
        binding.hint.text =
            "Posisikan wajah di dalam lingkaran, lalu kedipkan mata"
        binding.ring.setBackgroundResource(R.drawable.bg_face_ring)
        binding.statusDot.setBackgroundResource(R.drawable.bg_dot_gray)
        ringAnimator?.resume()
        refreshCaptureButton()
    }

    /** Wajah pas + kedip selesai -> foto diambil dan berhenti
     *  (terkunci) di wajah sukses itu; preview tidak bergerak lagi. */
    private fun lockCapture(result: FaceTemplate.Assessment) {
        val template = result.template ?: return
        val capture = imageCapture ?: return
        val ctx = context ?: return
        locking = true
        binding.status.text = "Mengunci wajah…"
        val (file, _) = SelfieCapture.newPhotoUri(ctx)
        capture.takePicture(
            ImageCapture.OutputFileOptions.Builder(file).build(),
            ContextCompat.getMainExecutor(ctx),
            object : ImageCapture.OnImageSavedCallback {
                override fun onImageSaved(output: ImageCapture.OutputFileResults) {
                    locking = false
                    if (_binding == null) { file.delete(); return }
                    lockedFile = file
                    lockedTemplate = template
                    lockedDetail = result.detail
                    // lifecycleScope fragment: callback kamera bisa tiba
                    // sesudah view hancur (viewLifecycleOwner null).
                    lifecycleScope.launch {
                        val bitmap = kotlinx.coroutines.withContext(
                            kotlinx.coroutines.Dispatchers.IO) {
                            loadLockedBitmap(file)
                        }
                        if (_binding != null && bitmap != null) {
                            binding.lockedImage.setImageBitmap(bitmap)
                            binding.lockedImage.isVisible = true
                        }
                    }
                    binding.status.text = "Wajah terkunci"
                    binding.hint.text =
                        "Foto ini yang dikirim ke server. Ketuk tombol untuk lanjut."
                    binding.ring.setBackgroundResource(R.drawable.bg_face_ring_green)
                    binding.statusDot.setBackgroundResource(R.drawable.bg_dot_green)
                    ringAnimator?.pause()
                    Anim.pop(binding.previewClip)
                    refreshCaptureButton()
                }
                override fun onError(exception: ImageCaptureException) {
                    locking = false
                    file.delete()
                    if (_binding == null) return
                    liveness = Liveness.WAIT_OPEN
                    AppToast.show(binding.root,
                        "Gagal mengunci foto. Coba lagi.", success = false)
                    refreshCaptureButton()
                }
            })
    }

    /** Bitmap foto terkunci dengan rotasi EXIF + cermin kamera depan,
     *  supaya yang tampil sama seperti preview. */
    private fun loadLockedBitmap(file: File): android.graphics.Bitmap? {
        val bounds = android.graphics.BitmapFactory.Options()
            .apply { inJustDecodeBounds = true }
        android.graphics.BitmapFactory.decodeFile(file.absolutePath, bounds)
        var sample = 1
        while (bounds.outWidth / (sample * 2) >= 720 &&
            bounds.outHeight / (sample * 2) >= 720) sample *= 2
        val raw = android.graphics.BitmapFactory.decodeFile(
            file.absolutePath,
            android.graphics.BitmapFactory.Options().apply { inSampleSize = sample })
            ?: return null
        val orientation = runCatching {
            android.media.ExifInterface(file.absolutePath).getAttributeInt(
                android.media.ExifInterface.TAG_ORIENTATION,
                android.media.ExifInterface.ORIENTATION_NORMAL)
        }.getOrDefault(android.media.ExifInterface.ORIENTATION_NORMAL)
        val matrix = android.graphics.Matrix()
        when (orientation) {
            android.media.ExifInterface.ORIENTATION_ROTATE_90 -> matrix.postRotate(90f)
            android.media.ExifInterface.ORIENTATION_ROTATE_180 -> matrix.postRotate(180f)
            android.media.ExifInterface.ORIENTATION_ROTATE_270 -> matrix.postRotate(270f)
        }
        matrix.postScale(-1f, 1f) // cermin seperti preview kamera depan
        return runCatching {
            android.graphics.Bitmap.createBitmap(
                raw, 0, 0, raw.width, raw.height, matrix, true)
        }.getOrDefault(raw)
    }

    /**
     * Render status bank-style: border lingkaran hijau (pas) / kuning
     * (menunggu kedip) / merah (belum pas), titik status mengikuti,
     * teks satu baris. Daftar/ganti wajah wajib liveness kedip.
     */
    private fun renderFaceState(result: FaceTemplate.Assessment) {
        if (_binding == null || lockedFile != null || locking) return
        // Liveness kedip wajib di SEMUA mode (daftar, ganti, selfie
        // absen): foto wajah orang lain tidak bisa berkedip.
        when {
            result.faceCount != 1 -> {
                if (liveness != Liveness.DONE) liveness = Liveness.WAIT_OPEN
            }
            liveness == Liveness.WAIT_OPEN && result.ok && result.eyesOpen ->
                liveness = Liveness.WAIT_BLINK
            liveness == Liveness.WAIT_BLINK && result.eyesClosed ->
                liveness = Liveness.WAIT_REOPEN
            liveness == Liveness.WAIT_REOPEN && result.ok && result.eyesOpen ->
                liveness = Liveness.DONE
        }
        val waitingBlink = result.ok && liveness != Liveness.DONE
        binding.status.text = when {
            waitingBlink && liveness == Liveness.WAIT_REOPEN ->
                "Bagus, buka mata lagi"
            waitingBlink -> "Kedipkan mata untuk verifikasi"
            result.ok -> "Wajah pas, mengunci…"
            else -> result.message
        }
        // Border lingkaran yang berubah warna, bukan kotak bergerak:
        // abu = belum ada wajah, kuning = menunggu kedip,
        // hijau = wajah pas, merah = wajah ada tapi belum pas.
        binding.ring.setBackgroundResource(when {
            result.faceCount == 0 -> R.drawable.bg_face_ring
            waitingBlink -> R.drawable.bg_face_ring_yellow
            result.ok -> R.drawable.bg_face_ring_green
            else -> R.drawable.bg_face_ring_red
        })
        binding.statusDot.setBackgroundResource(when {
            result.faceCount == 0 -> R.drawable.bg_dot_gray
            waitingBlink -> R.drawable.bg_dot_yellow
            result.ok -> R.drawable.bg_dot_green
            else -> R.drawable.bg_dot_red
        })
        if (result.ok && !waitingBlink) ringAnimator?.pause()
        else ringAnimator?.resume()
        refreshCaptureButton()
        // Pas + kedip selesai: otomatis terkunci di wajah sukses ini.
        if (result.ok && liveness == Liveness.DONE) lockCapture(result)
    }

    /** Tombol diklik manual: mengirim foto+template yang sudah
     *  terkunci otomatis, bukan mengambil foto baru. */
    private fun capture() {
        if (mode == Mode.ENROLL && pendingChange) {
            AppToast.show(binding.root,
                "Ganti wajahmu masih menunggu persetujuan admin.",
                success = false)
            return
        }
        val file = lockedFile
        val template = lockedTemplate
        if (file == null || template == null) {
            AppToast.show(binding.root,
                "Posisikan wajah lalu kedipkan mata sampai terkunci",
                success = false)
            return
        }
        if (mode == Mode.ENROLL && pin == null) {
            // PIN dulu lewat sheet, lalu foto terkunci dikirim.
            openPinSheet(thenCapture = true)
            return
        }
        when (mode) {
            Mode.ENROLL -> {
                capturing = true
                refreshCaptureButton()
                binding.capture.setLoading(true,
                    if (isChange) "Mengirim…" else "Mendaftarkan…")
                lifecycleScope.launch {
                    val selfie = kotlinx.coroutines.withContext(
                        kotlinx.coroutines.Dispatchers.IO) {
                        SelfieCapture.encodeBase64(file)
                    }
                    if (_binding != null)
                        viewModel.enroll(template, lockedDetail, selfie, pin)
                }
            }
            Mode.CAPTURE -> {
                val callback = onCaptured
                if (callback == null) {
                    AppToast.show(binding.root,
                        "Layar dimuat ulang. Kembali lalu coba absen lagi ya.",
                        success = false)
                } else {
                    capturing = true
                    refreshCaptureButton()
                    binding.capture.setLoading(true, "Menyiapkan…")
                    callback.invoke(file, template, lockedDetail)
                }
            }
        }
    }

    /** Lingkaran bernapas halus saat mencari wajah; berhenti saat pas. */
    private fun startRingAnimation() {
        ringAnimator?.cancel()
        ringAnimator = android.animation.ObjectAnimator.ofFloat(
            binding.previewClip, View.SCALE_X, 1f, 1.015f).apply {
            duration = 1600
            repeatCount = android.animation.ValueAnimator.INFINITE
            repeatMode = android.animation.ValueAnimator.REVERSE
            interpolator =
                android.view.animation.AccelerateDecelerateInterpolator()
            addUpdateListener {
                if (_binding == null) return@addUpdateListener
                val v = it.animatedValue as Float
                binding.previewClip.scaleY = v
            }
            start()
        }
    }
    override fun onDestroyView() {
        ringAnimator?.cancel()
        detector?.close(); detector = null
        analysisExecutor.shutdown()
        super.onDestroyView(); _binding = null
    }
}
