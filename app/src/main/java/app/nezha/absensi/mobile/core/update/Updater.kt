package app.nezha.absensi.mobile.core.update
import app.nezha.absensi.mobile.ui.common.showSafe
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import androidx.fragment.app.FragmentManager
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.ui.common.UpdateSheet
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject

/**
 * Updater seperti NurQalam: cek version.json di repo (update/), popup
 * sheet bila versionCode lebih baru, unduh dengan progres, pasang lewat
 * installer sistem, file APK dihapus setelah versi baru terpasang
 * (dibersihkan saat aplikasi dibuka dengan versionCode >= unduhan).
 */
object Updater {
    /** Fase unduhan update yang diamati sheet (persen di dalam app). */
    enum class Phase { IDLE, DOWNLOADING, DONE, FAILED }
    data class DownloadState(
        val phase: Phase = Phase.IDLE,
        val versionCode: Int = -1,
        val versionName: String = "",
        val percent: Int = -1,
        val downloaded: Long = 0,
        val total: Long = 0,
        val filePath: String? = null,
        val message: String? = null
    )
    private val _downloadState = MutableStateFlow(DownloadState())
    val downloadState: StateFlow<DownloadState> = _downloadState
    fun publishDownload(state: DownloadState) { _downloadState.value = state }

    private var lastShownCode = -1
    private var lastCheckAt = 0L
    private val client = OkHttpClient()

    fun check(
        context: Context,
        scope: CoroutineScope,
        fragmentManager: FragmentManager,
        force: Boolean = false,
        onUpToDate: (() -> Unit)? = null
    ) {
        cleanupInstalled(context)
        val now = System.currentTimeMillis()
        if (!force && now - lastCheckAt < 45_000) return
        lastCheckAt = now
        scope.launch {
            val info = withContext(Dispatchers.IO) {
                runCatching {
                    val request = Request.Builder()
                        .url("${BuildConfig.UPDATE_URL}?t=$now")
                        .header("Cache-Control", "no-cache")
                        .build()
                    client.newCall(request).execute().use { response ->
                        val json = JSONObject(response.body?.string().orEmpty())
                        Triple(json.optInt("versionCode"), json.optString("versionName"),
                            json.optString("apkUrl"))
                    }
                }.getOrNull()
            }
            if (info == null) { if (force) onUpToDate?.invoke(); return@launch }
            val (code, name, apkUrl) = info
            if (code <= BuildConfig.VERSION_CODE || apkUrl.isBlank()) {
                onUpToDate?.invoke(); return@launch
            }
            // version.json bisa live sebelum aset rilis terunggah:
            // pastikan APK benar-benar ada sebelum menawarkan,
            // supaya pengguna tidak menabrak unduhan 404.
            val assetReady = withContext(Dispatchers.IO) {
                runCatching {
                    val head = Request.Builder().url(apkUrl)
                        .head().build()
                    client.newCall(head).execute().use { it.isSuccessful }
                }.getOrDefault(false)
            }
            if (!assetReady) {
                // Jujur saat cek manual; diam saat cek otomatis
                // (akan dicoba lagi pada cek berikutnya).
                if (force) onUpToDate?.invoke()
                lastCheckAt = 0L
                return@launch
            }
            if (!force && code == lastShownCode) return@launch
            if (fragmentManager.isStateSaved) return@launch
            if (fragmentManager.findFragmentByTag("update") != null) return@launch
            lastShownCode = code
            UpdateSheet.newInstance(code, name, apkUrl).showSafe(fragmentManager, "update")
        }
    }

    /** Unduh APK ke cache dengan progres 0..100; file siap dipasang. */
    suspend fun download(
        context: Context, versionCode: Int, versionName: String, apkUrl: String,
        onProgress: (percent: Int, downloaded: Long, total: Long) -> Unit
    ): File = withContext(Dispatchers.IO) {
        val dir = File(context.cacheDir, "updates").apply { mkdirs() }
        val file = File(dir, "e-absensi-v$versionName.apk")
        val request = Request.Builder().url(apkUrl).build()
        client.newCall(request).execute().use { response ->
            check(response.isSuccessful) {
                if (response.code == 404)
                    "File pembaruan belum tersedia di server. " +
                        "Coba lagi beberapa menit lagi ya."
                else "Unduhan gagal (HTTP ${response.code}). Coba lagi ya."
            }
            val body = response.body ?: error("Unduhan kosong")
            val total = body.contentLength()
            var downloaded = 0L
            var lastPercent = -2
            var lastEmitAt = 0L
            body.byteStream().use { input ->
                file.outputStream().use { output ->
                    val buffer = ByteArray(64 * 1024)
                    while (true) {
                        val read = input.read(buffer)
                        if (read < 0) break
                        output.write(buffer, 0, read)
                        downloaded += read
                        val percent = if (total > 0)
                            (downloaded * 100 / total).toInt() else -1
                        // Granular: kabari UI/notifikasi hanya saat persen
                        // berubah (atau 300ms untuk ukuran tak diketahui),
                        // bukan tiap potongan 64KB.
                        val nowMs = System.currentTimeMillis()
                        if (percent != lastPercent || nowMs - lastEmitAt >= 300) {
                            lastPercent = percent; lastEmitAt = nowMs
                            withContext(Dispatchers.Main) {
                                onProgress(percent, downloaded, total)
                            }
                        }
                    }
                }
            }
            withContext(Dispatchers.Main) {
                onProgress(if (total > 0) 100 else -1, downloaded, total)
            }
        }
        context.getSharedPreferences("updater", Context.MODE_PRIVATE).edit()
            .putInt("pending_code", versionCode)
            .putString("pending_file", file.absolutePath)
            .apply()
        file
    }

    /** File update yang sudah selesai diunduh (bila ada & lebih baru). */
    fun downloadedFile(context: Context): File? {
        val prefs = context.getSharedPreferences("updater", Context.MODE_PRIVATE)
        val code = prefs.getInt("pending_code", -1)
        if (code <= BuildConfig.VERSION_CODE) return null
        val path = prefs.getString("pending_file", null) ?: return null
        return File(path).takeIf { it.exists() && it.length() > 0 }
    }

    /** Buka installer sistem; minta izin pasang bila belum diberikan. */
    fun install(context: Context, file: File): Boolean {
        if (Build.VERSION.SDK_INT >= 26 &&
            !context.packageManager.canRequestPackageInstalls()) {
            runCatching {
                context.startActivity(Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + context.packageName)
                ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
            return false
        }
        val uri = FileProvider.getUriForFile(
            context, context.packageName + ".fileprovider", file)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        runCatching { context.startActivity(intent) }
            .onFailure { return false }
        return true
    }

    /** Hapus APK unduhan setelah versi baru benar-benar terpasang. */
    fun cleanupInstalled(context: Context) {
        val prefs = context.getSharedPreferences("updater", Context.MODE_PRIVATE)
        val pending = prefs.getInt("pending_code", -1)
        if (pending in 0..BuildConfig.VERSION_CODE) {
            prefs.getString("pending_file", null)?.let { runCatching { File(it).delete() } }
            prefs.edit().clear().apply()
        }
        // Sisa unduhan lama yang versinya sudah terlewati ikut dibersihkan.
        File(context.cacheDir, "updates").listFiles()?.forEach { file ->
            if (pending < 0 && System.currentTimeMillis() - file.lastModified() > 7L * 24 * 3600 * 1000)
                runCatching { file.delete() }
        }
    }
}
