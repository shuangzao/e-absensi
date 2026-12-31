package app.nezha.absensi.mobile.ui.hr

import android.graphics.Typeface
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.User
import app.nezha.absensi.mobile.databinding.FragmentHrHubBinding
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.setTextIfChanged
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject
import kotlinx.coroutines.launch

/**
 * Hub HR: grid menu per role (Chat, WFH, Tugas, Progress,
 * Pengumuman, Dokumen, Slip Gaji, Reimbursement, Aset, Survei,
 * Absen Lembur). Role dari /me; cache tampil duluan, refresh
 * granular hanya bila role berubah.
 */
@AndroidEntryPoint class HrHubFragment : Fragment() {
    @Inject lateinit var repo: Repository
    private var _binding: FragmentHrHubBinding? = null
    private val binding get() = _binding!!
    private var user: User? = null
    private var shimmer: android.animation.ObjectAnimator? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentHrHubBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition
                .apply(this, binding.root)) Anim.enter(binding.root)
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener { refresh() }
        shimmer = Anim.shimmer(binding.skeleton.root)
        user = repo.cachedMe()
        if (user != null) render(user) else {
            binding.skeleton.root.isVisible = true
        }
        refresh()
    }

    private fun refresh() {
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching { repo.me() }
                .onSuccess { fresh ->
                    if (_binding == null) return@onSuccess
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    // Granular: grid dibangun ulang hanya bila role/nama
                    // berubah; refresh biasa tidak menggerakkan menu.
                    if (fresh.normalizedRole != user?.normalizedRole ||
                        fresh.name != user?.name) {
                        user = fresh
                        render(fresh)
                    } else user = fresh
                }
                .onFailure { e ->
                    if (_binding == null) return@onFailure
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    if (user == null) {
                        binding.empty.showEmptyState(
                            "Layanan belum bisa dimuat", e.userMessage(),
                            isError = true) { refresh() }
                    } else AppToast.show(binding.root, e.userMessage(),
                        success = false)
                }
        }
    }

    private fun render(current: User?) {
        if (_binding == null) return
        binding.empty.hideEmptyState()
        binding.hubTitle.setTextIfChanged(HrFeature.hubTitle(current))
        binding.roleChip.setTextIfChanged(current?.roleLabel ?: "Karyawan")
        binding.subtitle.setTextIfChanged(
            listOfNotNull(current?.name?.takeIf { it.isNotBlank() },
                current?.position?.takeIf { it.isNotBlank() },
                current?.division?.takeIf { it.isNotBlank() })
                .joinToString(" · ").ifBlank { "Layanan karyawan" })
        val sections = HrFeature.sectionsFor(current)
        val signature = sections.joinToString(";") { (title, features) ->
            title + ":" + features.joinToString(",") { it.key }
        } + "|" + (current?.normalizedRole ?: "")
        if (Granular.unchanged(binding.menuGrid, signature)) return
        binding.menuGrid.removeAllViews()
        sections.forEach { (sectionTitle, features) ->
            // Judul bagian hanya bila ada dua bagian (owner/HR);
            // karyawan langsung grid layanan tanpa label yatim.
            if (sections.size > 1) {
                binding.menuGrid.addView(TextView(requireContext()).apply {
                    text = sectionTitle
                    setTextAppearance(R.style.Text_Absensi_BodyStrong)
                    setTextColor(themeColor(R.color.text))
                    setTypeface(typeface, Typeface.BOLD)
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                        topMargin = dp(18); bottomMargin = dp(10)
                    }
                })
            }
            renderGrid(features, current, sectionTitle)
        }
    }

    private fun renderGrid(features: List<HrFeature>, current: User?,
                           sectionTitle: String) {
        features.chunked(2).forEachIndexed { rowIndex, rowFeatures ->
            val row = LinearLayout(requireContext()).apply {
                orientation = LinearLayout.HORIZONTAL
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    if (rowIndex > 0) topMargin = dp(10)
                }
            }
            rowFeatures.forEachIndexed { colIndex, feature ->
                row.addView(menuCard(feature, current).apply {
                    layoutParams = LinearLayout.LayoutParams(
                        0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                        if (colIndex > 0) marginStart = dp(10)
                    }
                })
            }
            if (rowFeatures.size == 1) {
                row.addView(View(requireContext()).apply {
                    layoutParams = LinearLayout.LayoutParams(
                        0, 1, 1f).apply { marginStart = dp(10) }
                })
            }
            binding.menuGrid.addView(row)
            Granular.enterIfNew(binding.menuGrid, "$sectionTitle-row$rowIndex", row,
                delay = rowIndex * 30L)
        }
    }

    private fun menuCard(feature: HrFeature, current: User?): View {
        val ctx = requireContext()
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.bg_card)
            setPadding(dp(16), dp(16), dp(16), dp(16))
            isClickable = true; isFocusable = true
            contentDescription = feature.title
        }
        card.addView(ImageView(ctx).apply {
            setImageResource(feature.icon)
            setBackgroundResource(R.drawable.bg_circle)
            setPadding(dp(12), dp(12), dp(12), dp(12))
            layoutParams = LinearLayout.LayoutParams(dp(48), dp(48))
            contentDescription = null
        })
        card.addView(TextView(ctx).apply {
            text = feature.title
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            maxLines = 1
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) }
        })
        card.addView(TextView(ctx).apply {
            // Subtitle menyesuaikan hak buat role ini, tanpa teks basa-basi.
            text = when {
                feature == HrFeature.PAYSLIPS -> "Wajah + PIN untuk membuka"
                feature.canCreate(current) && feature.addLabel != null ->
                    feature.subtitle
                feature.resource != null && feature.createRoles.isNotEmpty() ->
                    feature.subtitle
                else -> feature.subtitle
            }
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            maxLines = 2
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(2) }
        })
        card.setOnClickListener {
            Anim.press(it)
            val activity = activity as? MainActivity ?: return@setOnClickListener
            when (feature) {
                HrFeature.CHAT -> activity.openChatList(it)
                HrFeature.PAYSLIPS -> activity.openPayslips(it)
                else -> activity.openHrList(feature, it)
            }
        }
        return card
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    override fun onDestroyView() {
        shimmer?.cancel()
        super.onDestroyView(); _binding = null
    }
}
