package app.nezha.absensi.mobile.widget
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.data.AppPrefs
import app.nezha.absensi.mobile.ui.MainActivity

/**
 * Widget layar utama: status absen + istirahat tersimpan + jam shift,
 * tombol cepat kontekstual. Tombol Absen/Istirahat membuka aplikasi
 * ke aksi yang benar (alur GPS+selfie / slide istirahat), tidak pernah
 * absen diam-diam dari widget.
 */
class AbsensiWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        ids.forEach { id -> manager.updateAppWidget(id, views(context)) }
    }
    companion object {
        fun views(context: Context): RemoteViews {
            val views = RemoteViews(context.packageName, R.layout.widget_absensi)
            views.setTextViewText(R.id.widgetStatus, AppPrefs.statusText(context))
            views.setTextViewText(R.id.widgetShift, AppPrefs.shiftText(context))
            val checkedIn = !AppPrefs.checkIn(context).isNullOrBlank()
            val checkedOut = !AppPrefs.checkOut(context).isNullOrBlank()
            val onBreak = AppPrefs.onBreak(context)
            views.setTextViewText(R.id.widgetAttendanceButton, when {
                checkedOut -> "Sudah Absen"
                checkedIn -> "Absen Pulang"
                else -> "Absen Masuk"
            })
            views.setTextViewText(R.id.widgetBreakButton, when {
                onBreak -> "Selesai Istirahat"
                checkedIn && !checkedOut -> "Mulai Istirahat"
                else -> "Istirahat"
            })
            views.setOnClickPendingIntent(R.id.widgetRoot,
                openIntent(context, 7300, null))
            views.setOnClickPendingIntent(R.id.widgetAttendanceButton,
                openIntent(context, 7301, MainActivity.ACTION_ATTENDANCE))
            views.setOnClickPendingIntent(R.id.widgetBreakButton,
                openIntent(context, 7302, MainActivity.ACTION_BREAK))
            return views
        }
        private fun openIntent(
            context: Context, requestCode: Int, action: String?
        ): PendingIntent = PendingIntent.getActivity(
            context, requestCode,
            Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or
                    Intent.FLAG_ACTIVITY_CLEAR_TOP
                if (action != null)
                    putExtra(MainActivity.EXTRA_WIDGET_ACTION, action)
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        /** Segarkan semua widget terpasang (dipanggil setelah dashboard/boot). */
        fun refreshAll(context: Context) {
            runCatching {
                val manager = AppWidgetManager.getInstance(context)
                val ids = manager.getAppWidgetIds(
                    ComponentName(context, AbsensiWidgetProvider::class.java))
                ids.forEach { id -> manager.updateAppWidget(id, views(context)) }
            }
        }
    }
}
