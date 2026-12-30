package app.nezha.absensi.mobile.ui.common

import android.content.res.ColorStateList
import android.widget.TextView
import app.nezha.absensi.mobile.R
import com.google.android.material.button.MaterialButton
import com.google.android.material.progressindicator.CircularProgressDrawable

/**
 * Loading state tombol aksi: spinner berputar + teks "Mengirim…" dan
 * tombol nonaktif selama proses, lalu teks/ikon asal dipulihkan persis.
 * Dipakai semua aksi (auth, absen, istirahat, pengajuan, persetujuan,
 * tukar shift, wajah, antrean offline, update) supaya tidak ada aksi
 * yang terasa diam atau bisa diketuk dua kali.
 */
fun MaterialButton.setLoading(loading: Boolean, loadingText: String = "Mengirim…") {
    if (loading) {
        if (getTag(R.id.loading_original_text) == null) {
            setTag(R.id.loading_original_text, text?.toString().orEmpty())
        }
        val spinner = CircularProgressDrawable(context).apply {
            strokeWidth = 3f * resources.displayMetrics.density
            centerRadius = 9f * resources.displayMetrics.density
            // Spinner mengikuti warna teks tombol (putih di tombol hitam,
            // hitam di tombol outline) supaya selalu terlihat.
            setColorSchemeColors(currentTextColor)
            start()
        }
        icon = spinner
        iconGravity = MaterialButton.ICON_GRAVITY_TEXT_START
        iconSize = (20 * resources.displayMetrics.density).toInt()
        iconPadding = (10 * resources.displayMetrics.density).toInt()
        iconTint = ColorStateList.valueOf(currentTextColor)
        text = loadingText
        isEnabled = false
    } else {
        (icon as? CircularProgressDrawable)?.stop()
        icon = null
        (getTag(R.id.loading_original_text) as? String)?.let { text = it }
        setTag(R.id.loading_original_text, null)
        isEnabled = true
    }
}

/** Loading state untuk aksi berbentuk teks (mis. "Tandai dibaca"). */
fun TextView.setTextLoading(loading: Boolean, loadingText: String = "Memproses…") {
    if (loading) {
        if (getTag(R.id.loading_original_text) == null) {
            setTag(R.id.loading_original_text, text?.toString().orEmpty())
        }
        text = loadingText
        isEnabled = false
        alpha = 0.5f
    } else {
        (getTag(R.id.loading_original_text) as? String)?.let { text = it }
        setTag(R.id.loading_original_text, null)
        isEnabled = true
        alpha = 1f
    }
}
