package app.nezha.absensi.mobile.core.push

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.os.Build
import app.nezha.absensi.mobile.BuildConfig
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.messaging.FirebaseMessaging

/**
 * Firebase Cloud Messaging.
 *
 * Konfigurasi Firebase TIDAK ditanam sebagai google-services.json di
 * repo: nilai-nilainya datang dari secret CI (FIREBASE_API_KEY,
 * FIREBASE_APP_ID, FIREBASE_PROJECT_ID, FIREBASE_SENDER_ID) dan
 * tertanam sebagai BuildConfig. Bila kosong (build lokal / Firebase
 * belum dibuat), push mati dengan jujur: aplikasi tetap jalan penuh,
 * notifikasi in-app tetap ada, tidak ada crash.
 */
object PushNotifications {
    const val CHANNEL_ID = "absensi_push"
    const val EXTRA_PUSH_TYPE = "push_type"
    const val EXTRA_NOTIFICATION_ID = "notification_id"
    private const val PREFS = "push"
    private const val KEY_TOKEN = "fcm_token"

    fun configured(): Boolean =
        BuildConfig.FIREBASE_API_KEY.isNotBlank() &&
            BuildConfig.FIREBASE_APP_ID.isNotBlank() &&
            BuildConfig.FIREBASE_PROJECT_ID.isNotBlank() &&
            BuildConfig.FIREBASE_SENDER_ID.isNotBlank()

    /** Inisialisasi FirebaseApp manual + channel. Aman dipanggil ulang. */
    fun init(context: Context): Boolean {
        createChannel(context)
        if (!configured()) return false
        val app = context.applicationContext
        if (FirebaseApp.getApps(app).isEmpty()) {
            runCatching {
                FirebaseApp.initializeApp(
                    app,
                    FirebaseOptions.Builder()
                        .setApiKey(BuildConfig.FIREBASE_API_KEY)
                        .setApplicationId(BuildConfig.FIREBASE_APP_ID)
                        .setProjectId(BuildConfig.FIREBASE_PROJECT_ID)
                        .setGcmSenderId(BuildConfig.FIREBASE_SENDER_ID)
                        .build()
                )
            }.onFailure { return false }
        }
        return true
    }

    fun createChannel(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE)
            as NotificationManager
        if (manager.getNotificationChannel(CHANNEL_ID) == null) {
            manager.createNotificationChannel(
                NotificationChannel(
                    CHANNEL_ID, "Notifikasi E-Absensi",
                    NotificationManager.IMPORTANCE_HIGH
                ).apply {
                    description = "Persetujuan, tukar shift, absensi, dan info penting"
                    enableVibration(true)
                }
            )
        }
    }

    fun savedToken(context: Context): String? =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString(KEY_TOKEN, null)?.takeIf { it.isNotBlank() }

    fun saveToken(context: Context, token: String) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putString(KEY_TOKEN, token).apply()
    }

    /** Ambil token FCM terbaru (atau token tersimpan bila offline). */
    fun fetchToken(context: Context, onToken: (String) -> Unit) {
        savedToken(context)?.let(onToken)
        if (!init(context)) return
        runCatching {
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                // isSuccessful dulu: task.result pada task gagal melempar
                // ExecutionException (SERVICE_NOT_AVAILABLE) tak tertangkap
                // dan crash (Sentry ABSENSI-ANDROID-3).
                if (!task.isSuccessful) return@addOnCompleteListener
                val token = task.result?.takeIf { it.isNotBlank() }
                    ?: return@addOnCompleteListener
                saveToken(context, token)
                onToken(token)
            }
        }
    }
}
