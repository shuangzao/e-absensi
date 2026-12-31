package app.nezha.absensi.mobile.core.face

import android.graphics.Bitmap

/**
 * Hook deteksi rokok pada foto wajah/absen — BELUM AKTIF.
 *
 * Status jujur v0.2.0: belum ada model deteksi rokok yang lisensinya
 * aman untuk aplikasi ini. Model YOLO yang umum tersedia berlisensi
 * AGPL, yang tidak boleh dimasukkan tanpa keputusan lisensi eksplisit
 * pemilik produk, jadi sengaja TIDAK ditambahkan. Interface ini
 * disiapkan supaya model berlisensi permisif (mis. Apache-2.0/MIT,
 * atau model latih sendiri) bisa dipasang nanti tanpa mengubah
 * pemanggil: cukup ganti [active] dengan implementasi nyata.
 *
 * Selama [NoOpSmokingDetector] yang aktif, aplikasi tidak mengklaim
 * bisa mendeteksi rokok dan tidak menolak foto atas dasar ini.
 */
interface SmokingDetector {
    /** true bila implementasi nyata terpasang dan siap menilai. */
    val isActive: Boolean

    /**
     * Nilai satu frame/foto. Balikan null = tidak bisa dinilai
     * (detektor belum aktif / frame tidak layak), bukan "aman".
     */
    fun detect(bitmap: Bitmap): Result?

    data class Result(
        val smokingDetected: Boolean,
        val confidence: Float
    )

    companion object {
        /** Detektor aktif saat ini: belum ada (lihat catatan lisensi). */
        val active: SmokingDetector = NoOpSmokingDetector
    }
}

/** Implementasi kosong: tidak menilai apa pun, tidak mengarang hasil. */
object NoOpSmokingDetector : SmokingDetector {
    override val isActive: Boolean = false
    override fun detect(bitmap: Bitmap): SmokingDetector.Result? = null
}
