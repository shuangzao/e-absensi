package app.nezha.absensi.mobile.core.xmpp

import android.util.Base64
import app.nezha.absensi.mobile.data.model.XmppToken
import java.util.UUID
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener

/**
 * Klien XMPP-over-WebSocket minimal (RFC 7395) tanpa library berat:
 * framing <open/>, SASL PLAIN (token dari api/xmpp/token sebagai
 * kata sandi, username = localpart JID), bind resource, presence,
 * join MUC, kirim/terima stanza <message/>, ping berkala seperlunya.
 *
 * Jujur soal batasnya: belum ada stream management (XEP-0198),
 * MAM/arsip (XEP-0313), carbons, atau OMEMO. Pesan yang diterima
 * hanya yang tiba selama layar chat terbuka; riwayat lama tidak
 * dikarang. Bila server menolak auth/bind, status dilaporkan apa
 * adanya ke UI dan tidak ada pesan palsu yang ditampilkan.
 */
class XmppClient(
    // Audit v0.2.8: pingInterval agar soket half-open (jaringan
    // putus diam-diam) terdeteksi -> onFailure -> status FAILED
    // jujur, bukan CONNECTED palsu dan pesan hilang senyap.
    private val http: OkHttpClient = OkHttpClient.Builder()
        .pingInterval(30, java.util.concurrent.TimeUnit.SECONDS)
        .connectTimeout(15, java.util.concurrent.TimeUnit.SECONDS)
        .build()
) {
    enum class State { IDLE, CONNECTING, AUTHENTICATING, CONNECTED, FAILED, CLOSED }

    data class Incoming(
        val fromJid: String,
        val body: String,
        val groupChat: Boolean,
        val senderName: String? = null,
        val stanzaId: String? = null,
        val originId: String? = null,
        val attachmentUrl: String? = null,
        val attachmentName: String? = null,
        /** Echo sendiri (carbon/MAM/pantulan MUC/self). */
        val fromMe: Boolean = false,
        val sentAtMillis: Long? = null
    )

    var onState: ((State, String?) -> Unit)? = null
    var onMessage: ((Incoming) -> Unit)? = null

    @Volatile var state: State = State.IDLE
        private set

    private var socket: WebSocket? = null
    private var token: XmppToken? = null
    private var authenticated = false
    private var bound = false
    private val joinedRooms = mutableSetOf<String>()

    fun connect(token: XmppToken) {
        if (state == State.CONNECTING || state == State.CONNECTED ||
            state == State.AUTHENTICATING) return
        // URL websocket invalid dari server tidak boleh crash:
        // validasi skema/host dulu, laporkan jujur ke UI.
        // Server lama bisa memberi ws://IP:8082; paksa WSS domain
        // neza-workforce (cleartext dilarang network security config).
        val url = XmppUrl.normalize(token.websocketUrl)
        val parsed = url.replaceFirst("ws://", "http://")
            .replaceFirst("wss://", "https://").toHttpUrlOrNull()
        val valid = parsed != null &&
            (url.startsWith("ws://") || url.startsWith("wss://") ||
                url.startsWith("http://") || url.startsWith("https://")) &&
            parsed.host.isNotBlank() &&
            token.jid.contains("@") && token.domain.isNotBlank() &&
            token.token.isNotBlank()
        if (!valid) {
            setState(State.FAILED,
                "Alamat server chat tidak valid. Hubungi admin perusahaan.")
            return
        }
        this.token = token
        authenticated = false
        bound = false
        setState(State.CONNECTING, null)
        val request = runCatching {
            Request.Builder()
                .url(url)
                .header("Sec-WebSocket-Protocol", "xmpp")
                .build()
        }.getOrElse {
            setState(State.FAILED,
                "Alamat server chat tidak valid. Hubungi admin perusahaan.")
            return
        }
        socket = http.newWebSocket(request, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                sendOpen(webSocket)
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                handleFrame(webSocket, text)
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable,
                                   response: Response?) {
                if (state != State.CLOSED) {
                    setState(State.FAILED,
                        "Koneksi chat gagal: ${t.message ?: "jaringan"}")
                }
            }

            override fun onClosed(webSocket: WebSocket, code: Int,
                                  reason: String) {
                if (state != State.CLOSED && state != State.FAILED) {
                    setState(State.FAILED,
                        "Koneksi chat tertutup${if (reason.isBlank()) "" else ": $reason"}")
                }
            }
        })
    }

    fun close() {
        setState(State.CLOSED, null)
        runCatching { socket?.send("<close xmlns='urn:ietf:params:xml:ns:xmpp-framing'/>") }
        runCatching { socket?.close(1000, "bye") }
        socket = null
        joinedRooms.clear()
    }

    /** Gabung room MUC (presence ke room/nick). */
    fun joinRoom(roomJid: String) {
        val nick = token?.jid?.substringBefore("@") ?: "karyawan"
        if (!bound || roomJid in joinedRooms) return
        joinedRooms += roomJid
        socket?.send(
            "<presence to='${escape(roomJid)}/${escape(nick)}'>" +
                "<x xmlns='http://jabber.org/protocol/muc'/></presence>")
    }

    /**
     * Kirim pesan; balikan stanza id (untuk dedup echo) atau null
     * bila belum terhubung (UI menyimpan draft). Lampiran dikirim
     * sebagai URL hasil unggah generik dalam elemen attachment +
     * OOB agar klien lain tetap bisa membukanya.
     */
    fun sendMessage(toJid: String, body: String, groupChat: Boolean,
                    attachmentUrl: String? = null,
                    attachmentName: String? = null): String? {
        if (state != State.CONNECTED || !bound) return null
        val type = if (groupChat) "groupchat" else "chat"
        val id = UUID.randomUUID().toString()
        val attachmentXml = if (attachmentUrl.isNullOrBlank()) "" else
            "<attachment xmlns='urn:nezha:attachment' " +
                "url='${escape(attachmentUrl)}' " +
                "name='${escape(attachmentName.orEmpty())}'/>" +
                "<x xmlns='jabber:x:oob'><url>${escape(attachmentUrl)}" +
                "</url></x>"
        val sent = socket?.send(
            "<message to='${escape(toJid)}' type='$type' id='$id'>" +
                "<body>${escape(body)}</body>" +
                "<origin-id xmlns='urn:xmpp:sid:0' id='$id'/>" +
                attachmentXml + "</message>") == true
        return if (sent) id else null
    }

    private fun sendOpen(webSocket: WebSocket) {
        val domain = token?.domain ?: return
        webSocket.send(
            "<open xmlns='urn:ietf:params:xml:ns:xmpp-framing' " +
                "to='${escape(domain)}' version='1.0'/>")
    }

    private fun handleFrame(webSocket: WebSocket, text: String) {
        val frame = text.trim()
        when {
            frame.startsWith("<open") -> Unit // menunggu stream features
            frame.contains("<stream:features") ||
                frame.contains("<features") -> onFeatures(webSocket, frame)
            frame.contains("<success") && frame.contains("sasl") -> {
                authenticated = true
                // RFC 7395: sesudah SASL sukses, buka stream baru.
                sendOpen(webSocket)
            }
            frame.contains("<failure") && frame.contains("sasl") -> {
                setState(State.FAILED,
                    "Server chat menolak token. Coba muat ulang.")
                runCatching { webSocket.close(1000, "auth failed") }
            }
            frame.contains("<iq") && frame.contains("bind") &&
                frame.contains("result") -> {
                bound = true
                webSocket.send("<presence/>")
                setState(State.CONNECTED, null)
                joinedRooms.toList().forEach { room ->
                    joinedRooms.remove(room); joinRoom(room)
                }
            }
            frame.contains("<iq") && frame.contains("error") && !bound -> {
                setState(State.FAILED, "Server chat menolak sesi ini.")
            }
            frame.contains("<message") -> parseMessage(frame)
            frame.contains("<close") -> {
                if (state != State.CLOSED) setState(State.FAILED,
                    "Server chat menutup koneksi.")
            }
            else -> Unit
        }
    }

    private fun onFeatures(webSocket: WebSocket, frame: String) {
        val current = token ?: return
        if (!authenticated) {
            if (!frame.contains("PLAIN")) {
                setState(State.FAILED,
                    "Server chat tidak menawarkan login token (SASL PLAIN).")
                return
            }
            setState(State.AUTHENTICATING, null)
            val user = current.jid.substringBefore("@")
            val payload = "\u0000$user\u0000${current.token}"
            val encoded = Base64.encodeToString(
                payload.toByteArray(Charsets.UTF_8), Base64.NO_WRAP)
            webSocket.send(
                "<auth xmlns='urn:ietf:params:xml:ns:xmpp-sasl' " +
                    "mechanism='PLAIN'>$encoded</auth>")
        } else if (!bound && frame.contains("bind")) {
            val id = UUID.randomUUID().toString()
            webSocket.send(
                "<iq type='set' id='$id'>" +
                    "<bind xmlns='urn:ietf:params:xml:ns:xmpp-bind'>" +
                    "<resource>e-absensi</resource></bind></iq>")
        }
    }

    private fun parseMessage(frame: String) {
        val parsed = XmppStanza.parse(
            frame,
            myJid = token?.jid,
            ownNick = token?.jid?.substringBefore("@")) ?: return
        // Echo sendiri diteruskan bertanda fromMe; dedup sesi
        // yang memutuskan: sudah tampil = buang, belum tampil
        // (perangkat lain) = tampil sekali sebagai pesan sendiri.
        onMessage?.invoke(Incoming(
            fromJid = parsed.conversationJid,
            body = parsed.body,
            groupChat = parsed.groupChat,
            senderName = parsed.senderNick,
            stanzaId = parsed.stanzaId,
            originId = parsed.originId,
            attachmentUrl = parsed.attachmentUrl,
            attachmentName = parsed.attachmentName,
            fromMe = parsed.fromMe,
            sentAtMillis = parsed.sentAtMillis
        ))
    }

    private fun setState(newState: State, message: String?) {
        state = newState
        onState?.invoke(newState, message)
    }

    private fun escape(value: String): String = value
        .replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        .replace("'", "&apos;").replace("\"", "&quot;")

}
