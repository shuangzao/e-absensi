package app.nezha.absensi.mobile.core.util
import java.util.Calendar

/**
 * Penentu absen di luar jam shift (wajib alasan + validasi atasan).
 * Shift malam ditangani penuh: jam pulang <= jam masuk berarti pulang
 * keesokan hari (mis. 22:00-06:00), jadi absen masuk 21:30, kerja
 * lewat tengah malam, dan pulang 06:30 semuanya di dalam jam.
 *
 * Jendela normal: masuk boleh maks 2 jam lebih awal sampai jam pulang;
 * pulang maks 1 jam sebelum jam pulang sampai 3 jam lembur sesudahnya.
 * Di luar itu = luar jam. Hari libur selalu luar jam.
 */
object OutsideHours {
    fun minutesOf(time: String?): Int? {
        val match = Regex("(\\d{1,2}):(\\d{2})").find(time.orEmpty()) ?: return null
        val h = match.groupValues[1].toInt(); val m = match.groupValues[2].toInt()
        if (h > 23 || m > 59) return null
        return h * 60 + m
    }
    fun isNightShift(startTime: String?, endTime: String?): Boolean {
        val start = minutesOf(startTime) ?: return false
        val end = minutesOf(endTime) ?: return false
        return end <= start
    }
    fun reasonRequired(
        checkIn: Boolean, startTime: String?, endTime: String?,
        isHoliday: Boolean, now: Calendar = Calendar.getInstance()
    ): Boolean {
        if (isHoliday) return true
        val start = minutesOf(startTime) ?: return false
        val rawEnd = minutesOf(endTime) ?: return false
        // Timeline ternormalisasi: pulang shift malam = besok (+1440).
        val end = if (rawEnd <= start) rawEnd + 1440 else rawEnd
        val window = if (checkIn) (start - 120)..end else (end - 60)..(end + 180)
        val current = now.get(Calendar.HOUR_OF_DAY) * 60 + now.get(Calendar.MINUTE)
        // Jam dinding yang sama bisa berarti hari ini atau besok pada
        // timeline shift malam; cukup satu kandidat masuk jendela.
        val inside = listOf(current - 1440, current, current + 1440)
            .any { it in window }
        return !inside
    }
}
