package app.nezha.absensi.mobile.core.device
import android.content.Context
import android.provider.Settings
import java.security.MessageDigest

/**
 * ID perangkat stabil untuk anti nitip absen: SHA-256 dari ANDROID_ID.
 * Stabil selama aplikasi terpasang dengan tanda tangan yang sama di HP
 * yang sama; nilai mentah ANDROID_ID tidak pernah dikirim ke server.
 */
object DeviceId {
    @Volatile private var cached: String? = null
    fun get(context: Context): String {
        cached?.let { return it }
        val raw = runCatching {
            Settings.Secure.getString(
                context.contentResolver, Settings.Secure.ANDROID_ID)
        }.getOrNull()?.takeIf { it.isNotBlank() } ?: "unknown-device"
        val digest = MessageDigest.getInstance("SHA-256")
            .digest("e-absensi:$raw".toByteArray(Charsets.UTF_8))
        val hex = digest.joinToString("") { "%02x".format(it) }
        cached = hex
        return hex
    }
}
