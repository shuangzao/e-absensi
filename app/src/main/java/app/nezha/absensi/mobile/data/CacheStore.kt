package app.nezha.absensi.mobile.data
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import com.google.gson.Gson
import com.google.gson.JsonElement
import com.google.gson.JsonObject
import com.google.gson.JsonParser
import dagger.hilt.android.qualifiers.ApplicationContext
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Cache respons terakhir: layar tampil seketika, lalu disegarkan server.
 *
 * Keamanan (audit v0.2.0): isi terenkripsi AES-256-GCM dengan kunci
 * Android Keystore (tidak pernah keluar perangkat), setiap entri
 * terikat user id + role pemiliknya dan punya TTL. Cache lama
 * plaintext (api_cache) dihapus saat pertama kali dibuka. Nominal
 * gaji tidak pernah masuk cache (dipotong di Repository sebelum
 * save); enkripsi ini lapisan kedua untuk data HR/pribadi lain.
 */
@Singleton class CacheStore @Inject constructor(@ApplicationContext context: Context) {
    private val prefs = context.getSharedPreferences("api_cache_v2", Context.MODE_PRIVATE)
    private val gson = Gson()
    /** Hasil parse terakhir per kunci: load berulang tidak parse ulang
     *  di main thread (Infinix). */
    private val memory = mutableMapOf<String, JsonElement>()

    @Volatile private var scopeUserId: Long = 0
    @Volatile private var scopeRole: String? = null

    init {
        // Buang cache plaintext lama beserta nominal gaji di dalamnya.
        runCatching {
            context.getSharedPreferences("api_cache", Context.MODE_PRIVATE)
                .edit().clear().apply()
        }
    }

    /** Ikat cache ke pengguna aktif; entri milik user/role lain
     *  dianggap tidak ada dan dihapus saat dibaca. */
    fun setUserScope(userId: Long, role: String?) {
        if (userId != 0L) scopeUserId = userId
        if (!role.isNullOrBlank()) scopeRole = role
    }

    fun save(key: String, value: JsonElement) {
        memory[key] = value
        val envelope = JsonObject().apply {
            addProperty("u", scopeUserId)
            addProperty("r", scopeRole ?: "")
            addProperty("ts", System.currentTimeMillis())
            add("data", value)
        }
        val encrypted = runCatching { encrypt(gson.toJson(envelope)) }
            .getOrNull() ?: return
        prefs.edit().putString(key, encrypted).apply()
    }

    fun load(key: String): JsonElement? {
        memory[key]?.let { return it }
        val raw = prefs.getString(key, null) ?: return null
        val envelope = runCatching {
            JsonParser.parseString(decrypt(raw)).asJsonObject
        }.getOrNull() ?: run {
            prefs.edit().remove(key).apply(); return null
        }
        val ownerId = envelope.get("u")?.takeIf { it.isJsonPrimitive }
            ?.asLong ?: 0
        val ownerRole = envelope.get("r")?.takeIf { it.isJsonPrimitive }
            ?.asString.orEmpty()
        val savedAt = envelope.get("ts")?.takeIf { it.isJsonPrimitive }
            ?.asLong ?: 0
        // Scope belum diketahui (cold start): adopsi pemilik entri
        // agar entri lain tetap terikat user yang sama.
        if (scopeUserId == 0L && ownerId != 0L) {
            scopeUserId = ownerId
            if (ownerRole.isNotBlank()) scopeRole = ownerRole
        }
        val foreign = (ownerId != 0L && scopeUserId != 0L &&
            ownerId != scopeUserId) ||
            (ownerRole.isNotBlank() && !scopeRole.isNullOrBlank() &&
                ownerRole != scopeRole)
        if (foreign || System.currentTimeMillis() - savedAt > ttlMs(key)) {
            prefs.edit().remove(key).apply()
            return null
        }
        val data = envelope.get("data") ?: return null
        memory[key] = data
        return data
    }

    fun clear() {
        memory.clear()
        scopeUserId = 0
        scopeRole = null
        prefs.edit().clear().apply()
    }

    /** TTL per jenis data: HR/payroll pendek, kalender panjang. */
    private fun ttlMs(key: String): Long = when {
        key == "payroll" || key.startsWith("hr_") -> 30L * 60 * 1000
        key.startsWith("holidays_") -> 7L * 24 * 3600 * 1000
        else -> 12L * 3600 * 1000
    }

    private fun secretKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (keyStore.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry)
            ?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(
            KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return generator.generateKey()
    }

    private fun encrypt(plain: String): String {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        val iv = cipher.iv
        val body = cipher.doFinal(plain.toByteArray(Charsets.UTF_8))
        return Base64.encodeToString(iv, Base64.NO_WRAP) + ":" +
            Base64.encodeToString(body, Base64.NO_WRAP)
    }

    private fun decrypt(stored: String): String {
        val parts = stored.split(":", limit = 2)
        require(parts.size == 2) { "format cache tidak dikenal" }
        val iv = Base64.decode(parts[0], Base64.NO_WRAP)
        val body = Base64.decode(parts[1], Base64.NO_WRAP)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(128, iv))
        return String(cipher.doFinal(body), Charsets.UTF_8)
    }

    private companion object { const val KEY_ALIAS = "eabsensi_cache_key" }
}
