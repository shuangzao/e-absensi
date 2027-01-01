package app.nezha.absensi.mobile.ui.common

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.graphics.ColorUtils
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.util.Format

/**
 * Gaya kartu daftar bersama (HR, persetujuan, pengajuan, slip gaji):
 * satu pill status semantik kecil, judul/subjudul satu baris ellipsis,
 * info keputusan teks kecil muted (tidak dobel dengan pill, tidak
 * hijau tebal besar). Warna dari token tema light/dark.
 */
object ListCards {

    /** Warna semantik status; null = netral. */
    fun statusColorRes(status: String?): Int = when (status?.lowercase()) {
        "approved", "disetujui", "paid", "dibayar", "completed", "selesai",
        "active", "aktif", "present", "hadir", "borrowed", "dipinjam" ->
            R.color.green
        "rejected", "ditolak", "absent", "alpa", "cancelled", "dibatalkan" ->
            R.color.live
        "pending", "menunggu", "waiting", "pending_approval", "late",
        "telat", "draft" -> R.color.amber
        else -> R.color.muted
    }

    /** Terapkan pill status ke TextView yang sudah ada (XML/programatik). */
    fun applyStatusPill(view: TextView, status: String?) {
        val ctx = view.context
        val color = ctx.themeColor(statusColorRes(status))
        val density = ctx.resources.displayMetrics.density
        view.background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = 999f * density
            setColor(ColorUtils.setAlphaComponent(color, 28))
            setStroke((1 * density).toInt(),
                ColorUtils.setAlphaComponent(color, 90))
        }
        view.setTextColor(color)
        view.maxLines = 1
        view.ellipsize = TextUtils.TruncateAt.END
    }

    /** Pill status programatik siap tempel di baris judul kartu. */
    fun statusPill(ctx: Context, status: String): TextView =
        TextView(ctx).apply {
            text = Format.statusLabel(status)
            setTextAppearance(R.style.Text_Absensi_MicroStrong)
            val d = ctx.resources.displayMetrics.density
            setPadding((9 * d).toInt(), (3 * d).toInt(),
                (9 * d).toInt(), (3 * d).toInt())
            applyStatusPill(this, status)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                marginStart = (8 * d).toInt()
            }
        }

    /**
     * Baris keputusan ringkas dari jejak persetujuan: statusnya sudah
     * di pill, jadi di sini cukup "oleh Nama (Jabatan) · tanggal"
     * teks kecil muted. Jejak yang tidak dikenal ditampilkan apa
     * adanya (tetap satu baris di pemanggil).
     */
    fun decisionLine(trail: String?): String? {
        val raw = trail?.trim()?.takeIf { it.isNotBlank() } ?: return null
        val stripped = raw.replace(
            Regex("^(Disetujui|Ditolak|Dibatalkan|Disahkan) oleh\\s+",
                RegexOption.IGNORE_CASE), "")
        return if (stripped != raw) "oleh $stripped" else raw
    }

    /**
     * Ikon kategori kontekstual dari judul/kategori item; fallback
     * ikon fitur. "Makan" tidak lagi memakai grafik generik.
     */
    fun categoryIcon(title: String, fields: List<Pair<String, String>>,
                     fallback: Int): Int {
        val hay = (title + " " + fields.joinToString(" ") {
            "${it.first} ${it.second}"
        }).lowercase()
        return when {
            listOf("makan", "kopi", "konsumsi", "snack", "catering")
                .any { it in hay } -> R.drawable.ic3d_coffee
            listOf("transport", "bensin", "bbm", "parkir", "tol ", "ojek",
                "taksi", "perjalanan", "dinas luar")
                .any { it in hay } -> R.drawable.ic3d_building
            listOf("kesehatan", "obat", "dokter", "klinik", "bpjs")
                .any { it in hay } -> R.drawable.ic3d_face
            listOf("atk", "alat tulis", "kertas", "tinta")
                .any { it in hay } -> R.drawable.ic3d_documents
            listOf("pulsa", "kuota", "internet", "telepon", "komunikasi")
                .any { it in hay } -> R.drawable.ic3d_chat
            listOf("pelatihan", "training", "kursus", "sertifikasi")
                .any { it in hay } -> R.drawable.ic3d_briefcase
            else -> fallback
        }
    }
}
