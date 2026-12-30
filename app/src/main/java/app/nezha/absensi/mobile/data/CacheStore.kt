package app.nezha.absensi.mobile.data
import android.content.Context
import com.google.gson.Gson
import com.google.gson.JsonElement
import com.google.gson.JsonParser
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton

/** Cache respons terakhir: layar tampil seketika, lalu disegarkan server. */
@Singleton class CacheStore @Inject constructor(@ApplicationContext context: Context) {
    private val prefs = context.getSharedPreferences("api_cache", Context.MODE_PRIVATE)
    private val gson = Gson()
    fun save(key: String, value: JsonElement) {
        prefs.edit().putString(key, gson.toJson(value)).apply()
    }
    fun load(key: String): JsonElement? = runCatching {
        prefs.getString(key, null)?.let { JsonParser.parseString(it) }
    }.getOrNull()
    fun clear() { prefs.edit().clear().apply() }
}
