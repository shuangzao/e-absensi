package app.nezha.absensi.mobile.ui.report
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.fragment.app.viewModels
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.databinding.FragmentReportBinding
import app.nezha.absensi.mobile.databinding.ItemRowBinding
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.Segment
import app.nezha.absensi.mobile.ui.common.setTextIfChanged
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.showEmptyState
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

@AndroidEntryPoint class ReportFragment : Fragment() {
    private var _binding: FragmentReportBinding? = null
    private val binding get() = _binding!!
    private val viewModel: ReportViewModel by viewModels()
    /** Mode awal dari arguments (tahan recreate), bukan var biasa. */
    var initialPayroll: Boolean
        get() = arguments?.getBoolean(ARG_PAYROLL) ?: false
        set(value) {
            arguments = (arguments ?: Bundle()).apply {
                putBoolean(ARG_PAYROLL, value)
            }
        }
    private var payrollMode = false
    private var shimmer: android.animation.ObjectAnimator? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentReportBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        app.nezha.absensi.mobile.ui.common.SharedTransition.enterIfFirst(this, binding.root)
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener {
            viewModel.refresh { if (_binding != null) binding.swipe.isRefreshing = false }
        }
        binding.segmentLeft.setOnClickListener { showSegment(false) }
        binding.segmentRight.setOnClickListener { showSegment(true) }
        binding.heroValue.setOnClickListener {
            if (payrollMode) {
                Anim.press(it)
                (activity as? MainActivity)?.openPayslips(it)
            }
        }
        binding.holidayRow.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openHolidays(it) }
        shimmer = Anim.shimmer(binding.skeleton.root)
        payrollMode = state?.getBoolean(KEY_PAYROLL_MODE) ?: initialPayroll
        renderSegment()
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch { viewModel.report.collect { render() } }
                launch { viewModel.payroll.collect { render() } }
                launch { viewModel.recap.collect { render() } }
                launch {
                    viewModel.message.collect { msg ->
                        if (msg != null && _binding != null) {
                            AppToast.show(binding.root, msg, success = false)
                            viewModel.clearMessage()
                        }
                    }
                }
            }
        }
    }
    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(KEY_PAYROLL_MODE, payrollMode)
    }
    fun showSegment(payroll: Boolean) {
        payrollMode = payroll
        if (_binding != null) { renderSegment(); render() }
    }
    private fun renderSegment() =
        Segment.select(binding.segmentLeft, binding.segmentRight, !payrollMode)
    private fun render() {
        if (_binding == null) return
        binding.swipe.isRefreshing = false
        if (payrollMode) renderPayroll() else renderReport()
    }
    private fun renderReport() {
        when (val ui = viewModel.report.value) {
            is UiState.Loading -> showSkeleton()
            is UiState.Error -> showError("Gagal memuat laporan", ui.message)
            is UiState.Success -> {
                val r = ui.data
                val recap = viewModel.recap.value
                showContent()
                binding.heroLabel.setTextIfChanged(
                    "REKAP ${((recap?.month ?: r.month) ?: "BULAN INI").uppercase()}")
                binding.heroValue.setTextIfChanged("${recap?.present ?: r.present} hari hadir")
                binding.heroSub.setTextIfChanged(
                    "Telat ${recap?.late ?: r.late} · Alpha ${recap?.absent ?: r.absent}" +
                        " · Izin ${recap?.leave ?: r.leave}")
                val rows = mutableListOf<Pair<String, String>>()
                recap?.workingDays?.let { rows.add("Hari kerja" to "$it hari") }
                rows.addAll(listOf(
                    "Hadir" to "${recap?.present ?: r.present} hari",
                    "Telat" to "${recap?.late ?: r.late} hari",
                    "Alpha" to "${recap?.absent ?: r.absent} hari",
                    "Izin / cuti" to "${recap?.leave ?: r.leave} hari",
                    "Lembur" to "${Format.number(recap?.overtimeHours ?: r.overtimeHours)} jam"
                ))
                recap?.breakMinutes?.let {
                    rows.add("Total istirahat" to Format.duration(it)) }
                r.totalWorkHours?.let { rows.add("Total jam kerja" to "${Format.number(it)} jam") }
                rows.addAll(r.rows)
                fillRows(rows)
            }
        }
    }
    private fun renderPayroll() {
        when (val ui = viewModel.payroll.value) {
            is UiState.Loading -> showSkeleton()
            is UiState.Error -> showError("Gagal memuat payroll", ui.message)
            is UiState.Success -> {
                val p = ui.data
                if (p == null) {
                    showEmpty("Belum ada data payroll",
                        "Slip gaji akan tampil di sini setelah diterbitkan.")
                    return
                }
                // Nominal gaji tidak pernah tampil di Laporan:
                // hanya metadata terkunci, angka dibuka di Slip
                // Gaji sesudah wajah + PIN (audit v0.2.0).
                showContent()
                binding.heroLabel.setTextIfChanged(
                    "SLIP GAJI ${(p.period ?: "").uppercase()}".trim())
                binding.heroValue.setTextIfChanged("Terkunci")
                binding.heroSub.setTextIfChanged(listOf(
                    Format.statusLabel(p.status),
                    p.payDate?.let { "dibayar ${Format.dateShort(it)}" },
                    "ketuk untuk verifikasi wajah + PIN"
                ).filter { !it.isNullOrBlank() && it != "–" }
                    .joinToString(" · "))
                val rows = mutableListOf<Pair<String, String>>()
                p.period?.let { rows.add("Periode" to it) }
                p.status?.let {
                    rows.add("Status" to Format.statusLabel(it)) }
                p.payDate?.let {
                    rows.add("Tanggal bayar" to Format.dateShort(it)) }
                rows.add("Rincian gaji" to "Wajah + PIN")
                fillRows(rows)
            }
        }
    }
    private fun fillRows(rows: List<Pair<String, String>>) {
        if (app.nezha.absensi.mobile.ui.common.Granular
                .unchanged(binding.rows, rows.toString())) return
        binding.rows.removeAllViews()
        rows.forEachIndexed { index, (label, value) ->
            val row = ItemRowBinding.inflate(layoutInflater, binding.rows, false)
            row.label.text = label
            row.value.text = value
            row.divider.isVisible = index < rows.lastIndex
            binding.rows.addView(row.root)
            app.nezha.absensi.mobile.ui.common.Granular.enterIfNew(
                binding.rows, "rep-$label", row.root,
                (index.coerceAtMost(8) * 40).toLong())
        }
    }
    private fun showSkeleton() {
        binding.skeleton.root.isVisible = true
        binding.content.isVisible = false
        binding.empty.hideEmptyState()
    }
    private fun showContent() {
        binding.skeleton.root.isVisible = false
        binding.empty.hideEmptyState()
        if (!binding.content.isVisible) {
            binding.content.isVisible = true
            app.nezha.absensi.mobile.ui.common.SharedTransition.enterIfFirst(this, binding.content)
        }
    }
    private fun showEmpty(title: String, sub: String) {
        binding.skeleton.root.isVisible = false
        binding.content.isVisible = false
        binding.empty.showEmptyState(title, sub)
    }
    private fun showError(title: String, sub: String) {
        binding.skeleton.root.isVisible = false
        binding.content.isVisible = false
        binding.empty.showEmptyState(title, sub, isError = true) {
            viewModel.refresh()
        }
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
    companion object {
        private const val ARG_PAYROLL = "initial_payroll"
        private const val KEY_PAYROLL_MODE = "payroll_mode"
    }
}

