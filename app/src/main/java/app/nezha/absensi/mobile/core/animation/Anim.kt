package app.nezha.absensi.mobile.core.animation
import android.animation.ObjectAnimator
import android.view.View
import android.view.animation.DecelerateInterpolator
import android.view.animation.OvershootInterpolator

/** Animasi bersama design system Threads: tekan, masuk, pulse, shimmer. */
object Anim {
    fun press(view: View) {
        view.animate().scaleX(0.94f).scaleY(0.94f).setDuration(90).withEndAction {
            view.animate().scaleX(1f).scaleY(1f).setDuration(220)
                .setInterpolator(OvershootInterpolator(2f)).start()
        }.start()
    }
    fun enter(view: View, delay: Long = 0) {
        view.alpha = 0f; view.translationY = 36f
        view.animate().alpha(1f).translationY(0f).setStartDelay(delay)
            .setDuration(380).setInterpolator(DecelerateInterpolator()).start()
    }
    fun pop(view: View) {
        view.scaleX = 0.6f; view.scaleY = 0.6f; view.alpha = 0f
        view.animate().alpha(1f).scaleX(1f).scaleY(1f).setDuration(340)
            .setInterpolator(OvershootInterpolator(2.2f)).start()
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
        view.animate().rotation(degrees).setDuration(320)
            .setInterpolator(OvershootInterpolator(1.4f)).start()
    }
}
