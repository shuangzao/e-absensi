package app.nezha.absensi.mobile.ui.history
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
import androidx.recyclerview.widget.LinearLayoutManager
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.data.model.AttendanceRecord
import app.nezha.absensi.mobile.databinding.FragmentHistoryBinding
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.Chips
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.detail.DetailFragment
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

@AndroidEntryPoint class HistoryFragment : Fragment() {
    private var _binding: FragmentHistoryBinding? = null
    private val binding get() = _binding!!
    private val viewModel: HistoryViewModel by viewModels()
    private val adapter = HistoryAdapter { item, view, position ->
        openDetail(item, view, position)
    }
    private var all: List<AttendanceRecord> = emptyList()
    private var filter = 0
    private var shimmer: android.animation.ObjectAnimator? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentHistoryBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        // Kembali dari detail: kartu menyusut pulang, halaman diam.
        app.nezha.absensi.mobile.ui.common.SharedTransition.enterIfFirst(this, binding.root)
        binding.list.layoutManager = LinearLayoutManager(requireContext())
        binding.list.adapter = adapter
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener {
            viewModel.refresh { if (_binding != null) binding.swipe.isRefreshing = false }
        }
        Chips(binding.chips, listOf("Semua", "Hadir", "Telat", "Izin")) { index ->
            filter = index; applyFilter()
        }
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.empty.emptyTitle.text = "Belum ada riwayat"
        binding.empty.emptySub.text = "Catatan absen masuk dan pulang akan tampil di sini."
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
                    viewModel.message.collect { msg ->
                        if (msg != null && _binding != null) {
                            AppToast.show(binding.root, msg, success = false)
                            viewModel.clearMessage()
                        }
                    }
                }
                viewModel.state.collect { ui ->
                    if (_binding == null) return@collect
                    binding.swipe.isRefreshing = false
                    when (ui) {
                        is UiState.Loading -> {
                            binding.skeleton.root.isVisible = true
                            binding.empty.root.isVisible = false
                        }
                        is UiState.Success -> {
                            binding.skeleton.root.isVisible = false
                            all = ui.data; applyFilter()
                        }
                        is UiState.Error -> {
                            binding.skeleton.root.isVisible = false
                            adapter.submit(emptyList())
                            binding.empty.showEmptyState(
                                "Gagal memuat riwayat", ui.message,
                                isError = true) { viewModel.refresh() }
                        }
                    }
                }
            }
        }
    }
    private fun applyFilter() {
        val filtered = when (filter) {
            1 -> all.filter { it.status?.lowercase() in
                listOf("present", "hadir", "on_time", "checked_in", "checked_out") ||
                (it.status.isNullOrBlank() && !it.checkIn.isNullOrBlank()) }
            2 -> all.filter { it.status?.lowercase() in
                listOf("late", "telat", "terlambat") || (it.lateMinutes ?: 0) > 0 }
            3 -> all.filter { it.status?.lowercase() in
                listOf("leave", "izin", "cuti", "sick", "sakit") }
            else -> all
        }
        adapter.submit(filtered)
        when {
            filtered.isNotEmpty() -> binding.empty.hideEmptyState()
            all.isNotEmpty() -> binding.empty.showEmptyState(
                "Tidak ada data untuk filter ini", "Coba pilih filter lain.")
            else -> binding.empty.showEmptyState(
                "Belum ada riwayat",
                "Catatan absen masuk dan pulang akan tampil di sini.")
        }
    }
    private fun openDetail(item: AttendanceRecord, view: View, position: Int) {
        val transition = "detail_attendance_${item.id}_${item.date}"
        val breakMinutes = item.breakMinutes
            ?: Format.minutesBetween(item.breakStart, item.breakEnd)
        val detail = DetailFragment.newInstance(
            transitionName = transition,
            kind = "DETAIL ABSEN",
            icon = when (item.status?.lowercase()) {
                "late", "telat", "terlambat" -> R.drawable.ic3d_late
                "leave", "izin", "cuti", "sick", "sakit" -> R.drawable.ic3d_leave
                "absent", "alpha" -> R.drawable.ic3d_absent
                else -> R.drawable.ic3d_check
            },
            title = Format.dateLong(item.date ?: item.checkIn),
            subtitle = "Masuk ${Format.timeOf(item.checkIn)} · " +
                "Pulang ${Format.timeOf(item.checkOut)}",
            badge = Format.approvalBadge(item.approvalStatus)
                ?: Format.statusLabel(item.status),
            explain = Format.approvalExplain(item.approvalStatus, item.outsideReason),
            rows = listOf(
                "Status" to Format.statusLabel(item.status),
                "Absen masuk" to item.checkIn?.let {
                    "${Format.dateShort(it)} · ${Format.timeOf(it)}" },
                "Absen pulang" to item.checkOut?.let {
                    "${Format.dateShort(it)} · ${Format.timeOf(it)}" },
                "Durasi kerja" to item.workMinutes?.let { Format.duration(it) },
                "Keterlambatan" to item.lateMinutes?.takeIf { it > 0 }
                    ?.let { Format.duration(it) },
                "Istirahat" to if (item.breakStart.isNullOrBlank()) null else
                    "${Format.timeOf(item.breakStart)}–" +
                        "${Format.timeOf(item.breakEnd)} · " +
                        Format.breakDurationText(breakMinutes,
                            item.breakStart, item.breakEnd),
                "Kantor" to item.officeName,
                "Validasi luar jam" to Format.approvalBadge(item.approvalStatus),
                "Alasan luar jam" to item.outsideReason,
                "Catatan" to item.note
            )
        )
        (activity as? MainActivity)?.openDetail(detail, view, transition)
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}

