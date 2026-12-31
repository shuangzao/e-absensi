package app.nezha.absensi.mobile.ui.common
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.view.animation.TranslateAnimation
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.R

/**
 * Sheet PIN reusable: keypad numerik, 6 titik, mode buat+konfirmasi
 * atau masukkan PIN lama. PIN salah/tidak sama -> shake + haptic +
 * titik dikosongkan, sheet tetap terbuka. Menggantikan PIN inline.
 */
class PinSheet : AppSheet() {
    /** true = buat PIN baru lalu ulangi; false = masukkan PIN lama.
     *  Di arguments: recreate tidak mengubah mode PIN. */
    var createMode: Boolean
        get() = args().getBoolean("create", true)
        set(v) { args().putBoolean("create", v) }
    var sheetTitle: String
        get() = args().getString("title") ?: "PIN Wajah"
        set(v) { args().putString("title", v) }
    var sheetSubtitle: String
        get() = args().getString("subtitle") ?: ""
        set(v) { args().putString("subtitle", v) }
    /** Error awal (mis. PIN ditolak server): tampil + shake saat dibuka. */
    var initialError: String?
        get() = args().getString("error")
        set(v) { args().putString("error", v) }
    var onPinConfirmed: ((String) -> Unit)? = null
    var onCancelled: (() -> Unit)? = null

    private var entered = StringBuilder()
    private var firstPin: String? = null
    private var dots: LinearLayout? = null
    private var titleView: TextView? = null
    private var errorView: TextView? = null
    private var done = false

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        val ctx = requireContext()
        fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
        val root = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.bg_sheet)
            setPadding(dp(16), dp(12), dp(16), dp(20))
        }
        root.addView(View(ctx).apply {
            setBackgroundResource(R.drawable.bg_handle)
            layoutParams = LinearLayout.LayoutParams(dp(40), dp(4)).apply {
                gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(18)
            }
        })
        titleView = TextView(ctx).apply {
            text = sheetTitle; setTextAppearance(R.style.Text_Absensi_Title); setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD); gravity = Gravity.CENTER
        }
        root.addView(titleView)
        if (sheetSubtitle.isNotBlank()) root.addView(TextView(ctx).apply {
            text = sheetSubtitle; setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted)); gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(4) }
        })
        dots = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(22) }
            contentDescription = "PIN 0 dari 6 digit terisi"
        }
        repeat(6) { i ->
            dots!!.addView(View(ctx).apply {
                layoutParams = LinearLayout.LayoutParams(dp(16), dp(16)).apply {
                    if (i > 0) marginStart = dp(14)
                }
            })
        }
        root.addView(dots)
        errorView = TextView(ctx).apply {
            setTextAppearance(R.style.Text_Absensi_Caption); setTextColor(themeColor(R.color.live))
            gravity = Gravity.CENTER; isVisible = false
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) }
        }
        root.addView(errorView)
        // Keypad 1-9, kosong, 0, hapus.
        val keys = listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "", "0", "⌫")
        keys.chunked(3).forEach { rowKeys ->
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_HORIZONTAL
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) }
            }
            rowKeys.forEach { key ->
                val cell = TextView(ctx).apply {
                    text = key; textSize = 24f; gravity = Gravity.CENTER
                    setTextColor(themeColor(R.color.text))
                    if (key.isNotEmpty()) {
                        background = GradientDrawable().apply {
                            shape = GradientDrawable.OVAL
                            setColor(ctx.themeColor(R.color.surface))
                            setStroke(dp(1), ctx.themeColor(R.color.hairline))
                        }
                        isClickable = true; isFocusable = true
                        contentDescription = if (key == "⌫") "Hapus digit" else "Angka $key"
                        setOnClickListener { onKey(it, key) }
                    }
                    // Lingkaran tetap, bukan oval lonjong mengikuti lebar sel.
                    layoutParams = LinearLayout.LayoutParams(dp(72), dp(72)).apply {
                        marginStart = dp(10); marginEnd = dp(10)
                    }
                }
                row.addView(cell)
            }
            root.addView(row)
        }
        root.addView(TextView(ctx).apply {
            text = "Batal"; setTextAppearance(R.style.Text_Absensi_Body); gravity = Gravity.CENTER
            setTextColor(themeColor(R.color.muted))
            setTypeface(typeface, Typeface.BOLD)
            setPadding(dp(16), dp(14), dp(16), dp(6))
            isClickable = true; isFocusable = true
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(8)
            }
            setOnClickListener { dismiss(); onCancelled?.invoke() }
        })
        renderDots()
        return root
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        initialError?.let { error ->
            view.post { if (isAdded) showWrong(error) }
        }
    }

    private fun onKey(view: View, key: String) {
        if (done) return
        view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
        errorView?.isVisible = false
        when {
            key == "⌫" -> if (entered.isNotEmpty())
                entered.deleteCharAt(entered.length - 1)
            entered.length < 6 -> entered.append(key)
        }
        renderDots()
        if (entered.length == 6) onComplete()
    }

    private fun onComplete() {
        val pin = entered.toString()
        when {
            !createMode -> finish(pin)
            firstPin == null -> {
                firstPin = pin
                entered.clear()
                titleView?.text = "Ulangi PIN Baru"
                renderDots()
            }
            pin == firstPin -> finish(pin)
            else -> {
                // Tidak sama: shake, kosongkan, mulai dari buat PIN lagi.
                firstPin = null
                entered.clear()
                titleView?.text = sheetTitle
                errorView?.text = "PIN dan ulangannya tidak sama. Buat lagi ya."
                errorView?.isVisible = true
                shake()
                renderDots()
            }
        }
    }

    private fun finish(pin: String) {
        done = true
        val callback = onPinConfirmed
        if (callback == null) { callbackLost(); return }
        dismiss()
        callback.invoke(pin)
    }

    /** Panggil dari luar bila PIN ditolak server: sheet baru bisa dibuka
     *  lagi; fungsi ini untuk shake bila sheet masih tampil. */
    fun showWrong(message: String) {
        entered.clear(); firstPin = null; done = false
        titleView?.text = sheetTitle
        errorView?.text = message
        errorView?.isVisible = true
        shake(); renderDots()
    }

    private fun shake() {
        val target = dots ?: return
        target.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        target.startAnimation(TranslateAnimation(-18f, 18f, 0f, 0f).apply {
            duration = 55; repeatCount = 5
            repeatMode = TranslateAnimation.REVERSE
        })
    }

    private fun renderDots() {
        val container = dots ?: return
        container.contentDescription =
            "PIN ${entered.length} dari 6 digit terisi"
        for (i in 0 until container.childCount) {
            val filled = i < entered.length
            container.getChildAt(i).background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(if (filled) requireContext().themeColor(R.color.text) else Color.TRANSPARENT)
                setStroke((2 * resources.displayMetrics.density).toInt(),
                    if (filled) requireContext().themeColor(R.color.text) else requireContext().themeColor(R.color.faint))
            }
        }
    }
}
