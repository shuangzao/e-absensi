package app.nezha.absensi.mobile.ui.hr
import app.nezha.absensi.mobile.ui.common.showSafe

import android.content.Intent
import android.graphics.Typeface
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.content.FileProvider
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Payslip
import app.nezha.absensi.mobile.data.model.PayslipUnlock
import app.nezha.absensi.mobile.databinding.FragmentHrListBinding
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.applyThreadsButton
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.PinSheet
import app.nezha.absensi.mobile.ui.common.ThreadsButtonVariant
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.resolveServerUrl
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.setTextIfChanged
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.threadsButton
import app.nezha.absensi.mobile.ui.common.userMessage
import app.nezha.absensi.mobile.ui.face.FaceCameraFragment
import com.google.android.material.button.MaterialButton
import com.google.gson.JsonArray
import dagger.hilt.android.AndroidEntryPoint
import java.io.File
import javax.inject.Inject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Slip gaji terkunci: daftar hanya metadata periode/status.
 * Membuka slip wajib verifikasi wajah (liveness kedip, template
 * dikirim ke server) lalu PIN 6 digit; sesudah unlock server,
 * rincian tampil dan PDF bisa diunduh dari api/payslips/{id}/pdf.
 * Nominal tidak pernah tampil sebelum kedua gerbang lolos.
 */
@AndroidEntryPoint class PayslipFragment : Fragment() {
    @Inject lateinit var repo: Repository
    private var _binding: FragmentHrListBinding? = null
    private val binding get() = _binding!!
    private var items: List<Payslip> = emptyList()
    /** Filter periode terpilih (YYYY-MM); null = semua periode. */
    private var periodFilter: String? = null
    private var loadedOnce = false
    private var shimmer: android.animation.ObjectAnimator? = null
    /** Slip yang sedang dibuka; id/periode/status di SavedState
     *  agar recreate tidak menghilangkan konteks unlock. Template
     *  wajah sengaja tidak disimpan: sesudah recreate verifikasi
     *  wajah diulang, bukan dipercaya dari bundle. */
    private var pendingSlip: Payslip? = null
    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        pendingSlip?.let {
            outState.putLong("pending_slip_id", it.id)
            outState.putString("pending_slip_period", it.period)
            outState.putString("pending_slip_status", it.status)
        }
    }
    private var faceTemplate: JsonArray? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentHrListBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition
                .apply(this, binding.root)) Anim.enter(binding.root)
        binding.title.setTextIfChanged("Slip Gaji")
        binding.subtitle.isVisible = true
        binding.subtitle.setTextIfChanged("Ketuk slip, verifikasi wajah dan PIN")
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        // HR/owner: buat slip gaji (karyawan+periode+komponen+
        // lampiran). Karyawan biasa hanya membuka slipnya.
        val isHr = repo.cachedMe()?.isHrAdmin == true
        binding.addButton.isVisible = isHr
        binding.addButton.applyThreadsButton()
        binding.addButton.text = "Buat Slip Gaji"
        binding.addButton.setOnClickListener {
            Anim.press(it); openCreateSlip()
        }
        binding.secondaryButton.isVisible = true
        binding.secondaryButton.text = "Semua Periode"
        binding.secondaryButton.setOnClickListener {
            Anim.press(it); pickPeriod()
        }
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener { refresh() }
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.skeleton.root.isVisible = true
        state?.getLong("pending_slip_id", -1)?.takeIf { it > 0 }?.let { id ->
            pendingSlip = Payslip(id = id,
                period = state.getString("pending_slip_period"),
                status = state.getString("pending_slip_status"))
        }
        refresh()
    }

    private fun pickPeriod() {
        val periods = items.mapNotNull { it.period }
            .distinct().sortedDescending()
        val labels = listOf("Semua Periode") +
            periods.map { Format.periodLabel(it) }
        app.nezha.absensi.mobile.ui.common.PickerSheet().apply {
            sheetTitle = "Periode Slip Gaji"
            items = labels.map { it to "" }
            emptyMessage = "Belum ada periode slip gaji."
            selectedIndex = if (periodFilter == null) 0
                else periods.indexOf(periodFilter) + 1
            onPick = { index ->
                periodFilter = if (index == 0) null
                    else periods.getOrNull(index - 1)
                binding.secondaryButton.text = periodFilter
                    ?.let { Format.periodLabel(it) } ?: "Semua Periode"
                render()
            }
        }.showSafe(parentFragmentManager, "payslip-period")
    }

    private fun openCreateSlip() {
        HrFormSheet().apply {
            feature = HrFeature.PAYSLIPS
            onSubmit = { resource, body, attachment, done ->
                viewLifecycleOwner.lifecycleScope.launch {
                    runCatching {
                        repo.createHrWithAttachment(resource, body, attachment)
                    }.onSuccess {
                        if (_binding != null) AppToast.show(binding.root,
                            "Slip gaji tersimpan")
                        done(null)
                        refresh()
                    }.onFailure { e -> done(e.userMessage()) }
                }
            }
        }.showSafe(parentFragmentManager, "payslip-create")
    }

    private fun refresh() {
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching { repo.payslips() }
                .onSuccess { fresh ->
                    if (_binding == null) return@onSuccess
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    items = fresh; loadedOnce = true
                    render()
                }
                .onFailure { e ->
                    if (_binding == null) return@onFailure
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    if (!loadedOnce || items.isEmpty()) {
                        binding.list.removeAllViews()
                        binding.empty.showEmptyState(
                            "Slip gaji belum bisa dimuat", e.userMessage(),
                            isError = true) { refresh() }
                    } else AppToast.show(binding.root, e.userMessage(),
                        success = false)
                }
        }
    }

    private fun render() {
        if (_binding == null) return
        val shown = if (periodFilter == null) items
            else items.filter { it.period == periodFilter }
        if (shown.isEmpty()) {
            binding.list.removeAllViews()
            binding.empty.showEmptyState(
                if (periodFilter == null) "Belum ada slip gaji"
                else "Tidak ada slip periode ini",
                if (periodFilter == null)
                    "Slip gaji yang diterbitkan tampil di sini."
                else "Pilih periode lain untuk melihat slip gaji.")
            return
        }
        binding.empty.hideEmptyState()
        Granular.reconcile(binding.list, shown.map { slip ->
            Triple("payslip-${slip.id}",
                "${slip.period}:${slip.status}:${slip.payDate}") {
                slipRow(slip)
            }
        })
    }

    private fun slipRow(slip: Payslip): View {
        val ctx = requireContext()
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundResource(R.drawable.bg_card)
            setPadding(dp(14), dp(14), dp(14), dp(14))
            minimumHeight = dp(72)
            clipToOutline = true
            isClickable = true; isFocusable = true
            contentDescription =
                "Slip gaji ${Format.periodLabel(slip.period)} terkunci"
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                bottomMargin = dp(10)
            }
        }
        card.addView(ImageView(ctx).apply {
            setImageResource(R.drawable.ic3d_payslip)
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
            text = "Slip ${Format.periodLabel(slip.period)}"
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
        })
        texts.addView(TextView(ctx).apply {
            text = listOfNotNull(
                slip.employeeName?.takeIf { it.isNotBlank() },
                slip.payDate?.let { "Bayar ${Format.dateShort(it)}" },
                slip.attachmentName?.let { "Ada lampiran" }
            ).joinToString(" · ").ifBlank { "Terkunci" }
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(3) }
        })
        card.addView(texts)
        if (!slip.status.isNullOrBlank()) card.addView(
            app.nezha.absensi.mobile.ui.common.ListCards
                .statusPill(ctx, slip.status))
        card.addView(ImageView(ctx).apply {
            setImageResource(R.drawable.ic_lock)
            layoutParams = LinearLayout.LayoutParams(dp(22), dp(22)).apply {
                marginStart = dp(10)
            }
            contentDescription = "Terkunci"
        })
        card.setOnClickListener {
            Anim.press(it); startUnlock(slip)
        }
        return card
    }

    /** Gerbang 1: wajah hidup (kedip). Gerbang 2: PIN. Lalu unlock API. */
    private fun startUnlock(slip: Payslip) {
        pendingSlip = slip
        faceTemplate = null
        val fragment = FaceCameraFragment().apply {
            mode = FaceCameraFragment.Mode.CAPTURE
            captureTitle = "Verifikasi Slip Gaji"
            onCaptured = { file, template, _ ->
                file.delete()
                faceTemplate = template
                parentFragmentManager.popBackStack()
                openPin()
            }
        }
        (activity as? MainActivity)?.openFaceCapture(fragment)
    }

    private fun openPin(initialError: String? = null) {
        if (!isAdded) return
        val slip = pendingSlip ?: return
        PinSheet().apply {
            createMode = false
            sheetTitle = "PIN Slip Gaji"
            sheetSubtitle = "Slip ${Format.periodLabel(slip.period)}"
            this.initialError = initialError
            onPinConfirmed = { pin -> unlock(slip, pin) }
            onCancelled = { faceTemplate = null }
        }.showSafe(parentFragmentManager, "payslip-pin")
    }

    private fun unlock(slip: Payslip, pin: String) {
        // lifecycleScope fragment: callback PIN/selfie bisa tiba saat
        // view belum dibuat lagi sesudah popBackStack (Sentry -4).
        lifecycleScope.launch {
            runCatching {
                repo.unlockPayslip(slip.id, pin,
                    faceVerified = faceTemplate != null,
                    faceTemplate = faceTemplate)
            }.onSuccess { result ->
                faceTemplate = null
                if (_binding != null) showUnlocked(slip, result)
            }.onFailure { e ->
                if (_binding == null) return@onFailure
                val message = e.userMessage()
                // PIN salah: buka lagi sheet PIN dengan shake + pesan.
                if (message.contains("pin", ignoreCase = true)) {
                    openPin(initialError = "PIN salah. Coba lagi ya.")
                } else AppToast.show(binding.root, message, success = false)
            }
        }
    }

    private fun showUnlocked(original: Payslip, result: PayslipUnlock) {
        if (!isAdded) return
        val slip = result.payslip ?: original
        PayslipDetailSheet().apply {
            this.slip = slip
            pdfUrl = result.pdfUrl ?: slip.pdfUrl
            onDownloadPdf = { button -> downloadPdf(slip, result, button) }
        }.showSafe(parentFragmentManager, "payslip-detail")
    }

    private fun downloadPdf(slip: Payslip, result: PayslipUnlock,
                            button: MaterialButton) {
        val ctx = context ?: return
        button.setLoading(true, "Mengunduh…")
        lifecycleScope.launch {
            runCatching {
                val bytes = repo.downloadPayslipPdf(slip.id, result.unlockToken)
                withContext(Dispatchers.IO) {
                    val dir = File(ctx.cacheDir, "payslips")
                        .apply { mkdirs() }
                    val safePeriod = (slip.period ?: slip.id.toString())
                        .replace(Regex("[^A-Za-z0-9-]"), "-")
                    File(dir, "slip-gaji-$safePeriod.pdf").apply {
                        writeBytes(bytes)
                    }
                }
            }.onSuccess { file ->
                button.setLoading(false)
                openPdf(file)
            }.onFailure { e ->
                button.setLoading(false)
                if (_binding != null) AppToast.show(binding.root,
                    "PDF belum bisa diunduh: ${e.userMessage()}",
                    success = false)
            }
        }
    }

    private fun openPdf(file: File) {
        runCatching {
            val uri = FileProvider.getUriForFile(requireContext(),
                "${requireContext().packageName}.fileprovider", file)
            startActivity(Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/pdf")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            })
        }.onFailure {
            AppToast.show(binding.root,
                "PDF tersimpan, tetapi tidak ada aplikasi pembaca PDF",
                success = false)
        }
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    override fun onDestroyView() {
        shimmer?.cancel()
        super.onDestroyView(); _binding = null
    }
}

/** Rincian slip sesudah unlock + tombol unduh PDF. */
class PayslipDetailSheet : AppSheet() {
    /** Slip terbuka di arguments agar rincian utuh sesudah recreate;
     *  token unlock tidak disimpan (unduh PDF sesudah recreate
     *  meminta unlock ulang secara jujur). */
    var slip: Payslip?
        get() = args().getString("slip")?.let {
            runCatching {
                com.google.gson.Gson().fromJson(it, Payslip::class.java)
            }.getOrNull() }
        set(v) { args().putString("slip",
            v?.let { com.google.gson.Gson().toJson(it) }) }
    var pdfUrl: String?
        get() = args().getString("pdf_url")
        set(v) { args().putString("pdf_url", v) }
    var onDownloadPdf: ((MaterialButton) -> Unit)? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        val ctx = requireContext()
        val data = slip ?: Payslip()
        val content = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.bg_sheet)
            setPadding(dp(16), dp(12), dp(16), dp(20))
        }
        content.addView(View(ctx).apply {
            setBackgroundResource(R.drawable.bg_handle)
            layoutParams = LinearLayout.LayoutParams(dp(40), dp(4)).apply {
                gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(16)
            }
        })
        content.addView(LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(ImageView(ctx).apply {
                setImageResource(R.drawable.ic_lock_open)
                layoutParams = LinearLayout.LayoutParams(dp(24), dp(24))
                contentDescription = null
            })
            addView(TextView(ctx).apply {
                text = "Slip ${Format.periodLabel(data.period)}"
                setTextAppearance(R.style.Text_Absensi_Title)
                setTextColor(themeColor(R.color.text))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    marginStart = dp(10)
                }
            })
        })
        val rows = mutableListOf<Pair<String, String>>()
        data.components.forEach { (name, amount) ->
            rows += name to Format.rupiah(amount)
        }
        data.total?.let { rows += "Total diterima" to Format.rupiah(it) }
        data.period?.let { rows += "Periode" to Format.periodLabel(it) }
        data.employeeName?.let { rows += "Karyawan" to it }
        data.payDate?.let { rows += "Tanggal bayar" to Format.dateShort(it) }
        data.attachmentName?.let { rows += "Lampiran" to "Ada lampiran" }
        data.status?.let { rows += "Status" to Format.statusLabel(it) }
        if (rows.isNotEmpty()) {
            val card = LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                setBackgroundResource(R.drawable.bg_card)
                setPadding(dp(14), dp(6), dp(14), dp(6))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    topMargin = dp(16)
                }
            }
            rows.forEachIndexed { index, (label, value) ->
                if (index > 0) card.addView(View(ctx).apply {
                    setBackgroundColor(themeColor(R.color.hairline))
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, 1)
                })
                val isTotal = label.contains("total", ignoreCase = true)
                val row = LinearLayout(ctx).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                    setPadding(0, dp(10), 0, dp(10))
                }
                row.addView(TextView(ctx).apply {
                    text = label
                    setTextAppearance(R.style.Text_Absensi_Secondary)
                    setTextColor(themeColor(R.color.muted))
                    layoutParams = LinearLayout.LayoutParams(0,
                        ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                })
                row.addView(TextView(ctx).apply {
                    text = value
                    setTextAppearance(R.style.Text_Absensi_SecondaryStrong)
                    setTextColor(themeColor(R.color.text))
                    if (isTotal) setTypeface(typeface, Typeface.BOLD)
                    gravity = Gravity.END
                    layoutParams = LinearLayout.LayoutParams(0,
                        ViewGroup.LayoutParams.WRAP_CONTENT, 1.2f).apply {
                        marginStart = dp(12)
                    }
                })
                card.addView(row)
            }
            content.addView(card)
        } else {
            content.addView(TextView(ctx).apply {
                text = "Rincian slip tersedia di PDF."
                setTextAppearance(R.style.Text_Absensi_Secondary)
                setTextColor(themeColor(R.color.muted))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    topMargin = dp(12)
                }
            })
        }
        lateinit var download: MaterialButton
        download = ctx.threadsButton("Unduh PDF") {
            if (onDownloadPdf == null) callbackLost()
            else onDownloadPdf?.invoke(download)
        }.apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(52)).apply {
                topMargin = dp(16)
            }
        }
        content.addView(download)
        return androidx.core.widget.NestedScrollView(ctx).apply {
            addView(content)
        }
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()
}
