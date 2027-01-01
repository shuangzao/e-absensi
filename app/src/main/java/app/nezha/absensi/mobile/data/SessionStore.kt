package app.nezha.absensi.mobile.data
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import dagger.hilt.android.qualifiers.ApplicationContext
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

private val Context.dataStore by preferencesDataStore("session")

/**
 * Token sesi terenkripsi AES-256-GCM kunci Android Keystore
 * (audit v0.2.8; sebelumnya plaintext di DataStore). Nilai lama
 * tanpa prefix "enc1:" dibaca apa adanya sekali (migrasi lunak,
 * sesi tidak putus saat update) dan terenkripsi pada save berikut.
 * Dekripsi gagal = null, pengguna login ulang secara jujur.
 */
@Singleton class SessionStore @Inject constructor(
    @ApplicationContext private val context: Context
) {
    private val tokenKey = stringPreferencesKey("token")
    val token: Flow<String?> = context.dataStore.data.map { prefs ->
        prefs[tokenKey]?.let { stored ->
            if (stored.startsWith(PREFIX)) {
                runCatching { decrypt(stored.removePrefix(PREFIX)) }
                    .getOrNull()
            } else stored
        }
    }
    @Volatile var cachedToken: String? = null
    suspend fun save(token: String) {
        cachedToken = token
        val stored = runCatching { PREFIX + encrypt(token) }
            .getOrElse { token }
        context.dataStore.edit { it[tokenKey] = stored }
    }
    suspend fun clear() {
        cachedToken = null
        context.dataStore.edit { it.remove(tokenKey) }
    }

    private fun secretKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore")
            .apply { load(null) }
        (keyStore.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry)
            ?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(
            KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or
                    KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(
                    KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build())
        return generator.generateKey()
    }

    private fun encrypt(plain: String): String {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        val body = cipher.doFinal(plain.toByteArray(Charsets.UTF_8))
        return Base64.encodeToString(cipher.iv, Base64.NO_WRAP) + ":" +
            Base64.encodeToString(body, Base64.NO_WRAP)
    }

    private fun decrypt(stored: String): String {
        val parts = stored.split(":", limit = 2)
        require(parts.size == 2) { "format token tidak dikenal" }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(
            Cipher.DECRYPT_MODE, secretKey(),
            GCMParameterSpec(128, Base64.decode(parts[0], Base64.NO_WRAP)))
        return String(
            cipher.doFinal(Base64.decode(parts[1], Base64.NO_WRAP)),
            Charsets.UTF_8)
    }

    private companion object {
        const val KEY_ALIAS = "eabsensi_session_key"
        const val PREFIX = "enc1:"
    }
}
