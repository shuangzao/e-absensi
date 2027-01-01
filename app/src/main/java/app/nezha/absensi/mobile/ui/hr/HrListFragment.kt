package app.nezha.absensi.mobile.ui.hr
import app.nezha.absensi.mobile.ui.common.showSafe

import android.graphics.Typeface
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.HrItem
import app.nezha.absensi.mobile.databinding.FragmentHrListBinding
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.applyThreadsButton
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.setTextIfChanged
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.core.camera.SelfieCapture
import app.nezha.absensi.mobile.core.location.Fix
import app.nezha.absensi.mobile.core.location.LocationHelper
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.face.FaceCameraFragment
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Daftar HR generik untuk semua resource api/hr/{resource}:
 * pull-refresh tema, skeleton, empty/error, render granular
 * (signature sama = tidak dibangun ulang), form sheet buat data,
 * detail sheet + approval atasan dengan jejak keputusan.
 */
@AndroidEntryPoint class HrListFragment : Fragment() {
    @Inject lateinit var repo: Repository
    private var _binding: FragmentHrListBinding? = null
    private val binding get() = _binding!!
    private val feature: HrFeature
        get() = HrFeature.byKey(arguments?.getString(ARG_FEATURE))
            ?: HrFeature.WFH
    private var items: List<HrItem> = emptyList()
    private var targetOpened = false
    private val targetId: Long?
        get() = arguments?.getLong(ARG_TARGET_ID, 0L)?.takeIf { it > 0 }
    private var loadedOnce = false
    /** Sesi lembur aktif saya (null = belum mulai). */
    private var activeOvertime: HrItem? = null
    private var overtimeBusy = false
    private val locationPermission = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()) { grants ->
        if (grants.values.any { it }) pendingOvertimeAction?.invoke()
        else if (_binding != null) AppToast.show(binding.root,
            "Izin lokasi diperlukan untuk absen lembur", success = false)
        pendingOvertimeAction = null
    }
    private var pendingOvertimeAction: (() -> Unit)? = null
    private var pendingOvertimeAttachment:
        app.nezha.absensi.mobile.data.model.Attachment? = null
    private var pendingOvertimeLocation: String? = null
    private var pendingOvertimePlanned: Triple<String?, String?, String?> =
        Triple(null, null, null)
    /** Peminjaman aktif saya per asset_id (tombol Kembalikan). */
    private var myLoans: List<HrItem> = emptyList()
    private var shimmer: android.animation.ObjectAnimator? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentHrListBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition
                .apply(this, binding.root)) Anim.enter(binding.root)
        binding.title.setTextIfChanged(feature.title)
        binding.subtitle.isVisible = true
        binding.subtitle.setTextIfChanged(feature.subtitle)
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener { refresh() }
        binding.addButton.applyThreadsButton()
        binding.addButton.text = feature.addLabel ?: "Tambah"
        binding.addButton.setOnClickListener {
            Anim.press(it)
            when {
                feature == HrFeature.OVERTIME_ATTENDANCE &&
                    activeOvertime != null ->
                    // Selesai lembur: langsung GPS + selfie wajah.
                    startOvertimeCapture(finish = true, reason = null)
                feature == HrFeature.ASSETS &&
                    repo.cachedMe()?.isHrAdmin != true ->
                    openForm(assetMode = "borrow")
                else -> openForm()
            }
        }
        binding.secondaryButton.setOnClickListener {
            Anim.press(it)
            when (feature) {
                // Dedup Lembur: pengajuan (rencana+persetujuan) di tab
                // Pengajuan, absen sesi di sini; saling ditautkan.
                HrFeature.OVERTIME_ATTENDANCE ->
                    (activity as? MainActivity)?.openRequest(leave = false)
                HrFeature.ASSETS -> openForm(assetMode = "borrow")
                else -> Unit
            }
        }
        updateAddButton()
        shimmer = Anim.shimmer(binding.skeleton.root)
        // Cache tampil instan; skeleton hanya bila belum ada apa pun.
        val cached = feature.resource?.let { repo.cachedHrItems(it) }
            ?: emptyList()
        if (cached.isNotEmpty()) {
            items = cached; loadedOnce = true; render()
        } else binding.skeleton.root.isVisible = true
        refresh()
    }

    private fun updateAddButton() {
        val user = repo.cachedMe()
        val canCreate = feature.canCreate(user)
        binding.addButton.isVisible = canCreate && feature.addLabel != null
        binding.secondaryButton.isVisible = false
        when (feature) {
            HrFeature.OVERTIME_ATTENDANCE -> {
                binding.addButton.text =
                    if (activeOvertime != null) "Selesai Lembur"
                    else "Mulai Lembur"
                binding.secondaryButton.isVisible = true
                binding.secondaryButton.text = "Pengajuan Lembur"
            }
            HrFeature.ASSETS -> {
                if (user?.isHrAdmin == true) {
                    binding.addButton.text = "Tambah Aset"
                    binding.secondaryButton.isVisible = true
                    binding.secondaryButton.text = "Pinjam Aset"
                } else {
                    // Karyawan: lihat aset + ajukan pinjam/kembali.
                    binding.addButton.isVisible = true
                    binding.addButton.text = "Pinjam Aset"
                }
            }
            else -> Unit
        }
        if (binding.addButton.isVisible) Anim.pop(binding.addButton)
    }

    private fun refresh() {
        val resource = feature.resource ?: return
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching {
                if (feature == HrFeature.OVERTIME_ATTENDANCE) {
                    // Kontrak sama dengan sesi backend: data baru
                    // langsung tampil; pending bawahan (atasan)
                    // digabung dari daftar generik, dedupe per id.
                    val (mine, active) = repo.overtimeSessions()
                    activeOvertime = active
                    val others = runCatching { repo.hrItems(resource) }
                        .getOrDefault(emptyList())
                    (mine + others).distinctBy { it.id }
                } else {
                    if (feature == HrFeature.ASSETS) {
                        myLoans = runCatching { repo.assetLoans() }
                            .getOrDefault(emptyList())
                        mergeAssetLoans(repo.hrItems(resource), myLoans)
                    } else repo.hrItems(resource)
                }
            }
                .onSuccess { fresh ->
                    if (_binding == null) return@onSuccess
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    items = fresh; loadedOnce = true
                    updateAddButton()
                    render()
                    openTargetIfNeeded()
                }
                .onFailure { e ->
                    if (_binding == null) return@onFailure
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    if (!loadedOnce || items.isEmpty()) {
                        binding.list.removeAllViews()
                        binding.empty.showEmptyState(
                            "${feature.title} belum bisa dimuat",
                            e.userMessage(), isError = true) { refresh() }
                    } else AppToast.show(binding.root, e.userMessage(),
                        success = false)
                }
        }
    }

    private fun render() {
        if (_binding == null) return
        if (items.isEmpty()) {
            binding.list.removeAllViews()
            binding.empty.showEmptyState(feature.emptyTitle, feature.emptySub)
            return
        }
        binding.empty.hideEmptyState()
        // Granular: hanya baris berubah yang dibangun ulang.
        Granular.reconcile(binding.list, items.map { item ->
            Triple("${feature.key}-${item.id}",
                "${item.title}:${item.status}:${item.approvalTrail}:" +
                    "${item.employeeName}:${item.subtitle}:" +
                    "${item.attachmentName}:${item.holderName}:" +
                    "${item.workflowLabel}:${item.workflow}") {
                itemRow(item)
            }
        })
    }

    private fun itemRow(item: HrItem): View {
        val ctx = requireContext()
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundResource(R.drawable.bg_card)
            foreground = ctx.obtainStyledAttributes(
                intArrayOf(android.R.attr.selectableItemBackground))
                .let { val d = it.getDrawable(0); it.recycle(); d }
            clipToOutline = true
            setPadding(dp(14), dp(14), dp(14), dp(14))
            minimumHeight = dp(72)
            isClickable = true; isFocusable = true
            contentDescription = item.title
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                bottomMargin = dp(10)
            }
        }
        card.addView(ImageView(ctx).apply {
            setImageResource(app.nezha.absensi.mobile.ui.common.ListCards
                .categoryIcon(item.title, item.fields, feature.icon))
            layoutParams = LinearLayout.LayoutParams(dp(46), dp(46))
            contentDescription = null
        })
        val texts = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = dp(12)
            }
        }
        // Baris judul: judul satu baris ellipsis + satu pill status.
        val titleRow = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        titleRow.addView(TextView(ctx).apply {
            text = item.title
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        if (!item.status.isNullOrBlank()) titleRow.addView(
            app.nezha.absensi.mobile.ui.common.ListCards
                .statusPill(ctx, item.status))
        texts.addView(titleRow)
        // Subjudul satu baris: nama · tanggal, tidak membungkus aneh.
        val sub = listOfNotNull(
            item.employeeName?.takeIf { it.isNotBlank() },
            item.createdAt?.let { Format.dateShort(it) }
        ).joinToString(" · ")
        if (sub.isNotBlank()) texts.addView(TextView(ctx).apply {
            text = sub
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(3) }
        })
        // Meta satu baris muted: keterangan item/peminjam/lampiran.
        val meta = listOfNotNull(
            item.holderName?.takeIf { it.isNotBlank() }
                ?.let { "Dipinjam $it" },
            item.subtitle?.takeIf { it.isNotBlank() },
            item.attachmentName?.takeIf { it.isNotBlank() }
                ?.let { "Ada lampiran" }
        ).joinToString(" · ")
        if (meta.isNotBlank()) texts.addView(TextView(ctx).apply {
            text = meta
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(2) }
        })
        // Tahap alur / jejak keputusan: teks kecil muted satu baris,
        // status tidak didobel (sudah ada pill di baris judul).
        val trail = item.workflowLabel?.takeIf { it.isNotBlank() }
            ?: app.nezha.absensi.mobile.ui.common.ListCards
                .decisionLine(item.approvalTrail)
        if (!trail.isNullOrBlank()) texts.addView(TextView(ctx).apply {
            text = trail
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.faint))
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(2) }
        })
        card.addView(texts)
        card.setOnClickListener {
            Anim.press(it); openDetail(item)
        }
        return card
    }

    /** Deep link notifikasi: buka detail target, fallback jelas. */
    private fun openTargetIfNeeded() {
        val id = targetId ?: return
        if (targetOpened) return
        targetOpened = true
        val item = items.firstOrNull { it.id == id }
        if (item != null) openDetail(item)
        else if (_binding != null) AppToast.show(binding.root,
            "Data tujuan notifikasi tidak ditemukan atau sudah tidak bisa diakses",
            success = false)
    }

    private fun openForm(survey: HrItem? = null,
                         assetMode: String = "create",
                         asset: HrItem? = null, loan: HrItem? = null) {
        HrFormSheet().apply {
            feature = this@HrListFragment.feature
            surveyId = survey?.id
            surveyTitle = survey?.title
            surveyQuestions = survey?.questions ?: emptyList()
            this.assetMode = assetMode
            assetId = asset?.id
            assetTitle = asset?.title
            loanId = loan?.loanId ?: loan?.id
            onSubmit = { resource, body, attachment, done ->
                if (feature == HrFeature.OVERTIME_ATTENDANCE) {
                    // Form alasan/lokasi/lampiran; pengiriman sesudah
                    // GPS + selfie wajah liveness (sesi backend).
                    val reason = body.get("reason")?.asString.orEmpty()
                    pendingOvertimeAttachment = attachment
                    pendingOvertimeLocation =
                        body.get("location_note")?.asString
                    pendingOvertimePlanned = Triple(
                        body.get("planned_date")?.asString,
                        body.get("planned_start_time")?.asString,
                        body.get("planned_end_time")?.asString)
                    done(null)
                    startOvertimeCapture(finish = false, reason = reason)
                } else viewLifecycleOwner.lifecycleScope.launch {
                    runCatching {
                        when {
                            resource.startsWith("asset-borrow:") -> {
                                val id = resource.substringAfter(":")
                                    .toLongOrNull()
                                    ?: error("Pilih aset yang dipinjam")
                                repo.borrowAsset(id, body, attachment)
                            }
                            resource.startsWith("asset-return:") -> {
                                val id = resource.substringAfter(":")
                                    .toLongOrNull()
                                    ?: error("Peminjaman aktif tidak ditemukan")
                                repo.returnAssetLoan(id, body, attachment)
                            }
                            else -> repo.createHrWithAttachment(
                                resource, body, attachment)
                        }
                    }.onSuccess {
                        if (_binding != null) AppToast.show(binding.root,
                            when {
                                survey != null -> "Jawaban terkirim"
                                assetMode == "borrow" -> "Aset dipinjam"
                                assetMode == "return" -> "Aset dikembalikan"
                                else -> "${feature.title} terkirim"
                            })
                        done(null)
                        refresh()
                    }.onFailure { e -> done(e.userMessage()) }
                }
            }
        }.showSafe(parentFragmentManager, "hr-form")
    }

    /**
     * Mulai/selesai sesi lembur: izin lokasi -> fix GPS segar
     * (mock ditolak di klien dan server) -> selfie wajah terkunci
     * liveness kedip -> kirim sesi. Daftar disegarkan granular
     * sesudahnya sehingga sesi baru langsung tampil.
     */
    private fun startOvertimeCapture(finish: Boolean, reason: String?) {
        if (overtimeBusy) return
        val granted = ContextCompat.checkSelfPermission(
            requireContext(), Manifest.permission.ACCESS_FINE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED ||
            ContextCompat.checkSelfPermission(
                requireContext(), Manifest.permission.ACCESS_COARSE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        if (!granted) {
            pendingOvertimeAction = { startOvertimeCapture(finish, reason) }
            locationPermission.launch(arrayOf(
                Manifest.permission.ACCESS_FINE_LOCATION,
                Manifest.permission.ACCESS_COARSE_LOCATION))
            return
        }
        overtimeBusy = true
        binding.addButton.setLoading(true, "Mencari lokasi…")
        val ctx = context ?: run { overtimeBusy = false; return }
        viewLifecycleOwner.lifecycleScope.launch {
            val fix = LocationHelper.accurateFix(ctx)
            if (_binding == null) { overtimeBusy = false; return@launch }
            binding.addButton.setLoading(false)
            updateAddButton()
            when {
                fix == null -> {
                    overtimeBusy = false
                    AppToast.show(binding.root,
                        "GPS belum dapat sinyal. Nyalakan lokasi lalu coba lagi.",
                        success = false)
                }
                fix.isMock -> {
                    overtimeBusy = false
                    AppToast.show(binding.root,
                        "Lokasi palsu terdeteksi. Matikan fake GPS dulu ya.",
                        success = false)
                }
                fix.accuracy > LocationHelper.MAX_ACCURACY_M -> {
                    overtimeBusy = false
                    AppToast.show(binding.root,
                        "Akurasi GPS masih ±${fix.accuracy.toInt()} m " +
                            "(maks 100 m). Pindah ke area terbuka, " +
                            "tunggu sinyal stabil, lalu coba lagi.",
                        success = false)
                }
                else -> captureOvertimeFace(finish, reason, fix)
            }
        }
    }

    private fun captureOvertimeFace(finish: Boolean, reason: String?,
                                    fix: Fix) {
        val fragment = FaceCameraFragment().apply {
            mode = FaceCameraFragment.Mode.CAPTURE
            captureTitle = if (finish) "Selesai Lembur" else "Mulai Lembur"
            onCaptured = { file, template, _ ->
                parentFragmentManager.popBackStack()
                submitOvertimeSession(finish, reason, fix, file, template)
            }
        }
        (activity as? MainActivity)?.openFaceCapture(fragment)
            ?: run { overtimeBusy = false }
    }

    private fun submitOvertimeSession(
        finish: Boolean, reason: String?, fix: Fix,
        selfieFile: java.io.File, template: com.google.gson.JsonArray
    ) {
        // lifecycleScope fragment, BUKAN viewLifecycleOwner: callback
        // onCaptured jalan sesudah popBackStack() yang async, saat view
        // fragment ini belum dibuat lagi (getView() null) sehingga
        // viewLifecycleOwner melempar IllegalStateException dan crash
        // (Sentry ABSENSI-ANDROID-4). Update UI di bawah sudah dijaga
        // _binding != null.
        lifecycleScope.launch {
            runCatching {
                // Encode selfie di background, bukan main thread.
                val selfie = withContext(Dispatchers.IO) {
                    SelfieCapture.encodeBase64(selfieFile)
                }
                if (finish) repo.finishOvertimeSession(
                    fix, selfie, template,
                    attachment = pendingOvertimeAttachment)
                else repo.startOvertimeSession(
                    reason.orEmpty(), fix, selfie, template,
                    attachment = pendingOvertimeAttachment,
                    locationNote = pendingOvertimeLocation,
                    plannedDate = pendingOvertimePlanned.first,
                    plannedStartTime = pendingOvertimePlanned.second,
                    plannedEndTime = pendingOvertimePlanned.third)
            }.onSuccess {
                selfieFile.delete()
                overtimeBusy = false
                pendingOvertimeAttachment = null
                pendingOvertimeLocation = null
                pendingOvertimePlanned = Triple(null, null, null)
                // Toast lewat context activity: view fragment bisa
                // belum dibuat lagi sesudah popBackStack, dan hasil
                // absen tidak boleh hilang tanpa umpan balik.
                activity?.let { act ->
                    AppToast.show(act,
                        if (finish) "Absen lembur selesai, menunggu persetujuan"
                        else "Absen lembur dimulai")
                }
                if (_binding != null) refresh()
            }.onFailure { e ->
                selfieFile.delete()
                overtimeBusy = false
                activity?.let { act ->
                    AppToast.show(act, e.userMessage(), success = false)
                }
            }
        }
    }

    /**
     * Gabung peminjaman aktif ke item aset HANYA lewat id stabil:
     * asset.loan_id/active_loan_id == loan.id, atau
     * loan.asset_id == asset.id dengan status borrowed.
     * Heuristik judul+status dihapus: dua aset bernama sama
     * tidak boleh tertukar peminjamannya.
     */
    private fun loanForAsset(item: HrItem,
                             loans: List<HrItem>): HrItem? =
        loans.firstOrNull { loan ->
            (item.loanId != null && loan.id == item.loanId) ||
                (loan.assetId != null && loan.assetId == item.id &&
                    loan.status?.lowercase() in
                    setOf("borrowed", "dipinjam"))
        }

    private fun mergeAssetLoans(items: List<HrItem>,
                                loans: List<HrItem>): List<HrItem> =
        items.map { item ->
            val loan = loanForAsset(item, loans) ?: return@map item
            item.copy(
                loanId = item.loanId ?: loan.id,
                holderId = item.holderId ?: loan.holderId
                    ?: loan.employeeId,
                holderName = item.holderName ?: loan.holderName
                    ?: loan.employeeName,
                borrowedAt = loan.borrowedAt,
                dueAt = loan.dueAt,
                returnedAt = loan.returnedAt,
                conditionOut = loan.conditionOut,
                conditionIn = loan.conditionIn,
                returnAttachmentUrl = loan.returnAttachmentUrl,
                returnAttachmentName = loan.returnAttachmentName,
                returnAttachmentSize = loan.returnAttachmentSize,
                fields = item.fields + loan.fields.filter { row ->
                    item.fields.none { it.first == row.first }
                })
        }

    private fun openDetail(item: HrItem) {
        // Peminjaman aktif untuk aset ini (tombol Kembalikan),
        // dicocokkan hanya lewat loan_id/asset_id stabil.
        val myLoan = loanForAsset(item, myLoans)
            ?: item.takeIf { it.loanId != null }
        HrDetailSheet().apply {
            feature = this@HrListFragment.feature
            this.item = item
            onRespondSurvey = { survey -> openForm(survey) }
            onBorrowAsset = { asset ->
                openForm(assetMode = "borrow", asset = asset)
            }
            onReturnAsset = { asset ->
                openForm(assetMode = "return", asset = asset,
                    loan = myLoan ?: asset)
            }
            canReturnAsset = myLoan != null &&
                (item.holderId == repo.cachedMe()?.id ||
                    repo.cachedMe()?.isHrAdmin == true)
            onDecide = { approve, note, done ->
                val resource = feature.resource
                if (resource == null) done("Fitur tidak tersedia")
                else viewLifecycleOwner.lifecycleScope.launch {
                    runCatching {
                        if (approve) repo.approveHr(resource, item.id, note)
                        else repo.rejectHr(resource, item.id, note)
                    }.onSuccess {
                        if (_binding != null) AppToast.show(binding.root,
                            if (approve) "Disetujui" else "Ditolak")
                        done(null)
                        refresh()
                    }.onFailure { e -> done(e.userMessage()) }
                }
            }
        }.showSafe(parentFragmentManager, "hr-detail")
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    override fun onDestroyView() {
        shimmer?.cancel()
        super.onDestroyView(); _binding = null
    }

    companion object {
        private const val ARG_FEATURE = "hr_feature"
        private const val ARG_TARGET_ID = "hr_target_id"
        fun newInstance(feature: HrFeature,
                        targetId: Long? = null): HrListFragment =
            HrListFragment().apply {
                arguments = Bundle().apply {
                    putString(ARG_FEATURE, feature.key)
                    targetId?.let { putLong(ARG_TARGET_ID, it) }
                }
            }
    }
}
