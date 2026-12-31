package app.nezha.absensi.mobile.ui.common
import android.view.View
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.databinding.ComponentEmptyBinding

/**
 * State kosong/error konsisten semua halaman: ikon + judul + pesan +
 * tombol Coba Lagi (hanya untuk error). Dipakai bersama supaya tidak
 * ada halaman yang diam saat gagal.
 */
fun ComponentEmptyBinding.showEmptyState(
    title: String, sub: String, isError: Boolean = false,
    onRetry: (() -> Unit)? = null
) {
    root.isVisible = true
    emptyRetry.applyThreadsButton()
    emptyTitle.text = title
    emptySub.text = sub
    emptyRetry.isVisible = isError && onRetry != null
    emptyRetry.setOnClickListener { onRetry?.invoke() }
}
fun ComponentEmptyBinding.hideEmptyState() {
    root.isVisible = false
    emptyRetry.setOnClickListener(null)
}
