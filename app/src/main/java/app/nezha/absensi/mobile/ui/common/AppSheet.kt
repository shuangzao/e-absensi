package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import com.google.android.material.bottomsheet.BottomSheetBehavior
import com.google.android.material.bottomsheet.BottomSheetDialog
import androidx.fragment.app.DialogFragment
import androidx.fragment.app.FragmentManager
import com.google.android.material.bottomsheet.BottomSheetDialogFragment

/** Sheet modal dasar Threads: sudut atas membulat, geser untuk tutup,
 *  langsung terbuka penuh tanpa setengah. */
abstract class AppSheet : BottomSheetDialogFragment() {
    /**
     * Arguments yang selalu ada: konfigurasi sheet disimpan di sini
     * (bukan var biasa) supaya ganti tema/process-death memulihkan
     * sheet yang sama, bukan sheet kosong/macet (audit v0.2.0).
     * Callback tidak bisa ikut arguments; pemanggil yang hilang
     * ditangani jujur lewat [callbackLost].
     */
    protected fun args(): Bundle =
        arguments ?: Bundle().also {
            if (!isAdded) arguments = it
        }

    /** Callback pemanggil hilang sesudah recreate: jangan macet,
     *  beri tahu pengguna dan tutup sheet dengan bersih. */
    protected fun callbackLost(): Boolean {
        view?.let {
            AppToast.show(it,
                "Layar dimuat ulang. Tutup lalu buka lagi ya.",
                success = false)
        }
        runCatching { dismissAllowingStateLoss() }
        return true
    }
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

/**
 * Tampilkan sheet dengan aman (audit v0.2.0):
 * - ketuk ganda tidak menumpuk sheet/fragment dengan tag sama;
 * - sesudah onSaveInstanceState tidak crash IllegalStateException
 *   (transaksi allowingStateLoss hanya untuk sheet yang memang
 *   boleh hilang saat process death, bukan data penting).
 * Mengembalikan true bila sheet benar-benar ditampilkan.
 */
fun DialogFragment.showSafe(manager: FragmentManager, tag: String): Boolean {
    if (isAdded || manager.findFragmentByTag(tag) != null) return false
    return runCatching {
        if (manager.isStateSaved) {
            val tx = manager.beginTransaction()
            tx.add(this, tag)
            tx.commitAllowingStateLoss()
        } else {
            show(manager, tag)
        }
        true
    }.getOrDefault(false)
}

/** Guard ketuk ganda untuk aksi navigasi: abaikan ketukan kedua
 *  dalam jendela singkat pada view yang sama. */
object TapGuard {
    private val lastTapAt = java.util.WeakHashMap<android.view.View, Long>()
    fun allow(view: android.view.View, windowMs: Long = 600): Boolean {
        val now = android.os.SystemClock.uptimeMillis()
        val last = lastTapAt[view] ?: 0L
        if (now - last < windowMs) return false
        lastTapAt[view] = now
        return true
    }
}
