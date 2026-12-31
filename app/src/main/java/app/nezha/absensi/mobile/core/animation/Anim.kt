package app.nezha.absensi.mobile.core.animation
import android.animation.ObjectAnimator
import android.view.View
import android.view.animation.OvershootInterpolator
import android.view.animation.PathInterpolator

/**
 * Animasi bersama gaya Threads: kurva easing yang sama di semua tempat
 * (PathInterpolator 0.2,0,0,1 — cepat di awal, halus berhenti),
 * durasi pendek konsisten, hanya elemen yang disentuh yang bergerak.
 */
object Anim {
    /** Kurva tunggal semua animasi, termasuk shared element masuk/kembali. */
    val EASE_OUT = PathInterpolator(0.2f, 0f, 0f, 1f)
    private val easeOut get() = EASE_OUT
    fun press(view: View) {
        // Pendek dan tanpa overshoot: press lama (90+220ms) menahan
        // rasa respons tiap ketuk/back dan skala kartu besar memicu
        // gambar ulang bayangan tiap frame di HP kelas bawah.
        view.animate().cancel()
        view.animate().scaleX(0.985f).scaleY(0.985f).setDuration(70)
            .setInterpolator(easeOut).withEndAction {
                view.animate().scaleX(1f).scaleY(1f).setDuration(130)
                    .setInterpolator(easeOut).start()
            }.start()
    }
    fun enter(view: View, delay: Long = 0) {
        view.animate().cancel()
        view.alpha = 0f
        view.translationY = 8f * view.resources.displayMetrics.density
        // withLayer: alpha+geser satu hierarki dikomposit GPU dari
        // layer, bukan menggambar ulang seluruh isi tiap frame
        // (penyebab patah/freeze saat transisi halaman).
        view.animate().alpha(1f).translationY(0f).setStartDelay(delay)
            .setDuration(200).setInterpolator(easeOut).withLayer().start()
    }
    fun pop(view: View) {
        view.animate().cancel()
        view.scaleX = 0.92f; view.scaleY = 0.92f; view.alpha = 0f
        view.animate().alpha(1f).scaleX(1f).scaleY(1f).setDuration(220)
            .setInterpolator(OvershootInterpolator(1.8f)).start()
    }
    fun pulse(view: View): ObjectAnimator =
        ObjectAnimator.ofFloat(view, View.ALPHA, 1f, 0.25f, 1f).apply {
            duration = 1100; repeatCount = ObjectAnimator.INFINITE; start()
        }
    fun shimmer(view: View): ObjectAnimator =
        ObjectAnimator.ofFloat(view, View.ALPHA, 0.45f, 1f, 0.45f).apply {
            duration = 1200; repeatCount = ObjectAnimator.INFINITE; start()
        }
    fun rotateTo(view: View, degrees: Float) {
        view.animate().rotation(degrees).setDuration(300)
            .setInterpolator(easeOut).start()
    }
}
