package app.nezha.absensi.mobile.ui.approval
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
import app.nezha.absensi.mobile.data.model.ApprovalItem
import app.nezha.absensi.mobile.databinding.FragmentApprovalBinding
import app.nezha.absensi.mobile.ui.common.ActionRows
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.ApprovalNoteSheet
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.showEmptyState
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

/** Persetujuan atasan: validasi absen luar jam, izin, lembur, tukar shift, ganti wajah. */
@AndroidEntryPoint class ApprovalFragment : Fragment() {
    private var _binding: FragmentApprovalBinding? = null
    private val binding get() = _binding!!
    private val viewModel: ApprovalViewModel by viewModels()
    private var shimmer: android.animation.ObjectAnimator? = null
    private var noteSheet: ApprovalNoteSheet? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentApprovalBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition.apply(this, binding.root)) Anim.enter(binding.root)
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.delegation.setOnClickListener {
            Anim.press(it); openDelegation()
        }
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener {
            viewModel.refresh { if (_binding != null) binding.swipe.isRefreshing = false }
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
                                    "Gagal memuat persetujuan", ui.message,
                                    isError = true) { viewModel.refresh() }
                            }
                            is UiState.Success -> render(ui.data)
                        }
                    }
                }
                launch {
                    viewModel.busy.collect { busy ->
                        noteSheet?.setSubmitting(busy)
                        if (_binding != null) {
                            binding.rows.alpha = if (busy) 0.6f else 1f
                            binding.rows.isEnabled = !busy
                        }
                    }
                }
                launch {
                    viewModel.message.collect { msg ->
                        if (msg != null && _binding != null) {
                            AppToast.show(binding.root, msg.first, success = msg.second)
                            if (msg.second) { noteSheet?.dismiss(); noteSheet = null }
                            else noteSheet?.showError(msg.first)
                            viewModel.clearMessage()
                        }
                    }
                }
            }
        }
    }
    private fun render(items: List<ApprovalItem>) {
        binding.skeleton.root.isVisible = false
        binding.rows.isVisible = true
        // Granular: isi sama -> baris tidak dibangun ulang/bergerak.
        if (Granular.unchanged(binding.rows, items.toString()) &&
            binding.rows.childCount > 0) {
            showEmpty(false, "", ""); return
        }
        binding.rows.removeAllViews()
        val groups = listOf(
            "attendance" to "Validasi Absen Luar Jam",
            "leave" to "Izin / Cuti", "overtime" to "Lembur",
            "shift-swap" to "Tukar Shift", "face-change" to "Ganti Wajah")
        groups.forEach { (kind, label) ->
            val group = items.filter { it.kind == kind }
            if (group.isEmpty()) return@forEach
            ActionRows.sectionTitle(binding.rows, "$label (${group.size})")
            group.forEach { item ->
                ActionRows.add(
                    binding.rows, iconFor(kind),
                    "${item.title} · ${item.employeeName}",
                    // Label tahap alur bertingkat tampil sebagai
                    // baris pertama subjudul, mis. "Tahap 1 dari 2 ·
                    // Menunggu Atasan (Supervisor)".
                    listOfNotNull(
                        item.workflowLabel?.takeIf { it.isNotBlank() },
                        item.subtitle.takeIf { it.isNotBlank() })
                        .joinToString("\n") +
                        if (item.kind == "attendance")
                            "\nAbsen ini belum final sampai kamu menyetujui."
                        else "",
                    approveLabel = "Setujui", rejectLabel = "Tolak",
                    onApprove = { confirm(item, approve = true) },
                    onReject = { confirm(item, approve = false) })
            }
        }
        // Persetujuan terpusat juga menautkan antrean layanan HR;
        // keputusan per item tetap di detail menu masing-masing
        // (jejak "Disetujui oleh ..." tampil di sana).
        ActionRows.sectionTitle(binding.rows, "Persetujuan Layanan")
        val services = listOf(
            app.nezha.absensi.mobile.ui.hr.HrFeature.WFH,
            app.nezha.absensi.mobile.ui.hr.HrFeature.TASKS,
            app.nezha.absensi.mobile.ui.hr.HrFeature.PROGRESS,
            app.nezha.absensi.mobile.ui.hr.HrFeature.REIMBURSEMENTS,
            app.nezha.absensi.mobile.ui.hr.HrFeature.OVERTIME_ATTENDANCE)
        services.forEach { feature ->
            ActionRows.add(binding.rows, feature.icon,
                "Persetujuan ${feature.title}",
                "Buka antrean ${feature.title.lowercase()} bawahan",
                onClick = {
                    (activity as?
                        app.nezha.absensi.mobile.ui.MainActivity)
                        ?.openHrList(feature)
                })
        }
        showEmpty(false, "", "")
    }
    private fun confirm(item: ApprovalItem, approve: Boolean) {
        ApprovalNoteSheet().apply {
            noteSheet = this
            sheetTitle = (if (approve) "Setujui " else "Tolak ") + item.title
            // Label tahap + timeline ringkas ikut di konfirmasi,
            // supaya jelas keputusan ini tahap ke berapa dan siapa
            // tahap berikutnya.
            sheetMessage = listOfNotNull(
                listOf(item.employeeName, item.subtitle)
                    .filter { it.isNotBlank() }.joinToString(" · ")
                    .takeIf { it.isNotBlank() },
                item.workflowLabel?.takeIf { it.isNotBlank() },
                item.workflow?.timelineLines()
                    ?.takeIf { it.isNotEmpty() }
                    ?.joinToString("\n"))
                .joinToString("\n")
            confirmLabel = if (approve) "Ya, Setujui" else "Ya, Tolak"
            onConfirm = { note -> viewModel.act(item, approve, note) }
        }.showSafe(parentFragmentManager, "approval-note")
    }
    /** Sheet delegasi persetujuan: lihat/buat/hapus delegasi saya. */
    private fun openDelegation() {
        DelegationSheet().apply {
            onLoad = { done -> viewModel.loadDelegations(done) }
            onCreate = { delegateId, startsAt, endsAt, reason, done ->
                viewModel.createDelegation(
                    delegateId, startsAt, endsAt, reason, done)
            }
            onDelete = { id, done -> viewModel.deleteDelegation(id, done) }
        }.showSafe(parentFragmentManager, "delegation")
    }
    private fun iconFor(kind: String): Int = when (kind) {
        "leave" -> R.drawable.ic3d_leave
        "overtime" -> R.drawable.ic3d_overtime
        "shift-swap" -> R.drawable.ic3d_swap
        "face-change" -> R.drawable.ic3d_face
        "attendance" -> R.drawable.ic3d_clock
        else -> R.drawable.ic3d_approval
    }
    private fun showEmpty(empty: Boolean, title: String, sub: String) {
        if (empty) binding.empty.showEmptyState(title, sub)
        else binding.empty.hideEmptyState()
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}

