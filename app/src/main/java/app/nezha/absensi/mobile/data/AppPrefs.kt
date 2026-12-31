package app.nezha.absensi.mobile.data
import android.content.Context
import androidx.appcompat.app.AppCompatDelegate
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.Dashboard
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

/** State ringan untuk pengingat, widget, dan indikator: jam shift +
 *  status absen hari ini dari dashboard terakhir, disimpan di prefs
 *  supaya receiver/widget bisa membaca tanpa jaringan. */
object AppPrefs {
    private const val NAME = "absensi_state"
    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(NAME, Context.MODE_PRIVATE)

    /** Mode tampilan: "light" (default), "dark", atau "system". */
    fun themeMode(context: Context): String =
        prefs(context).getString("theme_mode", "light") ?: "light"
    fun setThemeMode(context: Context, mode: String) {
        prefs(context).edit().putString("theme_mode", mode).apply()
        applyTheme(context)
    }
    fun applyTheme(context: Context) {
        AppCompatDelegate.setDefaultNightMode(when (themeMode(context)) {
            "dark" -> AppCompatDelegate.MODE_NIGHT_YES
            "system" -> AppCompatDelegate.MODE_NIGHT_FOLLOW_SYSTEM
            else -> AppCompatDelegate.MODE_NIGHT_NO
        })
    }
    fun themeLabel(context: Context): String = when (themeMode(context)) {
        "dark" -> "Gelap"; "system" -> "Mengikuti sistem"; else -> "Terang"
    }
    fun reminderEnabled(context: Context): Boolean =
        prefs(context).getBoolean("reminder_enabled", true)
    fun setReminderEnabled(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean("reminder_enabled", enabled).apply()
    }
    /** Menit sebelum jam shift pengingat berbunyi (slider profil, 5-60). */
    fun reminderLeadMinutes(context: Context): Int =
        prefs(context).getInt("reminder_lead_minutes", 15).coerceIn(5, 60)
    fun setReminderLeadMinutes(context: Context, minutes: Int) {
        prefs(context).edit()
            .putInt("reminder_lead_minutes", minutes.coerceIn(5, 60)).apply()
    }
    fun reminderForCheckIn(context: Context): Boolean =
        prefs(context).getBoolean("reminder_check_in", true)
    fun reminderForCheckOut(context: Context): Boolean =
        prefs(context).getBoolean("reminder_check_out", true)
    fun setReminderForCheckIn(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean("reminder_check_in", enabled).apply()
    }
    fun setReminderForCheckOut(context: Context, enabled: Boolean) {
        prefs(context).edit().putBoolean("reminder_check_out", enabled).apply()
    }
    fun notificationAsked(context: Context): Boolean =
        prefs(context).getBoolean("notif_asked", false)
    fun setNotificationAsked(context: Context) {
        prefs(context).edit().putBoolean("notif_asked", true).apply()
    }
    fun shiftStart(context: Context): String? = prefs(context).getString("shift_start", null)
    fun shiftEnd(context: Context): String? = prefs(context).getString("shift_end", null)
    fun shiftName(context: Context): String? = prefs(context).getString("shift_name", null)
    fun checkIn(context: Context): String? =
        if (statusDate(context) == today()) prefs(context).getString("check_in", null) else null
    fun checkOut(context: Context): String? =
        if (statusDate(context) == today()) prefs(context).getString("check_out", null) else null
    fun isHoliday(context: Context): Boolean =
        statusDate(context) == today() && prefs(context).getBoolean("is_holiday", false)
    fun holidayName(context: Context): String? =
        if (isHoliday(context)) prefs(context).getString("holiday_name", null) else null
    /** Status istirahat tersimpan untuk widget (bertahan ganti hari shift malam:
     *  istirahat mulai sebelum tengah malam tetap terbaca sesudahnya). */
    fun onBreak(context: Context): Boolean =
        prefs(context).getBoolean("on_break", false)
    fun breakStart(context: Context): String? =
        prefs(context).getString("break_start", null)
    fun approvalStatus(context: Context): String? =
        if (statusDate(context) == today())
            prefs(context).getString("approval_status", null) else null
    private fun statusDate(context: Context): String? =
        prefs(context).getString("status_date", null)
    fun today(): String =
        SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Calendar.getInstance().time)

    /** Simpan shift + status hari ini dari dashboard segar. */
    fun updateFromDashboard(context: Context, dash: Dashboard) {
        val edit = prefs(context).edit()
        dash.shift?.let { shift ->
            edit.putString("shift_name", shift.name)
            shift.startTime?.let { edit.putString("shift_start", Format.timeOf(it)) }
            shift.endTime?.let { edit.putString("shift_end", Format.timeOf(it)) }
        }
        edit.putString("status_date", today())
        edit.putString("check_in", dash.today?.checkIn)
        edit.putString("check_out", dash.today?.checkOut)
        edit.putBoolean("is_holiday", dash.isHoliday)
        edit.putString("holiday_name", dash.holidayName)
        edit.putBoolean("on_break", dash.today?.isOnBreak == true)
        edit.putString("break_start",
            if (dash.today?.isOnBreak == true) dash.today?.breakStart else null)
        edit.putString("approval_status", dash.today?.approvalStatus)
        edit.apply()
    }
    /** Teks status untuk widget. */
    fun statusText(context: Context): String = when {
        onBreak(context) -> "Sedang istirahat" +
            (breakStart(context)?.let { " sejak ${Format.timeOf(it)}" } ?: "")
        isHoliday(context) -> "Libur" + (holidayName(context)?.let { " · $it" } ?: "")
        !checkOut(context).isNullOrBlank() -> "Selesai · pulang ${Format.timeOf(checkOut(context))}"
        !checkIn(context).isNullOrBlank() -> "Sudah masuk ${Format.timeOf(checkIn(context))}"
        else -> "Belum absen hari ini"
    } +
        // Validasi luar jam belum final harus terlihat juga di widget.
        (Format.approvalBadge(approvalStatus(context))
            ?.let { "\n$it (belum final)" } ?: "")
    fun shiftText(context: Context): String {
        val start = shiftStart(context); val end = shiftEnd(context)
        val name = shiftName(context)
        return when {
            start != null && end != null ->
                listOfNotNull(name, "$start – $end").joinToString(" · ")
            name != null -> name
            else -> "Shift belum diketahui"
        }
    }
}
