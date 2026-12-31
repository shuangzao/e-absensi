package app.nezha.absensi.mobile.ui.common
import android.content.Context
import android.graphics.Typeface
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.data.model.Attachment
import java.io.ByteArrayOutputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Bidang bukti pengajuan opsional (gambar/PDF/DOCX), reusable:
 * nama file, progres persen saat dibaca+dikodekan, batal/ganti,
 * error jujur (jenis/ukuran) tanpa menutup sheet.
 * Pemanggil mendaftarkan picker dan meneruskan Uri ke [attach].
 */
class AttachmentField(context: Context) : LinearLayout(context) {
    var onPickRequested: (() -> Unit)? = null
    var attachment: Attachment? = null
        private set
    var preparing: Boolean = false
        private set

    private val title: TextView
    private val sub: TextView
    private val progress: ProgressBar
    private val action: TextView
    private var job: Job? = null
    private var scope: CoroutineScope? = null

    init {
        orientation = VERTICAL
        setBackgroundResource(R.drawable.bg_input)
        setPadding(dp(14), dp(12), dp(14), dp(12))
        val row = LinearLayout(context).apply {
            orientation = HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
        }
        val texts = LinearLayout(context).apply {
            orientation = VERTICAL
            layoutParams = LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f)
        }
        title = TextView(context).apply {
            text = "Bukti pendukung (opsional)"; setTextAppearance(R.style.Text_Absensi_Secondary)
            setTextColor(themeColor(R.color.muted))
        }
        sub = TextView(context).apply {
            text = "Gambar, PDF, atau DOCX · maks 8 MB"; setTextAppearance(R.style.Text_Absensi_CaptionStrong)
            setTextColor(themeColor(R.color.text)); setTypeface(typeface, Typeface.BOLD)
        }
        texts.addView(title); texts.addView(sub)
        action = TextView(context).apply {
            text = "Pilih"; setTextAppearance(R.style.Text_Absensi_Secondary)
            setTextColor(themeColor(R.color.text)); setTypeface(typeface, Typeface.BOLD)
            setPadding(dp(12), dp(8), dp(4), dp(8))
            isClickable = true; isFocusable = true
            setOnClickListener { onAction() }
        }
        row.addView(texts); row.addView(action)
        addView(row)
        progress = ProgressBar(context, null,
            android.R.attr.progressBarStyleHorizontal).apply {
            max = 100; isVisible = false
            layoutParams = LayoutParams(LayoutParams.MATCH_PARENT, dp(6))
                .apply { topMargin = dp(10) }
        }
        addView(progress)
    }

    fun bindScope(scope: CoroutineScope) { this.scope = scope }

    private fun onAction() {
        when {
            preparing -> cancelPreparing()
            attachment != null -> {
                // Sudah ada bukti: ketuk = ganti; hapus lewat tekan lama
                // juga disediakan tombol teks di subjudul? Pakai dua aksi:
                // ketuk ganti, dan clear() dipanggil pemanggil bila perlu.
                onPickRequested?.invoke()
            }
            else -> onPickRequested?.invoke()
        }
    }

    /** Hapus bukti terpilih (tombol Batal pada baris bukti). */
    fun clear() {
        cancelPreparing()
        attachment = null
        title.text = "Bukti pendukung (opsional)"
        sub.text = "Gambar, PDF, atau DOCX · maks 8 MB"
        sub.setTextColor(themeColor(R.color.text))
        action.text = "Pilih"
        progress.isVisible = false
    }

    fun cancelPreparing() {
        job?.cancel(); job = null
        if (preparing) {
            preparing = false
            progress.isVisible = false
            if (attachment == null) {
                sub.text = "Dibatalkan. Ketuk Pilih untuk mencoba lagi."
                action.text = "Pilih"
            }
        }
    }

    /** Baca file bertahap (progres persen nyata) lalu base64. */
    fun attach(uri: Uri) {
        val sc = scope ?: return
        cancelPreparing()
        preparing = true
        attachment = null
        progress.isVisible = true
        progress.progress = 0
        action.text = "Batal"
        sub.text = "Membaca file… 0%"
        job = sc.launch {
            runCatching { readAttachment(uri) { percent ->
                progress.progress = percent
                sub.text = "Menyiapkan bukti… $percent%"
            } }.onSuccess { result ->
                preparing = false
                attachment = result
                progress.progress = 100
                title.text = "Bukti terlampir · Ganti untuk mengganti, tekan lama untuk menghapus"
                sub.text = "${result.name} · ${formatSize(result.sizeBytes)} · siap kirim"
                sub.setTextColor(themeColor(R.color.text))
                action.text = "Ganti"
                // Progress selesai disembunyikan sesaat kemudian.
                postDelayed({ if (!preparing) progress.isVisible = false }, 600)
            }.onFailure { e ->
                preparing = false
                if (e is kotlinx.coroutines.CancellationException) return@onFailure
                progress.isVisible = false
                sub.text = e.message ?: "File tidak bisa dibaca. Coba file lain."
                sub.setTextColor(themeColor(R.color.live))
                action.text = "Pilih"
            }
        }
    }

    private suspend fun readAttachment(
        uri: Uri, onProgress: (Int) -> Unit
    ): Attachment = withContext(Dispatchers.IO) {
        val resolver = context.contentResolver
        val mime = resolver.getType(uri)?.lowercase()
            ?: throw IllegalArgumentException(
                "Jenis file tidak dikenali. Pakai gambar, PDF, atau DOCX.")
        val allowed = mime.startsWith("image/") ||
            mime == "application/pdf" ||
            mime == "application/vnd.openxmlformats-officedocument.wordprocessingml.document" ||
            mime == "application/msword"
        if (!allowed) throw IllegalArgumentException(
            "Jenis file tidak didukung ($mime). Pakai gambar, PDF, atau DOCX.")
        var name = "bukti"
        var size = -1L
        resolver.query(uri, null, null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                if (nameIdx >= 0) name = cursor.getString(nameIdx) ?: name
                if (sizeIdx >= 0 && !cursor.isNull(sizeIdx))
                    size = cursor.getLong(sizeIdx)
            }
        }
        if (size > MAX_BYTES) throw IllegalArgumentException(
            "File terlalu besar (${formatSize(size)}). Maksimal 8 MB.")
        val input = resolver.openInputStream(uri)
            ?: throw IllegalArgumentException("File tidak bisa dibuka.")
        val output = ByteArrayOutputStream()
        val buffer = ByteArray(32 * 1024)
        var read = 0L
        input.use {
            while (true) {
                ensureActive()
                val n = it.read(buffer)
                if (n < 0) break
                output.write(buffer, 0, n)
                read += n
                if (read > MAX_BYTES) throw IllegalArgumentException(
                    "File terlalu besar. Maksimal 8 MB.")
                val percent = if (size > 0)
                    ((read * 90) / size).toInt().coerceIn(0, 90)
                else (read / 1024).toInt().coerceIn(0, 90)
                withContext(Dispatchers.Main) { onProgress(percent) }
            }
        }
        if (read == 0L) throw IllegalArgumentException("File kosong.")
        val base64 = Base64.encodeToString(output.toByteArray(), Base64.NO_WRAP)
        withContext(Dispatchers.Main) { onProgress(100) }
        Attachment(name, mime, base64, read)
    }

    /** Saat sheet mengirim: progres jadi tak tentu + teks menunggu. */
    fun setSending(sending: Boolean) {
        if (attachment == null && !preparing) return
        progress.isVisible = sending || preparing
        progress.isIndeterminate = sending
        if (sending) sub.text = "Mengirim bukti ${attachment?.name ?: ""}… jangan tutup dulu"
        else if (attachment != null)
            sub.text = "${attachment!!.name} · ${formatSize(attachment!!.sizeBytes)} · siap kirim"
        action.isEnabled = !sending
        action.alpha = if (sending) 0.4f else 1f
    }

    private fun formatSize(bytes: Long): String = when {
        bytes >= 1_000_000 -> String.format("%.1f MB", bytes / 1_000_000.0)
        bytes >= 1_000 -> "${bytes / 1_000} KB"
        else -> "$bytes B"
    }
    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()
    companion object { const val MAX_BYTES = 8L * 1024 * 1024 }
}
