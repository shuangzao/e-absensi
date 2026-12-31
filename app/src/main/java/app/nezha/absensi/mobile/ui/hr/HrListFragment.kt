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
            if (feature == HrFeature.OVERTIME_ATTENDANCE &&
                activeOvertime != null) {
                // Selesai lembur: langsung GPS + selfie wajah.
                startOvertimeCapture(finish = true, reason = null)
            } else openForm()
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
        val canCreate = feature.canCreate(repo.cachedMe())
        binding.addButton.isVisible = canCreate && feature.addLabel != null
        if (feature == HrFeature.OVERTIME_ATTENDANCE) {
            binding.addButton.text =
                if (activeOvertime != null) "Selesai Lembur"
                else "Mulai Lembur"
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
                } else repo.hrItems(resource)
            }
                .onSuccess { fresh ->
                    if (_binding == null) return@onSuccess
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    items = fresh; loadedOnce = true
                    updateAddButton()
                    render()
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
                    "${item.employeeName}:${item.subtitle}") {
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
            setPadding(dp(14), dp(14), dp(14), dp(14))
            isClickable = true; isFocusable = true
            contentDescription = item.title
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                bottomMargin = dp(10)
            }
        }
        card.addView(ImageView(ctx).apply {
            setImageResource(feature.icon)
            setBackgroundResource(R.drawable.bg_circle)
            setPadding(dp(11), dp(11), dp(11), dp(11))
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
        texts.addView(TextView(ctx).apply {
            text = item.title
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            maxLines = 2
        })
        val sub = listOfNotNull(
            item.employeeName?.takeIf { it.isNotBlank() },
            item.subtitle?.takeIf { it.isNotBlank() },
            item.createdAt?.let { Format.dateShort(it) }
        ).joinToString(" · ")
        if (sub.isNotBlank()) texts.addView(TextView(ctx).apply {
            text = sub
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            maxLines = 2
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(2) }
        })
        // Jejak persetujuan tampil langsung di daftar, bukan cuma detail.
        if (!item.approvalTrail.isNullOrBlank()) texts.addView(TextView(ctx).apply {
            text = item.approvalTrail
            setTextAppearance(R.style.Text_Absensi_CaptionStrong)
            setTextColor(themeColor(
                if (item.status?.lowercase() in setOf("rejected", "ditolak"))
                    R.color.live else R.color.green))
            maxLines = 2
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(4) }
        })
        card.addView(texts)
        if (!item.status.isNullOrBlank()) {
            card.addView(TextView(ctx).apply {
                text = Format.statusLabel(item.status)
                setTextAppearance(R.style.Text_Absensi_CaptionStrong)
                setTextColor(themeColor(when (item.status.lowercase()) {
                    "approved", "disetujui", "paid", "dibayar", "completed",
                    "selesai", "active", "aktif" -> R.color.green
                    "rejected", "ditolak" -> R.color.live
                    "pending", "menunggu", "waiting", "pending_approval" ->
                        R.color.amber
                    else -> R.color.muted
                }))
                setBackgroundResource(R.drawable.bg_chip)
                setPadding(dp(10), dp(5), dp(10), dp(5))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    marginStart = dp(10)
                }
            })
        }
        card.setOnClickListener {
            Anim.press(it); openDetail(item)
        }
        return card
    }

    private fun openForm(survey: HrItem? = null) {
        HrFormSheet().apply {
            feature = this@HrListFragment.feature
            surveyId = survey?.id
            surveyTitle = survey?.title
            onSubmit = { resource, body, done ->
                if (feature == HrFeature.OVERTIME_ATTENDANCE) {
                    // Form hanya alasan; pengiriman sesudah GPS +
                    // selfie wajah liveness (sesi backend).
                    val reason = body.get("reason")?.asString.orEmpty()
                    done(null)
                    startOvertimeCapture(finish = false, reason = reason)
                } else viewLifecycleOwner.lifecycleScope.launch {
                    runCatching { repo.createHr(resource, body) }
                        .onSuccess {
                            if (_binding != null) AppToast.show(binding.root,
                                if (survey != null) "Jawaban terkirim"
                                else "${feature.title} terkirim")
                            done(null)
                            refresh()
                        }
                        .onFailure { e -> done(e.userMessage()) }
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
        viewLifecycleOwner.lifecycleScope.launch {
            val fix = LocationHelper.currentFix(requireContext())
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
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching {
                // Encode selfie di background, bukan main thread.
                val selfie = withContext(Dispatchers.IO) {
                    SelfieCapture.encodeBase64(selfieFile)
                }
                if (finish) repo.finishOvertimeSession(fix, selfie, template)
                else repo.startOvertimeSession(
                    reason.orEmpty(), fix, selfie, template)
            }.onSuccess {
                selfieFile.delete()
                overtimeBusy = false
                if (_binding != null) {
                    AppToast.show(binding.root,
                        if (finish) "Absen lembur selesai, menunggu persetujuan"
                        else "Absen lembur dimulai")
                    refresh()
                }
            }.onFailure { e ->
                selfieFile.delete()
                overtimeBusy = false
                if (_binding != null) AppToast.show(binding.root,
                    e.userMessage(), success = false)
            }
        }
    }

    private fun openDetail(item: HrItem) {
        HrDetailSheet().apply {
            feature = this@HrListFragment.feature
            this.item = item
            onRespondSurvey = { survey -> openForm(survey) }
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
        fun newInstance(feature: HrFeature): HrListFragment =
            HrListFragment().apply {
                arguments = Bundle().apply { putString(ARG_FEATURE, feature.key) }
            }
    }
}
