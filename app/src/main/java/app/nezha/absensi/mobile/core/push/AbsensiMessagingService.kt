package app.nezha.absensi.mobile.core.push

import android.Manifest
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.NotificationIcons
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import dagger.hilt.EntryPoint
import dagger.hilt.InstallIn
import dagger.hilt.android.EntryPointAccessors
import dagger.hilt.components.SingletonComponent
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * Penerima push FCM. Backend mengirim data-message (title/body/type/
 * notification_id) supaya ikon, channel, dan tujuan klik konsisten
 * di foreground maupun background.
 */
class AbsensiMessagingService : FirebaseMessagingService() {

    @EntryPoint
    @InstallIn(SingletonComponent::class)
    interface PushEntryPoint { fun repository(): Repository }

    override fun onNewToken(token: String) {
        PushNotifications.saveToken(this, token)
        // Daftarkan ke backend bila sudah login; bila belum, token
        // tersimpan dan didaftarkan MainActivity setelah masuk.
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            runCatching {
                EntryPointAccessors.fromApplication(
                    applicationContext, PushEntryPoint::class.java
                ).repository().registerPushToken(token)
            }
        }
    }

    override fun onMessageReceived(message: RemoteMessage) {
        val data = message.data
        val title = data["title"] ?: message.notification?.title ?: "E-Absensi"
        val body = data["body"] ?: message.notification?.body ?: ""
        val type = data["type"] ?: "system"
        val notificationId = data["notification_id"]?.toLongOrNull()
        show(title, app.nezha.absensi.mobile.core.util.Format
            .humanizeMinutesInText(body), type, notificationId,
            data["target_type"], data["target_id"]?.toLongOrNull())
    }

    private fun show(title: String, body: String, type: String, id: Long?,
                     targetType: String? = null, targetId: Long? = null) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(
                this, Manifest.permission.POST_NOTIFICATIONS
            ) != PackageManager.PERMISSION_GRANTED
        ) return
        PushNotifications.createChannel(this)
        val open = PendingIntent.getActivity(
            this,
            (id ?: title.hashCode().toLong()).toInt(),
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or
                    Intent.FLAG_ACTIVITY_CLEAR_TOP or
                    Intent.FLAG_ACTIVITY_SINGLE_TOP
                putExtra(PushNotifications.EXTRA_PUSH_TYPE, type)
                putExtra(PushNotifications.EXTRA_PUSH_TITLE, title)
                putExtra(PushNotifications.EXTRA_PUSH_BODY, body)
                targetType?.let { putExtra(PushNotifications.EXTRA_TARGET_TYPE, it) }
                targetId?.let { putExtra(PushNotifications.EXTRA_TARGET_ID, it) }
                id?.let { putExtra(PushNotifications.EXTRA_NOTIFICATION_ID, it) }
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val notification = NotificationCompat.Builder(this, PushNotifications.CHANNEL_ID)
            .setSmallIcon(NotificationIcons.system(type))
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
            .setAutoCancel(true)
            .setContentIntent(open)
            .build()
        runCatching {
            NotificationManagerCompat.from(this).notify(
                ((id ?: System.currentTimeMillis()) % 1_000_000).toInt() + 9000,
                notification
            )
        }
    }
}
