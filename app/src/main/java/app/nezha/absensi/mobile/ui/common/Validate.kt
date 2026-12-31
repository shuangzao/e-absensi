package app.nezha.absensi.mobile.ui.common

import android.text.Editable
import android.text.TextWatcher
import android.util.Patterns
import android.widget.EditText

/**
 * Validasi semua input form E-ABSENSI, satu tempat.
 * Setiap field: error inline di field-nya (bukan cuma toast),
 * fokus pindah ke field salah, goyang kecil, error hilang saat
 * pengguna memperbaiki. Aturan sama di semua form.
 */
object Validate {
    const val REASON_MIN = 5
    const val TEXT_MAX = 500

    fun name(v: String): String? = when {
        v.isBlank() -> "Nama wajib diisi"
        v.length < 3 -> "Nama minimal 3 karakter"
        v.length > 80 -> "Nama maksimal 80 karakter"
        !v.all { it.isLetter() || it.isWhitespace() || it in ".'-" } ->
            "Nama hanya boleh huruf"
        else -> null
    }

    fun email(v: String): String? = when {
        v.isBlank() -> "Email wajib diisi"
        v.length > 254 || !Patterns.EMAIL_ADDRESS.matcher(v).matches() ->
            "Format email belum benar"
        else -> null
    }

    /** Login: minimal lama 6 (akun lama tidak terkunci). Daftar: 8+. */
    fun password(v: String, register: Boolean): String? = when {
        v.isEmpty() -> "Kata sandi wajib diisi"
        register && v.length < 8 -> "Kata sandi minimal 8 karakter"
        !register && v.length < 6 -> "Kata sandi minimal 6 karakter"
        v.length > 72 -> "Kata sandi maksimal 72 karakter"
        register && v.none { it.isLetter() } -> "Kata sandi harus ada hurufnya"
        register && v.none { it.isDigit() } -> "Kata sandi harus ada angkanya"
        else -> null
    }

    /** Telepon opsional; kalau diisi harus nomor Indonesia masuk akal. */
    fun phone(v: String): String? {
        if (v.isBlank()) return null
        val digits = v.filter { it.isDigit() }
        return when {
            !v.all { it.isDigit() || it in "+ -()" } -> "Nomor telepon belum benar"
            digits.length !in 9..15 -> "Nomor telepon 9–15 digit"
            !(digits.startsWith("08") || digits.startsWith("628")) ->
                "Nomor harus diawali 08 atau +628"
            else -> null
        }
    }

    fun address(v: String): String? =
        if (v.length > 255) "Alamat maksimal 255 karakter" else null

    /** Alasan wajib (izin/lembur/tukar shift/luar jam/penolakan). */
    fun reason(v: String, label: String = "Alasan"): String? = when {
        v.isBlank() -> "$label wajib diisi"
        v.length < REASON_MIN -> "$label minimal $REASON_MIN karakter, jelaskan singkat ya"
        v.length > TEXT_MAX -> "$label maksimal $TEXT_MAX karakter"
        else -> null
    }

    /** Catatan opsional: kosong boleh, kepanjangan tidak. */
    fun note(v: String): String? =
        if (v.length > TEXT_MAX) "Catatan maksimal $TEXT_MAX karakter" else null
}

/** Tampilkan error di field + fokus + goyang; kembalikan false. */
fun EditText.fieldError(message: String): Boolean {
    error = message
    requestFocus()
    val d = resources.displayMetrics.density
    animate().cancel()
    translationX = 0f
    animate().translationX(-6f * d).setDuration(60).withEndAction {
        animate().translationX(6f * d).setDuration(90).withEndAction {
            animate().translationX(0f).setDuration(70).start()
        }.start()
    }.start()
    return false
}

/** Error hilang begitu pengguna mengetik lagi. */
fun EditText.clearErrorOnType() {
    addTextChangedListener(object : TextWatcher {
        override fun afterTextChanged(s: Editable?) { error = null }
        override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
        override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
    })
}

/** true kalau valid; kalau tidak, error inline terpasang. */
fun EditText.check(message: String?): Boolean =
    message == null || fieldError(message)
