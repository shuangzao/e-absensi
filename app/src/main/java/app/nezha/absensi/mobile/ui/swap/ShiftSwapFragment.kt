package app.nezha.absensi.mobile.ui.swap
import app.nezha.absensi.mobile.ui.common.showSafe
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
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.ConfirmSheet
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.detail.DetailFragment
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
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition.apply(this, binding.root)) Anim.enter(binding.root)
        shimmer = Anim.shimmer(binding.skeleton.root)
        parentFragmentManager.setFragmentResultListener(
            DetailFragment.RESULT_SWAP_RESPOND, viewLifecycleOwner) { _, bundle ->
            val id = bundle.getLong(DetailFragment.KEY_SWAP_ID)
            val accept = bundle.getBoolean(DetailFragment.KEY_SWAP_ACCEPT)
            viewModel.state.value.let { ui ->
                if (ui is UiState.Success)
                    ui.data.firstOrNull { it.id == id && it.incoming }
                        ?.let { confirmRespond(it, accept) }
            }
        }
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener {
            viewModel.refresh { if (_binding != null) binding.swipe.isRefreshing = false }
        }
        binding.addButton.setOnClickListener {
            Anim.press(it)
            ShiftSwapFormSheet().apply {
                formSheet = this
                colleagues = viewModel.colleagues.value
                onSubmit = { id, date, reason, attachment -> viewModel.submit(id, date, reason, attachment) }
            }.showSafe(parentFragmentManager, "shift-swap-form")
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
                                binding.empty.showEmptyState(
                                    "Gagal memuat tukar shift", ui.message,
                                    isError = true) { viewModel.refresh() }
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
                            } else {
                                formSheet?.showError(msg.first)
                                confirmSheet?.showError(msg.first)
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
        if (Granular.unchanged(binding.rows, swaps.toString())) return
        binding.rows.removeAllViews()
        val incoming = swaps.filter { it.incoming }
        val mine = swaps.filter { !it.incoming }
        if (incoming.isNotEmpty()) {
            ActionRows.sectionTitle(binding.rows, "Permintaan Masuk (${incoming.size})")
            incoming.forEach { swap ->
                val pending = swap.status.isNullOrBlank() ||
                    swap.status.lowercase() in setOf("pending_target", "pending", "menunggu", "waiting")
                ActionRows.add(
                    binding.rows, R.drawable.ic3d_swap,
                    swap.requesterName?.let { "$it minta tukar shift" }
                        ?: "Permintaan tukar shift",
                    subtitle(swap),
                    status = if (pending) null else Format.statusLabel(swap.status),
                    approveLabel = "Terima", rejectLabel = "Tolak",
                    onApprove = if (pending) ({ confirmRespond(swap, true) }) else null,
                    onReject = if (pending) ({ confirmRespond(swap, false) }) else null)
                attachDetailClick(swap)
            }
        }
        if (mine.isNotEmpty()) {
            ActionRows.sectionTitle(binding.rows, "Pengajuan Saya (${mine.size})")
            mine.forEach { swap ->
                ActionRows.add(
                    binding.rows, R.drawable.ic3d_swap,
                    swap.targetName?.let { "Tukar dengan $it" } ?: "Pengajuan tukar shift",
                    subtitle(swap), status = Format.statusLabel(swap.status))
                attachDetailClick(swap)
            }
        }
        showEmpty(swaps.isEmpty(), "Belum ada tukar shift",
            "Ketuk Ajukan Tukar Shift untuk membuat permintaan.")
    }
    private fun attachDetailClick(swap: ShiftSwap) {
        val row = binding.rows.getChildAt(binding.rows.childCount - 1) ?: return
        // Nama deterministik per permintaan: baris yang sama ketemu
        // lagi saat kembali dari detail walau daftar dibangun ulang.
        val transition = "detail_swap_${swap.id}_${swap.incoming}"
        row.transitionName = transition
        row.tag = transition
        row.setOnClickListener { view ->
            openDetail(swap, view)
        }
    }
    private fun openDetail(swap: ShiftSwap, source: View) {
        val transition = "detail_swap_${swap.id}_${swap.incoming}"
        val detail = DetailFragment.newInstance(
            transitionName = transition,
            kind = "DETAIL TUKAR SHIFT",
            icon = R.drawable.ic3d_swap,
            title = if (swap.incoming)
                swap.requesterName?.let { "$it minta tukar shift" }
                    ?: "Permintaan tukar shift"
            else swap.targetName?.let { "Tukar dengan $it" }
                ?: "Pengajuan tukar shift",
            subtitle = subtitle(swap),
            badge = Format.statusLabel(swap.status),
            explain = when (swap.status?.lowercase()) {
                "pending_target", "pending", "menunggu", "waiting", null, "" ->
                    if (swap.incoming)
                        "Permintaan ini menunggu keputusanmu. Ketuk Terima atau Tolak di bawah ini."
                    else "Pengajuanmu menunggu respons rekan/atasan dan belum final."
                "approved", "accepted", "disetujui" ->
                    "Tukar shift sudah disetujui dan tercatat."
                "rejected", "ditolak" -> "Tukar shift ditolak."
                else -> null
            },
            rows = listOf(
                "Arah" to if (swap.incoming) "Permintaan masuk" else "Pengajuan saya",
                "Peminta" to swap.requesterName,
                "Rekan tujuan" to swap.targetName,
                "Tanggal tukar" to swap.date?.let { Format.dateLong(it) },
                "Alasan" to swap.reason,
                "Status" to Format.statusLabel(swap.status),
                "Diajukan" to swap.createdAt?.let {
                    "${Format.dateShort(it)} · ${Format.timeOf(it)}" }
            ),
            swapRespondId = if (swap.incoming &&
                swap.status?.lowercase() in setOf(
                    "pending_target", "pending", "menunggu", "waiting"))
                swap.id else 0L
        )
        (activity as? MainActivity)?.openDetail(detail, source, transition)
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
        }.showSafe(parentFragmentManager, "swap-respond")
    }
    private fun showEmpty(empty: Boolean, title: String, sub: String) {
        if (empty) binding.empty.showEmptyState(title, sub)
        else binding.empty.hideEmptyState()
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}

