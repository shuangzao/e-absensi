package app.nezha.absensi.mobile.ui.face
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.util.AttributeSet
import android.view.View

/**
 * Kotak wajah saja (gaya verifikasi bank) di atas pratinjau lingkaran:
 * hijau = wajah pas, merah = wajah ada tapi belum pas,
 * kuning = menunggu kedip (liveness), tanpa kotak = belum ada wajah.
 * Koordinat kotak ML Kit (frame analisis) dipetakan ke view dengan
 * crop fillCenter yang sama seperti PreviewView, dicerminkan karena
 * kamera depan.
 */
class FaceBoxOverlayView @JvmOverloads constructor(
    context: Context, attrs: AttributeSet? = null
) : View(context, attrs) {
    enum class State { NONE, BAD, WAITING, GOOD }
    private var box: Rect? = null
    private var frameWidth = 0
    private var frameHeight = 0
    private var state = State.NONE
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 3f * resources.displayMetrics.density
        strokeCap = Paint.Cap.ROUND
    }
    private val rect = RectF()

    fun setFace(box: Rect?, frameWidth: Int, frameHeight: Int, state: State) {
        val changed = box != this.box || state != this.state ||
            frameWidth != this.frameWidth || frameHeight != this.frameHeight
        this.box = box; this.frameWidth = frameWidth
        this.frameHeight = frameHeight; this.state = state
        if (changed) invalidate()
    }
    fun clear() = setFace(null, 0, 0, State.NONE)

    override fun onDraw(canvas: Canvas) {
        val face = box ?: return
        if (frameWidth <= 0 || frameHeight <= 0 || width == 0) return
        val scale = maxOf(width.toFloat() / frameWidth,
            height.toFloat() / frameHeight)
        val offsetX = (width - frameWidth * scale) / 2f
        val offsetY = (height - frameHeight * scale) / 2f
        // Kamera depan dicerminkan: tepi kiri frame tampil di kanan.
        val left = width - (offsetX + face.right * scale)
        val right = width - (offsetX + face.left * scale)
        rect.set(left, offsetY + face.top * scale,
            right, offsetY + face.bottom * scale)
        paint.color = when (state) {
            State.GOOD -> Color.parseColor("#1FA855")
            State.WAITING -> Color.parseColor("#E0A93E")
            State.BAD -> Color.parseColor("#FF3040")
            State.NONE -> return
        }
        val radius = 16f * resources.displayMetrics.density
        canvas.drawRoundRect(rect, radius, radius, paint)
    }
}
