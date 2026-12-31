package app.nezha.absensi.mobile.ui.common
import android.content.Context
import android.view.View
import androidx.core.content.ContextCompat

/** Warna dari token tema (values / values-night) untuk view programatik. */
fun Context.themeColor(resId: Int): Int = ContextCompat.getColor(this, resId)
fun View.themeColor(resId: Int): Int = context.themeColor(resId)
