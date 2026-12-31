package app.nezha.absensi.mobile.ui.notification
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
import app.nezha.absensi.mobile.databinding.FragmentNotificationBinding
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.common.setTextLoading
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

@AndroidEntryPoint class NotificationFragment : Fragment() {
    private var _binding: FragmentNotificationBinding? = null
    private val binding get() = _binding!!
    private val viewModel: NotificationViewModel by viewModels()
    private val adapter = NotificationAdapter { item ->
        // Klik notifikasi tukar shift -> halaman tukar shift (tombol
        // Terima/Tolak rekan ada di daftar + detailnya).
        if (item.type == "registration_approved")
            (activity as? app.nezha.absensi.mobile.ui.MainActivity)
                ?.selectTabPublic(4)
        else if (item.type?.contains("swap") == true ||
            item.title.contains("tukar shift", ignoreCase = true))
            (activity as? app.nezha.absensi.mobile.ui.MainActivity)
                ?.openShiftSwaps()
    }
    private var shimmer: android.animation.ObjectAnimator? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentNotificationBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition.apply(this, binding.root)) Anim.enter(binding.root)
        binding.list.layoutManager = LinearLayoutManager(requireContext())
        binding.list.adapter = adapter
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener {
            viewModel.refresh { if (_binding != null) binding.swipe.isRefreshing = false }
        }
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack() }
        binding.markRead.setOnClickListener {
            Anim.press(it)
            viewModel.markAllRead {
                if (_binding != null)
                    AppToast.show(binding.root, "Semua notifikasi ditandai dibaca")
            }
        }
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.empty.emptyTitle.text = "Belum ada notifikasi"
        binding.empty.emptySub.text = "Info absensi, pengajuan, dan gaji akan tampil di sini."
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
                    viewModel.busy.collect { busy ->
                        if (_binding != null)
                            binding.markRead.setTextLoading(busy)
                    }
                }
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
                            adapter.submit(ui.data)
                            if (ui.data.isEmpty()) binding.empty.showEmptyState(
                                "Belum ada notifikasi",
                                "Info absensi, pengajuan, dan gaji akan tampil di sini.")
                            else binding.empty.hideEmptyState()
                        }
                        is UiState.Error -> {
                            binding.skeleton.root.isVisible = false
                            adapter.submit(emptyList())
                            binding.empty.showEmptyState(
                                "Gagal memuat notifikasi", ui.message,
                                isError = true) { viewModel.refresh() }
                        }
                    }
                }
            }
        }
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}

