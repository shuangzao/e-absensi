package app.nezha.absensi.mobile.ui.holiday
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
import app.nezha.absensi.mobile.databinding.FragmentHolidayBinding
import app.nezha.absensi.mobile.ui.common.ActionRows
import app.nezha.absensi.mobile.ui.common.UiState
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

/** Kalender libur per bulan dari GET api/holidays?month= (ter-cache). */
@AndroidEntryPoint class HolidayFragment : Fragment() {
    private var _binding: FragmentHolidayBinding? = null
    private val binding get() = _binding!!
    private val viewModel: HolidayViewModel by viewModels()
    private var shimmer: android.animation.ObjectAnimator? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentHolidayBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        Anim.enter(binding.root)
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setOnRefreshListener { viewModel.refresh() }
        binding.prevMonth.setOnClickListener {
            Anim.press(it); viewModel.moveMonth(-1); renderMonth()
        }
        binding.nextMonth.setOnClickListener {
            Anim.press(it); viewModel.moveMonth(1); renderMonth()
        }
        renderMonth()
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                viewModel.state.collect { ui ->
                    if (_binding == null) return@collect
                    binding.swipe.isRefreshing = false
                    when (ui) {
                        is UiState.Loading -> {
                            binding.skeleton.root.isVisible = true
                            binding.rows.isVisible = false
                            binding.empty.root.isVisible = false
                        }
                        is UiState.Error -> {
                            binding.skeleton.root.isVisible = false
                            binding.rows.isVisible = false
                            showEmpty(true, "Gagal memuat kalender libur", ui.message)
                        }
                        is UiState.Success -> {
                            binding.skeleton.root.isVisible = false
                            binding.rows.isVisible = true
                            binding.rows.removeAllViews()
                            ui.data.forEach { holiday ->
                                ActionRows.add(
                                    binding.rows, R.drawable.ic3d_holiday,
                                    holiday.name,
                                    Format.dateLong(holiday.date),
                                    status = holidayTypeLabel(holiday.type))
                            }
                            showEmpty(ui.data.isEmpty(),
                                "Tidak ada hari libur bulan ini",
                                "Hari libur dan cuti bersama akan tampil di sini.")
                        }
                    }
                }
            }
        }
    }
    private fun renderMonth() { binding.monthLabel.text = viewModel.monthLabel() }
    private fun showEmpty(empty: Boolean, title: String, sub: String) {
        binding.empty.root.isVisible = empty
        if (empty) {
            binding.empty.emptyTitle.text = title
            binding.empty.emptySub.text = sub
        }
    }
    private fun holidayTypeLabel(type: String?): String? = when (type?.lowercase()) {
        "national", "nasional" -> "Libur nasional"
        "collective", "cuti_bersama", "bersama" -> "Cuti bersama"
        "company", "perusahaan" -> "Libur perusahaan"
        null, "" -> null
        else -> type.replace('_', ' ').replaceFirstChar { it.uppercaseChar() }
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}
