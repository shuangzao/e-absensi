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
import app.nezha.absensi.mobile.ui.common.UiState
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

@AndroidEntryPoint class HistoryFragment : Fragment() {
    private var _binding: FragmentHistoryBinding? = null
    private val binding get() = _binding!!
    private val viewModel: HistoryViewModel by viewModels()
    private val adapter = HistoryAdapter()
    private var all: List<AttendanceRecord> = emptyList()
    private var filter = 0
    private var shimmer: android.animation.ObjectAnimator? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentHistoryBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        Anim.enter(binding.root)
        binding.list.layoutManager = LinearLayoutManager(requireContext())
        binding.list.adapter = adapter
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setOnRefreshListener { viewModel.refresh() }
        Chips(binding.chips, listOf("Semua", "Hadir", "Telat", "Izin")) { index ->
            filter = index; applyFilter()
        }
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.empty.emptyTitle.text = "Belum ada riwayat"
        binding.empty.emptySub.text = "Catatan absen masuk dan pulang akan tampil di sini."
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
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
                            binding.empty.root.isVisible = true
                            binding.empty.emptyTitle.text = "Gagal memuat riwayat"
                            binding.empty.emptySub.text = ui.message
                            AppToast.show(binding.root, ui.message, success = false)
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
        binding.empty.root.isVisible = filtered.isEmpty()
        if (filtered.isEmpty() && all.isNotEmpty()) {
            binding.empty.emptyTitle.text = "Tidak ada data untuk filter ini"
            binding.empty.emptySub.text = "Coba pilih filter lain."
        }
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}
