package app.nezha.absensi.mobile.core.reminder
import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import app.nezha.absensi.mobile.data.AppPrefs
import java.util.Calendar

/** Pengingat absen harian: sejumlah menit (slider profil, default 15)
 *  sebelum jam masuk/pulang sesuai checkbox, dari jam shift di prefs.
 *  Alarm dijadwal ulang tiap dashboard segar, setelah alarm berbunyi,
 *  dan setelah HP menyala (BootReceiver). */
object ReminderScheduler {
    const val EXTRA_KIND = "kind"
    const val KIND_IN = "in"
    const val KIND_OUT = "out"
    private const val REQ_IN = 7101
    private const val REQ_OUT = 7102

    fun schedule(context: Context) {
        val app = context.applicationContext
        cancel(app)
        if (!AppPrefs.reminderEnabled(app)) return
        val lead = AppPrefs.reminderLeadMinutes(app)
        if (AppPrefs.reminderForCheckIn(app))
            scheduleOne(app, KIND_IN, REQ_IN, AppPrefs.shiftStart(app), lead)
        if (AppPrefs.reminderForCheckOut(app))
            scheduleOne(app, KIND_OUT, REQ_OUT, AppPrefs.shiftEnd(app), lead)
    }
    fun cancel(context: Context) {
        val app = context.applicationContext
        val alarms = app.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        alarms.cancel(pendingIntent(app, KIND_IN, REQ_IN))
        alarms.cancel(pendingIntent(app, KIND_OUT, REQ_OUT))
    }
    private fun pendingIntent(context: Context, kind: String, requestCode: Int): PendingIntent {
        val intent = Intent(context, ReminderReceiver::class.java)
            .putExtra(EXTRA_KIND, kind)
        return PendingIntent.getBroadcast(
            context, requestCode, intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }
    private fun scheduleOne(context: Context, kind: String, requestCode: Int,
                            shiftTime: String?, beforeMinutes: Int) {
        val trigger = nextTrigger(shiftTime, beforeMinutes) ?: return
        val alarms = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val intent = pendingIntent(context, kind, requestCode)
        // Alarm tepat bila izinnya ada; kalau tidak, alarm longgar tetap
        // berbunyi (mungkin bergeser beberapa menit) daripada tidak sama sekali.
        val exact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
            alarms.canScheduleExactAlarms()
        runCatching {
            if (exact) alarms.setExactAndAllowWhileIdle(
                AlarmManager.RTC_WAKEUP, trigger, intent)
            else alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, trigger, intent)
        }.onFailure {
            runCatching {
                alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, trigger, intent)
            }
        }
    }
    /** Waktu picu berikutnya untuk jam "HH:mm" dikurangi menit pengingat. */
    fun nextTrigger(shiftTime: String?, beforeMinutes: Int,
                    now: Calendar = Calendar.getInstance()): Long? {
        val match = Regex("^(\\d{1,2}):(\\d{2})").find(shiftTime?.trim().orEmpty())
            ?: return null
        val cal = now.clone() as Calendar
        cal.set(Calendar.HOUR_OF_DAY, match.groupValues[1].toInt())
        cal.set(Calendar.MINUTE, match.groupValues[2].toInt())
        cal.set(Calendar.SECOND, 0)
        cal.set(Calendar.MILLISECOND, 0)
        cal.add(Calendar.MINUTE, -beforeMinutes)
        if (cal.timeInMillis <= now.timeInMillis) cal.add(Calendar.DAY_OF_YEAR, 1)
        return cal.timeInMillis
    }
}
