package app.nezha.absensi.mobile.ui.profile
import app.nezha.absensi.mobile.ui.common.showSafe
import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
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
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.reminder.ReminderScheduler
import app.nezha.absensi.mobile.data.AppPrefs
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.databinding.FragmentProfileBinding
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.setTextIfChanged
import app.nezha.absensi.mobile.ui.common.ConfirmSheet
import app.nezha.absensi.mobile.ui.common.PickerSheet
import app.nezha.absensi.mobile.data.model.User
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.bindAvatar
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

@AndroidEntryPoint class ProfileFragment : Fragment() {
    private var _binding: FragmentProfileBinding? = null
    private val binding get() = _binding!!
    private val viewModel: ProfileViewModel by viewModels()
    private var shimmer: android.animation.ObjectAnimator? = null
    private var currentUser: User? = null
    private var currentOffice: String? = null
    private var currentShift: String? = null
    private var editSheet: EditProfileSheet? = null
    private val notificationPermission = registerForActivityResult(
        ActivityResultContracts.RequestPermission()) { granted ->
        if (_binding != null && !granted) AppToast.show(binding.root,
            "Izin notifikasi ditolak. Pengingat tidak akan tampil.",
            success = false)
    }
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentProfileBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        app.nezha.absensi.mobile.ui.common.SharedTransition.enterIfFirst(this, binding.root)
        // Kartu profil overlay di FrameLayout header yang sama dengan hero
        // (layout). JANGAN bringToFront(): di LinearLayout itu memindahkan
        // kartu jadi anak terakhir sehingga kartu turun ke bawah menu.
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.menuVersionSub.setTextIfChanged(BuildConfig.VERSION_NAME)
        binding.menuFace.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openFaceEnroll(it) }
        binding.menuNotification.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openNotifications(it) }
        binding.menuPayroll.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openPayslips(it) }
        binding.menuEmployeeData.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openEmployeeData(it) }
        binding.menuUpdate.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.checkUpdateManually() }
        binding.menuVersion.setOnClickListener {
            Anim.press(it)
            AppToast.show(binding.root, "E-ABSENSI ${BuildConfig.VERSION_NAME}")
        }
        binding.menuEdit.setOnClickListener { Anim.press(it); openEditProfile() }
        binding.editPencil.setOnClickListener { Anim.press(it); openEditProfile() }
        binding.avatarBox.setOnClickListener { Anim.press(it); openEditProfile() }
        binding.menuPhone.setOnClickListener { Anim.press(it); openEditProfile() }
        binding.menuAddress.setOnClickListener { Anim.press(it); openEditProfile() }
        binding.menuEmployee.setOnClickListener {
            Anim.press(it)
            AppToast.show(binding.root, "Nomor induk dikelola admin")
        }
        binding.menuDivision.setOnClickListener {
            Anim.press(it)
            AppToast.show(binding.root, "Divisi dikelola admin")
        }
        binding.menuOffice.setOnClickListener {
            Anim.press(it)
            (activity as? MainActivity)?.openOfficeMap(null, null, it)
        }
        binding.menuShift.setOnClickListener { Anim.press(it) }
        binding.menuPosition.setOnClickListener { Anim.press(it) }
        binding.menuSupervisor.setOnClickListener { Anim.press(it) }
        binding.menuHoliday.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openHolidays(it) }
        binding.menuSwap.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openShiftSwaps(it) }
        binding.menuApproval.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openApprovals(it) }
        setupReminderToggle()
        setupThemeMenu()
        binding.logout.setOnClickListener {
            Anim.press(it)
            ConfirmSheet.newInstance(
                "Keluar dari E-ABSENSI?",
                "Kamu perlu masuk lagi untuk absen dan melihat data.",
                "Keluar"
            ).apply {
                val sheet = this
                onConfirm = {
                    viewModel.logout {
                        sheet.dismiss()
                        (activity as? MainActivity)?.onLoggedOut()
                    }
                }
            }.showSafe(parentFragmentManager, "logout")
        }
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
                    viewModel.face.collect { face ->
                        if (_binding == null || face == null) return@collect
                        binding.menuFaceSub.setTextIfChanged(when {
                            face.pendingChange ->
                                "Ganti wajah menunggu persetujuan admin"
                            face.enrolled && face.pinSet ->
                                "Terdaftar · ganti wajah wajib PIN + persetujuan admin"
                            face.enrolled ->
                                "Terdaftar · ketuk untuk ganti wajah (wajib PIN)"
                            else -> "Belum terdaftar · ketuk untuk mendaftar"
                        })
                    }
                }
                launch {
                    viewModel.saving.collect { saving ->
                        editSheet?.setSubmitting(saving)
                    }
                }
                launch {
                    viewModel.message.collect { msg ->
                        if (msg != null && _binding != null) {
                            AppToast.show(binding.root, msg.first,
                                success = msg.second)
                            if (!msg.second) editSheet?.showError(msg.first)
                            viewModel.clearMessage()
                        }
                    }
                }
                viewModel.state.collect { ui ->
                    if (_binding == null) return@collect
                    when (ui) {
                        is UiState.Loading -> {
                            binding.skeleton.root.isVisible = true
                            binding.content.isVisible = false
                            binding.profileCard.isVisible = false
                        }
                        is UiState.Success -> {
                            binding.skeleton.root.isVisible = false
                            if (!binding.content.isVisible) {
                                binding.content.isVisible = true
                                binding.profileCard.isVisible = true
                                // Tanpa Anim.enter lagi di sini: root
                                // sudah enterIfFirst, mengulang animasi
                                // kartu+konten tiap back membuat lag.
                            }
                            binding.profileCard.isVisible = true
                            val (user, dash) = ui.data
                            currentUser = user
                            currentOffice = dash?.office?.name ?: user.officeName
                            bindAvatar(binding.avatarImage, binding.avatar,
                                user.name, user.avatarUrl)
                            binding.employeeLine.isVisible =
                                !user.employeeNumber.isNullOrBlank()
                            binding.employeeLine.setTextIfChanged(
                                "No. induk ${user.employeeNumber}")
                            binding.menuEmployeeSub.setTextIfChanged(
                                user.employeeNumber ?: "–")
                            binding.menuDivisionSub.setTextIfChanged(
                                user.division ?: "–")
                            binding.menuPhoneSub.setTextIfChanged(
                                user.phone?.takeIf { it.isNotBlank() }
                                    ?: "Belum diisi · ketuk untuk edit")
                            binding.menuAddressSub.setTextIfChanged(
                                user.address?.takeIf { it.isNotBlank() }
                                    ?: "Belum diisi · ketuk untuk edit")
                            binding.name.setTextIfChanged(user.name.ifBlank { "Pengguna" })
                            // Kartu profil hanya data penting: nama,
                            // no. induk, jabatan/divisi. Email & nomor
                            // HP tidak ditampilkan di kartu (tetap bisa
                            // dilihat/diedit lewat menu & Edit Profil).
                            // Dedupe case-insensitive agar tidak tampil
                            // "Karyawan · STAF IT · karyawan".
                            val seen = mutableSetOf<String>()
                            binding.roleLine.setTextIfChanged(
                                listOf(user.position, user.division, user.role)
                                    .mapNotNull { it?.trim()?.takeIf { v -> v.isNotEmpty() } }
                                    .filter { seen.add(it.lowercase()) }
                                    .joinToString(" · ")
                                    .ifBlank { "Karyawan" })
                            binding.menuOfficeSub.setTextIfChanged(
                                dash?.office?.name ?: user.officeName ?: "–")
                            val shift = dash?.shift
                            binding.menuPositionSub.setTextIfChanged(
                                user.position?.takeIf { it.isNotBlank() } ?: "–")
                            binding.menuSupervisorSub.setTextIfChanged(when {
                                !user.supervisorName.isNullOrBlank() ->
                                    user.supervisorName
                                user.canApprove && user.subordinateCount > 0 ->
                                    "Kamu atasan dari ${user.subordinateCount} karyawan"
                                else -> "–"
                            })
                            // Persetujuan satu pintu: kartu Home
                            // (dengan jumlah menunggu). Menu Profil
                            // tidak diduplikat lagi di sini.
                            binding.menuApproval.isVisible = false
                            currentShift = when {
                                shift?.startTime != null && shift.endTime != null ->
                                    "${shift.name} · ${Format.timeOf(shift.startTime)} – ${Format.timeOf(shift.endTime)}"
                                shift != null -> shift.name
                                else -> user.shiftName
                            }
                            binding.menuShiftSub.setTextIfChanged(when {
                                shift?.startTime != null && shift.endTime != null ->
                                    "${shift.name} · ${Format.timeOf(shift.startTime)} – ${Format.timeOf(shift.endTime)}"
                                shift != null -> shift.name
                                else -> user.shiftName ?: "–"
                            })
                        }
                        is UiState.Error -> {
                            binding.skeleton.root.isVisible = false
                            binding.content.isVisible = true
                            AppToast.show(binding.root, ui.message, success = false)
                        }
                    }
                }
            }
        }
    }
    private fun openEditProfile() {
        val user = currentUser
        if (user == null) {
            AppToast.show(binding.root,
                "Data profil belum termuat. Coba lagi sebentar.",
                success = false)
            viewModel.refresh()
            return
        }
        EditProfileSheet().apply {
            editSheet = this
            this.user = user
            officeName = currentOffice
            shiftName = currentShift
            onSave = { name, phone, address, avatarBase64, mime ->
                viewModel.saveProfile(name, phone, address,
                    avatarBase64, mime) { success ->
                    if (success) {
                        editSheet?.dismiss(); editSheet = null
                    }
                }
            }
        }.showSafe(parentFragmentManager, "edit-profile")
    }
    /** Pengaturan Mode Tampilan: Terang / Gelap / Mengikuti sistem.
     *  Pilihan tersimpan dan langsung diterapkan (activity recreate). */
    private fun setupThemeMenu() {
        fun render() {
            val context = context ?: return
            binding.menuThemeSub.setTextIfChanged(AppPrefs.themeLabel(context))
            binding.menuThemeIcon.setImageResource(
                if (AppPrefs.themeMode(context) == "dark")
                    app.nezha.absensi.mobile.R.drawable.ic_sun
                else app.nezha.absensi.mobile.R.drawable.ic_moon)
        }
        render()
        binding.menuTheme.setOnClickListener {
            Anim.press(it)
            // Tangkap context SEBELUM apply{}: di dalam apply, receiver
            // terdekat adalah PickerSheet, jadi requireContext() di
            // onPick menunjuk sheet yang sudah ter-dismiss/detach saat
            // callback jalan -> IllegalStateException "Fragment not
            // attached to a context" (Sentry ABSENSI-ANDROID-1, force
            // close saat klik ubah tema).
            val appContext = requireContext().applicationContext
            PickerSheet().apply {
                sheetTitle = "Mode Tampilan"
                compact = true
                selectedIndex = listOf("light", "dark", "system")
                    .indexOf(AppPrefs.themeMode(appContext))
                items = listOf(
                    "Terang" to "Latar putih, teks hitam",
                    "Gelap" to "Latar hitam, teks putih",
                    "Mengikuti Sistem" to "Sesuai pengaturan HP")
                icons = listOf(
                    app.nezha.absensi.mobile.R.drawable.ic_sun,
                    app.nezha.absensi.mobile.R.drawable.ic_moon,
                    app.nezha.absensi.mobile.R.drawable.ic_settings)
                onPick = { index ->
                    val mode = listOf("light", "dark", "system")[index]
                    if (mode != AppPrefs.themeMode(appContext)) {
                        AppPrefs.setThemeMode(appContext, mode)
                    } else render()
                }
            }.showSafe(parentFragmentManager, "theme-picker")
        }
    }
    /** Toggle pengingat absen: simpan prefs, jadwalkan/batalkan alarm,
     *  minta izin notifikasi saat dinyalakan. */
    private fun setupReminderToggle() {
        val context = requireContext()
        binding.reminderSwitch.setChecked(
            AppPrefs.reminderEnabled(context), animate = false)
        setupReminderOptions()
        updateReminderSub()
        binding.reminderSwitch.setOnCheckedChangeListener { _, checked ->
            AppPrefs.setReminderEnabled(context, checked)
            if (checked) {
                ReminderScheduler.schedule(context)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                    ContextCompat.checkSelfPermission(
                        context, Manifest.permission.POST_NOTIFICATIONS) !=
                    PackageManager.PERMISSION_GRANTED) {
                    notificationPermission.launch(
                        Manifest.permission.POST_NOTIFICATIONS)
                }
                AppToast.show(binding.root, "Pengingat absen dinyalakan")
            } else {
                ReminderScheduler.cancel(context)
                AppToast.show(binding.root, "Pengingat absen dimatikan")
            }
            updateReminderSub()
            renderReminderOptions(animate = true)
        }
        binding.menuReminder.setOnClickListener {
            Anim.press(it)
            binding.reminderSwitch.isChecked = !binding.reminderSwitch.isChecked
        }
    }
    /** Slider menit + checkbox masuk/pulang (komponen Threads custom):
     *  tersimpan di prefs dan alarm dijadwal ulang seketika. Minimal satu
     *  checkbox harus aktif — validasi mengembalikan centang terakhir. */
    private fun setupReminderOptions() {
        val context = requireContext()
        val slider = binding.reminderLeadSlider
        slider.minValue = 5; slider.maxValue = 60; slider.stepValue = 5
        slider.setValue(AppPrefs.reminderLeadMinutes(context), animate = false)
        binding.reminderLeadLabel.setTextIfChanged(
            Format.duration(AppPrefs.reminderLeadMinutes(context).toLong()))
        slider.onValueChanged = { minutes, _ ->
            binding.reminderLeadLabel.setTextIfChanged(Format.duration(minutes.toLong()))
        }
        slider.onValueChangeFinished = { minutes ->
            AppPrefs.setReminderLeadMinutes(context, minutes)
            if (AppPrefs.reminderEnabled(context))
                ReminderScheduler.schedule(context)
            updateReminderSub()
        }
        binding.reminderInCheck.setChecked(
            AppPrefs.reminderForCheckIn(context), animate = false)
        binding.reminderOutCheck.setChecked(
            AppPrefs.reminderForCheckOut(context), animate = false)
        fun onCheckChanged(isIn: Boolean, checked: Boolean) {
            val other = if (isIn) AppPrefs.reminderForCheckOut(context)
                else AppPrefs.reminderForCheckIn(context)
            if (!checked && !other) {
                // Validasi: pengingat wajib untuk minimal satu arah.
                if (isIn) binding.reminderInCheck.setCheckedSilently(true)
                else binding.reminderOutCheck.setCheckedSilently(true)
                AppToast.show(binding.root,
                    "Minimal satu pengingat harus aktif", success = false)
                return
            }
            if (isIn) AppPrefs.setReminderForCheckIn(context, checked)
            else AppPrefs.setReminderForCheckOut(context, checked)
            if (AppPrefs.reminderEnabled(context))
                ReminderScheduler.schedule(context)
        }
        binding.reminderInCheck.setOnCheckedChangeListener { _, c ->
            onCheckChanged(true, c) }
        binding.reminderOutCheck.setOnCheckedChangeListener { _, c ->
            onCheckChanged(false, c) }
        binding.reminderInRow.setOnClickListener {
            binding.reminderInCheck.toggle() }
        binding.reminderOutRow.setOnClickListener {
            binding.reminderOutCheck.toggle() }
        renderReminderOptions(animate = false)
    }
    private fun renderReminderOptions(animate: Boolean) {
        val context = context ?: return
        val show = AppPrefs.reminderEnabled(context)
        val options = binding.reminderOptions
        if (show && !options.isVisible) {
            options.isVisible = true
            if (animate) Anim.enter(options)
        } else if (!show) options.isVisible = false
    }
    private fun updateReminderSub() {
        val context = context ?: return
        binding.menuReminderSub.setTextIfChanged(
            if (AppPrefs.reminderEnabled(context))
                "Aktif · ${Format.duration(AppPrefs.reminderLeadMinutes(context).toLong())} sebelum · " +
                    AppPrefs.shiftText(context)
            else "Nonaktif")
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}

