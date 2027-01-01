package app.nezha.absensi.mobile.ui.home
import app.nezha.absensi.mobile.ui.common.showSafe
import android.Manifest
import android.content.pm.PackageManager
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.activity.result.contract.ActivityResultContracts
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
import app.nezha.absensi.mobile.core.location.Fix
import app.nezha.absensi.mobile.core.location.LocationHelper
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.Dashboard
import app.nezha.absensi.mobile.databinding.FragmentHomeBinding
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.detail.DetailFragment
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.QueueSheet
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.bindAvatar
import app.nezha.absensi.mobile.ui.common.setAlphaIfChanged
import app.nezha.absensi.mobile.ui.common.setEnabledIfChanged
import app.nezha.absensi.mobile.ui.common.setTextIfChanged
import app.nezha.absensi.mobile.ui.common.setVisibleIfChanged
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.face.FaceCameraFragment
import com.google.gson.JsonArray
import dagger.hilt.android.AndroidEntryPoint
import java.io.File
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

@AndroidEntryPoint class HomeFragment : Fragment() {
    private var _binding: FragmentHomeBinding? = null
    private val binding get() = _binding!!
    private val viewModel: HomeViewModel by viewModels()
    private var dashboard: Dashboard? = null
    private var lastFix: Fix? = null
    private var pendingCheckIn = true
    private var selfieFile: File? = null
    private var faceTemplate: JsonArray? = null
    private var breakStartMillis: Long? = null
    private var clockJob: Job? = null
    private var shimmer: android.animation.ObjectAnimator? = null
    private var dotPulse: android.animation.ObjectAnimator? = null
    private var attendanceSheet: AttendanceConfirmSheet? = null
    private var queueSheet: QueueSheet? = null

    private val locationPermission = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()) { result ->
        if (result.values.any { it }) refreshLocation()
        else if (_binding != null) AppToast.show(binding.root,
            "Izin lokasi diperlukan untuk absen", success = false)
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentHomeBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        binding.dateLine.setTextIfChanged(Format.todayLong())
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener {
            viewModel.refresh { if (_binding != null) binding.swipe.isRefreshing = false }
            refreshLocation()
        }
        binding.retry.setOnClickListener { Anim.press(it); viewModel.refresh() }
        binding.bell.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openNotifications(it)
        }
        binding.refreshLocation.setOnClickListener { Anim.press(it); refreshLocation() }
        binding.attendanceButton.setOnClickListener { Anim.press(it); startAttendance() }
        binding.breakSlide.onSlideComplete = { toggleBreak() }
        binding.breakSlide.setLabel("Geser untuk mulai istirahat")
        binding.officeCard.setOnClickListener {
            Anim.press(it)
            (activity as? MainActivity)?.openOfficeMap(
                lastFix?.lat, lastFix?.lng, it)
        }
        binding.quickLeave.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openRequest(leave = true) }
        binding.quickOvertime.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openRequest(leave = false) }
        // Payroll = Slip Gaji: satu layar terkunci wajah+PIN,
        // tidak lagi lewat segment Payroll di Laporan.
        binding.quickPayroll.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openPayslips(it) }
        binding.quickReport.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openReport(payroll = false) }
        binding.quickSwap.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openShiftSwaps(it) }
        binding.quickHoliday.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openHolidays(it) }
        // Riwayat sudah ada di bottom nav; menu cepat ini Chat.
        binding.quickChat.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openChatList(it) }
        binding.quickHr.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openHrHub(it) }
        binding.approvalCard.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openApprovals(it) }
        binding.approvalBox.setOnClickListener {
            Anim.press(it); openApprovalDetail(it) }
        binding.holidayBanner.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openHolidays(it) }
        binding.queueCard.setOnClickListener {
            Anim.press(it)
            QueueSheet().apply {
                queueSheet = this
                events = viewModel.queueEvents()
                onSync = { viewModel.syncQueue() }
                onClearRejected = {
                    viewModel.clearRejectedQueue()
                    queueSheet?.setSubmitting(false)
                }
            }.showSafe(parentFragmentManager, "offline-queue")
        }
        shimmer = Anim.shimmer(binding.skeleton.root)
        dotPulse = Anim.pulse(binding.liveDot)
        startClock()
        ensureLocationPermission()
        observe()
    }
    private fun startClock() {
        clockJob?.cancel()
        // Audit v0.2.8: jam 1 detik hanya saat layar STARTED;
        // di background/tab lain loop berhenti (baterai/CPU).
        clockJob = viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                while (isActive) {
                    if (_binding != null) {
                        binding.clock.setTextIfChanged(Format.clockNow())
                        // Timer istirahat berjalan tiap detik.
                        breakStartMillis?.let {
                            binding.breakTimer
                                .setTextIfChanged(Format.elapsedClock(it))
                        }
                    }
                    delay(1000)
                }
            }
        }
    }
    private fun observe() {
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
                    viewModel.state.collect { ui ->
                        if (_binding == null) return@collect
                        binding.swipe.isRefreshing = false
                        when (ui) {
                            is UiState.Loading -> {
                                binding.skeleton.root.isVisible = true
                                binding.content.isVisible = false
                                binding.errorBox.isVisible = false
                            }
                            is UiState.Success -> {
                                binding.skeleton.root.isVisible = false
                                binding.errorBox.isVisible = false
                                if (!binding.content.isVisible) {
                                    binding.content.isVisible = true
                                    // Kembali dari halaman shared element:
                                    // kartu menyusut pulang, isi diam.
                                    app.nezha.absensi.mobile.ui.common.SharedTransition.enterIfFirst(this@HomeFragment, binding.content)
                                }
                                render(ui.data)
                            }
                            is UiState.Error -> {
                                binding.skeleton.root.isVisible = false
                                binding.content.isVisible = false
                                binding.errorBox.isVisible = true
                                binding.errorText.setTextIfChanged(ui.message)
                            }
                        }
                    }
                }
                launch {
                    viewModel.message.collect { msg ->
                        if (msg != null && _binding != null) {
                            AppToast.show(binding.root, msg.first, success = msg.second)
                            // Gagal kirim: sheet konfirmasi tetap terbuka
                            // dengan error, bisa diperbaiki dan kirim ulang.
                            if (!msg.second) attendanceSheet?.showError(msg.first)
                            viewModel.clearMessage()
                        }
                    }
                }
                launch {
                    viewModel.queue.collect { (pending, rejected) ->
                        if (_binding == null) return@collect
                        binding.queueCard.setVisibleIfChanged(pending + rejected > 0)
                        binding.queueTitle.setTextIfChanged(when {
                            rejected > 0 && pending > 0 ->
                                "$pending absen menunggu terkirim · $rejected ditolak"
                            rejected > 0 -> "$rejected absen offline ditolak server"
                            else -> "$pending absen offline menunggu terkirim"
                        })
                    }
                }
                launch {
                    viewModel.submitting.collect { submitting ->
                        attendanceSheet?.setSubmitting(submitting)
                        queueSheet?.setSubmitting(submitting)
                        if (_binding != null) {
                            if (submitting) {
                                binding.attendanceButton.setLoading(true)
    binding.breakSlide.setSlideLoading(true)
                            } else {
                                binding.attendanceButton.setLoading(false)
binding.breakSlide.setSlideLoading(false)
                                dashboard?.let { render(it) }
                            }
                        }
                    }
                }
            }
        }
    }
    private fun render(dash: Dashboard) {
        dashboard = dash
        val user = dash.user
        binding.greeting.setTextIfChanged("Halo, ${user?.name?.substringBefore(" ") ?: "kamu"}")
        binding.quickHrLabel.setTextIfChanged(
            app.nezha.absensi.mobile.ui.hr.HrFeature.hubTitle(user))
        bindAvatar(binding.avatarImage, binding.avatar, user?.name, user?.avatarUrl)
        binding.bellBadge.setVisibleIfChanged(dash.unreadNotifications > 0, animateIn = false)
        val today = dash.today
        val checkedIn = !today?.checkIn.isNullOrBlank()
        val checkedOut = !today?.checkOut.isNullOrBlank()
        binding.statusToday.setTextIfChanged(when {
            checkedOut -> "Selesai · sudah absen pulang"
            checkedIn -> "Sudah absen masuk"
            else -> "Belum absen hari ini"
        })
        binding.checkInTime.setTextIfChanged(Format.timeOf(today?.checkIn))
        binding.checkOutTime.setTextIfChanged(Format.timeOf(today?.checkOut))
        binding.workDuration.setTextIfChanged(Format.duration(today?.workMinutes))
        val shift = dash.shift
        binding.shiftChip.setTextIfChanged(shift?.name ?: user?.shiftName ?: "Shift –")
        binding.shiftLine.setTextIfChanged(when {
            shift?.startTime != null && shift.endTime != null ->
                "Jam kerja ${Format.timeOf(shift.startTime)} – ${Format.timeOf(shift.endTime)}" +
                    (today?.lateMinutes?.takeIf { it > 0 }?.let { " · telat ${Format.duration(it)}" } ?: "")
            else -> "Jadwal shift dari server"
        })
        binding.officeName.setTextIfChanged(dash.office?.name ?: user?.officeName ?: "Kantor")
        binding.attendanceButton.setTextIfChanged(when {
            checkedOut -> "Sudah Absen Hari Ini"
            checkedIn -> "Absen Pulang"
            else -> "Absen Masuk"
        })
        binding.attendanceButton.setEnabledIfChanged(!checkedOut)
        binding.attendanceHint.setVisibleIfChanged(false, animateIn = false)
        binding.holidayBanner.setVisibleIfChanged(dash.isHoliday)
        if (dash.isHoliday) binding.holidayText.setTextIfChanged(
            "Hari ini libur" + (dash.holidayName?.let { " · $it" } ?: "") +
                " · absen wajib alasan")
        // Validasi luar jam: badge + penjelasan belum final yang eksplisit.
        val approvalBadge = Format.approvalBadge(today?.approvalStatus)
        binding.approvalBox.setVisibleIfChanged(approvalBadge != null)
        if (approvalBadge != null) {
            binding.approvalBadge.setTextIfChanged(approvalBadge)
            binding.approvalExplain.setTextIfChanged(
                Format.approvalExplain(today?.approvalStatus, today?.outsideReason))
        }
        val canApprove = user?.canApprove == true
        // Persetujuan satu pintu: kartu di bawah (selalu tampil
        // untuk atasan), bukan kartu + menu cepat yang sama.
        binding.quickApproval.setVisibleIfChanged(false, animateIn = false)
        binding.quickSpacerStart.setVisibleIfChanged(false, animateIn = false)
        binding.quickSpacerEnd.setVisibleIfChanged(false, animateIn = false)
        binding.approvalCard.setVisibleIfChanged(canApprove)
        binding.approvalText.setTextIfChanged(
            if (dash.pendingApprovals > 0)
                "${dash.pendingApprovals} pengajuan menunggu keputusanmu"
            else "Tidak ada yang menunggu keputusanmu")
        binding.statPresent.setTextIfChanged(dash.summary.present.toString())
        binding.statLate.setTextIfChanged(dash.summary.late.toString())
        binding.statLeave.setTextIfChanged(dash.summary.leave.toString())
        binding.statOvertime.setTextIfChanged(Format.number(dash.summary.overtimeHours))
        renderBreak(dash)
        updateGeofenceLine()
        if (viewModel.submitting.value) {
            binding.attendanceButton.setLoading(true)
binding.breakSlide.setSlideLoading(true)
        }
    }
    private fun breakButtonEnabled(): Boolean {
        val today = dashboard?.today
        return !today?.checkIn.isNullOrBlank() && today?.checkOut.isNullOrBlank()
    }
    /**
     * Ketuk status persetujuan -> halaman detail lengkap dengan
     * shared element transition (kartu membesar jadi halaman detail,
     * menyusut lagi saat back), sama seperti detail riwayat.
     */
    private fun openApprovalDetail(source: View) {
        val dash = dashboard ?: return
        val today = dash.today ?: return
        val badge = Format.approvalBadge(today.approvalStatus) ?: return
        val transition = "detail_approval_today"
        val breakMinutes = today.breakMinutes
            ?: Format.minutesBetween(today.breakStart, today.breakEnd)
        val detail = DetailFragment.newInstance(
            transitionName = transition,
            kind = "DETAIL PERSETUJUAN",
            icon = R.drawable.ic3d_approval,
            title = badge,
            subtitle = Format.dateLong(today.date ?: today.checkIn),
            badge = badge,
            explain = Format.approvalExplain(
                today.approvalStatus, today.outsideReason),
            rows = listOf(
                "Status absen" to Format.statusLabel(today.status),
                "Absen masuk" to today.checkIn?.let {
                    "${Format.dateShort(it)} · ${Format.timeOf(it)}" },
                "Absen pulang" to today.checkOut?.let {
                    "${Format.dateShort(it)} · ${Format.timeOf(it)}" },
                "Durasi kerja" to today.workMinutes?.let { Format.duration(it) },
                "Keterlambatan" to today.lateMinutes?.takeIf { it > 0 }
                    ?.let { Format.duration(it) },
                "Istirahat" to if (today.breakStart.isNullOrBlank()) null else
                    "${Format.timeOf(today.breakStart)}–" +
                        "${Format.timeOf(today.breakEnd)} · " +
                        Format.breakDurationText(breakMinutes,
                            today.breakStart, today.breakEnd),
                "Kantor" to (dash.office?.name ?: dash.user?.officeName),
                "Validasi luar jam" to badge,
                "Alasan luar jam" to today.outsideReason
            )
        )
        (activity as? MainActivity)?.openDetail(detail, source, transition)
    }
    /** Kartu istirahat mengikuti status server: belum masuk / sedang
     *  istirahat (timer jalan) / selesai (durasi) / sudah pulang. */
    private fun renderBreak(dash: Dashboard) {
        val today = dash.today
        val checkedIn = !today?.checkIn.isNullOrBlank()
        val checkedOut = !today?.checkOut.isNullOrBlank()
        val onBreak = today?.isOnBreak == true
        breakStartMillis = if (onBreak)
            Format.epochMillis(today?.breakStart) else null
        val breakMinutes = today?.breakMinutes
            ?: Format.minutesBetween(today?.breakStart, today?.breakEnd)
        binding.breakLine.setTextIfChanged(when {
            onBreak -> "Sedang istirahat sejak ${Format.timeOf(today?.breakStart)}"
            !today?.breakStart.isNullOrBlank() && !today?.breakEnd.isNullOrBlank() ->
                if ((breakMinutes ?: 0) <= 0)
                    "Selesai · kurang dari 1 menit"
                else "Selesai ${Format.timeOf(today?.breakStart)}–" +
                    "${Format.timeOf(today?.breakEnd)} · " +
                    Format.breakDurationText(breakMinutes,
                        today?.breakStart, today?.breakEnd)
            checkedOut -> "Hari kerja selesai"
            checkedIn -> "Belum istirahat hari ini"
            else -> "Absen masuk dulu untuk mulai istirahat"
        })
        binding.breakTimer.setTextIfChanged(when {
            onBreak && breakStartMillis != null ->
                Format.elapsedClock(breakStartMillis!!)
            onBreak -> "Berjalan"
            !today?.breakStart.isNullOrBlank() ->
                Format.breakDurationText(breakMinutes,
                    today?.breakStart, today?.breakEnd)
            else -> "––:––"
        })
        binding.breakSlide.setLabel(
            if (onBreak) "Geser untuk selesai istirahat"
            else "Geser untuk mulai istirahat")
        binding.breakSlide.setEnabledIfChanged(breakButtonEnabled())
        binding.breakSlide.setActive(onBreak)
        binding.breakCard.setAlphaIfChanged(if (checkedIn) 1f else 0.75f)
    }
    private fun toggleBreak() {
        val today = dashboard?.today
        if (today?.checkIn.isNullOrBlank()) {
            AppToast.show(binding.root,
                "Absen masuk dulu sebelum istirahat", success = false)
            return
        }
        if (!today?.checkOut.isNullOrBlank()) {
            AppToast.show(binding.root,
                "Sudah absen pulang hari ini", success = false)
            return
        }
        viewModel.submitBreak(start = today?.isOnBreak != true)
    }
    private fun ensureLocationPermission() {
        val granted = ContextCompat.checkSelfPermission(
            requireContext(), Manifest.permission.ACCESS_FINE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        // Kembali/back ke Home tidak meminta fix GPS baru bila fix
        // terakhir masih segar (<90 detik): permintaan GPS tiap
        // onViewCreated membuat back terasa lag parah.
        val fix = lastFix
        if (granted && (fix == null ||
                System.currentTimeMillis() - fix.timeMs > 90_000)) refreshLocation()
        else if (granted) updateGeofenceLine()
        else locationPermission.launch(arrayOf(
            Manifest.permission.ACCESS_FINE_LOCATION,
            Manifest.permission.ACCESS_COARSE_LOCATION))
    }
    private fun refreshLocation() {
        val granted = ContextCompat.checkSelfPermission(
            requireContext(), Manifest.permission.ACCESS_FINE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED ||
            ContextCompat.checkSelfPermission(
                requireContext(), Manifest.permission.ACCESS_COARSE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        if (!granted) { ensureLocationPermission(); return }
        if (_binding != null && lastFix == null)
            binding.geofenceLine.setTextIfChanged("Memeriksa lokasi…")
        val ctx = context ?: return
        viewLifecycleOwner.lifecycleScope.launch {
            val fix = LocationHelper.accurateFix(ctx)
            if (_binding == null) return@launch
            if (fix == null) {
                binding.geofenceLine.setTextIfChanged("GPS belum dapat sinyal. Nyalakan lokasi lalu coba lagi.")
                return@launch
            }
            if (!fix.isMock &&
                fix.accuracy > LocationHelper.MAX_ACCURACY_M) {
                AppToast.show(binding.root,
                    "Akurasi GPS masih ±${fix.accuracy.toInt()} m " +
                        "(maks 100 m). Pindah ke area terbuka, " +
                        "tunggu sinyal stabil, lalu ketuk Absen lagi.",
                    success = false)
                return@launch
            }
            lastFix = fix
            updateGeofenceLine()
        }
    }
    private fun updateGeofenceLine() {
        if (_binding == null) return
        val fix = lastFix ?: return
        binding.mockWarning.setVisibleIfChanged(fix.isMock)
        val office = viewModel.office ?: dashboard?.office
        if (office?.lat != null && office.lng != null) {
            val distance = LocationHelper.distanceMeters(
                fix.lat, fix.lng, office.lat, office.lng)
            val radius = office.radius ?: 100.0
            val inside = distance <= radius
            binding.geofenceLine.setTextIfChanged(if (inside)
                "Di dalam area · ${Format.distance(distance)} · ±${fix.accuracy.toInt()} m"
            else
                "Di luar area · ${Format.distance(distance)} (radius ${radius.toInt()} m)")
            binding.geofenceLine.setTextColor(ContextCompat.getColor(requireContext(),
                if (inside) R.color.green else R.color.live))
        } else {
            binding.geofenceLine.setTextIfChanged(
                "Lokasi didapat · ±${fix.accuracy.toInt()} m")
            binding.geofenceLine.setTextColor(
                ContextCompat.getColor(requireContext(), R.color.muted))
        }
    }
    /** Alur absen: cek wajah terdaftar -> izin lokasi -> fix GPS segar
     *  -> selfie deteksi wajah -> sheet konfirmasi. */
    private fun startAttendance() {
        val today = dashboard?.today
        pendingCheckIn = today?.checkIn.isNullOrBlank()
        if (!pendingCheckIn && !today?.checkOut.isNullOrBlank()) return
        if (pendingCheckIn) {
            binding.attendanceButton.setLoading(true, "Memeriksa wajah…")
            viewLifecycleOwner.lifecycleScope.launch {
                val enrolled = viewModel.faceEnrolled()
                if (_binding == null) return@launch
                binding.attendanceButton.setLoading(false)
                dashboard?.let { render(it) }
                if (enrolled == false) {
                    AppToast.show(binding.root,
                        "Wajah belum terdaftar. Daftarkan dulu ya.",
                        success = false)
                    (activity as? MainActivity)?.openFaceEnroll()
                } else {
                    // Terdaftar, atau status tak terbaca (server
                    // memverifikasi template saat absen dikirim).
                    startAttendanceWithLocation()
                }
            }
            return
        }
        startAttendanceWithLocation()
    }
    private fun startAttendanceWithLocation() {
        val granted = ContextCompat.checkSelfPermission(
            requireContext(), Manifest.permission.ACCESS_FINE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        if (!granted) { ensureLocationPermission(); return }
        binding.attendanceButton.setLoading(true, "Mencari lokasi…")
        val ctx = context ?: return
        viewLifecycleOwner.lifecycleScope.launch {
            val fix = LocationHelper.currentFix(ctx)
            if (_binding == null) return@launch
            binding.attendanceButton.setLoading(false)
            dashboard?.let { render(it) }
            if (fix == null) {
                AppToast.show(binding.root,
                    "GPS belum dapat sinyal. Nyalakan lokasi lalu coba lagi.",
                    success = false)
                return@launch
            }
            lastFix = fix
            updateGeofenceLine()
            if (fix.isMock) {
                AppToast.show(binding.root,
                    "Lokasi palsu terdeteksi. Matikan fake GPS dulu ya.",
                    success = false)
            }
            captureSelfie()
        }
    }
    /** Selfie wajib dengan deteksi wajah real-time (ML Kit). */
    private fun captureSelfie() {
        val fragment = FaceCameraFragment().apply {
            mode = FaceCameraFragment.Mode.CAPTURE
            captureTitle = if (pendingCheckIn) "Absen Masuk" else "Absen Pulang"
            onCaptured = { file, template, _ ->
                selfieFile = file
                faceTemplate = template
                parentFragmentManager.popBackStack()
                // popBackStack async: selesaikan transaksinya dulu
                // supaya sheet konfirmasi benar-benar tampil, bukan
                // hilang di tengah transaksi (wajah terkunci lalu
                // berhenti tanpa kelanjutan).
                parentFragmentManager.executePendingTransactions()
                showConfirmSheet()
            }
        }
        (activity as? MainActivity)?.openFaceCapture(fragment)
    }
    private fun showConfirmSheet() {
        if (!isAdded) return
        val fix = lastFix ?: return
        val sheet = AttendanceConfirmSheet().apply {
            attendanceSheet = this
            checkIn = pendingCheckIn
            this.fix = fix
            office = viewModel.office ?: dashboard?.office
            shift = dashboard?.shift
            isHoliday = dashboard?.isHoliday == true
            holidayName = dashboard?.holidayName
            selfieFile = this@HomeFragment.selfieFile
            onRetake = { captureSelfie() }
            onSubmit = { note, outsideReason ->
                // Encode selfie (decode+JPEG+base64) di background:
                // main thread Infinix tidak macet saat kirim absen.
                lifecycleScope.launch {
                    val selfie = selfieFile?.let { file ->
                        kotlinx.coroutines.withContext(
                            kotlinx.coroutines.Dispatchers.IO) {
                            SelfieCapture.encodeBase64(file)
                        }
                    }
                    viewModel.submitAttendance(
                        pendingCheckIn, fix, selfie, note, faceTemplate,
                        outsideReason) {
                        selfieFile?.delete()
                        attendanceSheet?.dismiss(); attendanceSheet = null
                    }
                }
            }
        }
        sheet.showSafe(parentFragmentManager, "attendance")
    }
    override fun onResume() {
        super.onResume()
        viewModel.refreshQueue()
        if (viewModel.queue.value.first > 0) viewModel.syncQueue()
        handleWidgetAction()
    }
    /**
     * Aksi cepat widget: membuka alur yang benar di Home (absen =
     * alur GPS+selfie+konfirmasi, istirahat = slide terkonfirmasi),
     * tidak pernah absen diam-diam dari widget.
     */
    fun handleWidgetAction() {
        val action = (activity as? MainActivity)?.consumeWidgetAction() ?: return
        if (_binding == null) return
        when (action) {
            MainActivity.ACTION_ATTENDANCE -> {
                val today = dashboard?.today
                when {
                    dashboard == null -> AppToast.show(binding.root,
                        "Memuat status hari ini dulu, lalu ketuk Absen Masuk/Pulang")
                    !today?.checkOut.isNullOrBlank() -> AppToast.show(binding.root,
                        "Sudah absen pulang hari ini. Sampai jumpa besok!")
                    else -> startAttendance()
                }
            }
            MainActivity.ACTION_BREAK -> {
                val today = dashboard?.today
                when {
                    dashboard == null -> AppToast.show(binding.root,
                        "Memuat status hari ini dulu, lalu geser tombol istirahat")
                    today?.checkIn.isNullOrBlank() -> AppToast.show(binding.root,
                        "Absen masuk dulu sebelum istirahat", success = false)
                    !today?.checkOut.isNullOrBlank() -> AppToast.show(binding.root,
                        "Sudah absen pulang hari ini", success = false)
                    else -> {
                        // Sorot slide istirahat; user tetap menggeser sendiri.
                        Anim.pop(binding.breakCard)
                        AppToast.show(binding.root,
                            if (today?.isOnBreak == true)
                                "Geser untuk selesai istirahat"
                            else "Geser untuk mulai istirahat")
                    }
                }
            }
        }
    }
    override fun onDestroyView() {
        clockJob?.cancel(); shimmer?.cancel(); dotPulse?.cancel()
        super.onDestroyView(); _binding = null
    }
}


