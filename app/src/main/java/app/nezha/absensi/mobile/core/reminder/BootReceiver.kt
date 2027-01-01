package app.nezha.absensi.mobile.core.reminder
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.nezha.absensi.mobile.widget.AbsensiWidgetProvider

/** Setelah HP menyala / aplikasi diperbarui: jadwalkan ulang pengingat
 *  dan segarkan widget dari prefs terakhir. Baca prefs (disk) di
 *  background lewat goAsync, bukan main thread receiver (kelas ANR
 *  yang sama dengan Sentry ABSENSI-ANDROID-5). */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        val appContext = context.applicationContext
        Thread {
            try {
                runCatching { ReminderScheduler.schedule(appContext) }
                AbsensiWidgetProvider.refreshAll(appContext)
            } finally {
                pending.finish()
            }
        }.start()
    }
}
