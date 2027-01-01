package app.nezha.absensi.mobile.ui
import android.Manifest
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.widget.Toast
import androidx.activity.OnBackPressedCallback
import androidx.fragment.app.DialogFragment
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.fragment.app.FragmentManager
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.push.PushNotifications
import app.nezha.absensi.mobile.core.update.Updater
import app.nezha.absensi.mobile.data.AppPrefs
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.SessionStore
import app.nezha.absensi.mobile.data.model.FaceStatus
import app.nezha.absensi.mobile.databinding.ActivityMainBinding
import app.nezha.absensi.mobile.ui.approval.ApprovalFragment
import app.nezha.absensi.mobile.ui.auth.AuthFragment
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.SharedTransition
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.face.FaceCameraFragment
import app.nezha.absensi.mobile.ui.history.HistoryFragment
import app.nezha.absensi.mobile.ui.holiday.HolidayFragment
import app.nezha.absensi.mobile.ui.detail.DetailFragment
import app.nezha.absensi.mobile.ui.home.HomeFragment
import app.nezha.absensi.mobile.ui.map.OfficeMapFragment
import app.nezha.absensi.mobile.ui.notification.NotificationFragment
import app.nezha.absensi.mobile.ui.profile.ProfileFragment
import app.nezha.absensi.mobile.ui.report.ReportFragment
import app.nezha.absensi.mobile.ui.request.RequestFragment
import app.nezha.absensi.mobile.ui.swap.ShiftSwapFragment
import app.nezha.absensi.mobile.ui.chat.ChatFragment
import app.nezha.absensi.mobile.ui.chat.ChatListFragment
import app.nezha.absensi.mobile.ui.hr.HrFeature
import app.nezha.absensi.mobile.ui.hr.HrHubFragment
import app.nezha.absensi.mobile.ui.hr.HrListFragment
import app.nezha.absensi.mobile.ui.hr.EmployeeDataFragment
import app.nezha.absensi.mobile.ui.hr.PayslipFragment
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import retrofit2.HttpException

@AndroidEntryPoint class MainActivity : AppCompatActivity() {
    @Inject lateinit var session: SessionStore
    @Inject lateinit var repo: Repository
    private lateinit var binding: ActivityMainBinding
    private var currentTab = -1
    /** Tab sebelum recreate (mis. ganti theme): kembali ke tab yang sama, bukan Home. */
    private var restoredTab = -1
    /** Riwayat tab untuk back pintar (tab sebelumnya, lalu Home). */
    private val tabHistory = mutableListOf<Int>()
    private var lastBackAt = 0L
    /** Aksi dari widget: "attendance" / "break", dikonsumsi Home. */
    var pendingWidgetAction: String? = null
        private set
    /** Tujuan klik push FCM, dikonsumsi setelah auth gate lolos. */
    private var pendingPushType: String? = null
    private var pendingPushItem:
        app.nezha.absensi.mobile.data.model.AppNotification? = null
    private var authenticated = false
    @Volatile private var gateChecking = true
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    private val notificationPermission = registerForActivityResult(
        ActivityResultContracts.RequestPermission()) { /* ditolak: pengingat diam */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        // Splash API menahan layar sampai auth gate selesai memeriksa token.
        val splash = installSplashScreen()
        super.onCreate(savedInstanceState)
        splash.setKeepOnScreenCondition { gateChecking }
        restoredTab = savedInstanceState?.getInt(KEY_TAB, -1) ?: -1
        binding = ActivityMainBinding.inflate(layoutInflater)
        setContentView(binding.root)
        binding.navHome.setOnClickListener { selectTab(0) }
        binding.navHistory.setOnClickListener { selectTab(1) }
        binding.navRequest.setOnClickListener { selectTab(2) }
        binding.navReport.setOnClickListener { selectTab(3) }
        binding.navProfile.setOnClickListener { selectTab(4) }
        binding.gateRetry.setOnClickListener { checkAuth() }
        supportFragmentManager.addOnBackStackChangedListener {
            if (authenticated && supportFragmentManager.backStackEntryCount == 0) {
                binding.bottomNav.isVisible = true
            }
        }
        Updater.cleanupInstalled(this)
        registerNetworkSync()
        handleWidgetIntent(intent)
        handlePushIntent(intent)
        setupBackNavigation()
        checkAuth()
    }
    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putInt(KEY_TAB, currentTab)
    }
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleWidgetIntent(intent)
        handlePushIntent(intent)
        if (authenticated && pendingPushType != null) openPendingPush()
        else if (pendingPushType == "registration_approved") showAuth()
        if (authenticated && pendingWidgetAction != null) {
            // Widget diketuk saat app terbuka: ke Home lalu jalankan aksi
            // yang benar (bukan absen diam-diam; Home membuka alurnya).
            val home = supportFragmentManager.findFragmentById(R.id.container)
                as? HomeFragment
            if (home != null && currentTab == 0) home.handleWidgetAction()
            else selectTab(0, force = true)
        }
    }
    private fun handleWidgetIntent(intent: Intent?) {
        val action = intent?.getStringExtra(EXTRA_WIDGET_ACTION)
        if (!action.isNullOrBlank()) pendingWidgetAction = action
    }
    private fun handlePushIntent(intent: Intent?) {
        val type = intent?.getStringExtra(PushNotifications.EXTRA_PUSH_TYPE)
        if (!type.isNullOrBlank()) {
            pendingPushType = type
            pendingPushItem = app.nezha.absensi.mobile.data.model
                .AppNotification(
                    id = intent.getLongExtra(
                        PushNotifications.EXTRA_NOTIFICATION_ID, 0L),
                    title = intent.getStringExtra(
                        PushNotifications.EXTRA_PUSH_TITLE) ?: "",
                    body = intent.getStringExtra(
                        PushNotifications.EXTRA_PUSH_BODY) ?: "",
                    type = type,
                    targetType = intent.getStringExtra(
                        PushNotifications.EXTRA_TARGET_TYPE),
                    targetId = intent.getLongExtra(
                        PushNotifications.EXTRA_TARGET_ID, 0L)
                        .takeIf { it > 0 })
        }
    }
    /** Klik notifikasi (daftar/push) -> konteks tujuan langsung. */
    fun openNotification(
        item: app.nezha.absensi.mobile.data.model.AppNotification) {
        if (!authenticated) { showAuth(); return }
        if (item.id > 0) lifecycleScope.launch {
            runCatching { repo.markNotificationRead(item.id) }
        }
        when (val dest = app.nezha.absensi.mobile.ui.notification
            .NotificationRouter.destination(item)) {
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.History -> selectTab(1, force = true)
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.Request ->
                openRequest(dest.leave)
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.HrList ->
                openSecondary(HrListFragment.newInstance(dest.feature, dest.targetId))
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.Payslips -> openPayslips()
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.Approvals -> openApprovals()
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.ShiftSwaps -> openShiftSwaps()
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.ChatList -> openChatList()
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.Profile -> selectTab(4, force = true)
            is app.nezha.absensi.mobile.ui.notification
                .NotificationRouter.Destination.Notifications -> openNotifications()
        }
    }
    /** Klik push membuka halaman yang relevan, bukan sekadar Home. */
    private fun openPendingPush() {
        val type = pendingPushType ?: return
        pendingPushType = null
        pendingPushItem?.let { item ->
            pendingPushItem = null
            if (type != "registration_approved") {
                openNotification(item); return
            }
        }
        when (type) {
            // Diterima admin: login sudah dilewati, wajah sudah
            // digerbang sebelum enterApp; lanjut lengkapi profil,
            // setelah itu absen dari Home.
            "registration_approved" -> {
                selectTab(4, force = true)
                AppToast.show(binding.root,
                    "Pendaftaran diterima. Lengkapi profil, lalu absen dari Home.")
            }
            "registration", "registration_rejected" -> openNotifications()
            "shift_swap" -> openShiftSwaps()
            "approval", "leave", "overtime", "face" -> openApprovals()
            "chat", "message", "xmpp" -> openChatList()
            "payslip", "payslips", "slip_gaji" -> openPayslips()
            "hr", "wfh", "task", "tasks", "progress", "announcement",
            "document", "reimbursement", "asset", "survey",
            "overtime_attendance" -> openHrHub()
            else -> openNotifications()
        }
    }
    fun consumeWidgetAction(): String? {
        val action = pendingWidgetAction
        pendingWidgetAction = null
        return action
    }
    /**
     * Navigasi back pintar, berurutan:
     * sheet terbuka > halaman sekunder > tab non-Home kembali ke tab
     * sebelumnya/Home > double-back untuk keluar. Tidak pernah langsung
     * menutup app dari statistik/lainnya (tab mana pun).
     */
    private fun setupBackNavigation() {
        onBackPressedDispatcher.addCallback(this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    val sheet = supportFragmentManager.fragments
                        .filterIsInstance<DialogFragment>()
                        .lastOrNull { it.isVisible }
                    when {
                        sheet != null -> sheet.dismiss()
                        supportFragmentManager.backStackEntryCount > 0 ->
                            supportFragmentManager.popBackStack()
                        authenticated && currentTab > 0 -> {
                            val previous = tabHistory.lastOrNull { it != currentTab }
                            tabHistory.clear()
                            selectTab(previous ?: 0, force = true, fromBack = true)
                        }
                        else -> {
                            val now = System.currentTimeMillis()
                            if (now - lastBackAt < 2_000) finish()
                            else {
                                lastBackAt = now
                                Toast.makeText(this@MainActivity,
                                    "Tekan sekali lagi untuk keluar",
                                    Toast.LENGTH_SHORT).show()
                            }
                        }
                    }
                }
            })
    }
    override fun onResume() {
        super.onResume()
        Updater.cleanupInstalled(this)
        Updater.check(this, lifecycleScope, supportFragmentManager)
        // Kembali ke aplikasi: kirim antrean absen offline bila ada.
        if (authenticated) syncOfflineQueue()
    }
    override fun onDestroy() {
        networkCallback?.let { callback ->
            runCatching {
                (getSystemService(CONNECTIVITY_SERVICE) as ConnectivityManager)
                    .unregisterNetworkCallback(callback)
            }
        }
        super.onDestroy()
    }
    /** Koneksi kembali: sinkronkan antrean offline otomatis. */
    private fun registerNetworkSync() {
        val manager = getSystemService(CONNECTIVITY_SERVICE) as ConnectivityManager
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                if (authenticated) runOnUiThread { syncOfflineQueue() }
            }
        }
        networkCallback = callback
        runCatching {
            manager.registerNetworkCallback(
                NetworkRequest.Builder()
                    .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                    .build(), callback)
        }
    }
    fun syncOfflineQueue() {
        if (repo.offlineQueue.pendingCount() == 0) return
        lifecycleScope.launch {
            runCatching { repo.syncOfflineQueue() }
                .onSuccess { summary ->
                    summary.message()?.let {
                        AppToast.show(binding.root, it,
                            success = summary.rejected.isEmpty())
                    }
                }
            // Gagal jaringan: antrean tetap utuh, dicoba lagi nanti.
        }
    }
    /** Minta izin notifikasi sekali untuk pengingat absen. */
    private fun maybeRequestNotificationPermission() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        if (!AppPrefs.reminderEnabled(this)) return
        if (ContextCompat.checkSelfPermission(
                this, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED) return
        if (AppPrefs.notificationAsked(this)) return
        AppPrefs.setNotificationAsked(this)
        notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    /** Auth guard aman: tidak ada layar di belakang gate yang tampil
     *  (bottom nav pun sembunyi) sebelum token divalidasi ke backend.
     *  Tanpa token / 401 -> login. Gagal jaringan -> gate + coba lagi,
     *  bukan diam-diam masuk. */
    private fun checkAuth() {
        authenticated = false
        gateChecking = true
        binding.bottomNav.isVisible = false
        binding.gate.isVisible = true
        binding.gateLoading.isVisible = true
        binding.gateError.isVisible = false
        binding.gateRetry.isVisible = false
        binding.gateRetry.setOnClickListener { checkAuth() }
        lifecycleScope.launch {
            val token = session.token.first()
            session.cachedToken = token
            if (token.isNullOrBlank()) { showAuth(); return@launch }
            // Paralel: status wajah diambil bersamaan validasi token,
            // bukan sesudahnya — hemat satu RTT jaringan seluler.
            // Hasilnya hanya dipakai bila token terbukti valid.
            val faceDeferred = async { runCatching { repo.faceStatus() } }
            runCatching { repo.me() }
                .onSuccess { checkFaceGate(faceDeferred) }
                .onFailure { faceDeferred.cancel() }
                .onFailure { e ->
                    gateChecking = false
                    if (e is HttpException && e.code() == 401) {
                        session.clear(); showAuth()
                    } else {
                        binding.gateLoading.isVisible = false
                        binding.gateError.isVisible = true
                        binding.gateError.text =
                            "Tidak bisa terhubung ke server. Periksa koneksi lalu coba lagi."
                        binding.gateRetry.isVisible = true
                    }
                }
        }
    }
    private fun enterApp() {
        authenticated = true
        tabHistory.clear()
        gateChecking = false
        binding.gate.isVisible = false
        binding.bottomNav.isVisible = true
        selectTab(if (restoredTab in 0..4) restoredTab else 0, force = true)
        restoredTab = -1
        Updater.check(this, lifecycleScope, supportFragmentManager)
        maybeRequestNotificationPermission()
        // Daftarkan token FCM perangkat ini ke akun yang sedang masuk.
        PushNotifications.fetchToken(this) { token ->
            lifecycleScope.launch { repo.registerPushToken(token) }
        }
        syncOfflineQueue()
        if (pendingPushType != null) openPendingPush()
    }
    private fun showAuth() {
        authenticated = false
        gateChecking = false
        currentTab = -1
        binding.gate.isVisible = false
        binding.bottomNav.isVisible = false
        SharedTransition.clear()
        supportFragmentManager.popBackStack(null, FragmentManager.POP_BACK_STACK_INCLUSIVE)
        replace(AuthFragment(), animate = true)
        Updater.check(this, lifecycleScope, supportFragmentManager)
    }
    fun onLoggedIn() {
        // Baru login: bottom nav tetap sembunyi sampai wajah terdaftar.
        authenticated = false
        gateChecking = true
        binding.bottomNav.isVisible = false
        binding.gate.isVisible = true
        binding.gateLoading.isVisible = true
        binding.gateError.isVisible = false
        binding.gateRetry.isVisible = false
        checkFaceGate()
    }
    /**
     * Gerbang wajah: setelah token valid, cek api/face/status.
     * Belum terdaftar -> layar daftar wajah (tanpa bottom nav).
     * Endpoint belum ada (404) -> tetap arahkan daftar; pendaftaran
     * akan gagal dengan pesan jujur dan ada tombol keluar.
     * Gagal jaringan -> gate coba lagi, bukan diam-diam masuk.
     */
    private fun checkFaceGate(
        prefetched: Deferred<Result<FaceStatus>>? = null) {
        lifecycleScope.launch {
            (prefetched?.await() ?: runCatching { repo.faceStatus() })
                .onSuccess { status ->
                    if (status.enrolled) {
                        enterApp()
                        if (status.pendingChange) AppToast.show(binding.root,
                            "Ganti wajahmu menunggu persetujuan admin. " +
                                "Wajah lama tetap aktif.", success = false)
                    } else showFaceEnroll()
                }
                .onFailure { e ->
                    if (e is HttpException && e.code() == 401) {
                        session.clear(); showAuth()
                    } else if (e is HttpException && e.code() == 404) {
                        showFaceEnroll()
                    } else {
                        gateChecking = false
                        binding.gate.isVisible = true
                        binding.gateLoading.isVisible = false
                        binding.gateError.isVisible = true
                        binding.gateError.text =
                            "Tidak bisa memeriksa status wajah. Periksa koneksi lalu coba lagi."
                        binding.gateRetry.isVisible = true
                        binding.gateRetry.setOnClickListener { checkFaceGate() }
                    }
                }
        }
    }
    private fun showFaceEnroll() {
        authenticated = false
        gateChecking = false
        currentTab = -1
        binding.gate.isVisible = false
        binding.bottomNav.isVisible = false
        supportFragmentManager.popBackStack(null, FragmentManager.POP_BACK_STACK_INCLUSIVE)
        replace(FaceCameraFragment().apply {
            mode = FaceCameraFragment.Mode.ENROLL
            showLogout = true
            onEnrolled = { enterApp() }
            onLogout = {
                lifecycleScope.launch { repo.logout() }
                showAuth()
            }
        }, animate = true)
    }
    /** Daftar/ganti wajah dari profil / sebelum absen. Ganti wajah
     *  wajib PIN dan menunggu persetujuan admin (ditangani layar wajah). */
    fun openFaceEnroll(shared: View? = null) {
        if (!authenticated) { showAuth(); return }
        openSecondary(FaceCameraFragment().apply {
            mode = FaceCameraFragment.Mode.ENROLL
            onEnrolled = { supportFragmentManager.popBackStack() }
        }, shared, if (shared != null) "face_enroll_card" else null)
    }
    fun openHolidays(shared: View? = null) =
        openSecondary(HolidayFragment(), shared,
            if (shared != null) "holiday_card" else null)
    /** Detail (absen/libur/tukar shift) dgn shared element transition. */
    fun openDetail(fragment: DetailFragment, shared: View?, transitionName: String) =
        openSecondary(fragment, shared, transitionName)
    /** Peta semua kantor dari kartu lokasi Home. */
    fun openOfficeMap(lat: Double?, lng: Double?, shared: View? = null) =
        openSecondary(OfficeMapFragment.newInstance(lat, lng), shared,
            if (shared != null) "office_map_card" else null)
    fun openShiftSwaps(shared: View? = null) =
        openSecondary(ShiftSwapFragment(), shared,
            if (shared != null) "swap_card" else null)
    fun openApprovals(shared: View? = null) =
        openSecondary(ApprovalFragment(), shared,
            if (shared != null) "approval_card" else null)
    /** Kamera selfie absen dengan deteksi wajah real-time. */
    fun openFaceCapture(fragment: FaceCameraFragment, shared: View? = null) {
        if (!authenticated) { showAuth(); return }
        openSecondary(fragment, shared,
            if (shared != null) "face_capture_card" else null)
    }
    fun onLoggedOut() = showAuth()
    fun selectTabPublic(tab: Int) = selectTab(tab)
    fun openRequest(leave: Boolean) {
        if (!authenticated) { showAuth(); return }
        selectTab(2, force = true,
            fragmentOverride = RequestFragment().apply { initialLeave = leave })
    }
    /** Payroll lama = Slip Gaji; Laporan hanya rekap + progress. */
    fun openReport(payroll: Boolean) {
        if (!authenticated) { showAuth(); return }
        if (payroll) openPayslips()
        else selectTab(3, force = true,
            fragmentOverride = ReportFragment())
    }
    fun openNotifications(shared: View? = null) =
        openSecondary(NotificationFragment(), shared, "bell")
    /** Hub HR v0.2.0 dari menu cepat Home (shared element kartu). */
    fun openHrHub(shared: View? = null) =
        openSecondary(HrHubFragment(), shared,
            if (shared != null) "hr_hub_card" else null)
    fun openHrList(feature: HrFeature, shared: View? = null) =
        openSecondary(HrListFragment.newInstance(feature), shared,
            if (shared != null) "hr_${feature.key}_card" else null)
    fun openPayslips(shared: View? = null) =
        openSecondary(PayslipFragment(), shared,
            if (shared != null) "payslip_card" else null)
    /** Data Kepegawaian Saya dari hub layanan / profil. */
    fun openEmployeeData(shared: View? = null) =
        openSecondary(EmployeeDataFragment(), shared,
            if (shared != null) "employee_data_card" else null)
    fun openChatList(shared: View? = null) =
        openSecondary(ChatListFragment(), shared,
            if (shared != null) "chat_card" else null)
    fun openChat(jid: String, title: String, groupChat: Boolean) =
        openSecondary(ChatFragment.newInstance(jid, title, groupChat))
    /**
     * Layar sekunder di atas tab. Dengan shared element: SATU
     * spesifikasi transisi untuk masuk dan kembali (SharedTransition)
     * — kartu membesar jadi halaman, back menyusut ke kartu yang sama
     * mengikuti jalur sebelumnya. Tanpa shared element: slide masuk
     * dari kanan dan kembali persis kebalikannya (durasi/kurva sama).
     * Animasi slide tidak pernah dipasang bersama shared element,
     * karena itulah yang membuat arah kembali terasa berbeda.
     */
    private var lastSecondaryAt = 0L
    private var lastSecondaryName: String? = null
    fun openSecondary(fragment: Fragment, shared: View? = null, name: String? = null) {
        if (!authenticated) { showAuth(); return }
        // Ketuk ganda tidak menumpuk fragment yang sama.
        val now = android.os.SystemClock.uptimeMillis()
        val key = name ?: fragment.javaClass.simpleName
        if (key == lastSecondaryName && now - lastSecondaryAt < 600) return
        lastSecondaryName = key; lastSecondaryAt = now
        binding.bottomNav.isVisible = false
        val tx = supportFragmentManager.beginTransaction()
        if (shared != null && name != null) {
            val source = supportFragmentManager.findFragmentById(R.id.container)
            // Bounds awal harus utuh: batalkan Anim.press yang sedang
            // mengecilkan kartu saat diketuk.
            SharedTransition.prepareSource(shared)
            shared.transitionName = name
            SharedTransition.remember(name, shared, source)
            // Nama yang sama diteruskan ke halaman tujuan (root-nya
            // memasang transitionName ini lewat SharedTransition).
            val args = Bundle(fragment.arguments ?: Bundle())
            args.putString(SharedTransition.ARG_NAME, name)
            fragment.arguments = args
            SharedTransition.install(fragment, source, themeColor(R.color.bg))
            tx.addSharedElement(shared, name)
            tx.setReorderingAllowed(true)
        } else {
            tx.setCustomAnimations(R.anim.slide_in_right, R.anim.fade_out,
                R.anim.fade_in, R.anim.slide_out_right)
        }
        tx.replace(R.id.container, fragment).addToBackStack("secondary")
        if (supportFragmentManager.isStateSaved) tx.commitAllowingStateLoss()
        else tx.commit()
    }
    fun checkUpdateManually() {
        AppToast.show(binding.root, "Memeriksa pembaruan…")
        Updater.check(this, lifecycleScope, supportFragmentManager, force = true) {
            AppToast.show(binding.root, "Sudah versi terbaru")
        }
    }
    private fun selectTab(tab: Int, force: Boolean = false,
                          fragmentOverride: Fragment? = null,
                          fromBack: Boolean = false) {
        if (!authenticated) { showAuth(); return }
        if (tab == currentTab && !force) return
        if (!fromBack && currentTab >= 0 && currentTab != tab) {
            tabHistory.remove(tab)
            tabHistory.add(currentTab)
            if (tabHistory.size > 8) tabHistory.removeAt(0)
        }
        currentTab = tab
        SharedTransition.clear()
        supportFragmentManager.popBackStack(null, FragmentManager.POP_BACK_STACK_INCLUSIVE)
        binding.bottomNav.isVisible = true
        val tabs = listOf(binding.navHome, binding.navHistory, binding.navRequest,
            binding.navReport, binding.navProfile)
        tabs.forEachIndexed { index, view ->
            view.setColorFilter(themeColor(if (index == tab) R.color.text else R.color.faint))
            view.alpha = if (index == tab) 1f else 0.7f
        }
        movePill(tabs[tab])
        Anim.press(tabs[tab])
        replace(fragmentOverride ?: when (tab) {
            1 -> HistoryFragment()
            2 -> RequestFragment()
            3 -> ReportFragment()
            4 -> ProfileFragment()
            else -> HomeFragment()
        }, animate = true)
    }
    private var pillAnimator: android.animation.ValueAnimator? = null
    private var pillPlaced = false

    /**
     * Liquid glass: kapsul kaca mengalir ke menu aktif seperti air —
     * memanjang (squash-stretch) di tengah perjalanan lalu menyusut
     * dengan overshoot lembut saat tiba, bukan geser kaku.
     */
    private fun movePill(target: View) {
        target.post {
            val pill = binding.navPill
            val endX = target.x + target.width / 2f - pill.width / 2f
            if (!pillPlaced) {
                pillPlaced = true
                pill.x = endX
                return@post
            }
            val startX = pill.x
            val distance = kotlin.math.abs(endX - startX)
            if (distance < 1f) return@post
            pillAnimator?.cancel()
            // Makin jauh lompatannya, makin terasa melarnya (dibatasi).
            val stretch = (distance / pill.width * 0.12f).coerceIn(0.08f, 0.28f)
            pillAnimator = android.animation.ValueAnimator.ofFloat(0f, 1f).apply {
                duration = 380
                interpolator =
                    app.nezha.absensi.mobile.core.animation.Anim.EASE_SPRING
                addUpdateListener { anim ->
                    val f = anim.animatedValue as Float
                    pill.x = startX + (endX - startX) * f
                    // Melar maksimal di tengah, kembali utuh saat tiba.
                    val wave = kotlin.math.sin(
                        f.coerceIn(0f, 1f) * Math.PI).toFloat()
                    pill.scaleX = 1f + stretch * wave
                    pill.scaleY = 1f - stretch * 0.45f * wave
                }
                addListener(object : android.animation.AnimatorListenerAdapter() {
                    override fun onAnimationEnd(a: android.animation.Animator) {
                        pill.x = endX; pill.scaleX = 1f; pill.scaleY = 1f
                    }
                })
                start()
            }
        }
    }
    companion object {
        const val EXTRA_WIDGET_ACTION = "open_action"
        private const val KEY_TAB = "current_tab"
        const val ACTION_ATTENDANCE = "attendance"
        const val ACTION_BREAK = "break"
    }
    private fun replace(fragment: Fragment, animate: Boolean) {
        val tx = supportFragmentManager.beginTransaction()
        if (animate) tx.setCustomAnimations(R.anim.fade_slide_in, R.anim.fade_out)
        tx.replace(R.id.container, fragment)
        if (supportFragmentManager.isStateSaved) tx.commitAllowingStateLoss()
        else tx.commit()
    }
}
