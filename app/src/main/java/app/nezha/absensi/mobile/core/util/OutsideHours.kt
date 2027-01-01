package app.nezha.absensi.mobile.core.util
import java.util.Calendar

/**
 * Klasifikasi absen terhadap jam shift, selaras backend
 * (attendance_policy): masuk lebih awal >60 menit atau sesudah jam
 * pulang +30 menit, dan masuk pada hari libur = luar jam (wajib
 * alasan + persetujuan atasan). Pulang sebelum jam selesai BUKAN
 * luar jam: itu pulang awal, konfirmasi normal tanpa persetujuan.
 * Pulang lewat jam selesai +30 menit = luar jam (lembur).
 * Shift malam: jam pulang <= jam masuk berarti pulang keesokan hari.
 */
object OutsideHours {
    enum class Kind { NORMAL, EARLY_LEAVE, OUTSIDE }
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
    fun classify(
        checkIn: Boolean, startTime: String?, endTime: String?,
        isHoliday: Boolean, now: Calendar = Calendar.getInstance()
    ): Kind {
        val start = minutesOf(startTime) ?: return Kind.NORMAL
        val rawEnd = minutesOf(endTime) ?: return Kind.NORMAL
        val end = if (rawEnd <= start) rawEnd + 1440 else rawEnd
        val current = now.get(Calendar.HOUR_OF_DAY) * 60 +
            now.get(Calendar.MINUTE)
        // Kandidat timeline: jam dinding yang sama bisa hari ini/besok
        // pada shift malam; pilih kandidat terdekat ke jendela shift.
        val candidates = listOf(current - 1440, current, current + 1440)
        val t = candidates.minByOrNull {
            when { it < start -> start - it; it > end -> it - end; else -> 0 }
        } ?: current
        return if (checkIn) {
            when {
                isHoliday -> Kind.OUTSIDE
                t < start - 60 -> Kind.OUTSIDE
                t > end + 30 -> Kind.OUTSIDE
                else -> Kind.NORMAL
            }
        } else {
            when {
                t > end + 30 -> Kind.OUTSIDE
                t < end - 30 -> Kind.EARLY_LEAVE
                else -> Kind.NORMAL
            }
        }
    }
    fun reasonRequired(
        checkIn: Boolean, startTime: String?, endTime: String?,
        isHoliday: Boolean, now: Calendar = Calendar.getInstance()
    ): Boolean = classify(checkIn, startTime, endTime, isHoliday, now) ==
        Kind.OUTSIDE
}
