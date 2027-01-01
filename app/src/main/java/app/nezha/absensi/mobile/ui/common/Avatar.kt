package app.nezha.absensi.mobile.ui.common
import android.view.View
import android.widget.ImageView
import android.widget.TextView
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.core.util.Format
import coil.load
import coil.transform.CircleCropTransformation

/**
 * URL relatif dari server (/storage/...) ditempel ke host API.
 * URL absolut lama http://IP:8082/... (atau http ke domain API)
 * ditulis ulang ke HTTPS domain neza-workforce: cleartext dilarang
 * sejak v0.2.4, URL lama dari server tidak boleh jadi gambar/
 * lampiran rusak.
 */
fun resolveServerUrl(url: String?): String? {
    val u = url?.trim().orEmpty()
    if (u.isBlank()) return null
    val legacy = Regex(
        "^http://(109\\.123\\.235\\.168(:8082)?|" +
            "api-neza-workforce\\.nurqalam\\.my\\.id)(/.*)?$",
        RegexOption.IGNORE_CASE)
    legacy.matchEntire(u)?.let { match ->
        return "https://api-neza-workforce.nurqalam.my.id" +
            (match.groupValues[3].ifBlank { "/" })
    }
    if (u.startsWith("http://") || u.startsWith("https://") ||
        u.startsWith("data:")) return u
    val base = BuildConfig.API_BASE.trimEnd('/')
    return if (u.startsWith("/")) base + u else "$base/$u"
}

/**
 * Avatar: foto avatar_url (Coil, lingkaran) menimpa inisial; bila URL
 * kosong/gagal muat, inisial tetap tampil (tidak pernah kosong).
 */
fun bindAvatar(image: ImageView, initial: TextView, name: String?, avatarUrl: String?) {
    initial.setTextIfChanged(Format.initial(name))
    val url = resolveServerUrl(avatarUrl)
    // Granular: URL sama tidak dimuat ulang (tidak berkedip saat refresh).
    if (url != null && image.tag == url && image.drawable != null) return
    image.tag = url
    initial.isVisible = true
    if (url == null) {
        image.isVisible = false
        image.setImageDrawable(null)
        return
    }
    image.isVisible = true
    image.load(url) {
        crossfade(true)
        transformations(CircleCropTransformation())
        listener(
            onSuccess = { _, _ -> initial.isVisible = false },
            onError = { _, _ ->
                image.isVisible = false
                initial.isVisible = true
            }
        )
    }
}
