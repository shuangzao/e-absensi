package app.nezha.absensi.mobile.ui.common
sealed interface UiState<out T> {
    data object Loading : UiState<Nothing>
    data class Success<T>(val data: T) : UiState<T>
    data class Error(val message: String) : UiState<Nothing>
}
/**
 * Pesan error sesuai konteks: 401 saat login = email/sandi salah,
 * 401 di layar lain = sesi berakhir (bukan menyalahkan kata sandi).
 * Pemanggil login meneruskan context="login".
 */
fun Throwable.userMessage(context: String? = null): String {
    if (this is retrofit2.HttpException) {
        val body = runCatching { response()?.errorBody()?.string() }.getOrNull()
        val serverMessage = body?.let {
            runCatching {
                val json = org.json.JSONObject(it)
                json.optString("message").ifBlank {
                    // Validasi Laravel: errors -> pesan pertama.
                    val errors = json.optJSONObject("errors")
                    val key = errors?.keys()?.asSequence()?.firstOrNull()
                    key?.let { k -> errors.optJSONArray(k)?.optString(0) } ?: ""
                }
            }.getOrNull()
        }
        if (!serverMessage.isNullOrBlank()) return serverMessage
        return when (code()) {
            401 -> if (context == "login")
                "Email atau kata sandi salah."
            else "Sesi berakhir. Masuk lagi ya."
            403 -> "Akses ditolak server."
            404 -> "Data tidak ditemukan di server."
            409 -> "Data sudah ada."
            422 -> "Data yang dikirim belum valid."
            in 500..599 -> "Server bermasalah. Coba lagi sebentar."
            else -> "Permintaan gagal (HTTP ${code()})."
        }
    }
    return message?.takeIf { it.isNotBlank() && it.length < 120 }
        ?: "Tidak bisa terhubung ke server. Coba lagi."
}
