package app.nezha.absensi.mobile.ui.common
import android.view.View
import android.widget.TextView
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.core.animation.Anim
import java.util.WeakHashMap

/**
 * Granular state update (partial update): state berubah hanya
 * memperbarui elemen yang benar-benar berubah. Teks/visibilitas yang
 * sama tidak disentuh (tidak memicu layout/animasi ulang), baris daftar
 * yang isinya sama tidak dibangun ulang, dan animasi masuk hanya untuk
 * item yang baru pertama kali muncul — item lama diam di tempatnya.
 */
object Granular {
    private val signatures = WeakHashMap<View, String>()
    private val seenKeys = WeakHashMap<View, MutableSet<String>>()

    /** true bila signature container sama dengan render sebelumnya:
     *  pemanggil melewati rebuild baris sama sekali. */
    fun unchanged(container: View, signature: String): Boolean {
        if (signatures[container] == signature) return true
        signatures[container] = signature
        return false
    }

    /** Animasi masuk hanya untuk key yang belum pernah tampil di
     *  anchor ini; refresh/re-bind item lama tidak bergerak. */
    fun enterIfNew(anchor: View, key: String, view: View, delay: Long = 0) {
        val seen = seenKeys.getOrPut(anchor) { mutableSetOf() }
        // Delay berjenjang dibatasi 120ms: item jauh tidak diam
        // membeku lalu muncul terlambat sesudah transisi selesai.
        if (seen.add(key)) Anim.enter(view, delay.coerceIn(0L, 120L))
        else { view.animate().cancel(); view.alpha = 1f; view.translationY = 0f }
    }
}

fun TextView.setTextIfChanged(value: CharSequence?) {
    if (text?.toString() != value?.toString()) text = value
}

/** Visibilitas berubah: hanya view ini yang beranimasi masuk. */
fun View.setVisibleIfChanged(visible: Boolean, animateIn: Boolean = true) {
    if (isVisible == visible) return
    isVisible = visible
    if (visible && animateIn) Anim.enter(this)
}

fun View.setEnabledIfChanged(value: Boolean) {
    if (isEnabled != value) isEnabled = value
}

fun View.setAlphaIfChanged(value: Float) {
    if (alpha != value) alpha = value
}
