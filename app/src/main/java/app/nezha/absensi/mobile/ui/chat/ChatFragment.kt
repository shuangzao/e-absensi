package app.nezha.absensi.mobile.ui.chat

import android.content.Context
import android.os.Bundle
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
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
import app.nezha.absensi.mobile.databinding.FragmentChatBinding
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.setTextIfChanged
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.common.themeColor
import dagger.hilt.android.AndroidEntryPoint
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import javax.inject.Inject
import kotlinx.coroutines.launch
import androidx.activity.result.contract.ActivityResultContracts
import app.nezha.absensi.mobile.ui.common.AttachmentField
import app.nezha.absensi.mobile.ui.common.resolveServerUrl
import app.nezha.absensi.mobile.ui.common.userMessage

/**
 * Ruang chat 1-1 / grup via XMPP WebSocket. Status koneksi jujur,
 * draft tersimpan lokal per JID (tidak hilang saat pindah layar),
 * pesan hanya yang benar-benar terkirim/diterima sesi ini.
 */
@AndroidEntryPoint class ChatFragment : Fragment() {
    @Inject lateinit var session: ChatSession
    private var _binding: FragmentChatBinding? = null
    private val binding get() = _binding!!
    private val jid: String get() = arguments?.getString(ARG_JID).orEmpty()
    private val title: String get() = arguments?.getString(ARG_TITLE)
        ?: "Chat"
    private val groupChat: Boolean
        get() = arguments?.getBoolean(ARG_GROUP) == true
    private var renderedCount = -1
    private var sendingAttachment = false
    private var sendingText = false
    private var attachmentHelper: AttachmentField? = null
    private val attachmentPicker = registerForActivityResult(
        ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) prepareAndSendAttachment(uri)
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentChatBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        Anim.enter(binding.root)
        binding.title.setTextIfChanged(title)
        binding.avatar.setTextIfChanged(Format.initial(title))
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        // Draft lokal per percakapan.
        binding.input.setText(draft())
        binding.input.setSelection(binding.input.text.length)
        binding.input.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) = Unit
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {
                saveDraft(s?.toString().orEmpty())
                updateSendAlpha()
            }
            override fun afterTextChanged(s: Editable?) = Unit
        })
        binding.send.setOnClickListener {
            Anim.press(it); send()
        }
        binding.attach.setOnClickListener {
            Anim.press(it)
            if (sendingAttachment) return@setOnClickListener
            if (session.state.value != XmppClient.State.CONNECTED) {
                session.ensureConnected()
                AppToast.show(binding.root,
                    "Belum terhubung. Lampiran belum bisa dikirim.",
                    success = false)
                return@setOnClickListener
            }
            // Chat: dokumen/gambar + audio/video pendek maks 5 MB.
            attachmentPicker.launch(
                app.nezha.absensi.mobile.data.model.AttachmentRules
                    .pickerMimes(chat = true))
        }
        updateSendAlpha()
        if (groupChat) session.joinRoom(jid) else session.ensureConnected()
        observe()
        renderMessages(session.messagesFor(jid))
    }

    private fun observe() {
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
                    session.state.collect { state ->
                        if (_binding == null) return@collect
                        val (dot, label) = when (state) {
                            XmppClient.State.CONNECTED ->
                                R.drawable.bg_dot_green to
                                    if (groupChat) "Grup · terhubung"
                                    else "Terhubung"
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
                        if (state == XmppClient.State.CONNECTED && groupChat) {
                            session.joinRoom(jid)
                        }
                        updateSendAlpha()
                    }
                }
                launch {
                    session.messages.collect { all ->
                        if (_binding == null) return@collect
                        renderMessages(all[jid] ?: emptyList())
                    }
                }
            }
        }
    }

    private fun renderMessages(messages: List<ChatMessage>) {
        if (_binding == null) return
        if (messages.isEmpty()) {
            binding.messages.removeAllViews()
            renderedCount = 0
            binding.empty.showEmptyState("Belum ada pesan",
                "Pesan sesi ini tampil di sini. Riwayat lama belum dimuat.")
            return
        }
        binding.empty.hideEmptyState()
        if (messages.size == renderedCount) return
        // Granular: hanya gelembung baru yang ditambah + beranimasi.
        if (renderedCount < 0 || messages.size < renderedCount) {
            binding.messages.removeAllViews()
            renderedCount = 0
        }
        for (i in renderedCount until messages.size) {
            val bubble = bubble(messages[i])
            binding.messages.addView(bubble)
            Granular.enterIfNew(binding.messages, "msg-$i", bubble)
        }
        renderedCount = messages.size
        binding.scroll.post {
            if (_binding != null) binding.scroll.fullScroll(View.FOCUS_DOWN)
        }
    }

    private fun bubble(message: ChatMessage): View {
        val ctx = requireContext()
        val wrap = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            gravity = if (message.fromMe) Gravity.END else Gravity.START
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                bottomMargin = dp(8)
            }
        }
        if (!message.fromMe && groupChat &&
            !message.senderName.isNullOrBlank()) {
            wrap.addView(TextView(ctx).apply {
                text = message.senderName
                setTextAppearance(R.style.Text_Absensi_CaptionStrong)
                setTextColor(themeColor(R.color.muted))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    marginStart = dp(4); bottomMargin = dp(2)
                }
            })
        }
        wrap.addView(TextView(ctx).apply {
            text = message.body
            setTextAppearance(R.style.Text_Absensi_Body)
            setTextColor(themeColor(
                if (message.fromMe) R.color.on_accent else R.color.text))
            setBackgroundResource(
                if (message.fromMe) R.drawable.bg_bubble_me
                else R.drawable.bg_card)
            setPadding(dp(14), dp(10), dp(14), dp(10))
            maxWidth = (resources.displayMetrics.widthPixels * 0.78f).toInt()
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT)
        })
        if (!message.attachmentUrl.isNullOrBlank()) {
            wrap.addView(TextView(ctx).apply {
                text = "Lampiran: ${message.attachmentName ?: "berkas"} · Ketuk untuk membuka"
                setTextAppearance(R.style.Text_Absensi_CaptionStrong)
                setTextColor(themeColor(R.color.accent))
                setBackgroundResource(R.drawable.bg_card)
                setPadding(dp(12), dp(8), dp(12), dp(8))
                isClickable = true; isFocusable = true
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    topMargin = dp(4)
                }
                setOnClickListener {
                    Anim.press(it)
                    val url = resolveServerUrl(message.attachmentUrl)
                    if (url == null) {
                        AppToast.show(binding.root,
                            "Alamat lampiran tidak valid", success = false)
                    } else runCatching {
                        startActivity(android.content.Intent(
                            android.content.Intent.ACTION_VIEW,
                            android.net.Uri.parse(url)))
                    }.onFailure {
                        AppToast.show(binding.root,
                            "Tidak ada aplikasi untuk membuka lampiran ini",
                            success = false)
                    }
                }
            })
        }
        wrap.addView(TextView(ctx).apply {
            text = SimpleDateFormat("HH:mm", Locale.US)
                .format(Date(message.atMillis))
            setTextAppearance(R.style.Text_Absensi_Micro)
            setTextColor(themeColor(R.color.faint))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(2)
                marginStart = dp(4); marginEnd = dp(4)
            }
        })
        return wrap
    }

    /** Baca berkas (progres di AttachmentField tersembunyi dipakai
     *  sebagai mesin baca), unggah generik, lalu kirim stanza. */
    private fun prepareAndSendAttachment(uri: android.net.Uri) {
        val helper = AttachmentField(requireContext()).apply {
            bindScope(viewLifecycleOwner.lifecycleScope)
            chatMode = true
            fieldLabel = "Lampiran chat"
        }
        attachmentHelper = helper
        sendingAttachment = true
        binding.attach.alpha = 0.45f
        AppToast.show(binding.root, "Menyiapkan lampiran…")
        helper.attach(uri)
        viewLifecycleOwner.lifecycleScope.launch {
            // Tunggu pembacaan selesai (maks ~30 detik).
            var waited = 0
            while (helper.preparing && waited < 300) {
                kotlinx.coroutines.delay(100)
                waited++
            }
            val attachment = helper.attachment
            if (attachment == null) {
                sendingAttachment = false
                if (_binding != null) {
                    binding.attach.alpha = 1f
                    AppToast.show(binding.root,
                        helper.lastError
                            ?: "Lampiran tidak bisa dibaca. Pakai PDF, " +
                                "DOCX, JPG, PNG, WEBP, audio, atau " +
                                "video MP4 maks 5 MB.", success = false)
                }
                return@launch
            }
            val caption = binding.input.text.toString().trim()
            runCatching {
                session.sendAttachment(jid, groupChat, caption, attachment)
            }.onSuccess { sent ->
                sendingAttachment = false
                if (_binding == null) return@onSuccess
                binding.attach.alpha = 1f
                if (sent) {
                    binding.input.setText("")
                    saveDraft("")
                } else AppToast.show(binding.root,
                    "Lampiran terunggah tetapi pesan belum terkirim. " +
                        "Periksa koneksi chat.", success = false)
            }.onFailure { e ->
                sendingAttachment = false
                if (_binding != null) {
                    binding.attach.alpha = 1f
                    AppToast.show(binding.root,
                        "Lampiran belum terkirim: ${e.userMessage()}",
                        success = false)
                }
            }
        }
    }

    private fun send() {
        if (sendingText || sendingAttachment) return
        val body = binding.input.text.toString().trim()
        if (body.isBlank()) return
        sendingText = true
        binding.send.isEnabled = false
        try {
            if (session.state.value != XmppClient.State.CONNECTED) {
                // Jujur: belum terhubung, draft tetap tersimpan lokal.
                session.ensureConnected()
                AppToast.show(binding.root,
                    "Belum terhubung. Pesan tersimpan sebagai draft.",
                    success = false)
                return
            }
            if (session.send(jid, body, groupChat)) {
                binding.input.setText("")
                saveDraft("")
            } else {
                AppToast.show(binding.root,
                    "Pesan belum terkirim. Draft tetap tersimpan.",
                    success = false)
            }
        } finally {
            sendingText = false
            if (_binding != null) binding.send.isEnabled = true
        }
    }

    private fun updateSendAlpha() {
        if (_binding == null) return
        val ready = binding.input.text.toString().isNotBlank() &&
            session.state.value == XmppClient.State.CONNECTED
        binding.send.alpha = if (ready) 1f else 0.45f
    }

    private fun prefs() = requireContext()
        .getSharedPreferences("chat_drafts", Context.MODE_PRIVATE)

    private fun draft(): String = prefs().getString("draft_$jid", "") ?: ""

    private fun saveDraft(value: String) {
        prefs().edit().apply {
            if (value.isBlank()) remove("draft_$jid")
            else putString("draft_$jid", value)
        }.apply()
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    override fun onDestroyView() {
        super.onDestroyView(); _binding = null
    }

    companion object {
        private const val ARG_JID = "chat_jid"
        private const val ARG_TITLE = "chat_title"
        private const val ARG_GROUP = "chat_group"
        fun newInstance(jid: String, title: String,
                        groupChat: Boolean): ChatFragment =
            ChatFragment().apply {
                arguments = Bundle().apply {
                    putString(ARG_JID, jid)
                    putString(ARG_TITLE, title)
                    putBoolean(ARG_GROUP, groupChat)
                }
            }
    }
}
