package app.nezha.absensi.mobile.core.push

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.Looper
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
    const val EXTRA_TARGET_TYPE = "target_type"
    const val EXTRA_TARGET_ID = "target_id"
    const val EXTRA_PUSH_TITLE = "push_title"
    const val EXTRA_PUSH_BODY = "push_body"
    private const val PREFS = "push"
    private const val KEY_TOKEN = "fcm_token"

    fun configured(): Boolean =
        BuildConfig.FIREBASE_API_KEY.isNotBlank() &&
            BuildConfig.FIREBASE_APP_ID.isNotBlank() &&
            BuildConfig.FIREBASE_PROJECT_ID.isNotBlank() &&
            BuildConfig.FIREBASE_SENDER_ID.isNotBlank()

    /** Inisialisasi FirebaseApp manual + channel. Aman dipanggil ulang. */
    fun init(context: Context): Boolean {
        runCatching { createChannel(context) }
        if (!configured()) return false
        val app = context.applicationContext
        val alreadyInit = runCatching {
            FirebaseApp.getApps(app).isNotEmpty()
        }.getOrDefault(false)
        if (!alreadyInit) {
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

    /**
     * Ambil token FCM terbaru (atau token tersimpan bila offline).
     * Kegagalan SERVICE_NOT_AVAILABLE (Play Services belum siap /
     * jaringan) tidak pernah fatal: dicoba ulang terbatas 2x dengan
     * jeda, sesudah itu aplikasi tetap jalan tanpa token baru —
     * token tersimpan/onNewToken menyusul saat layanan pulih
     * (Sentry ABSENSI-ANDROID-3).
     */
    fun fetchToken(context: Context, onToken: (String) -> Unit) {
        val app = context.applicationContext
        runCatching { savedToken(app)?.let(onToken) }
        fetchTokenAttempt(app, onToken, attempt = 0)
    }

    private fun fetchTokenAttempt(
        context: Context, onToken: (String) -> Unit, attempt: Int
    ) {
        if (!init(context)) return
        runCatching {
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                // isSuccessful dulu: task.result pada task gagal melempar
                // ExecutionException (SERVICE_NOT_AVAILABLE) tak tertangkap
                // dan crash (Sentry ABSENSI-ANDROID-3).
                val token = if (task.isSuccessful) {
                    runCatching { task.result }.getOrNull()
                        ?.takeIf { it.isNotBlank() }
                } else null
                if (token != null) {
                    runCatching { saveToken(context, token) }
                    runCatching { onToken(token) }
                } else if (attempt < 2) {
                    Handler(Looper.getMainLooper()).postDelayed({
                        fetchTokenAttempt(context, onToken, attempt + 1)
                    }, if (attempt == 0) 5_000L else 15_000L)
                }
                // attempt habis: diam, app jalan tanpa token baru.
            }
        }.onFailure {
            if (attempt < 2) {
                Handler(Looper.getMainLooper()).postDelayed({
                    fetchTokenAttempt(context, onToken, attempt + 1)
                }, if (attempt == 0) 5_000L else 15_000L)
            }
        }
    }
}
