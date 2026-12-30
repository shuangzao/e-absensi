package app.nezha.absensi.mobile.ui.profile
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
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.databinding.FragmentProfileBinding
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.ConfirmSheet
import app.nezha.absensi.mobile.ui.common.UiState
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

@AndroidEntryPoint class ProfileFragment : Fragment() {
    private var _binding: FragmentProfileBinding? = null
    private val binding get() = _binding!!
    private val viewModel: ProfileViewModel by viewModels()
    private var shimmer: android.animation.ObjectAnimator? = null
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentProfileBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        Anim.enter(binding.root)
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.menuVersionSub.text = BuildConfig.VERSION_NAME
        binding.menuFace.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openFaceEnroll() }
        binding.menuNotification.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openNotifications() }
        binding.menuPayroll.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.openReport(payroll = true) }
        binding.menuUpdate.setOnClickListener {
            Anim.press(it); (activity as? MainActivity)?.checkUpdateManually() }
        binding.menuVersion.setOnClickListener {
            Anim.press(it)
            AppToast.show(binding.root, "E-ABSENSI ${BuildConfig.VERSION_NAME}")
        }
        binding.menuOffice.setOnClickListener { Anim.press(it) }
        binding.menuShift.setOnClickListener { Anim.press(it) }
        binding.logout.setOnClickListener {
            Anim.press(it)
            ConfirmSheet.newInstance(
                "Keluar dari E-ABSENSI?",
                "Kamu perlu masuk lagi untuk absen dan melihat data.",
                "Keluar"
            ).apply {
                onConfirm = {
                    viewModel.logout {
                        (activity as? MainActivity)?.onLoggedOut()
                    }
                }
            }.show(parentFragmentManager, "logout")
        }
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                viewModel.state.collect { ui ->
                    if (_binding == null) return@collect
                    when (ui) {
                        is UiState.Loading -> {
                            binding.skeleton.root.isVisible = true
                            binding.content.isVisible = false
                        }
                        is UiState.Success -> {
                            binding.skeleton.root.isVisible = false
                            if (!binding.content.isVisible) {
                                binding.content.isVisible = true
                                Anim.enter(binding.content)
                            }
                            val (user, dash) = ui.data
                            binding.avatar.text = Format.initial(user.name)
                            binding.name.text = user.name.ifBlank { "Pengguna" }
                            binding.email.text = user.email.ifBlank { user.username }
                            binding.roleLine.text = listOf(user.position, user.role)
                                .filter { !it.isNullOrBlank() }.joinToString(" · ")
                                .ifBlank { "Karyawan" }
                            binding.menuOfficeSub.text =
                                dash?.office?.name ?: user.officeName ?: "–"
                            val shift = dash?.shift
                            binding.menuShiftSub.text = when {
                                shift?.startTime != null && shift.endTime != null ->
                                    "${shift.name} · ${Format.timeOf(shift.startTime)} – ${Format.timeOf(shift.endTime)}"
                                shift != null -> shift.name
                                else -> user.shiftName ?: "–"
                            }
                        }
                        is UiState.Error -> {
                            binding.skeleton.root.isVisible = false
                            binding.content.isVisible = true
                            AppToast.show(binding.root, ui.message, success = false)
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
