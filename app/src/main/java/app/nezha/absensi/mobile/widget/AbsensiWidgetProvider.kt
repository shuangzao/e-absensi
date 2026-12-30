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

/** Widget layar utama: status absen hari ini + jam shift dari prefs
 *  yang diperbarui dashboard. Ketuk membuka aplikasi. */
class AbsensiWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        ids.forEach { id -> manager.updateAppWidget(id, views(context)) }
    }
    companion object {
        fun views(context: Context): RemoteViews {
            val views = RemoteViews(context.packageName, R.layout.widget_absensi)
            views.setTextViewText(R.id.widgetStatus, AppPrefs.statusText(context))
            views.setTextViewText(R.id.widgetShift, AppPrefs.shiftText(context))
            val open = PendingIntent.getActivity(
                context, 7300,
                Intent(context, MainActivity::class.java).apply {
                    flags = Intent.FLAG_ACTIVITY_NEW_TASK or
                        Intent.FLAG_ACTIVITY_CLEAR_TOP
                },
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            views.setOnClickPendingIntent(R.id.widgetRoot, open)
            return views
        }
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
