package app.nezha.absensi.mobile.core.location
import android.annotation.SuppressLint
import android.content.Context
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import kotlin.coroutines.resume
import kotlinx.coroutines.suspendCancellableCoroutine

data class Fix(
    val lat: Double, val lng: Double, val accuracy: Float,
    val isMock: Boolean, val provider: String?, val timeMs: Long
)

/**
 * GPS tanpa Play Services (HP 32-bit tetap ringan): LocationManager
 * GPS + network, ambil fix paling akurat dalam jendela waktu singkat.
 * Anti fake GPS di klien: flag mock location + akurasi diteruskan ke
 * server (is_mock, accuracy) agar backend bisa menolak/menandai.
 */
object LocationHelper {
    @Suppress("DEPRECATION")
    fun isMock(location: Location): Boolean =
        if (Build.VERSION.SDK_INT >= 31) location.isMock
        else location.isFromMockProvider

    fun distanceMeters(lat1: Double, lng1: Double, lat2: Double, lng2: Double): Float {
        val result = FloatArray(1)
        Location.distanceBetween(lat1, lng1, lat2, lng2, result)
        return result[0]
    }

    @SuppressLint("MissingPermission")
    suspend fun currentFix(context: Context, timeoutMs: Long = 12_000): Fix? =
        suspendCancellableCoroutine { cont ->
            val manager = context.getSystemService(Context.LOCATION_SERVICE) as LocationManager
            val providers = listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
                .filter { runCatching { manager.isProviderEnabled(it) }.getOrDefault(false) }
            if (providers.isEmpty()) { cont.resume(null); return@suspendCancellableCoroutine }
            var best: Location? = null
            // Fix terakhir yang masih segar (<2 menit) jadi cadangan.
            providers.forEach { p ->
                runCatching { manager.getLastKnownLocation(p) }.getOrNull()?.let { loc ->
                    if (System.currentTimeMillis() - loc.time < 120_000 &&
                        (best == null || loc.accuracy < best!!.accuracy)) best = loc
                }
            }
            val handler = Handler(Looper.getMainLooper())
            lateinit var listener: LocationListener
            fun finish() {
                runCatching { manager.removeUpdates(listener) }
                handler.removeCallbacksAndMessages(null)
                if (cont.isActive) cont.resume(best?.let {
                    Fix(it.latitude, it.longitude, it.accuracy, isMock(it), it.provider, it.time)
                })
            }
            listener = object : LocationListener {
                override fun onLocationChanged(location: Location) {
                    if (best == null || location.accuracy <= best!!.accuracy) best = location
                    // Akurasi <= 25 m sudah cukup untuk geofence kantor.
                    if (location.accuracy in 0f..25f) finish()
                }
                @Deprecated("Deprecated in Java")
                override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}
                override fun onProviderEnabled(provider: String) {}
                override fun onProviderDisabled(provider: String) {}
            }
            providers.forEach { p ->
                runCatching { manager.requestLocationUpdates(p, 0L, 0f, listener, Looper.getMainLooper()) }
            }
            handler.postDelayed({ finish() }, timeoutMs)
            cont.invokeOnCancellation {
                runCatching { manager.removeUpdates(listener) }
                handler.removeCallbacksAndMessages(null)
            }
        }
}
