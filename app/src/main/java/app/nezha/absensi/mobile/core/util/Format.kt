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
    fun parseDate(value: String?): Calendar? =
        epochMillis(value)?.let { ms ->
            Calendar.getInstance().apply { timeInMillis = ms }
        }
    fun duration(minutes: Long?): String {
        if (minutes == null || minutes < 0) return "–"
        val h = minutes / 60; val m = minutes % 60
        return if (h > 0) "${h}j ${m}m" else "${m}m"
    }
    fun distance(meters: Float): String =
        if (meters < 1000) "${meters.toInt()} m" else String.format(idLocale, "%.1f km", meters / 1000f)
    /**
     * Timestamp server -> epoch millis, toleran terhadap format nyata:
     * ISO ber-offset (dengan/tanpa titik dua, "Z", fraksi detik),
     * "yyyy-MM-dd HH:mm:ss", tanggal saja, epoch detik/millis sebagai
     * teks, dan jam polos "HH:mm" (dianggap hari ini).
     * Null bila benar-benar tak terbaca.
     */
    fun epochMillis(value: String?): Long? {
        if (value.isNullOrBlank()) return null
        val v = value.trim()
        // Epoch numerik (detik 10 digit / millis 13 digit).
        if (v.all { it.isDigit() } && v.length in 10..13) {
            val n = v.toLongOrNull() ?: return null
            return if (v.length <= 10) n * 1000 else n
        }
        // Normalisasi: "2026-12-30T23:50:00.123456+07:00" / "+0700" / "Z".
        var norm = v.replace(' ', 'T')
        val frac = Regex("""(\.\d{1,9})""").find(norm)
        if (frac != null) {
            val digits = frac.groupValues[1].drop(1).padEnd(3, '0').take(3)
            norm = norm.replaceRange(frac.range, ".$digits")
        }
        if (norm.endsWith("Z") || norm.endsWith("z"))
            norm = norm.dropLast(1) + "+00:00"
        Regex("""([+-]\d{2})(\d{2})$""").find(norm)?.let { m ->
            norm = norm.dropLast(5) + m.groupValues[1] + ":" + m.groupValues[2]
        }
        val patterns = listOf(
            "yyyy-MM-dd'T'HH:mm:ss.SSSXXX", "yyyy-MM-dd'T'HH:mm:ssXXX",
            "yyyy-MM-dd'T'HH:mmXXX", "yyyy-MM-dd'T'HH:mm:ss.SSS",
            "yyyy-MM-dd'T'HH:mm:ss", "yyyy-MM-dd'T'HH:mm",
            "yyyy-MM-dd")
        for (pattern in patterns) {
            runCatching {
                val fmt = SimpleDateFormat(pattern, Locale.US)
                fmt.isLenient = false
                fmt.parse(norm)?.time?.let { return it }
            }
        }
        // Jam polos "HH:mm[:ss]": gabungkan dengan tanggal hari ini.
        val m = Regex("^(\\d{1,2}):(\\d{2})(?::(\\d{2}))?$").find(v) ?: return null
        val hour = m.groupValues[1].toInt(); val minute = m.groupValues[2].toInt()
        if (hour > 23 || minute > 59) return null
        val cal = Calendar.getInstance()
        cal.set(Calendar.HOUR_OF_DAY, hour)
        cal.set(Calendar.MINUTE, minute)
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
    /**
     * Menit antara dua timestamp server; null bila salah satu tak terbaca.
     * Lewat tengah malam ditangani: selesai "00:10" setelah mulai "23:50"
     * (jam polos / tanggal sama) dihitung 20 menit, bukan negatif/kosong.
     * Kandidat +24 jam hanya diterima bila durasinya masuk akal (<=16 jam)
     * supaya data rusak tetap null, bukan durasi raksasa.
     */
    fun minutesBetween(start: String?, end: String?): Long? {
        val a = epochMillis(start) ?: return null
        var b = epochMillis(end) ?: return null
        if (b < a) b += 24L * 60 * 60 * 1000
        val minutes = (b - a) / 60000
        return if (minutes in 0..(16 * 60)) minutes else null
    }
    /**
     * Durasi istirahat yang selalu punya teks jujur: menit server,
     * else hitung dari mulai-selesai, else penjelasan (bukan kosong/–).
     */
    fun breakDurationText(serverMinutes: Long?, start: String?, end: String?): String {
        val minutes = serverMinutes?.takeIf { it >= 0 }
            ?: minutesBetween(start, end)
        return when {
            minutes != null -> duration(minutes)
            start.isNullOrBlank() -> "Belum istirahat"
            end.isNullOrBlank() -> "Sedang istirahat"
            else -> "Durasi tidak terbaca dari server"
        }
    }
    /** Label badge validasi absen luar jam; null = tidak perlu badge. */
    fun approvalBadge(status: String?): String? = when (status?.lowercase()) {
        "pending", "menunggu", "waiting" -> "Menunggu persetujuan atasan"
        "approved", "disetujui", "approve" -> "Disetujui atasan"
        "rejected", "ditolak", "reject" -> "Ditolak atasan"
        else -> null
    }
    /** Badge pendek untuk daftar sempit. */
    fun approvalBadgeShort(status: String?): String? = when (status?.lowercase()) {
        "pending", "menunggu", "waiting" -> "Menunggu atasan"
        "approved", "disetujui", "approve" -> "Disetujui atasan"
        "rejected", "ditolak", "reject" -> "Ditolak atasan"
        else -> null
    }
    /** Teks eksplisit: absen luar jam belum final sebelum atasan memutuskan. */
    fun approvalExplain(status: String?, outsideReason: String? = null): String? {
        val base = when (status?.lowercase()) {
            "pending", "menunggu", "waiting" ->
                "Absen di luar jam ini MENUNGGU PERSETUJUAN ATASAN dan " +
                    "BELUM FINAL. Status kehadiran baru sah setelah atasan menyetujui."
            "approved", "disetujui", "approve" ->
                "Absen di luar jam sudah disetujui atasan dan tercatat final."
            "rejected", "ditolak", "reject" ->
                "Absen di luar jam DITOLAK atasan, jadi tidak tercatat sebagai " +
                    "kehadiran final. Hubungi atasanmu bila ada kekeliruan."
            else -> null
        } ?: return null
        return if (outsideReason.isNullOrBlank()) base
            else "$base Alasan yang kamu kirim: $outsideReason"
    }
    fun initial(name: String?): String =
        name?.trim()?.firstOrNull()?.uppercaseChar()?.toString() ?: "E"
    fun statusLabel(status: String?): String = when (status?.lowercase()) {
        "present", "hadir", "on_time", "tepat_waktu" -> "Hadir"
        "late", "telat", "terlambat" -> "Telat"
        "absent", "alpha", "tidak_hadir" -> "Alpha"
        "leave", "izin", "cuti", "sick", "sakit" -> "Izin"
        "approved", "disetujui", "approve" -> "Disetujui"
        "pending_target" -> "Menunggu rekan"
        "pending_approval" -> "Menunggu atasan/admin"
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
