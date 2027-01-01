package app.nezha.absensi.mobile.core.animation
import android.animation.ObjectAnimator
import android.animation.ValueAnimator
import android.view.View
import android.view.animation.PathInterpolator

/**
 * Sistem motion bersama gaya Threads + macOS/iOS (perintah Dadan
 * 2027-01-01): satu token durasi dan dua kurva untuk semua halaman,
 * bukan animasi acak per halaman.
 *
 * - EASE_OUT (0.2,0,0,1): cepat di awal, berhenti halus — navigasi,
 *   shared element, sheet, toast, list.
 * - EASE_SPRING (0.34,1.3,0.64,1): pegas lembut khas iOS untuk pop
 *   dan indikator bottom nav, tanpa pantulan berlebihan.
 * - Durasi: FAST 160 (tekan), BASE 240 (transisi), SHEET 320.
 * - Hanya transform/alpha (GPU), tidak ada layout/bitmap per frame;
 *   aman di Infinix SMART 9 32-bit.
 * - Reduced motion sistem (animator dimatikan pengguna) dihormati:
 *   elemen langsung di posisi akhir.
 */
object Anim {
    const val DURATION_FAST = 160L
    const val DURATION_BASE = 240L
    const val DURATION_SHEET = 320L

    val EASE_OUT = PathInterpolator(0.2f, 0f, 0f, 1f)
    val EASE_SPRING = PathInterpolator(0.34f, 1.3f, 0.64f, 1f)
    private val easeOut get() = EASE_OUT

    /** True bila pengguna mematikan animasi di pengaturan sistem. */
    fun reducedMotion(): Boolean = !ValueAnimator.areAnimatorsEnabled()

    fun press(view: View) {
        if (reducedMotion()) return
        view.animate().cancel()
        view.animate().scaleX(0.985f).scaleY(0.985f).setDuration(80)
            .setInterpolator(easeOut).withEndAction {
                view.animate().scaleX(1f).scaleY(1f)
                    .setDuration(DURATION_FAST)
                    .setInterpolator(EASE_SPRING).start()
            }.start()
    }

    fun enter(view: View, delay: Long = 0) {
        view.animate().cancel()
        if (reducedMotion()) {
            view.alpha = 1f; view.translationY = 0f; return
        }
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
        if (reducedMotion()) {
            view.alpha = 1f; view.scaleX = 1f; view.scaleY = 1f; return
        }
        view.scaleX = 0.96f; view.scaleY = 0.96f; view.alpha = 0f
        view.animate().alpha(1f).scaleX(1f).scaleY(1f)
            .setDuration(DURATION_BASE)
            .setInterpolator(EASE_SPRING).start()
    }

    fun pulse(view: View): ObjectAnimator =
        ObjectAnimator.ofFloat(view, View.ALPHA, 1f, 0.25f, 1f).apply {
            duration = 1100; repeatCount = ObjectAnimator.INFINITE
            if (!reducedMotion()) start() else view.alpha = 1f
        }

    fun shimmer(view: View): ObjectAnimator =
        ObjectAnimator.ofFloat(view, View.ALPHA, 0.45f, 1f, 0.45f).apply {
            duration = 1200; repeatCount = ObjectAnimator.INFINITE
            if (!reducedMotion()) start() else view.alpha = 1f
        }

    fun rotateTo(view: View, degrees: Float) {
        if (reducedMotion()) { view.rotation = degrees; return }
        view.animate().rotation(degrees).setDuration(DURATION_BASE)
            .setInterpolator(easeOut).start()
    }
}
