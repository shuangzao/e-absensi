package app.nezha.absensi.mobile.ui.chat

import app.nezha.absensi.mobile.core.xmpp.ChatDedup
import app.nezha.absensi.mobile.core.xmpp.XmppClient
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.XmppToken
import app.nezha.absensi.mobile.ui.common.userMessage
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** Satu pesan chat di sesi ini (tidak dikarang, tidak disimpan permanen). */
data class ChatMessage(
    val fromMe: Boolean,
    val body: String,
    val senderName: String? = null,
    val atMillis: Long = System.currentTimeMillis(),
    val stanzaId: String? = null,
    val attachmentUrl: String? = null,
    val attachmentName: String? = null
)

/**
 * Sesi chat bersama daftar kontak dan ruang chat: satu koneksi
 * XMPP, status jujur, pesan masuk selama sesi aplikasi berjalan.
 * Riwayat lama dari server (MAM) belum didukung klien minimal ini,
 * jadi daftar pesan mulai kosong tiap aplikasi dibuka — dinyatakan
 * apa adanya di UI, bukan diisi pesan contoh.
 */
@Singleton class ChatSession @Inject constructor(
    private val repo: Repository
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val client = XmppClient()

    private val _state = MutableStateFlow(XmppClient.State.IDLE)
    val state: StateFlow<XmppClient.State> = _state
    private val _statusMessage = MutableStateFlow<String?>(null)
    val statusMessage: StateFlow<String?> = _statusMessage
    private val _messages = MutableStateFlow<Map<String, List<ChatMessage>>>(
        emptyMap())
    val messages: StateFlow<Map<String, List<ChatMessage>>> = _messages

    @Volatile private var token: XmppToken? = null
    /** JID sendiri untuk menyaring kontak diri dari daftar. */
    val myJid: String? get() = token?.jid?.substringBefore("/")
    @Volatile private var connecting = false

    init {
        client.onState = { state, message ->
            scope.launch {
                _state.value = state
                _statusMessage.value = message
                if (state == XmppClient.State.CONNECTED ||
                    state == XmppClient.State.FAILED) connecting = false
            }
        }
        client.onMessage = { incoming ->
            scope.launch {
                val now = System.currentTimeMillis()
                if (dedup.isDuplicate(
                        incoming.stanzaId, incoming.originId,
                        incoming.fromJid, incoming.body,
                        incoming.attachmentUrl, incoming.groupChat,
                        incoming.fromMe, now)) return@launch
                dedup.recordShown(
                    incoming.stanzaId, incoming.originId,
                    incoming.fromJid, incoming.body,
                    incoming.attachmentUrl, incoming.fromMe, now)
                append(incoming.fromJid, ChatMessage(
                    fromMe = incoming.fromMe, body = incoming.body,
                    senderName = if (incoming.fromMe) null
                        else incoming.senderName,
                    atMillis = incoming.sentAtMillis ?: now,
                    stanzaId = incoming.originId ?: incoming.stanzaId,
                    attachmentUrl = incoming.attachmentUrl,
                    attachmentName = incoming.attachmentName))
            }
        }
    }

    /** Ambil token lalu sambungkan; aman dipanggil berulang. */
    fun ensureConnected() {
        if (connecting || _state.value == XmppClient.State.CONNECTED ||
            _state.value == XmppClient.State.CONNECTING ||
            _state.value == XmppClient.State.AUTHENTICATING) return
        connecting = true
        _state.value = XmppClient.State.CONNECTING
        _statusMessage.value = null
        scope.launch {
            runCatching { repo.xmppToken() }
                .onSuccess { fresh ->
                    token = fresh
                    client.connect(fresh)
                }
                .onFailure { e ->
                    connecting = false
                    _state.value = XmppClient.State.FAILED
                    _statusMessage.value =
                        "Chat belum tersedia: ${e.userMessage()}"
                }
        }
    }

    fun joinRoom(roomJid: String) {
        ensureConnected()
        client.joinRoom(roomJid)
        // Bila koneksi baru selesai sesudah ini, gabung ulang saat
        // status CONNECTED diamati layar ruang chat.
    }

    /** Dedup echo/carbon/MAM/pantulan MUC (lihat ChatDedup). */
    private val dedup = ChatDedup()

    /** Kirim; true bila stanza terkirim ke socket. */
    fun send(toJid: String, body: String, groupChat: Boolean,
             attachmentUrl: String? = null,
             attachmentName: String? = null): Boolean {
        val stanzaId = client.sendMessage(toJid, body, groupChat,
            attachmentUrl, attachmentName) ?: return false
        dedup.recordShown(stanzaId, stanzaId, toJid, body,
            attachmentUrl, fromMe = true,
            nowMillis = System.currentTimeMillis())
        append(toJid, ChatMessage(fromMe = true, body = body,
            stanzaId = stanzaId, attachmentUrl = attachmentUrl,
            attachmentName = attachmentName))
        return true
    }

    /**
     * Kirim lampiran chat: unggah generik POST /api/uploads dulu,
     * lalu stanza membawa URL-nya. Gagal unggah = error jujur,
     * pesan tidak dikirim setengah.
     */
    suspend fun sendAttachment(
        toJid: String, groupChat: Boolean, caption: String,
        attachment: app.nezha.absensi.mobile.data.model.Attachment
    ): Boolean {
        val uploaded = repo.uploadAttachment(attachment, purpose = "chat")
        val body = caption.ifBlank { "Lampiran" }
        return send(toJid, body, groupChat,
            attachmentUrl = uploaded.url,
            attachmentName = uploaded.name ?: attachment.name)
    }

    fun messagesFor(jid: String): List<ChatMessage> =
        _messages.value[jid] ?: emptyList()

    private fun append(jid: String, message: ChatMessage) {
        // Audit v0.2.8: sesi singleton hidup selama proses; batasi
        // riwayat per percakapan agar memori tidak tumbuh tanpa batas
        // (riwayat lama memang tidak dimuat dari server).
        val current = _messages.value.toMutableMap()
        current[jid] = ((current[jid] ?: emptyList()) + message)
            .takeLast(MAX_MESSAGES_PER_CONVERSATION)
        _messages.value = current
    }

    private companion object {
        const val MAX_MESSAGES_PER_CONVERSATION = 300
    }
}
