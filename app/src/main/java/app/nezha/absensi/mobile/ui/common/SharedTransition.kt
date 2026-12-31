package app.nezha.absensi.mobile.ui.common
import android.view.View
import androidx.fragment.app.Fragment

/**
 * Shared Element Transition konsisten: MainActivity menaruh nama unik
 * di arguments ("shared_name"), halaman tujuan memasangnya di root.
 * Mengembalikan true bila halaman dibuka dengan shared element, supaya
 * pemanggil melewati Anim.enter yang akan bertabrakan dengan transform.
 */
object SharedTransition {
    const val ARG_NAME = "shared_name"
    fun apply(fragment: Fragment, root: View): Boolean {
        val name = fragment.arguments?.getString(ARG_NAME)
        if (name.isNullOrBlank()) return false
        root.transitionName = name
        return true
    }
}
