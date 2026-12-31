package app.nezha.absensi.mobile.core.face
import com.google.gson.JsonArray
import com.google.gson.JsonObject
import com.google.mlkit.vision.face.Face
import com.google.mlkit.vision.face.FaceContour
import com.google.mlkit.vision.face.FaceLandmark
import kotlin.math.abs
import kotlin.math.round

/**
 * Template wajah ternormalisasi dari landmark + kontur ML Kit.
 *
 * Semua titik dinyatakan relatif terhadap kotak wajah (bounding box):
 * x' = (x - left) / width, y' = (y - top) / height, sehingga template
 * tidak bergantung pada jarak kamera maupun resolusi frame. Urutan titik
 * tetap (landmark terurut, tiap kontur di-resample ke jumlah titik tetap)
 * supaya server bisa membandingkan vektor daftar vs vektor absen
 * (mis. jarak Euclidean / cosine) dan menolak wajah yang tidak cocok.
 */
object FaceTemplate {
    /** Urutan landmark tetap; yang tidak terdeteksi diisi -1. */
    private val LANDMARKS = listOf(
        FaceLandmark.LEFT_EYE, FaceLandmark.RIGHT_EYE,
        FaceLandmark.LEFT_EAR, FaceLandmark.RIGHT_EAR,
        FaceLandmark.NOSE_BASE,
        FaceLandmark.MOUTH_LEFT, FaceLandmark.MOUTH_RIGHT,
        FaceLandmark.MOUTH_BOTTOM,
        FaceLandmark.LEFT_CHEEK, FaceLandmark.RIGHT_CHEEK
    )
    private val LANDMARK_NAMES = listOf(
        "left_eye", "right_eye", "left_ear", "right_ear", "nose_base",
        "mouth_left", "mouth_right", "mouth_bottom",
        "left_cheek", "right_cheek"
    )
    /** Kontur yang dipakai + jumlah titik resample per kontur. */
    private val CONTOURS = listOf(
        FaceContour.FACE to 16,
        FaceContour.LEFT_EYE to 8, FaceContour.RIGHT_EYE to 8,
        FaceContour.LEFT_EYEBROW_TOP to 6, FaceContour.RIGHT_EYEBROW_TOP to 6,
        FaceContour.NOSE_BRIDGE to 4, FaceContour.NOSE_BOTTOM to 6,
        FaceContour.UPPER_LIP_TOP to 8, FaceContour.LOWER_LIP_BOTTOM to 8
    )

    /** Hasil penilaian satu frame untuk panduan real-time di layar. */
    data class Assessment(
        val ok: Boolean, val message: String,
        val template: JsonArray? = null, val detail: JsonObject? = null,
        /** Kotak wajah frame analisis (untuk overlay bank-style). */
        val faceBox: android.graphics.Rect? = null,
        val frameWidth: Int = 0, val frameHeight: Int = 0,
        val faceCount: Int = 0,
        val eyesOpen: Boolean = false, val eyesClosed: Boolean = false
    )

    /**
     * Nilai frame: tepat satu wajah, cukup besar, menghadap kamera,
     * mata terbuka. Bila lolos, template siap dikirim.
     *
     * [formal] = foto pendaftaran/ganti wajah standar formal:
     * sudut Euler lebih ketat (lurus), mata wajib terbuka lebar,
     * senyum tidak berlebihan, mulut tertutup (bila kontur bibir
     * terbaca). Pesan penolakan spesifik per sebab supaya pengguna
     * tahu persis yang harus diperbaiki. Selfie absen tidak formal
     * (cukup wajah pas + liveness kedip) agar tidak menyulitkan.
     */
    fun assess(faces: List<Face>, frameWidth: Int, frameHeight: Int,
               formal: Boolean = false): Assessment {
        if (faces.isEmpty())
            return Assessment(false, "Wajah belum terdeteksi", frameWidth = frameWidth, frameHeight = frameHeight)
        if (faces.size > 1)
            return Assessment(false, "Hanya satu wajah yang boleh terlihat", faceBox = faces[0].boundingBox, frameWidth = frameWidth, frameHeight = frameHeight, faceCount = faces.size)
        val face = faces[0]
        val box = face.boundingBox
        val leftEyeP = face.leftEyeOpenProbability
        val rightEyeP = face.rightEyeOpenProbability
        val eyesOpen = leftEyeP != null && rightEyeP != null &&
            leftEyeP > 0.55f && rightEyeP > 0.55f
        val eyesClosed = leftEyeP != null && rightEyeP != null &&
            leftEyeP < 0.35f && rightEyeP < 0.35f
        fun bad(message: String) = Assessment(false, message,
            faceBox = box, frameWidth = frameWidth, frameHeight = frameHeight,
            faceCount = 1, eyesOpen = eyesOpen, eyesClosed = eyesClosed)
        val frameShort = minOf(frameWidth, frameHeight).coerceAtLeast(1)
        if (box.width() < frameShort * 0.32f)
            return bad("Dekatkan wajah ke kamera")
        // Formal: kepala lurus (Euler Y/Z/X kecil). Pesan menyebut
        // arah yang salah, bukan sekadar "belum pas".
        val limitY = if (formal) 12f else 22f
        val limitZ = if (formal) 10f else 22f
        val limitX = if (formal) 12f else 20f
        if (abs(face.headEulerAngleY) > limitY)
            return bad(if (formal)
                "Wajah menoleh, luruskan menghadap kamera"
                else "Hadapkan wajah lurus ke kamera")
        if (abs(face.headEulerAngleZ) > limitZ)
            return bad(if (formal)
                "Kepala miring, tegakkan kepala lurus"
                else "Hadapkan wajah lurus ke kamera")
        if (abs(face.headEulerAngleX) > limitX)
            return bad(if (formal)
                if (face.headEulerAngleX > 0) "Kepala terlalu mendongak, luruskan"
                else "Kepala terlalu menunduk, luruskan"
                else "Hadapkan wajah lurus ke kamera")
        // Wajah wajib di tengah lingkaran: foto/wajah di pinggir
        // frame (mis. layar HP lain di samping) tidak lolos.
        val cx = box.exactCenterX() / frameWidth.coerceAtLeast(1)
        val cy = box.exactCenterY() / frameHeight.coerceAtLeast(1)
        if (cx !in 0.32f..0.68f || cy !in 0.30f..0.70f)
            return bad("Posisikan wajah di tengah lingkaran")
        if (eyesClosed)
            return bad("Buka mata dan lihat ke kamera")
        if (formal) {
            // Mata wajib terbuka lebar (bukan setengah terpejam).
            // Frame kedip liveness tetap terbaca eyesClosed di atas,
            // jadi alur kedip tidak terganggu.
            if (!eyesOpen)
                return bad("Buka mata lebih lebar dan lihat ke kamera")
            // Senyum berlebihan ditolak untuk foto formal; senyum
            // tipis tetap boleh (ambang 0,75 probabilitas ML Kit).
            val smile = face.smilingProbability
            if (smile != null && smile > 0.75f)
                return bad("Senyum terlalu lebar, rilekskan wajah")
            // Mulut tertutup: jarak vertikal kontur bibir atas-bawah
            // relatif tinggi wajah. Hanya dinilai bila kedua kontur
            // terbaca; bila tidak, tidak mengarang penolakan.
            val upper = face.getContour(FaceContour.UPPER_LIP_BOTTOM)?.points
            val lower = face.getContour(FaceContour.LOWER_LIP_TOP)?.points
            if (!upper.isNullOrEmpty() && !lower.isNullOrEmpty() &&
                box.height() > 0) {
                val upperY = upper.maxOf { it.y }
                val lowerY = lower.minOf { it.y }
                if ((lowerY - upperY) / box.height() > 0.045f)
                    return bad("Tutup mulut untuk foto formal")
            }
        }
        val template = build(face) ?: return bad(
            "Cahaya kurang terang, coba tempat lebih terang")
        return Assessment(true, "Wajah terdeteksi", template,
            detail(face, formal),
            faceBox = box, frameWidth = frameWidth, frameHeight = frameHeight,
            faceCount = 1, eyesOpen = eyesOpen, eyesClosed = eyesClosed)
    }

    /** Vektor datar [x1,y1,x2,y2,...] ternormalisasi, 4 angka desimal. */
    fun build(face: Face): JsonArray? {
        val box = face.boundingBox
        if (box.width() <= 0 || box.height() <= 0) return null
        val out = JsonArray()
        var found = 0
        for (type in LANDMARKS) {
            val pos = face.getLandmark(type)?.position
            if (pos == null) { out.add(-1.0); out.add(-1.0) }
            else {
                found++
                out.add(norm((pos.x - box.left) / box.width()))
                out.add(norm((pos.y - box.top) / box.height()))
            }
        }
        // Minimal mata + hidung + mulut terbaca agar template bermakna.
        if (found < 5) return null
        for ((type, count) in CONTOURS) {
            val points = face.getContour(type)?.points.orEmpty()
            for (i in 0 until count) {
                if (points.isEmpty()) { out.add(-1.0); out.add(-1.0) }
                else {
                    val idx = if (count == 1) 0
                        else (i.toFloat() / (count - 1) * (points.size - 1)).toInt()
                    val p = points[idx.coerceIn(0, points.size - 1)]
                    out.add(norm((p.x - box.left) / box.width()))
                    out.add(norm((p.y - box.top) / box.height()))
                }
            }
        }
        return out
    }

    /** Detail landmark bernama, untuk server yang ingin memverifikasi per titik. */
    fun detail(face: Face, formal: Boolean = false): JsonObject {
        val box = face.boundingBox
        val landmarks = JsonObject()
        LANDMARKS.forEachIndexed { i, type ->
            val pos = face.getLandmark(type)?.position ?: return@forEachIndexed
            landmarks.add(LANDMARK_NAMES[i], JsonArray().apply {
                add(norm((pos.x - box.left) / box.width().coerceAtLeast(1)))
                add(norm((pos.y - box.top) / box.height().coerceAtLeast(1)))
            })
        }
        return JsonObject().apply {
            add("landmarks", landmarks)
            addProperty("template_version", 1)
            addProperty("source", "mlkit-face-detection")
            addProperty("formal", formal)
            addProperty("euler_x", face.headEulerAngleX)
            addProperty("euler_y", face.headEulerAngleY)
            addProperty("euler_z", face.headEulerAngleZ)
            face.smilingProbability?.let { addProperty("smiling_probability", it) }
            face.leftEyeOpenProbability?.let {
                addProperty("left_eye_open_probability", it) }
            face.rightEyeOpenProbability?.let {
                addProperty("right_eye_open_probability", it) }
        }
    }

    private fun norm(v: Float): Double = round(v * 10000.0) / 10000.0
}
