package app.nezha.absensi.mobile.core.reminder
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.nezha.absensi.mobile.widget.AbsensiWidgetProvider

/** Setelah HP menyala / aplikasi diperbarui: jadwalkan ulang pengingat
 *  dan segarkan widget dari prefs terakhir. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        ReminderScheduler.schedule(context)
        AbsensiWidgetProvider.refreshAll(context)
    }
}
