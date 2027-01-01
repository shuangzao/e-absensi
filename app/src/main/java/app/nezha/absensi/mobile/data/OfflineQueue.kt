package app.nezha.absensi.mobile.data
import android.content.Context
import com.google.gson.JsonArray
import com.google.gson.JsonObject
import com.google.gson.JsonParser
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.File
import javax.inject.Inject
import javax.inject.Singleton

/** Hasil sinkronisasi antrean offline untuk ditampilkan ke pengguna. */
data class SyncSummary(
    val accepted: Int = 0, val duplicates: Int = 0,
    val rejected: List<String> = emptyList()
) {
    val changed: Boolean get() = accepted + duplicates + rejected.size > 0
    fun message(): String? {
        if (!changed) return null
        val parts = mutableListOf<String>()
        if (accepted > 0) parts += "$accepted absen offline terkirim"
        if (duplicates > 0) parts += "$duplicates sudah tercatat di server"
        if (rejected.isNotEmpty()) parts += "${rejected.size} ditolak server"
        return parts.joinToString(" · ")
    }
}

/** Dilempar saat event absen tersimpan ke antrean karena jaringan gagal,
 *  supaya UI menampilkan pesan jujur (bukan "tercatat di server"). */
class OfflineQueuedException(message: String) : Exception(message)

/**
 * Antrean event absen offline (check-in/out/break) di file JSON.
 * Tiap event: client_event_id (UUID), type, recorded_at (ISO), payload
 * absen persis seperti body online, state pending/rejected.
 * Yang ditolak server tetap disimpan dengan alasannya sampai dihapus
 * pengguna, supaya tidak hilang diam-diam.
 */
@Singleton class OfflineQueue @Inject constructor(
    @ApplicationContext context: Context
) {
    private val file = File(context.filesDir, "offline_queue.json")
    private val lock = Any()
    // Audit v0.2.8: cache memori write-through. Sebelumnya tiap
    // pendingCount()/rejectedCount() membaca+parse file (payload
    // bisa berisi selfie base64) di main thread tiap refresh.
    private var memory: MutableList<JsonObject>? = null

    fun add(event: JsonObject) = synchronized(lock) {
        val all = readLocked()
        all.add(event)
        writeLocked(all)
    }
    fun all(): List<JsonObject> = synchronized(lock) { readLocked() }
    fun pending(): List<JsonObject> = all().filter { stateOf(it) == STATE_PENDING }
    fun rejected(): List<JsonObject> = all().filter { stateOf(it) == STATE_REJECTED }
    fun pendingCount(): Int = pending().size
    fun rejectedCount(): Int = rejected().size
    fun totalCount(): Int = all().size

    /** Hapus event berdasarkan client_event_id (diterima/duplikat). */
    fun remove(ids: Set<String>) = synchronized(lock) {
        if (ids.isEmpty()) return@synchronized
        writeLocked(readLocked().filterNot { idOf(it) in ids })
    }
    /** Tandai ditolak server beserta alasannya; tidak dikirim ulang. */
    fun markRejected(id: String, message: String?) = synchronized(lock) {
        val all = readLocked()
        all.firstOrNull { idOf(it) == id }?.apply {
            addProperty("state", STATE_REJECTED)
            addProperty("reject_message", message ?: "Ditolak server")
        }
        writeLocked(all)
    }
    fun clearRejected() = synchronized(lock) {
        writeLocked(readLocked().filterNot { stateOf(it) == STATE_REJECTED })
    }
    fun clear() = synchronized(lock) { writeLocked(emptyList()) }

    private fun readLocked(): MutableList<JsonObject> {
        memory?.let { return it.toMutableList() }
        if (!file.exists()) {
            memory = mutableListOf()
            return mutableListOf()
        }
        val loaded = runCatching {
            val parsed = JsonParser.parseString(file.readText())
            if (!parsed.isJsonArray) return@runCatching mutableListOf<JsonObject>()
            parsed.asJsonArray.mapNotNull {
                if (it.isJsonObject) it.asJsonObject else null
            }.toMutableList()
        }.getOrElse { mutableListOf() }
        memory = loaded
        return loaded.toMutableList()
    }
    private fun writeLocked(events: List<JsonObject>) {
        memory = events.toMutableList()
        runCatching {
            val array = JsonArray()
            events.forEach { array.add(it) }
            val tmp = File(file.parentFile, "offline_queue.json.tmp")
            tmp.writeText(array.toString())
            if (!tmp.renameTo(file)) {
                file.writeText(array.toString()); tmp.delete()
            }
        }
    }
    companion object {
        const val STATE_PENDING = "pending"
        const val STATE_REJECTED = "rejected"
        fun idOf(event: JsonObject): String =
            event.get("client_event_id")?.takeIf { it.isJsonPrimitive }?.asString ?: ""
        fun stateOf(event: JsonObject): String =
            event.get("state")?.takeIf { it.isJsonPrimitive }?.asString ?: STATE_PENDING
        fun typeLabel(type: String?): String = when (type) {
            "check_in", "check-in" -> "Absen masuk"
            "check_out", "check-out" -> "Absen pulang"
            "break_start", "break-start" -> "Mulai istirahat"
            "break_end", "break-end" -> "Selesai istirahat"
            else -> "Absen"
        }
    }
}
