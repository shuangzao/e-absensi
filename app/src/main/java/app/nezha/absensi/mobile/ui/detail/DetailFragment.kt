package app.nezha.absensi.mobile.ui.detail
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.databinding.FragmentDetailBinding
import app.nezha.absensi.mobile.databinding.ItemRowBinding
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.resolveServerUrl

/**
 * Halaman detail generik (absen / libur / tukar shift): dibuka dengan
 * shared element transition (MaterialContainerTransform dari kartu
 * sumber, transitionName unik per item), isi lengkap label-nilai,
 * badge status, penjelasan, dan aksi opsional (mis. surat edaran).
 */
class DetailFragment : Fragment() {
    private var _binding: FragmentDetailBinding? = null
    private val binding get() = _binding!!

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentDetailBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        val args = requireArguments()
        // Target shared element: root detail memakai nama unik yang sama
        // dengan kartu sumber; transisi ditahan sampai root ter-layout.
        val shared = app.nezha.absensi.mobile.ui.common.SharedTransition
            .apply(this, binding.detailRoot)
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.detailKind.text = args.getString(ARG_KIND).orEmpty()
        binding.detailIcon.setImageResource(
            args.getInt(ARG_ICON, R.drawable.ic3d_info))
        binding.detailTitle.text = args.getString(ARG_TITLE).orEmpty()
        binding.detailSubtitle.text = args.getString(ARG_SUBTITLE).orEmpty()
        binding.detailSubtitle.isVisible =
            !args.getString(ARG_SUBTITLE).isNullOrBlank()
        val badge = args.getString(ARG_BADGE)
        binding.detailBadge.isVisible = !badge.isNullOrBlank()
        binding.detailBadge.text = badge
        val explain = args.getString(ARG_EXPLAIN)
        binding.detailExplain.isVisible = !explain.isNullOrBlank()
        binding.detailExplain.text = explain
        val rows = args.getStringArrayList(ARG_ROWS).orEmpty()
            .mapNotNull { entry ->
                val parts = entry.split(SEP, limit = 2)
                if (parts.size == 2 && parts[1].isNotBlank())
                    parts[0] to parts[1] else null
            }
        binding.detailRows.removeAllViews()
        rows.forEachIndexed { index, (label, value) ->
            val row = ItemRowBinding.inflate(layoutInflater, binding.detailRows, false)
            row.label.text = label
            row.value.text = value
            row.divider.isVisible = index < rows.lastIndex
            binding.detailRows.addView(row.root)
        }
        binding.detailRows.isVisible = rows.isNotEmpty()
        binding.detailRowsLabel.isVisible = rows.isNotEmpty()
        val actionLabel = args.getString(ARG_ACTION_LABEL)
        val actionUrl = resolveServerUrl(args.getString(ARG_ACTION_URL))
        binding.detailAction.isVisible =
            !actionLabel.isNullOrBlank() && !actionUrl.isNullOrBlank()
        binding.detailActionSub.isVisible = binding.detailAction.isVisible
        if (binding.detailAction.isVisible) {
            binding.detailAction.text = actionLabel
            binding.detailActionSub.text = args.getString(ARG_ACTION_SUB)
                ?: "Dibuka di aplikasi/browser untuk diunduh"
            binding.detailAction.setOnClickListener {
                Anim.press(it)
                openExternal(actionUrl!!)
            }
        }
        // Tukar shift masuk yang menunggu rekan: Terima/Tolak langsung
        // di detail, hasil dikirim ke daftar untuk konfirmasi+loading.
        val swapId = args.getLong(ARG_SWAP_RESPOND_ID)
        binding.detailSwapActions.isVisible = swapId != 0L
        if (swapId != 0L) {
            binding.detailSwapAccept.setOnClickListener {
                Anim.press(it); respondSwap(swapId, true)
            }
            binding.detailSwapReject.setOnClickListener {
                Anim.press(it); respondSwap(swapId, false)
            }
        }
        // Dengan shared element, isi TIDAK slide-up sendiri: container
        // transform yang menganimasikan kartu menjadi halaman ini, dan
        // arah kembali menyusut persis mengikuti jalur itu. Slide-up
        // berjenjang di dalam transform membuat kembali terasa beda.
        if (!shared) {
            Anim.enter(binding.detailHero)
            if (binding.detailExplain.isVisible)
                Anim.enter(binding.detailExplain, delay = 60)
            if (binding.detailRows.isVisible) {
                Anim.enter(binding.detailRowsLabel, delay = 110)
                Anim.enter(binding.detailRows, delay = 140)
            }
        }
    }

    private fun respondSwap(id: Long, accept: Boolean) {
        parentFragmentManager.setFragmentResult(RESULT_SWAP_RESPOND,
            Bundle().apply {
                putLong(KEY_SWAP_ID, id); putBoolean(KEY_SWAP_ACCEPT, accept)
            })
        parentFragmentManager.popBackStack()
    }

    /** Buka surat/berkas: unduhan/browser sistem, error jujur bila gagal. */
    private fun openExternal(url: String) {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).apply {
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        runCatching { startActivity(intent) }.onFailure {
            AppToast.show(binding.root,
                "Tidak ada aplikasi untuk membuka berkas ini. " +
                    "Coba unduh lewat browser.", success = false)
        }
    }

    override fun onDestroyView() { super.onDestroyView(); _binding = null }

    companion object {
        private const val SEP = "\u0001"
        private const val ARG_TRANSITION = "transition"
        private const val ARG_KIND = "kind"
        private const val ARG_ICON = "icon"
        private const val ARG_TITLE = "title"
        private const val ARG_SUBTITLE = "subtitle"
        private const val ARG_BADGE = "badge"
        private const val ARG_EXPLAIN = "explain"
        private const val ARG_ROWS = "rows"
        private const val ARG_ACTION_LABEL = "action_label"
        private const val ARG_ACTION_URL = "action_url"
        private const val ARG_ACTION_SUB = "action_sub"
        private const val ARG_SWAP_RESPOND_ID = "swap_respond_id"
        const val RESULT_SWAP_RESPOND = "swap_respond"
        const val KEY_SWAP_ID = "swap_id"
        const val KEY_SWAP_ACCEPT = "swap_accept"

        fun newInstance(
            transitionName: String, kind: String, icon: Int,
            title: String, subtitle: String,
            badge: String? = null, explain: String? = null,
            rows: List<Pair<String, String?>> = emptyList(),
            actionLabel: String? = null, actionUrl: String? = null,
            actionSub: String? = null, swapRespondId: Long = 0L
        ): DetailFragment = DetailFragment().apply {
            arguments = Bundle().apply {
                putString(ARG_TRANSITION, transitionName)
                putString(ARG_KIND, kind)
                putInt(ARG_ICON, icon)
                putString(ARG_TITLE, title)
                putString(ARG_SUBTITLE, subtitle)
                putString(ARG_BADGE, badge)
                putString(ARG_EXPLAIN, explain)
                putStringArrayList(ARG_ROWS, ArrayList(
                    rows.mapNotNull { (label, value) ->
                        value?.takeIf { it.isNotBlank() }?.let { "$label$SEP$it" }
                    }))
                putString(ARG_ACTION_LABEL, actionLabel)
                putString(ARG_ACTION_URL, actionUrl)
                putString(ARG_ACTION_SUB, actionSub)
                putLong(ARG_SWAP_RESPOND_ID, swapRespondId)
            }
        }
    }
}
