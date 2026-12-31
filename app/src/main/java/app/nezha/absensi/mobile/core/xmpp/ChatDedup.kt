package app.nezha.absensi.mobile.core.xmpp

/**
 * Dedup pesan chat (murni, bisa diunit-test) untuk echo sendiri
 * yang kembali lewat pantulan MUC, carbon copy (XEP-0280), dan
 * arsip MAM (XEP-0313).
 *
 * Aturan:
 * 1. Id stanza/origin yang sudah tampil tidak tampil lagi,
 *    dari jalur mana pun (langsung, carbon, MAM, pantulan).
 * 2. Echo sendiri (fromMe) yang id-nya BELUM tampil adalah
 *    pesan dari perangkat lain: tampil sekali sebagai pesan
 *    sendiri, bukan dibuang.
 * 3. Cadangan terakhir bila server membuang id/nick: pantulan
 *    grup berbody+lampiran sama persis dengan pesan sendiri
 *    <30 detik terakhir dianggap echo SEKALI saja (konsumsi),
 *    sehingga pesan identik berikutnya dari rekan tetap tampil.
 *    Nama pengirim yang sama TIDAK pernah jadi alasan buang.
 */
class ChatDedup(
    private val maxSeenIds: Int = 500,
    private val echoWindowMs: Long = 30_000
) {
    private val seenIds = ArrayDeque<String>()
    private val seenIdSet = mutableSetOf<String>()

    private data class OwnRecent(
        val conversationJid: String,
        val body: String,
        val attachmentUrl: String?,
        val atMillis: Long
    )
    private val recentOwn = mutableListOf<OwnRecent>()

    /** Catat pesan yang baru ditampilkan (kirim lokal / diterima). */
    fun recordShown(stanzaId: String?, originId: String?,
                    conversationJid: String, body: String,
                    attachmentUrl: String?, fromMe: Boolean,
                    nowMillis: Long) {
        listOfNotNull(originId, stanzaId)
            .filter { it.isNotBlank() }
            .forEach { rememberId(it) }
        if (fromMe) {
            recentOwn += OwnRecent(
                conversationJid.lowercase(), body, attachmentUrl, nowMillis)
            pruneOwn(nowMillis)
        }
    }

    /**
     * True bila pesan masuk ini duplikat/echo yang sudah tampil.
     * [fromMe] dari parser stanza (carbon sent, pantulan MUC
     * nick sendiri, MAM pesan sendiri, self).
     */
    fun isDuplicate(stanzaId: String?, originId: String?,
                    conversationJid: String, body: String,
                    attachmentUrl: String?, groupChat: Boolean,
                    fromMe: Boolean, nowMillis: Long): Boolean {
        val ids = listOfNotNull(originId, stanzaId)
            .filter { it.isNotBlank() }
        if (ids.any { it in seenIdSet }) return true
        if (groupChat && !fromMe) {
            pruneOwn(nowMillis)
            val match = recentOwn.firstOrNull {
                it.conversationJid == conversationJid.lowercase() &&
                    it.body == body &&
                    it.attachmentUrl == attachmentUrl &&
                    body.trim().length >= 4 &&
                    nowMillis - it.atMillis in 0..echoWindowMs
            }
            if (match != null) {
                // Konsumsi sekali: echo berikutnya yang identik
                // dari rekan tidak ikut terbuang.
                recentOwn.remove(match)
                ids.forEach { rememberId(it) }
                return true
            }
        }
        return false
    }

    private fun rememberId(id: String) {
        if (!seenIdSet.add(id)) return
        seenIds.addLast(id)
        while (seenIds.size > maxSeenIds) {
            seenIdSet.remove(seenIds.removeFirst())
        }
    }

    private fun pruneOwn(nowMillis: Long) {
        recentOwn.removeAll { nowMillis - it.atMillis > echoWindowMs }
        while (recentOwn.size > 50) recentOwn.removeAt(0)
    }
}
