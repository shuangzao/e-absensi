package app.nezha.absensi.mobile.core.xmpp

/**
 * Parser stanza pesan XMPP murni (tanpa Android, bisa diunit-test).
 *
 * Akar bug duplikat chat: echo pesan sendiri bisa kembali lewat
 * beberapa jalur — pantulan MUC (room mengembalikan pesan pengirim
 * ke semua peserta termasuk pengirim), carbon copy terkirim
 * (XEP-0280 <sent><forwarded>), dan arsip MAM (XEP-0313
 * <result><forwarded>). Parser lama hanya memeriksa from terluar
 * dan nick MUC, sehingga echo yang terbungkus forwarded atau
 * dengan nick berbeda lolos dan tampil sebagai pesan masuk dari
 * lawan bicara.
 *
 * Parser ini membongkar bungkus carbon/MAM, menentukan arah dari
 * pengirim stanza dalam, dan menandai echo sendiri secara eksplisit
 * supaya sesi chat tidak pernah menampilkannya sebagai pesan masuk.
 */
object XmppStanza {

    data class Parsed(
        /** JID percakapan (bare): lawan bicara atau room MUC. */
        val conversationJid: String,
        val body: String,
        val groupChat: Boolean,
        /** Nick pengirim di MUC (bila ada). */
        val senderNick: String? = null,
        /** JID asli pengirim bila server menyediakannya (item jid MUC). */
        val senderJid: String? = null,
        val stanzaId: String? = null,
        val originId: String? = null,
        /** True = echo pesan sendiri (carbon sent/MAM/pantulan MUC/self). */
        val fromMe: Boolean = false,
        /** URL lampiran dari <attachment> / OOB <x><url> bila ada. */
        val attachmentUrl: String? = null,
        val attachmentName: String? = null,
        /** Timestamp <delay stamp> MAM/carbon bila server memberi. */
        val sentAtMillis: Long? = null
    )

    private val messageOpen = Regex("<message\\b([^>]*)>")
    private val attrRegex = Regex("([\\w:-]+)\\s*=\\s*['\"]([^'\"]*)['\"]")

    private fun attrs(raw: String): Map<String, String> =
        attrRegex.findAll(raw).associate { it.groupValues[1] to it.groupValues[2] }

    private fun bare(jid: String?): String =
        jid?.substringBefore("/")?.trim()?.lowercase().orEmpty()

    private fun unescape(value: String): String = value
        .replace("&lt;", "<").replace("&gt;", ">")
        .replace("&apos;", "'").replace("&quot;", "\"")
        .replace("&#39;", "'").replace("&amp;", "&")

    private fun bodyOf(xml: String): String? =
        Regex("<body[^>]*>(.*?)</body\\s*>", RegexOption.DOT_MATCHES_ALL)
            .find(xml)?.groupValues?.get(1)?.let { unescape(it) }
            ?.takeIf { it.isNotBlank() }

    private fun attachmentOf(xml: String): Pair<String?, String?> {
        val attachment = Regex("<attachment\\b([^>]*?)(?:/>|>(.*?)</attachment\\s*>)",
            setOf(RegexOption.DOT_MATCHES_ALL)).find(xml)
        if (attachment != null) {
            val a = attrs(attachment.groupValues[1])
            val url = a["url"] ?: Regex("<url[^>]*>(.*?)</url\\s*>",
                RegexOption.DOT_MATCHES_ALL)
                .find(attachment.groupValues[2])?.groupValues?.get(1)
                ?.let { unescape(it) }
            if (!url.isNullOrBlank()) return url to a["name"]
        }
        // XEP-0066 Out of Band Data: <x xmlns='jabber:x:oob'><url>..</url>
        val oob = Regex(
            "<x[^>]*jabber:x:oob[^>]*>.*?<url[^>]*>(.*?)</url\\s*>",
            setOf(RegexOption.DOT_MATCHES_ALL)).find(xml)
        val url = oob?.groupValues?.get(1)?.let { unescape(it) }
        return url?.takeIf { it.isNotBlank() } to null
    }

    /** Stamp XEP-0203 "2026-12-31T10:00:00Z" -> epoch millis. */
    fun parseStamp(stamp: String): Long? {
        val patterns = listOf(
            "yyyy-MM-dd'T'HH:mm:ss.SSSXXX", "yyyy-MM-dd'T'HH:mm:ssXXX",
            "yyyy-MM-dd'T'HH:mm:ss")
        var norm = stamp.trim()
        if (norm.endsWith("Z") || norm.endsWith("z")) {
            norm = norm.dropLast(1) + "+00:00"
        }
        for (pattern in patterns) {
            runCatching {
                val fmt = java.text.SimpleDateFormat(
                    pattern, java.util.Locale.US)
                fmt.isLenient = false
                fmt.parse(norm)?.time?.let { return it }
            }
        }
        return null
    }

    /**
     * Parse satu frame pesan. [myJid] JID sendiri (bare/full),
     * [ownNick] nick MUC sendiri. Null bila bukan pesan berbodi.
     */
    fun parse(frame: String, myJid: String?, ownNick: String?): Parsed? {
        val openings = messageOpen.findAll(frame).toList()
        if (openings.isEmpty()) return null
        val outerAttrs = attrs(openings.first().groupValues[1])
        val outerInner = frame.substring(openings.first().range.last + 1)
        val me = bare(myJid)

        // Bongkar carbon (sent/received) dan MAM (result) forwarded:
        // stanza terdalam adalah pembuka <message> terakhir sesudah
        // <forwarded>. (Regex pasangan tag tidak dipakai karena
        // stanza bersarang memotong hasil non-greedy.)
        val isCarbonSent = outerInner.contains("urn:xmpp:carbons:2") &&
            Regex("<sent\\b").containsMatchIn(outerInner)
        val isCarbonReceived = outerInner.contains("urn:xmpp:carbons:2") &&
            Regex("<received\\b").containsMatchIn(outerInner)
        val isMam = outerInner.contains("urn:xmpp:mam") ||
            Regex("<result\\b").containsMatchIn(outerInner)
        val forwardedAt = outerInner.indexOf("<forwarded")
        val innerOpening = if ((isCarbonSent || isCarbonReceived || isMam) &&
            forwardedAt >= 0) {
            messageOpen.findAll(outerInner)
                .lastOrNull { it.range.first > forwardedAt }
        } else null

        val stanzaAttrs: Map<String, String>
        val stanzaInner: String
        if (innerOpening != null) {
            stanzaAttrs = attrs(innerOpening.groupValues[1])
            stanzaInner = outerInner.substring(innerOpening.range.last + 1)
        } else {
            stanzaAttrs = outerAttrs
            stanzaInner = outerInner
        }

        val (attachmentUrlEarly, attachmentNameEarly) =
            attachmentOf(stanzaInner)
        // Pesan lampiran tanpa body tetap pesan (caption kosong).
        val body = bodyOf(stanzaInner) ?: bodyOf(outerInner)
            ?: if (attachmentNameEarly != null) "Lampiran" else null
            ?: if (attachmentUrlEarly != null) "Lampiran" else return null
        val type = stanzaAttrs["type"] ?: outerAttrs["type"]
        val groupChat = type == "groupchat"
        val from = stanzaAttrs["from"] ?: outerAttrs["from"] ?: return null
        val to = stanzaAttrs["to"] ?: outerAttrs["to"]
        val fromBare = bare(from)
        val senderNick = from.substringAfter("/", "").takeIf { it.isNotBlank() }
        // MUC non-anonim: <x><item jid='pengirim@domain/res'/></x>
        val itemJid = Regex("<item\\b[^>]*\\bjid\\s*=\\s*['\"]([^'\"]+)['\"]")
            .find(stanzaInner)?.groupValues?.get(1)
        val senderJid = itemJid?.let { bare(it) }?.takeIf { it.isNotBlank() }

        val stanzaId = stanzaAttrs["id"] ?: outerAttrs["id"]
        val originId = Regex(
            "<origin-id\\b[^>]*\\bid\\s*=\\s*['\"]([^'\"]+)['\"]")
            .find(stanzaInner)?.groupValues?.get(1)
            ?: Regex("<stanza-id\\b[^>]*\\bid\\s*=\\s*['\"]([^'\"]+)['\"]")
                .find(stanzaInner)?.groupValues?.get(1)

        val fromMe = when {
            isCarbonSent -> true
            // Carbon diterima: arah dari pengirim stanza dalam.
            isCarbonReceived -> fromBare == me && me.isNotBlank()
            groupChat -> (ownNick != null && senderNick == ownNick) ||
                (senderJid != null && senderJid == me && me.isNotBlank())
            else -> me.isNotBlank() && fromBare == me
        }

        val conversationJid = when {
            groupChat -> fromBare
            fromMe -> bare(to).ifBlank { fromBare }
            else -> fromBare
        }
        if (conversationJid.isBlank()) return null
        val attachmentUrl = attachmentUrlEarly
        val attachmentName = attachmentNameEarly
        val sentAtMillis = Regex(
            "<delay\\b[^>]*\\bstamp\\s*=\\s*['\"]([^'\"]+)['\"]")
            .find(stanzaInner)?.groupValues?.get(1)
            ?.let { parseStamp(it) }
        return Parsed(
            conversationJid = conversationJid,
            body = body,
            groupChat = groupChat,
            senderNick = if (groupChat) senderNick else null,
            senderJid = senderJid,
            stanzaId = stanzaId,
            originId = originId,
            fromMe = fromMe,
            attachmentUrl = attachmentUrl,
            attachmentName = attachmentName,
            sentAtMillis = sentAtMillis
        )
    }
}
