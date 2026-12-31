package app.nezha.absensi.mobile.ui.chat

import android.graphics.Typeface
import android.os.Bundle
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.core.xmpp.XmppClient
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.XmppContact
import app.nezha.absensi.mobile.data.model.XmppRoom
import app.nezha.absensi.mobile.databinding.FragmentChatListBinding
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
 * Daftar kontak + grup chat dari api/xmpp/contacts, status koneksi
 * XMPP jujur di header, pencarian granular (hanya daftar berubah).
 */
@AndroidEntryPoint class ChatListFragment : Fragment() {
    @Inject lateinit var repo: Repository
    @Inject lateinit var session: ChatSession
    private var _binding: FragmentChatListBinding? = null
    private val binding get() = _binding!!
    private var contacts: List<XmppContact> = emptyList()
    private var rooms: List<XmppRoom> = emptyList()
    private var query: String = ""
    private var loadedOnce = false
    private var shimmer: android.animation.ObjectAnimator? = null
    private var dotPulse: android.animation.ObjectAnimator? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentChatListBinding.inflate(inflater, container, false)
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
        binding.swipe.setOnRefreshListener {
            session.ensureConnected()
            refresh()
        }
        binding.search.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) = Unit
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {
                query = s?.toString()?.trim().orEmpty()
                render()
            }
            override fun afterTextChanged(s: Editable?) = Unit
        })
        shimmer = Anim.shimmer(binding.skeleton.root)
        val (cachedContacts, cachedRooms) = repo.cachedXmppContacts()
        if (cachedContacts.isNotEmpty() || cachedRooms.isNotEmpty()) {
            contacts = cachedContacts; rooms = cachedRooms
            loadedOnce = true; render()
        } else binding.skeleton.root.isVisible = true
        session.ensureConnected()
        observeState()
        refresh()
    }

    private fun observeState() {
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
                    session.state.collect { state ->
                        if (_binding == null) return@collect
                        val (dot, label) = when (state) {
                            XmppClient.State.CONNECTED ->
                                R.drawable.bg_dot_green to "Terhubung"
                            XmppClient.State.CONNECTING,
                            XmppClient.State.AUTHENTICATING ->
                                R.drawable.bg_dot_yellow to "Menghubungkan…"
                            XmppClient.State.FAILED ->
                                R.drawable.bg_dot_red to "Tidak terhubung"
                            else -> R.drawable.bg_dot_gray to "Memeriksa koneksi…"
                        }
                        binding.statusDot.setBackgroundResource(dot)
                        binding.statusText.setTextIfChanged(
                            session.statusMessage.value ?: label)
                        if (state == XmppClient.State.CONNECTING) {
                            if (dotPulse == null)
                                dotPulse = Anim.pulse(binding.statusDot)
                        } else {
                            dotPulse?.cancel(); dotPulse = null
                            binding.statusDot.alpha = 1f
                        }
                    }
                }
            }
        }
    }

    private fun refresh() {
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching { repo.xmppContacts() }
                .onSuccess { (freshContacts, freshRooms) ->
                    if (_binding == null) return@onSuccess
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    contacts = freshContacts; rooms = freshRooms
                    loadedOnce = true
                    render()
                }
                .onFailure { e ->
                    if (_binding == null) return@onFailure
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    if (!loadedOnce) {
                        binding.list.removeAllViews()
                        binding.empty.showEmptyState(
                            "Kontak chat belum bisa dimuat", e.userMessage(),
                            isError = true) { refresh() }
                    } else AppToast.show(binding.root, e.userMessage(),
                        success = false)
                }
        }
    }

    private fun render() {
        if (_binding == null) return
        val q = query.lowercase()
        val shownRooms = rooms.filter { q.isBlank() ||
            it.name.lowercase().contains(q) }
        val shownContacts = contacts.filter { q.isBlank() ||
            it.name.lowercase().contains(q) ||
            (it.position?.lowercase()?.contains(q) == true) }
        if (shownRooms.isEmpty() && shownContacts.isEmpty()) {
            binding.list.removeAllViews()
            binding.empty.showEmptyState(
                if (q.isBlank()) "Belum ada kontak" else "Tidak ditemukan",
                if (q.isBlank()) "Rekan dan grup perusahaan tampil di sini."
                else "Tidak ada nama yang cocok dengan pencarianmu.")
            return
        }
        binding.empty.hideEmptyState()
        val signature = shownRooms.joinToString(",") { it.jid } + "|" +
            shownContacts.joinToString(",") { it.jid }
        if (Granular.unchanged(binding.list, signature)) return
        binding.list.removeAllViews()
        var index = 0
        if (shownRooms.isNotEmpty()) {
            binding.list.addView(sectionLabel("Grup"))
            shownRooms.forEach { room ->
                val row = contactRow(room.name, "Grup perusahaan",
                    group = true) {
                    (activity as? MainActivity)?.openChat(
                        room.jid, room.name, groupChat = true)
                }
                binding.list.addView(row)
                Granular.enterIfNew(binding.list, "room-${room.jid}", row,
                    delay = index++ * 30L)
            }
        }
        if (shownContacts.isNotEmpty()) {
            binding.list.addView(sectionLabel("Rekan"))
            shownContacts.forEach { contact ->
                val row = contactRow(contact.name,
                    contact.position ?: "Karyawan", group = false) {
                    (activity as? MainActivity)?.openChat(
                        contact.jid, contact.name, groupChat = false)
                }
                binding.list.addView(row)
                Granular.enterIfNew(binding.list, "contact-${contact.jid}",
                    row, delay = index++ * 30L)
            }
        }
    }

    private fun sectionLabel(text: String): TextView =
        TextView(requireContext()).apply {
            this.text = text
            setTextAppearance(R.style.Text_Absensi_Headline)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(16); bottomMargin = dp(10)
            }
        }

    private fun contactRow(name: String, subtitle: String, group: Boolean,
                           onClick: () -> Unit): View {
        val ctx = requireContext()
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundResource(R.drawable.bg_card)
            setPadding(dp(14), dp(12), dp(14), dp(12))
            isClickable = true; isFocusable = true
            contentDescription = "Chat $name"
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                bottomMargin = dp(10)
            }
        }
        if (group) {
            card.addView(ImageView(ctx).apply {
                setImageResource(R.drawable.ic_message_circle)
                setBackgroundResource(R.drawable.bg_circle)
                setPadding(dp(11), dp(11), dp(11), dp(11))
                layoutParams = LinearLayout.LayoutParams(dp(46), dp(46))
                contentDescription = null
            })
        } else {
            card.addView(TextView(ctx).apply {
                text = Format.initial(name)
                setTextAppearance(R.style.Text_Absensi_Headline)
                setTextColor(themeColor(R.color.on_accent))
                setBackgroundResource(R.drawable.bg_avatar)
                gravity = Gravity.CENTER
                layoutParams = LinearLayout.LayoutParams(dp(46), dp(46))
            })
        }
        val texts = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = dp(12)
            }
        }
        texts.addView(TextView(ctx).apply {
            text = name
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            maxLines = 1
        })
        texts.addView(TextView(ctx).apply {
            text = subtitle
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            maxLines = 1
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(2) }
        })
        card.addView(texts)
        card.addView(ImageView(ctx).apply {
            setImageResource(R.drawable.ic_chevron_right)
            layoutParams = LinearLayout.LayoutParams(dp(20), dp(20))
            contentDescription = null
        })
        card.setOnClickListener {
            Anim.press(it); onClick()
        }
        return card
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    override fun onDestroyView() {
        shimmer?.cancel(); dotPulse?.cancel()
        super.onDestroyView(); _binding = null
    }
}
