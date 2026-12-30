package app.nezha.absensi.mobile.core.util
import java.text.NumberFormat
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

/** Format tanggal/jam/rupiah Bahasa Indonesia untuk seluruh layar. */
object Format {
    private val idLocale = Locale("id", "ID")
    fun rupiah(value: Double?): String {
        if (value == null) return "–"
        val nf = NumberFormat.getCurrencyInstance(idLocale)
        nf.maximumFractionDigits = 0
        return nf.format(value).replace("Rp", "Rp ").trim()
    }
    fun number(value: Double?): String {
        if (value == null) return "–"
        return if (value % 1.0 == 0.0) value.toLong().toString()
        else String.format(idLocale, "%.1f", value)
    }
    fun todayLong(): String =
        SimpleDateFormat("EEEE, d MMMM yyyy", idLocale).format(Calendar.getInstance().time)
    fun clockNow(): String =
        SimpleDateFormat("HH:mm:ss", idLocale).format(Calendar.getInstance().time)
    fun timeNow(): String =
        SimpleDateFormat("HH:mm", idLocale).format(Calendar.getInstance().time)
    fun isoNow(): String =
        SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ssXXX", Locale.US).format(Calendar.getInstance().time)
    fun dateIso(cal: Calendar): String =
        SimpleDateFormat("yyyy-MM-dd", Locale.US).format(cal.time)
    fun dateLong(iso: String?): String {
        val cal = parseDate(iso) ?: return iso ?: "–"
        return SimpleDateFormat("EEEE, d MMM yyyy", idLocale).format(cal.time)
    }
    fun dateShort(iso: String?): String {
        val cal = parseDate(iso) ?: return iso ?: "–"
        return SimpleDateFormat("d MMM yyyy", idLocale).format(cal.time)
    }
    /** "2026-12-30 07:58:11" / ISO -> "07:58"; nilai jam polos diteruskan. */
    fun timeOf(value: String?): String {
        if (value.isNullOrBlank()) return "––:––"
        val m = Regex("(\\d{2}):(\\d{2})").find(value) ?: return value
        return m.value
    }
    fun parseDate(value: String?): Calendar? {
        if (value.isNullOrBlank()) return null
        val patterns = listOf("yyyy-MM-dd'T'HH:mm:ss", "yyyy-MM-dd HH:mm:ss", "yyyy-MM-dd")
        for (p in patterns) {
            runCatching {
                val cal = Calendar.getInstance()
                cal.time = SimpleDateFormat(p, Locale.US).parse(value.take(19))!!
                return cal
            }
        }
        return null
    }
    fun duration(minutes: Long?): String {
        if (minutes == null || minutes < 0) return "–"
        val h = minutes / 60; val m = minutes % 60
        return if (h > 0) "${h}j ${m}m" else "${m}m"
    }
    fun distance(meters: Float): String =
        if (meters < 1000) "${meters.toInt()} m" else String.format(idLocale, "%.1f km", meters / 1000f)
    /** Timestamp server -> epoch millis (ISO ber-offset, "yyyy-MM-dd HH:mm:ss",
     *  atau jam polos "HH:mm" dianggap hari ini). Null bila tak terbaca. */
    fun epochMillis(value: String?): Long? {
        if (value.isNullOrBlank()) return null
        val v = value.trim()
        if (v.endsWith("Z")) {
            runCatching {
                val fmt = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US)
                fmt.timeZone = java.util.TimeZone.getTimeZone("UTC")
                fmt.isLenient = false
                return fmt.parse(v)?.time
            }
        }
        val patterns = listOf(
            "yyyy-MM-dd'T'HH:mm:ssXXX", "yyyy-MM-dd'T'HH:mm:ss.SSSXXX",
            "yyyy-MM-dd HH:mm:ss", "yyyy-MM-dd'T'HH:mm:ss", "yyyy-MM-dd HH:mm")
        for (pattern in patterns) {
            runCatching {
                val fmt = SimpleDateFormat(pattern, Locale.US)
                fmt.isLenient = false
                return fmt.parse(v)?.time
            }
        }
        // Jam polos: gabungkan dengan tanggal hari ini.
        val m = Regex("^(\\d{2}):(\\d{2})(?::(\\d{2}))?$").find(v) ?: return null
        val cal = Calendar.getInstance()
        cal.set(Calendar.HOUR_OF_DAY, m.groupValues[1].toInt())
        cal.set(Calendar.MINUTE, m.groupValues[2].toInt())
        cal.set(Calendar.SECOND, m.groupValues[3].toIntOrNull() ?: 0)
        cal.set(Calendar.MILLISECOND, 0)
        return cal.timeInMillis
    }
    /** Durasi berjalan "MM:SS" / "H:MM:SS" untuk timer istirahat. */
    fun elapsedClock(fromMillis: Long, toMillis: Long = System.currentTimeMillis()): String {
        val totalSec = ((toMillis - fromMillis) / 1000).coerceAtLeast(0)
        val h = totalSec / 3600; val m = (totalSec % 3600) / 60; val sec = totalSec % 60
        return if (h > 0) String.format(Locale.US, "%d:%02d:%02d", h, m, sec)
        else String.format(Locale.US, "%02d:%02d", m, sec)
    }
    /** Menit antara dua timestamp server; null bila salah satu tak terbaca. */
    fun minutesBetween(start: String?, end: String?): Long? {
        val a = epochMillis(start) ?: return null
        val b = epochMillis(end) ?: return null
        if (b < a) return null
        return (b - a) / 60000
    }
    fun initial(name: String?): String =
        name?.trim()?.firstOrNull()?.uppercaseChar()?.toString() ?: "E"
    fun statusLabel(status: String?): String = when (status?.lowercase()) {
        "present", "hadir", "on_time", "tepat_waktu" -> "Hadir"
        "late", "telat", "terlambat" -> "Telat"
        "absent", "alpha", "tidak_hadir" -> "Alpha"
        "leave", "izin", "cuti", "sick", "sakit" -> "Izin"
        "approved", "disetujui", "approve" -> "Disetujui"
        "pending", "menunggu", "waiting" -> "Menunggu"
        "rejected", "ditolak", "reject" -> "Ditolak"
        "checked_in", "masuk" -> "Sudah masuk"
        "checked_out", "pulang", "completed", "selesai" -> "Selesai"
        "paid", "dibayar", "lunas" -> "Dibayar"
        "unpaid", "belum_dibayar" -> "Belum dibayar"
        null, "" -> "–"
        else -> status.replace('_', ' ').replaceFirstChar { it.uppercaseChar() }
    }
    fun leaveTypeLabel(type: String?): String = when (type?.lowercase()) {
        "sick", "sakit" -> "Sakit"
        "annual", "cuti", "annual_leave" -> "Cuti"
        "permission", "izin", "permit" -> "Izin"
        null, "" -> "Izin / Cuti"
        else -> type.replace('_', ' ').replaceFirstChar { it.uppercaseChar() }
    }
}
