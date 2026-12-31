package app.nezha.absensi.mobile.core.update
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.FileProvider
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.ui.common.NotificationIcons
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * Unduh update di background (foreground service): sheet boleh ditutup,
 * unduhan tetap jalan, notifikasi menampilkan progres, selesai ->
 * notifikasi yang diketuk langsung membuka installer.
 */
class UpdateDownloadService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var job: Job? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val code = intent?.getIntExtra(EXTRA_CODE, -1) ?: -1
        val name = intent?.getStringExtra(EXTRA_NAME).orEmpty()
        val url = intent?.getStringExtra(EXTRA_URL).orEmpty()
        if (code < 0 || url.isBlank()) { stopSelf(); return START_NOT_STICKY }
        if (job?.isActive == true) return START_STICKY
        ensureChannel(this)
        val initial = progressNotification(name, -1, 0, 0)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIF_ID, initial,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        } else startForeground(NOTIF_ID, initial)
        Updater.publishDownload(Updater.DownloadState(
            phase = Updater.Phase.DOWNLOADING,
            versionCode = code, versionName = name, percent = 0))
        job = scope.launch {
            runCatching {
                Updater.download(applicationContext, code, name, url) { percent, done, total ->
                    Updater.publishDownload(Updater.DownloadState(
                        phase = Updater.Phase.DOWNLOADING,
                        versionCode = code, versionName = name,
                        percent = percent, downloaded = done, total = total))
                    notify(progressNotification(name, percent, done, total))
                }
            }.onSuccess { file ->
                Updater.publishDownload(Updater.DownloadState(
                    phase = Updater.Phase.DONE,
                    versionCode = code, versionName = name, percent = 100,
                    downloaded = file.length(), total = file.length(),
                    filePath = file.absolutePath))
                notify(doneNotification(name, file))
                // Otomatis buka installer sistem begitu selesai unduh —
                // pengguna tinggal konfirmasi pasang di layar sistem.
                // Bila izin pasang belum ada / start diblokir latar
                // belakang, notifikasi selesai tetap jadi jalan masuk.
                Updater.install(applicationContext, file)
            }.onFailure { e ->
                Updater.publishDownload(Updater.DownloadState(
                    phase = Updater.Phase.FAILED,
                    versionCode = code, versionName = name,
                    message = e.message ?: "Periksa koneksi lalu coba lagi."))
                notify(failedNotification(name,
                    e.message ?: "Periksa koneksi lalu coba lagi."))
            }
            stopForeground(STOP_FOREGROUND_DETACH)
            stopSelf()
        }
        return START_STICKY
    }

    override fun onDestroy() {
        job?.cancel(); scope.cancel()
        super.onDestroy()
    }

    private fun notify(notification: Notification) {
        val manager = getSystemService(NotificationManager::class.java)
        runCatching { manager.notify(NOTIF_ID, notification) }
    }

    private fun progressNotification(
        name: String, percent: Int, done: Long, total: Long
    ): Notification {
        val text = when {
            percent >= 0 && total > 0 ->
                "Mengunduh E-ABSENSI $name · $percent% " +
                    "(${mb(done)} / ${mb(total)} MB)"
            done > 0 -> "Mengunduh E-ABSENSI $name · ${mb(done)} MB"
            else -> "Mengunduh E-ABSENSI $name…"
        }
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(NotificationIcons.system("update"))
            .setContentTitle("Mengunduh pembaruan")
            .setContentText(text)
            .setProgress(100, percent.coerceIn(0, 100), percent < 0)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .build()
    }

    private fun doneNotification(name: String, file: File): Notification {
        // Ketuk notifikasi = langsung installer sistem.
        val uri = FileProvider.getUriForFile(
            this, packageName + ".fileprovider", file)
        val install = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or
                Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        val pending = PendingIntent.getActivity(
            this, 7301, install,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(NotificationIcons.system("update"))
            .setContentTitle("Pembaruan siap dipasang")
            .setContentText("E-ABSENSI $name selesai diunduh 100%. Installer dibuka otomatis; ketuk bila belum muncul.")
            .setStyle(NotificationCompat.BigTextStyle().bigText(
                "E-ABSENSI $name selesai diunduh 100% dan installer " +
                    "dibuka otomatis. Bila layar pasang belum muncul, " +
                    "ketuk notifikasi ini untuk memasang."))
            .setContentIntent(pending)
            .setAutoCancel(true)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .build()
    }

    private fun failedNotification(name: String, message: String): Notification =
        NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_shield_alert)
            .setContentTitle("Unduhan pembaruan gagal")
            .setContentText("E-ABSENSI $name: $message")
            .setStyle(NotificationCompat.BigTextStyle()
                .bigText("E-ABSENSI $name gagal diunduh. $message " +
                    "Buka aplikasi lalu cek pembaruan lagi."))
            .setAutoCancel(true)
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .build()

    private fun mb(bytes: Long): String =
        String.format(java.util.Locale("id", "ID"), "%.1f", bytes / 1_000_000.0)

    companion object {
        const val CHANNEL_ID = "unduhan_update"
        const val NOTIF_ID = 7300
        private const val EXTRA_CODE = "code"
        private const val EXTRA_NAME = "name"
        private const val EXTRA_URL = "url"

        fun start(context: Context, code: Int, name: String, url: String) {
            ensureChannel(context)
            val intent = Intent(context, UpdateDownloadService::class.java).apply {
                putExtra(EXTRA_CODE, code)
                putExtra(EXTRA_NAME, name)
                putExtra(EXTRA_URL, url)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O)
                context.startForegroundService(intent)
            else context.startService(intent)
        }

        fun ensureChannel(context: Context) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
            val manager = context.getSystemService(NotificationManager::class.java)
            manager.createNotificationChannel(NotificationChannel(
                CHANNEL_ID, "Unduhan Pembaruan",
                NotificationManager.IMPORTANCE_LOW).apply {
                description = "Progres unduhan pembaruan E-ABSENSI"
            })
        }
    }
}
