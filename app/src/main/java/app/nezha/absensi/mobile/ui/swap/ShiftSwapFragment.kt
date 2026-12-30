package app.nezha.absensi.mobile.ui.swap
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
import app.nezha.absensi.mobile.data.model.ShiftSwap
import app.nezha.absensi.mobile.databinding.FragmentShiftSwapBinding
import app.nezha.absensi.mobile.ui.common.ActionRows
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.ConfirmSheet
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.setLoading
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

/** Tukar shift: permintaan masuk (terima/tolak) + pengajuan saya. */
@AndroidEntryPoint class ShiftSwapFragment : Fragment() {
    private var _binding: FragmentShiftSwapBinding? = null
    private val binding get() = _binding!!
    private val viewModel: ShiftSwapViewModel by viewModels()
    private var shimmer: android.animation.ObjectAnimator? = null
    private var formSheet: ShiftSwapFormSheet? = null
    private var confirmSheet: ConfirmSheet? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentShiftSwapBinding.inflate(inflater, container, false)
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
        binding.addButton.setOnClickListener {
            Anim.press(it)
            ShiftSwapFormSheet().apply {
                formSheet = this
                colleagues = viewModel.colleagues.value
                onSubmit = { id, date, reason -> viewModel.submit(id, date, reason) }
            }.show(parentFragmentManager, "shift-swap-form")
        }
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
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
                                showEmpty(true, "Gagal memuat tukar shift", ui.message)
                            }
                            is UiState.Success -> render(ui.data)
                        }
                    }
                }
                launch {
                    viewModel.submitting.collect { submitting ->
                        if (_binding != null)
                            binding.addButton.setLoading(submitting)
                        formSheet?.setSubmitting(submitting)
                        confirmSheet?.setSubmitting(submitting)
                        if (!submitting && _binding != null)
                            binding.addButton.text = "Ajukan Tukar Shift"
                    }
                }
                launch {
                    viewModel.message.collect { msg ->
                        if (msg != null && _binding != null) {
                            AppToast.show(binding.root, msg.first, success = msg.second)
                            if (msg.second) {
                                formSheet?.dismiss(); formSheet = null
                                confirmSheet?.dismiss(); confirmSheet = null
                            }
                            viewModel.clearMessage()
                        }
                    }
                }
            }
        }
    }
    private fun render(swaps: List<ShiftSwap>) {
        binding.skeleton.root.isVisible = false
        binding.rows.isVisible = true
        binding.rows.removeAllViews()
        val incoming = swaps.filter { it.incoming }
        val mine = swaps.filter { !it.incoming }
        if (incoming.isNotEmpty()) {
            ActionRows.sectionTitle(binding.rows, "Permintaan Masuk (${incoming.size})")
            incoming.forEach { swap ->
                val pending = swap.status.isNullOrBlank() ||
                    swap.status.lowercase() in setOf("pending", "menunggu", "waiting")
                ActionRows.add(
                    binding.rows, R.drawable.ic3d_swap,
                    swap.requesterName?.let { "$it minta tukar shift" }
                        ?: "Permintaan tukar shift",
                    subtitle(swap),
                    status = if (pending) null else Format.statusLabel(swap.status),
                    approveLabel = "Terima", rejectLabel = "Tolak",
                    onApprove = if (pending) ({ confirmRespond(swap, true) }) else null,
                    onReject = if (pending) ({ confirmRespond(swap, false) }) else null)
            }
        }
        if (mine.isNotEmpty()) {
            ActionRows.sectionTitle(binding.rows, "Pengajuan Saya (${mine.size})")
            mine.forEach { swap ->
                ActionRows.add(
                    binding.rows, R.drawable.ic3d_swap,
                    swap.targetName?.let { "Tukar dengan $it" } ?: "Pengajuan tukar shift",
                    subtitle(swap), status = Format.statusLabel(swap.status))
            }
        }
        showEmpty(swaps.isEmpty(), "Belum ada tukar shift",
            "Ketuk Ajukan Tukar Shift untuk membuat permintaan.")
    }
    private fun subtitle(swap: ShiftSwap): String = listOf(
        swap.date?.let { Format.dateLong(it) }, swap.reason
    ).filter { !it.isNullOrBlank() }.joinToString(" · ")
    private fun confirmRespond(swap: ShiftSwap, accept: Boolean) {
        ConfirmSheet.newInstance(
            if (accept) "Terima tukar shift?" else "Tolak tukar shift?",
            listOf(swap.requesterName, subtitle(swap))
                .filter { !it.isNullOrBlank() }.joinToString(" · "),
            if (accept) "Terima" else "Tolak"
        ).apply {
            confirmSheet = this
            onConfirm = { viewModel.respond(swap, accept) }
        }.show(parentFragmentManager, "swap-respond")
    }
    private fun showEmpty(empty: Boolean, title: String, sub: String) {
        binding.empty.root.isVisible = empty
        if (empty) {
            binding.empty.emptyTitle.text = title
            binding.empty.emptySub.text = sub
        }
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}
