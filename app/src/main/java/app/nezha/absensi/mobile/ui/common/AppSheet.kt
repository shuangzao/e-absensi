package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import com.google.android.material.bottomsheet.BottomSheetBehavior
import com.google.android.material.bottomsheet.BottomSheetDialog
import com.google.android.material.bottomsheet.BottomSheetDialogFragment

/** Sheet modal dasar Threads: sudut atas membulat, geser untuk tutup,
 *  langsung terbuka penuh tanpa setengah. */
abstract class AppSheet : BottomSheetDialogFragment() {
    /** Sheet picker (tanggal/jam) mematikan ini: swipe tidak sengaja
     *  saat menggeser kalender/roda tidak boleh menutup sheet; tutup
     *  hanya lewat Batal, konfirmasi, tap luar, atau tombol back. */
    open val swipeToDismiss: Boolean = true
    override fun getTheme(): Int = app.nezha.absensi.mobile.R.style.Theme_Absensi_BottomSheet
    private var toastHost: ViewGroup? = null
    override fun onStart() {
        super.onStart()
        val dialog = dialog as? BottomSheetDialog ?: return
        // Daftarkan decor window sheet ini sebagai host toast teratas,
        // supaya toast tidak ketutupan sheet (window dialog terpisah).
        (dialog.window?.decorView as? ViewGroup)?.let { host ->
            toastHost = host
            AppToast.registerSheetHost(host)
        }
        val sheet = dialog.findViewById<View>(
            com.google.android.material.R.id.design_bottom_sheet) ?: return
        sheet.setBackgroundResource(android.R.color.transparent)
        sheet.layoutParams = sheet.layoutParams.apply {
            width = ViewGroup.LayoutParams.MATCH_PARENT
        }
        BottomSheetBehavior.from(sheet).apply {
            skipCollapsed = true
            state = BottomSheetBehavior.STATE_EXPANDED
            if (!swipeToDismiss) {
                // Kunci sheet: tidak bisa didrag turun sama sekali,
                // jadi swipe vertikal/diagonal tidak sengaja di area
                // kalender, roda jam, judul, atau tombol tidak
                // menutup picker di tengah memilih.
                isDraggable = false
                isHideable = false
            }
        }
        // Isi sheet yang bisa di-scroll harus NestedScrollView (nested
        // scrolling child) supaya tarikan ke bawah men-scroll isi dulu;
        // sheet hanya ikut tertutup saat isi sudah di posisi paling atas.
        // ScrollView biasa tidak ikut nested scrolling sehingga behavior
        // mengambil alih gestur dan sheet langsung menutup.
        view?.let { root ->
            val maxH = (resources.displayMetrics.heightPixels * 0.92f).toInt()
            fun walk(v: View) {
                if (v is androidx.core.widget.NestedScrollView) {
                    v.isNestedScrollingEnabled = true
                    v.post {
                        if (v.height > maxH) {
                            v.layoutParams = v.layoutParams.apply { height = maxH }
                        }
                    }
                }
                if (v is ViewGroup) for (i in 0 until v.childCount) walk(v.getChildAt(i))
            }
            walk(root)
        }
    }
    override fun onDestroyView() {
        toastHost?.let { AppToast.unregisterSheetHost(it) }
        toastHost = null
        super.onDestroyView()
    }
    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        view.alpha = 0f; view.translationY = 48f
        view.animate().alpha(1f).translationY(0f).setDuration(320)
            .setInterpolator(android.view.animation.DecelerateInterpolator()).start()
    }
}
