package app.nezha.absensi.mobile.ui.common

import android.content.Context
import android.content.Intent
import android.graphics.Typeface
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.data.model.Attachment
import app.nezha.absensi.mobile.data.model.AttachmentRules
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Bidang lampiran reusable v0.2.3 selaras backend:
 * - maks 5 MB; menu HR PDF/DOCX/JPG/PNG/WEBP, chat ditambah
 *   audio/video pendek (mode [chatMode]);
 * - error jenis/ukuran tampil inline, sheet tidak tertutup,
 *   lampiran sebelumnya tidak hilang karena pilihan baru gagal;
 * - hanya URI+nama/mime/size disimpan (tanpa Base64 besar);
 *   izin persistable URI diambil bila provider memberi, dan
 *   state disimpan ke SavedState form lewat [saveState] /
 *   dipulihkan [restoreState] sesudah recreation/process death;
 * - bila file/izin hilang saat pulih, pesan pilih ulang tampil
 *   inline dan field lain form tidak disentuh; kirim diblokir
 *   pemanggil lewat [hasLostAttachment] sampai dipilih ulang
 *   atau dihapus (tekan lama).
 *
 * Pemanggil mendaftarkan picker OpenDocument dan meneruskan Uri
 * ke [attach]; mime picker dari [pickerMimes].
 */
class AttachmentField(context: Context) : LinearLayout(context) {
    var onPickRequested: (() -> Unit)? = null
    /** Label bidang per menu, mis. "Bukti pengeluaran". */
    var fieldLabel: String = "Bukti pendukung"
        set(value) { field = value; refreshIdleText() }
    /** Wajib diisi: teks idle menyebut wajib, validasi di pemanggil. */
    var required: Boolean = false
        set(value) { field = value; refreshIdleText() }
    /** Chat boleh audio/video; menu HR hanya dokumen/gambar. */
    var chatMode: Boolean = false
        set(value) { field = value; refreshIdleText() }
    var attachment: Attachment? = null
        private set
    var preparing: Boolean = false
        private set
    /** Nama file yang gagal dipulihkan (izin/file hilang). */
    var lostName: String? = null
        private set
    val hasLostAttachment: Boolean get() = lostName != null
    /** Error inline terakhir (untuk pemanggil tersembunyi, mis. chat). */
    var lastError: String? = null
        private set

    private val title: TextView
    private val sub: TextView
    private val progress: ProgressBar
    private val action: TextView
    private var job: Job? = null
    private var scope: CoroutineScope? = null

    init {
        orientation = VERTICAL
        applyThreadsInputContainer()
        setPadding(dp(14), dp(12), dp(14), dp(12))
        val row = LinearLayout(context).apply {
            orientation = HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
        }
        val texts = LinearLayout(context).apply {
            orientation = VERTICAL
            layoutParams = LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f)
        }
        title = TextView(context).apply {
            text = "Bukti pendukung (opsional)"
            setTextAppearance(R.style.Text_Absensi_Secondary)
            setTextColor(themeColor(R.color.muted))
        }
        sub = TextView(context).apply {
            text = idleSubText()
            setTextAppearance(R.style.Text_Absensi_CaptionStrong)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
        }
        texts.addView(title); texts.addView(sub)
        action = TextView(context).apply {
            text = "Pilih"; setTextAppearance(R.style.Text_Absensi_Secondary)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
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
        setOnLongClickListener {
            if (attachment != null || hasLostAttachment) { clear(); true }
            else false
        }
    }

    fun bindScope(scope: CoroutineScope) { this.scope = scope }

    fun pickerMimes(): Array<String> =
        AttachmentRules.pickerMimes(chatMode)

    private fun idleSubText(): String =
        "${AttachmentRules.typeHint(chatMode)} · maks 5 MB"

    private fun onAction() {
        if (preparing) cancelPreparing()
        else onPickRequested?.invoke()
    }

    private fun refreshIdleText() {
        if (attachment == null && !preparing && !hasLostAttachment) {
            title.text = if (required) "$fieldLabel (wajib)"
                else "$fieldLabel (opsional)"
            sub.text = idleSubText()
            sub.setTextColor(themeColor(R.color.text))
            action.text = "Pilih"
        }
    }

    private fun showAttached(result: Attachment) {
        lastError = null
        title.text = "$fieldLabel terlampir · ketuk Ganti untuk " +
            "mengganti, tekan lama untuk menghapus"
        // Tanpa nama file/ukuran (perintah Dadan 2027-01-01):
        // nama panjang membungkus beberapa baris dan jelek.
        sub.text = "Lampiran terpilih · siap kirim"
        sub.setTextColor(themeColor(R.color.text))
        action.text = "Ganti"
    }

    private fun showError(message: String) {
        lastError = message
        title.text = if (attachment != null)
            "$fieldLabel sebelumnya tetap terlampir"
        else if (required) "$fieldLabel (wajib)"
        else "$fieldLabel (opsional)"
        sub.text = message
        sub.setTextColor(themeColor(R.color.live))
        action.text = if (hasLostAttachment) "Pilih ulang"
            else if (attachment != null) "Ganti" else "Pilih"
    }

    fun clear() {
        cancelPreparing()
        attachment = null
        lostName = null
        progress.isVisible = false
        refreshIdleText()
    }

    fun cancelPreparing() {
        job?.cancel(); job = null
        if (preparing) {
            preparing = false
            progress.isVisible = false
            val current = attachment
            when {
                current != null -> showAttached(current)
                hasLostAttachment -> showError(lostMessage())
                else -> {
                    sub.text = "Dibatalkan. Ketuk Pilih untuk mencoba lagi."
                    sub.setTextColor(themeColor(R.color.text))
                    action.text = "Pilih"
                }
            }
        }
    }

    private fun lostMessage(): String =
        "Lampiran tidak bisa diakses lagi " +
            "(izin/file hilang). Pilih ulang file-nya, atau tekan " +
            "lama untuk menghapus lampiran. Isian lain tetap aman."

    /** Simpan URI+nama/mime/size ke SavedState form. */
    fun saveState(outState: Bundle, prefix: String = "attachment") {
        val current = attachment
        outState.putString("${prefix}_uri", current?.uri)
        outState.putString("${prefix}_name",
            current?.name ?: lostName)
        outState.putString("${prefix}_mime", current?.mime)
        outState.putLong("${prefix}_size", current?.sizeBytes ?: -1)
        outState.putBoolean("${prefix}_lost", hasLostAttachment)
    }

    /**
     * Pulihkan dari SavedState: verifikasi file masih bisa dibaca
     * (izin persistable). Gagal = pesan pilih ulang inline,
     * bukan lampiran hilang diam-diam.
     */
    fun restoreState(state: Bundle?, prefix: String = "attachment") {
        if (state == null) return
        val uriText = state.getString("${prefix}_uri")
        val name = state.getString("${prefix}_name")
        if (uriText.isNullOrBlank()) {
            if (state.getBoolean("${prefix}_lost") && !name.isNullOrBlank()) {
                lostName = name
                showError(lostMessage())
            }
            return
        }
        val saved = Attachment(
            name = name ?: "lampiran",
            mime = state.getString("${prefix}_mime") ?: "",
            uri = uriText,
            sizeBytes = state.getLong("${prefix}_size", -1))
        val sc = scope
        if (sc == null) {
            // Belum ada scope: tampilkan dulu, verifikasi saat
            // unggah akan gagal jujur bila izin hilang.
            attachment = saved
            showAttached(saved)
            return
        }
        preparing = true
        progress.isVisible = true
        progress.isIndeterminate = true
        sub.text = "Memeriksa lampiran ${saved.name}…"
        action.text = "Batal"
        job = sc.launch {
            val verified = runCatching {
                verifyReadable(Uri.parse(saved.uri), saved)
            }
            preparing = false
            progress.isIndeterminate = false
            progress.isVisible = false
            verified.onSuccess { result ->
                attachment = result
                lostName = null
                showAttached(result)
            }.onFailure { e ->
                if (e is CancellationException) return@onFailure
                attachment = null
                lostName = saved.name
                showError(lostMessage())
            }
        }
    }

    /** Periksa file pilihan: metadata + aliran terbaca + batas. */
    fun attach(uri: Uri) {
        val sc = scope ?: return
        cancelPreparing()
        // Izin persistable agar URI tetap sah sesudah process
        // death; provider yang tidak memberi tidak menggagalkan
        // pilihan saat ini (error jujur muncul saat pulih/unggah).
        runCatching {
            context.contentResolver.takePersistableUriPermission(
                uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        preparing = true
        progress.isVisible = true
        progress.isIndeterminate = false
        progress.progress = 0
        action.text = "Batal"
        sub.text = "Memeriksa file… 0%"
        sub.setTextColor(themeColor(R.color.text))
        job = sc.launch {
            runCatching { readAttachment(uri) { percent ->
                progress.progress = percent
                sub.text = "Memeriksa file… $percent%"
            } }.onSuccess { result ->
                preparing = false
                attachment = result
                lostName = null
                progress.progress = 100
                showAttached(result)
                postDelayed({ if (!preparing) progress.isVisible = false }, 600)
            }.onFailure { e ->
                preparing = false
                if (e is CancellationException) return@onFailure
                progress.isVisible = false
                showError(e.message
                    ?: "File tidak bisa dibaca. Coba file lain.")
            }
        }
    }

    private suspend fun verifyReadable(uri: Uri,
                                       saved: Attachment): Attachment {
        // Baca ulang metadata+aliran; nama/mime tersimpan dipakai
        // bila provider tidak lagi memberi metadata lengkap.
        return readAttachment(uri, fallbackName = saved.name,
            fallbackMime = saved.mime) { }
    }

    private suspend fun readAttachment(
        uri: Uri, fallbackName: String? = null,
        fallbackMime: String? = null,
        onProgress: (Int) -> Unit
    ): Attachment = withContext(Dispatchers.IO) {
        val resolver = context.contentResolver
        var name = fallbackName ?: "lampiran"
        var size = -1L
        runCatching {
            resolver.query(uri, null, null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIdx = cursor.getColumnIndex(
                        OpenableColumns.DISPLAY_NAME)
                    val sizeIdx = cursor.getColumnIndex(
                        OpenableColumns.SIZE)
                    if (nameIdx >= 0) {
                        cursor.getString(nameIdx)
                            ?.takeIf { it.isNotBlank() }?.let { name = it }
                    }
                    if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                        size = cursor.getLong(sizeIdx)
                    }
                }
            }
        }
        val claimedMime = runCatching { resolver.getType(uri) }
            .getOrNull() ?: fallbackMime
        AttachmentRules.validate(name, claimedMime, size, chatMode)
            ?.let { throw IllegalArgumentException(it) }
        val mime = AttachmentRules.canonicalMime(name, claimedMime)
            ?: throw IllegalArgumentException(
                "Jenis file tidak didukung. Pakai " +
                    "${AttachmentRules.typeHint(chatMode)}.")
        // Aliran dihitung tanpa disimpan: tegakkan maks 5 MB walau
        // metadata ukuran tidak tersedia, tanpa Base64 di memori.
        val input = runCatching { resolver.openInputStream(uri) }
            .getOrNull()
            ?: throw IllegalArgumentException(
                "File tidak bisa dibuka. Pilih ulang file-nya.")
        val buffer = ByteArray(32 * 1024)
        var read = 0L
        input.use {
            while (true) {
                ensureActive()
                val n = it.read(buffer)
                if (n < 0) break
                read += n
                if (read > AttachmentRules.MAX_BYTES) {
                    throw IllegalArgumentException(
                        "File terlalu besar. Maksimal 5 MB.")
                }
                val percent = if (size > 0)
                    ((read * 100) / size).toInt().coerceIn(0, 100)
                else (read / 1024).toInt().coerceIn(0, 99)
                withContext(Dispatchers.Main) { onProgress(percent) }
            }
        }
        if (read == 0L) throw IllegalArgumentException(
            "File kosong. Pilih file lain.")
        withContext(Dispatchers.Main) { onProgress(100) }
        Attachment(name, mime, uri.toString(), read)
    }

    /** Saat sheet mengirim: progres tak tentu + teks menunggu. */
    fun setSending(sending: Boolean) {
        if (attachment == null && !preparing) return
        progress.isVisible = sending || preparing
        progress.isIndeterminate = sending
        if (sending) {
            sub.text = "Mengunggah ${attachment?.name ?: "lampiran"}… " +
                "jangan tutup dulu"
        } else if (attachment != null) {
            showAttached(attachment!!)
        }
        action.isEnabled = !sending
        action.alpha = if (sending) 0.4f else 1f
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    companion object {
        const val MAX_BYTES = AttachmentRules.MAX_BYTES
    }
}
