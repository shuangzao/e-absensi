package app.nezha.absensi.mobile.ui.common

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.databinding.ComponentToastBinding
import java.lang.ref.WeakReference

/**
 * Toast Threads: pill hitam melayang, ikon + teks putih, animasi masuk/keluar.
 *
 * Z-index paling atas: sheet adalah window dialog terpisah di atas window
 * activity, jadi toast yang ditempel ke decor activity selalu ketutupan sheet.
 * Karena itu toast ditempel ke host window teratas yang sedang aktif:
 * decor dialog sheet bila ada sheet terbuka, selain itu decor activity,
 * lalu di-bringToFront dengan elevation/translationZ tertinggi di host itu.
 */
object AppToast {
    private var current: View? = null
    private val sheetHosts = mutableListOf<WeakReference<ViewGroup>>()

    fun registerSheetHost(host: ViewGroup) {
        sheetHosts.removeAll { it.get() == null || it.get() === host }
        sheetHosts.add(WeakReference(host))
    }

    fun unregisterSheetHost(host: ViewGroup) {
        sheetHosts.removeAll { it.get() == null || it.get() === host }
    }

    private fun topSheetHost(): ViewGroup? {
        sheetHosts.removeAll { it.get() == null }
        return sheetHosts.lastOrNull()?.get()
    }

    fun show(context: Context, message: String, success: Boolean = true) {
        val activity = context.findActivity() ?: return
        show(activity, null, message, success)
    }

    fun show(view: View, message: String, success: Boolean = true) {
        val activity = view.context.findActivity() ?: return
        val root = view.rootView as? ViewGroup
        val activityDecor = activity.window.decorView as? ViewGroup
        val callerHost = root?.takeIf { it !== activityDecor }
        show(activity, callerHost, message, success)
    }

    private fun show(activity: Activity, callerHost: ViewGroup?, message: String, success: Boolean) {
        val decor = callerHost ?: topSheetHost()
            ?: activity.window.decorView as? ViewGroup ?: return
        current?.let { old ->
            old.animate().cancel()
            (old.parent as? ViewGroup)?.removeView(old)
        }
        val binding = ComponentToastBinding.inflate(LayoutInflater.from(activity), decor, false)
        binding.toastText.text = message
        binding.toastIcon.setImageResource(if (success) R.drawable.ic_check else R.drawable.ic_info)
        val density = activity.resources.displayMetrics.density
        val params = FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT
        ).apply {
            gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
            bottomMargin = (96 * density).toInt()
            leftMargin = (24 * density).toInt(); rightMargin = (24 * density).toInt()
        }
        val toast = binding.root
        toast.layoutParams = params
        toast.elevation = 512f * density
        toast.translationZ = 512f * density
        toast.alpha = 0f; toast.translationY = 16f * density; toast.scaleX = 0.96f; toast.scaleY = 0.96f
        decor.addView(toast); current = toast
        toast.bringToFront()
        decor.requestLayout(); decor.invalidate()
        toast.animate().alpha(1f).translationY(0f).scaleX(1f).scaleY(1f)
            .setDuration(app.nezha.absensi.mobile.core.animation.Anim.DURATION_BASE)
            .setInterpolator(app.nezha.absensi.mobile.core.animation.Anim.EASE_SPRING)
            .withEndAction {
                toast.postDelayed({
                    if (current !== toast) return@postDelayed
                    toast.animate().alpha(0f).translationY(12f * density).setDuration(200)
                        .withEndAction {
                            (toast.parent as? ViewGroup)?.removeView(toast)
                            if (current === toast) current = null
                        }.start()
                }, 2400)
            }.start()
    }

    private fun Context.findActivity(): Activity? = when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.findActivity()
        else -> null
    }
}
