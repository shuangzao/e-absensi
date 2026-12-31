package app.nezha.absensi.mobile.ui.request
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
import androidx.recyclerview.widget.LinearLayoutManager
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.databinding.FragmentRequestBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.Segment
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.showEmptyState
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

@AndroidEntryPoint class RequestFragment : Fragment() {
    private var _binding: FragmentRequestBinding? = null
    private val binding get() = _binding!!
    private val viewModel: RequestViewModel by viewModels()
    private val adapter = RequestAdapter()
    var initialLeave: Boolean
        get() = arguments?.getBoolean("initial_leave", true) ?: true
        set(v) {
            arguments = (arguments ?: Bundle()).apply {
                putBoolean("initial_leave", v)
            }
        }
    private var leaveMode = true
    private var shimmer: android.animation.ObjectAnimator? = null
    private var formSheet: AppSheet? = null
    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean("leave_mode", leaveMode)
    }
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentRequestBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        app.nezha.absensi.mobile.ui.common.SharedTransition.enterIfFirst(this, binding.root)
        binding.list.layoutManager = LinearLayoutManager(requireContext())
        binding.list.adapter = adapter
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener {
            viewModel.refresh { if (_binding != null) binding.swipe.isRefreshing = false }
        }
        binding.overtimeAttendanceButton.setOnClickListener {
            Anim.press(it)
            (activity as? app.nezha.absensi.mobile.ui.MainActivity)
                ?.openHrList(
                    app.nezha.absensi.mobile.ui.hr.HrFeature
                        .OVERTIME_ATTENDANCE, it)
        }
        binding.segmentLeft.setOnClickListener { showSegment(true) }
        binding.segmentRight.setOnClickListener { showSegment(false) }
        binding.addButton.setOnClickListener {
            Anim.press(it)
            if (leaveMode) {
                LeaveFormSheet().apply {
                    formSheet = this
                    onSubmit = { type, start, end, reason, attachment ->
                        viewModel.submitLeave(type, start, end, reason, attachment) }
                }.showSafe(parentFragmentManager, "leave-form")
            } else {
                OvertimeFormSheet().apply {
                    formSheet = this
                    onSubmit = { date, start, end, reason, attachment ->
                        viewModel.submitOvertime(date, start, end, reason, attachment) }
                }.showSafe(parentFragmentManager, "overtime-form")
            }
        }
        shimmer = Anim.shimmer(binding.skeleton.root)
        leaveMode = state?.getBoolean("leave_mode") ?: initialLeave
        renderSegment()
        observe()
    }
    fun showSegment(leave: Boolean) {
        leaveMode = leave
        if (_binding != null) { renderSegment(); renderList() }
    }
    private fun renderSegment() {
        Segment.select(binding.segmentLeft, binding.segmentRight, leaveMode)
        binding.addButton.text =
            if (leaveMode) "Ajukan Izin / Cuti" else "Ajukan Lembur"
        // Pengajuan lembur (rencana) vs absen lembur (sesi):
        // ditautkan, bukan menu ganda yang membingungkan.
        binding.overtimeAttendanceButton.isVisible = !leaveMode
    }
    private fun observe() {
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch { viewModel.leaves.collect { renderList() } }
                launch { viewModel.overtimes.collect { renderList() } }
                launch {
                    viewModel.submitting.collect { submitting ->
                        if (_binding != null)
                            binding.addButton.setLoading(submitting)
                        (formSheet as? LeaveFormSheet)?.setSubmitting(submitting)
                        (formSheet as? OvertimeFormSheet)?.setSubmitting(submitting)
                        if (!submitting) renderSegment()
                    }
                }
                launch {
                    viewModel.message.collect { msg ->
                        if (msg != null && _binding != null) {
                            AppToast.show(binding.root, msg.first, success = msg.second)
                            if (msg.second) { formSheet?.dismiss(); formSheet = null }
                            else {
                                // Gagal: sheet tetap terbuka + error.
                                (formSheet as? LeaveFormSheet)?.showError(msg.first)
                                (formSheet as? OvertimeFormSheet)?.showError(msg.first)
                            }
                            viewModel.clearMessage()
                        }
                    }
                }
            }
        }
    }
    private fun renderList() {
        if (_binding == null) return
        binding.swipe.isRefreshing = false
        if (leaveMode) {
            when (val ui = viewModel.leaves.value) {
                is UiState.Loading -> showSkeleton()
                is UiState.Success -> {
                    binding.skeleton.root.isVisible = false
                    adapter.submit(ui.data.map { item ->
                        val range = if (item.startDate == item.endDate || item.endDate.isNullOrBlank())
                            Format.dateShort(item.startDate)
                        else "${Format.dateShort(item.startDate)} – ${Format.dateShort(item.endDate)}"
                        RequestRow(RequestAdapter.ICON_LEAVE,
                            Format.leaveTypeLabel(item.type),
                            listOf(range, item.reason,
                                item.attachmentName?.let { "Bukti: $it" })
                                .filter { !it.isNullOrBlank() }
                                .joinToString(" · "),
                            item.status)
                    })
                    showEmpty(ui.data.isEmpty(),
                        "Belum ada pengajuan izin/cuti",
                        "Ketuk Ajukan Izin / Cuti untuk membuat pengajuan.")
                }
                is UiState.Error -> showError(ui.message)
            }
        } else {
            when (val ui = viewModel.overtimes.value) {
                is UiState.Loading -> showSkeleton()
                is UiState.Success -> {
                    binding.skeleton.root.isVisible = false
                    adapter.submit(ui.data.map { item ->
                        val hours = item.hours?.let { " · ${Format.number(it)} jam" } ?: ""
                        RequestRow(RequestAdapter.ICON_OVERTIME,
                            "Lembur ${Format.dateShort(item.date)}",
                            "${Format.timeOf(item.startTime)} – ${Format.timeOf(item.endTime)}$hours" +
                                (item.reason?.let { " · $it" } ?: "") +
                                (item.attachmentName?.let { " · Bukti: $it" } ?: ""),
                            item.status)
                    })
                    showEmpty(ui.data.isEmpty(),
                        "Belum ada pengajuan lembur",
                        "Ketuk Ajukan Lembur untuk membuat pengajuan.")
                }
                is UiState.Error -> showError(ui.message)
            }
        }
    }
    private fun showSkeleton() {
        binding.skeleton.root.isVisible = true
        binding.empty.root.isVisible = false
    }
    private fun showEmpty(empty: Boolean, title: String, sub: String) {
        if (empty) binding.empty.showEmptyState(title, sub)
        else binding.empty.hideEmptyState()
    }
    private fun showError(message: String) {
        binding.skeleton.root.isVisible = false
        adapter.submit(emptyList())
        binding.empty.showEmptyState("Gagal memuat pengajuan", message,
            isError = true) { viewModel.refresh() }
    }
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}

