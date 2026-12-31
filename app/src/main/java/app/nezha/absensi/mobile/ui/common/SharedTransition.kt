package app.nezha.absensi.mobile.ui.common

import android.graphics.Color
import android.view.View
import android.view.ViewGroup
import androidx.core.view.doOnPreDraw
import androidx.fragment.app.Fragment
import androidx.core.app.SharedElementCallback
import androidx.transition.Fade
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
     * 280ms: transform container satu layar penuh di HP 32-bit kelas
     * bawah terasa lag parah pada 360ms (snapshot bitmap besar
     * diskalakan tiap frame); 280 tetap terbaca mengalir.
     */
    const val DURATION = 280L

    /** Fade isi non-shared: lebih singkat dari transform, bukan 360ms
     *  alpha satu layar penuh yang menumpuk beban komposit. */
    private const val FADE_DURATION = 160L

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
            fadeMode = MaterialContainerTransform.FADE_MODE_IN
            // Arah ditentukan posisi awal/akhir, bukan ditebak:
            // masuk membesar, kembali menyusut ke kartu asal.
            transitionDirection = MaterialContainerTransform.TRANSITION_DIRECTION_AUTO
            isHoldAtEndEnabled = false
        }

    private fun fade(): Fade = Fade().apply {
        duration = FADE_DURATION
        interpolator = Anim.EASE_OUT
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
        // Isi non-shared hanya fade dengan durasi/kurva yang sama di
        // kedua arah — tidak ada slide yang bertabrakan dengan transform.
        destination.enterTransition = fade()
        destination.returnTransition = fade()
        source?.let {
            it.exitTransition = fade()
            it.reenterTransition = fade()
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
                    val found = findByTransitionName(root, name)
                        ?: findByTag(root, name)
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

    private fun findByTag(root: View, name: String): View? =
        find(root) { it.tag == name }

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
        fragment.postponeEnterTransition()
        root.doOnPreDraw { fragment.startPostponedEnterTransition() }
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
