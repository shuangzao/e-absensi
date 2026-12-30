package app.nezha.absensi.mobile.core.reminder
import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.data.AppPrefs
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.NotificationIcons

/** Menampilkan notifikasi pengingat absen, lalu menjadwalkan besok. */
class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val kind = intent.getStringExtra(ReminderScheduler.EXTRA_KIND)
            ?: ReminderScheduler.KIND_IN
        // Jadwalkan hari berikutnya apa pun yang terjadi di bawah.
        ReminderScheduler.schedule(context)
        if (!AppPrefs.reminderEnabled(context)) return
        if (AppPrefs.isHoliday(context)) return
        val (title, body) = when (kind) {
            ReminderScheduler.KIND_OUT -> {
                if (!AppPrefs.checkOut(context).isNullOrBlank()) return
                if (AppPrefs.checkIn(context).isNullOrBlank()) return
                "Sebentar lagi jam pulang" to
                    "Shift ${AppPrefs.shiftText(context)}. Jangan lupa absen pulang ya."
            }
            else -> {
                if (!AppPrefs.checkIn(context).isNullOrBlank()) return
                "Sebentar lagi jam masuk" to
                    "Shift ${AppPrefs.shiftText(context)}. Siapkan absen masukmu."
            }
        }
        notify(context, kind, title, body)
    }
    private fun notify(context: Context, kind: String, title: String, body: String) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(
                context, Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED) return
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE)
            as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            manager.createNotificationChannel(NotificationChannel(
                CHANNEL_ID, "Pengingat Absen", NotificationManager.IMPORTANCE_HIGH)
                .apply { description = "Pengingat sebelum jam masuk dan pulang" })
        }
        val open = PendingIntent.getActivity(
            context, 7200,
            Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
                putExtra(MainActivity.EXTRA_WIDGET_ACTION,
                    MainActivity.ACTION_ATTENDANCE)
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(NotificationIcons.system(
                if (kind == ReminderScheduler.KIND_OUT) "reminder_out"
                else "reminder_in"))
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setContentIntent(open)
            .build()
        runCatching {
            NotificationManagerCompat.from(context).notify(
                if (kind == ReminderScheduler.KIND_OUT) 7202 else 7201, notification)
        }
    }
    companion object { const val CHANNEL_ID = "pengingat_absen" }
}
