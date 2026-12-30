package app.nezha.absensi.mobile.ui.common

import android.animation.ObjectAnimator
import android.animation.ValueAnimator
import android.content.res.ColorStateList
import android.view.animation.LinearInterpolator
import android.widget.TextView
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.R
import com.google.android.material.button.MaterialButton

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
        // Spinner arc berputar; tint mengikuti warna teks tombol
        // (putih di tombol hitam, hitam di tombol outline).
        val spinner = ContextCompat.getDrawable(context, R.drawable.ic_loading_spinner)
        icon = spinner
        (getTag(R.id.loading_animator) as? ObjectAnimator)?.cancel()
        if (spinner != null) {
            val animator = ObjectAnimator.ofInt(spinner, "level", 0, 10000).apply {
                duration = 800
                repeatCount = ValueAnimator.INFINITE
                interpolator = LinearInterpolator()
                start()
            }
            setTag(R.id.loading_animator, animator)
        }
        iconGravity = MaterialButton.ICON_GRAVITY_TEXT_START
        iconSize = (20 * resources.displayMetrics.density).toInt()
        iconPadding = (10 * resources.displayMetrics.density).toInt()
        iconTint = ColorStateList.valueOf(currentTextColor)
        text = loadingText
        isEnabled = false
    } else {
        (getTag(R.id.loading_animator) as? ObjectAnimator)?.cancel()
        setTag(R.id.loading_animator, null)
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
