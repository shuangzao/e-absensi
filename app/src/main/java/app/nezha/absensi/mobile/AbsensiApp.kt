package app.nezha.absensi.mobile
import android.app.Application
import app.nezha.absensi.mobile.core.push.PushNotifications
import app.nezha.absensi.mobile.data.AppPrefs
import dagger.hilt.android.HiltAndroidApp
@HiltAndroidApp class AbsensiApp : Application() {
    override fun onCreate() {
        super.onCreate()
        // Terapkan pilihan Terang/Gelap/Sistem sebelum activity pertama.
        AppPrefs.applyTheme(this)
        // Channel + FirebaseApp (bila secret CI terisi) sedini mungkin
        // agar push background langsung tampil benar.
        PushNotifications.init(this)
    }
}
