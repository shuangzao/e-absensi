package app.nezha.absensi.mobile.ui.common

import android.graphics.Color
import android.graphics.Path
import android.view.View
import android.view.ViewGroup
import androidx.core.view.doOnPreDraw
import androidx.fragment.app.Fragment
import androidx.core.app.SharedElementCallback
import androidx.transition.PathMotion
import androidx.transition.Transition
import app.nezha.absensi.mobile.core.animation.Anim
import com.google.android.material.transition.MaterialContainerTransform

/**
 * Shared Element Transition yang konsisten dan pintar (perintah Dadan):
 *
 * Satu spesifikasi yang sama persis dipakai untuk masuk DAN kembali —
 * durasi, kurva easing, warna container, dan fade isi tidak berubah
 * arah. Halaman tujuan membesar dari kartu sumber; saat back, halaman
 * menyusut kembali ke kartu yang sama mengikuti jalur sebelumnya,
 * bukan bergeser keluar dengan animasi slide yang berbeda.
 *
 * Pintar mengingat asal: setiap transisi dicatat (nama unik, id view
 * sumber, kelas halaman sumber) dalam tumpukan. Saat kembali, view
 * sumber dicari lagi di halaman asal yang view-nya sudah dibuat ulang —
 * lewat transitionName, tag deterministik baris daftar, atau id kartu
 * statis — lalu dipasang kembali sebagai target shared element.
 * Tanpa ini, target hilang setelah view dibuat ulang dan sistem jatuh
 * ke animasi cadangan yang terasa berbeda.
 */
object SharedTransition {
    const val ARG_NAME = "shared_name"

    /**
     * Durasi tunggal masuk = kembali, tidak ada arah yang lebih cepat.
     * 240ms: transform container satu layar penuh di HP 32-bit kelas
     * bawah terasa patah/freeze pada 280-360ms (snapshot bitmap besar
     * diskalakan tiap frame); 240 tetap terbaca mengalir dan frame
     * yang harus digambar lebih sedikit.
     */
    const val DURATION = 240L

    /** Halaman tab yang sudah pernah tampil proses ini: kembali/back
     *  tidak mengulang Anim.enter satu layar (penyebab lag saat back). */
    private val enteredPages = mutableSetOf<String>()

    /**
     * Anim.enter hanya pada penampilan pertama halaman ini dan tidak
     * saat dituju kembali shared element. Back/tab berikutnya isi
     * langsung diam di tempat (granular: hanya yang berubah bergerak).
     */
    fun enterIfFirst(fragment: Fragment, root: View) {
        val key = fragment.javaClass.name
        if (isReturningTo(fragment)) { enteredPages.add(key); return }
        if (enteredPages.add(key)) Anim.enter(root)
    }

    private data class Spec(
        val name: String,
        val sourceViewId: Int,
        val sourceClass: String
    )

    private val stack = mutableListOf<Spec>()

    /** Catat transisi yang akan jalan supaya arah kembali mengikutinya. */
    fun remember(name: String, source: View, sourceFragment: Fragment?) {
        // Transisi baru dengan nama sama menggantikan catatan lama.
        stack.removeAll { it.name == name }
        stack.add(
            Spec(name, source.id, sourceFragment?.javaClass?.name.orEmpty())
        )
        source.tag = name
    }

    fun clear() = stack.clear()

    /**
     * True bila halaman ini sedang dituju kembali oleh shared element
     * (kartu sumbernya ada di halaman ini). Pemanggil melewati
     * Anim.enter supaya halaman tidak ikut slide-up saat kartu
     * menyusut pulang — hanya elemen yang berubah yang bergerak.
     */
    fun isReturningTo(fragment: Fragment): Boolean =
        stack.any { it.sourceClass == fragment.javaClass.name }

    private fun containerTransform(containerColor: Int): MaterialContainerTransform =
        MaterialContainerTransform().apply {
            duration = DURATION
            interpolator = Anim.EASE_OUT
            scrimColor = Color.TRANSPARENT
            setAllContainerColors(containerColor)
            // FADE_MODE_THROUGH: isi awal memudar ke warna container
            // lalu isi akhir muncul — hanya satu snapshot yang
            // dikomposit pada satu waktu. FADE_MODE_IN lama
            // meng-crossfade dua snapshot satu layar penuh sekaligus
            // (beban GPU dobel, sumber patah di Infinix).
            fadeMode = MaterialContainerTransform.FADE_MODE_THROUGH
            // Tanpa bayangan elevation selama transform: menggambar
            // ulang shadow container yang diskalakan tiap frame mahal.
            isElevationShadowEnabled = false
            startElevation = 0f
            endElevation = 0f
            // Jalur lurus, bukan MaterialArcMotion: arc menghitung
            // kurva + rotasi snapshot tiap frame; lurus lebih ringan
            // dan arah kembali persis mengikuti jalur masuk.
            setPathMotion(object : PathMotion() {
                override fun getPath(
                    startX: Float, startY: Float, endX: Float, endY: Float
                ): Path = Path().apply {
                    moveTo(startX, startY); lineTo(endX, endY)
                }
            })
            // Arah ditentukan posisi awal/akhir, bukan ditebak:
            // masuk membesar, kembali menyusut ke kartu asal.
            transitionDirection = MaterialContainerTransform.TRANSITION_DIRECTION_AUTO
            isHoldAtEndEnabled = false
        }

    /**
     * Pasang spesifikasi yang sama ke halaman tujuan (masuk + kembali)
     * dan halaman sumber (keluar + masuk lagi), plus callback pemetaan
     * di kedua sisi supaya target ketemu lagi setelah view dibuat ulang.
     */
    fun install(destination: Fragment, source: Fragment?, containerColor: Int) {
        destination.sharedElementEnterTransition = containerTransform(containerColor)
        destination.sharedElementReturnTransition = containerTransform(containerColor)
            .also { transform ->
                // Selesai menyusut pulang: catatan transisi ini habis.
                transform.addListener(object : Transition.TransitionListener {
                    override fun onTransitionStart(t: Transition) = Unit
                    override fun onTransitionCancel(t: Transition) = finishReturn(destination)
                    override fun onTransitionPause(t: Transition) = Unit
                    override fun onTransitionResume(t: Transition) = Unit
                    override fun onTransitionEnd(t: Transition) = finishReturn(destination)
                })
            }
        // TANPA fade isi non-shared satu layar penuh: alpha hierarki
        // utuh bersamaan container transform = komposit dobel dan
        // frame patah. Container transform (fade-through) sudah
        // menganimasikan pergantian isi; halaman asal diam di tempat
        // sampai tertutup, dan saat back langsung utuh lagi.
        destination.enterTransition = null
        destination.returnTransition = null
        source?.let {
            it.exitTransition = null
            it.reenterTransition = null
            installMapping(it)
        }
        installMapping(destination)
    }

    private fun finishReturn(destination: Fragment) {
        val name = destination.arguments?.getString(ARG_NAME) ?: return
        stack.removeAll { it.name == name }
    }

    /**
     * Callback pemetaan di kedua arah: cari view target di hierarki
     * halaman ini. Urutan: transitionName persis, tag deterministik
     * (baris daftar), lalu id kartu statis halaman sumber.
     */
    private fun installMapping(fragment: Fragment) {
        val callback = object : SharedElementCallback() {
            override fun onMapSharedElements(
                names: MutableList<String>,
                sharedElements: MutableMap<String, View>
            ) {
                val root = fragment.view ?: return
                for (name in names) {
                    if (sharedElements[name]?.isAttachedToWindow == true) continue
                    val spec = stack.lastOrNull { it.name == name }
                    // Tag deterministik dulu (findViewWithTag bawaan):
                    // pemetaan dipanggil di tengah transisi, rekursi
                    // manual seluruh hierarki menahan frame pertama.
                    val found = root.findViewWithTag<View>(name)
                        ?: findByTransitionName(root, name)
                        ?: spec?.takeIf {
                            it.sourceClass == fragment.javaClass.name &&
                                it.sourceViewId != View.NO_ID
                        }?.let { root.findViewById<View>(it.sourceViewId) }
                    if (found != null) {
                        found.transitionName = name
                        sharedElements[name] = found
                    }
                }
            }
        }
        fragment.setEnterSharedElementCallback(callback)
        fragment.setExitSharedElementCallback(callback)
    }

    private fun findByTransitionName(root: View, name: String): View? =
        find(root) { it.transitionName == name }

    private fun find(root: View, match: (View) -> Boolean): View? {
        if (match(root)) return root
        if (root is ViewGroup) {
            for (i in 0 until root.childCount) {
                find(root.getChildAt(i), match)?.let { return it }
            }
        }
        return null
    }

    /**
     * Halaman tujuan memasang nama unik di root-nya. Mengembalikan true
     * bila dibuka dengan shared element, supaya pemanggil melewati
     * Anim.enter yang akan bertabrakan dengan transform.
     */
    fun apply(fragment: Fragment, root: View): Boolean {
        val name = fragment.arguments?.getString(ARG_NAME)
            ?: fragment.arguments?.getString("transition")
        if (name.isNullOrBlank()) return false
        root.transitionName = name
        // Tahan sampai root ter-layout supaya transform mulai dari
        // bounds akhir, bukan bounds setengah jadi yang melompat.
        // Batas 150ms: bila pre-draw tidak kunjung datang (halaman
        // berat), transisi tetap jalan — tidak membeku menunggu.
        fragment.postponeEnterTransition()
        var started = false
        fun start() {
            if (started) return
            started = true
            if (fragment.isAdded) fragment.startPostponedEnterTransition()
        }
        root.doOnPreDraw { start() }
        root.postDelayed({ start() }, 150)
        return true
    }

    /** Reset skala/alpha sumber: Anim.press tidak boleh menggeser bounds awal. */
    fun prepareSource(source: View) {
        source.animate().cancel()
        source.scaleX = 1f
        source.scaleY = 1f
        source.alpha = 1f
        source.translationX = 0f
        source.translationY = 0f
    }
}
