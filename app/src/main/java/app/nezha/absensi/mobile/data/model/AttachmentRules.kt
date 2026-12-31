package app.nezha.absensi.mobile.data.model

/**
 * Aturan lampiran v0.2.3 selaras backend (murni, bisa diunit-test):
 * unggahan generik POST /api/uploads maks 5 MB; menu HR hanya
 * PDF/DOCX/JPG/PNG/WEBP, chat ditambah audio/video pendek
 * (MP3/OGG/WAV/M4A/MP4). Purpose kanonik singular per menu;
 * purpose yang salah ditolak server, jadi pemetaan resource ->
 * purpose dipusatkan di sini, bukan ditebak per layar.
 */
object AttachmentRules {
    const val MAX_BYTES = 5L * 1024 * 1024

    /** Ekstensi diterima menu HR (backend upload_extensions_for). */
    val hrExtensions = listOf("pdf", "docx", "jpg", "png", "webp")
    /** Ekstensi diterima chat: HR + audio/video pendek. */
    val chatExtensions = hrExtensions +
        listOf("mp3", "ogg", "wav", "m4a", "mp4")

    private val mimeByExtension = mapOf(
        "pdf" to "application/pdf",
        "docx" to "application/vnd.openxmlformats-officedocument" +
            ".wordprocessingml.document",
        "jpg" to "image/jpeg",
        "jpeg" to "image/jpeg",
        "png" to "image/png",
        "webp" to "image/webp",
        "mp3" to "audio/mpeg",
        "ogg" to "audio/ogg",
        "wav" to "audio/wav",
        "m4a" to "audio/mp4",
        "mp4" to "video/mp4"
    )

    /** Mime picker OpenDocument eksplisit per jenis berkas. */
    fun pickerMimes(chat: Boolean): Array<String> {
        val hr = arrayOf(
            "image/jpeg", "image/png", "image/webp",
            "application/pdf",
            "application/vnd.openxmlformats-officedocument" +
                ".wordprocessingml.document")
        return if (!chat) hr else hr + arrayOf(
            "audio/mpeg", "audio/ogg", "audio/wav", "audio/x-wav",
            "audio/mp4", "audio/x-m4a", "video/mp4")
    }

    fun extensionOf(name: String?): String =
        name?.substringAfterLast('.', "")?.lowercase()?.trim().orEmpty()

    /**
     * Mime kanonik dari klaim provider + ekstensi nama. Provider
     * kadang memberi octet-stream/kosong untuk DOCX/WEBP; ekstensi
     * yang dikenal dipakai. Mime klaim yang bertentangan dengan
     * ekstensi ditolak backend, jadi kembalikan null (tidak valid)
     * bila keduanya dikenal tetapi berbeda keluarga.
     */
    fun canonicalMime(name: String?, claimedMime: String?): String? {
        val ext = extensionOf(name)
        val byExt = mimeByExtension[ext]
        val claimed = claimedMime?.substringBefore(';')?.trim()
            ?.lowercase()?.takeIf { it.isNotBlank() }
            ?.let { if (it == "image/jpg") "image/jpeg" else it }
        return when {
            claimed == null || claimed == "application/octet-stream" -> byExt
            byExt == null -> claimed
            claimed == byExt -> claimed
            // Alias wav/m4a dari provider Android yang sah.
            ext == "wav" && claimed in setOf("audio/x-wav", "audio/wave") ->
                "audio/wav"
            ext == "m4a" && claimed in setOf("audio/x-m4a", "audio/m4a") ->
                "audio/mp4"
            ext == "mp3" && claimed == "audio/mp3" -> "audio/mpeg"
            else -> null
        }
    }

    fun allowedExtensions(chat: Boolean): List<String> =
        if (chat) chatExtensions else hrExtensions

    fun typeHint(chat: Boolean): String =
        if (chat) "PDF, DOCX, JPG, PNG, WEBP, audio, atau video MP4"
        else "PDF, DOCX, JPG, PNG, atau WEBP"

    /**
     * Validasi nama/mime/ukuran sebelum unggah. Balikan pesan error
     * Indonesia siap tampil inline, atau null bila lolos. Ukuran
     * -1 = belum diketahui provider; pemeriksaan aliran berkas di
     * AttachmentField tetap menegakkan batas 5 MB.
     */
    fun validate(name: String?, claimedMime: String?, sizeBytes: Long,
                 chat: Boolean): String? {
        val ext = extensionOf(name)
        val mime = canonicalMime(name, claimedMime)
        val allowed = allowedExtensions(chat)
        val extOk = ext in allowed || (ext == "jpeg" && "jpg" in allowed)
        if (!extOk || mime == null) {
            return "Jenis file tidak didukung. Pakai ${typeHint(chat)}."
        }
        if (sizeBytes == 0L) return "File kosong. Pilih file lain."
        if (sizeBytes > MAX_BYTES) {
            return "File terlalu besar (${formatSize(sizeBytes)}). " +
                "Maksimal 5 MB."
        }
        return null
    }

    fun formatSize(bytes: Long): String = when {
        bytes >= 1_000_000 ->
            String.format(java.util.Locale.US, "%.1f MB", bytes / 1_000_000.0)
        bytes >= 1_000 -> "${bytes / 1_000} KB"
        else -> "$bytes B"
    }

    /**
     * Purpose unggahan kanonik untuk resource HR. Jawaban survei
     * memakai purpose generik `attachment`: purpose `survey`
     * hanya owner/HR (buat survei), karyawan penjawab tetap boleh
     * melampirkan bukti jawaban.
     */
    fun purposeForResource(resource: String): String = when (resource) {
        "wfh" -> "wfh"
        "tasks" -> "task"
        "progress" -> "progress"
        "announcements" -> "announcement"
        "documents" -> "document"
        "reimbursements" -> "reimbursement"
        "assets" -> "asset"
        "surveys" -> "survey"
        "survey-responses" -> "attachment"
        "payslips" -> "payslip"
        "overtime-attendance", "overtime-sessions" -> "overtime-session"
        "overtime" -> "overtime"
        "leave" -> "leave"
        "shift-swap", "shift-swaps" -> "shift-swap"
        "asset-loans" -> "asset-loan"
        "chat" -> "chat"
        else -> "attachment"
    }
}
