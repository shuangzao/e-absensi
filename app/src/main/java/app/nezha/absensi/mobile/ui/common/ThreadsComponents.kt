package app.nezha.absensi.mobile.ui.common

import android.content.Context
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.InputFilter
import android.text.InputType
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.content.ContextCompat
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import com.google.android.material.button.MaterialButton

/**
 * Komponen reusable dasar gaya Threads (perintah Dadan: siapkan dulu,
 * yang kepakai dipakai). Satu sumber untuk button/input/card/label
 * programatik; padanan XML-nya style `Widget.Absensi.Button*`,
 * `Widget.Absensi.Input`, dan `Widget.Absensi.Card` di themes.xml.
 *
 * Komponen lain yang sudah reusable dan terpakai (jangan buat duplikat):
 * - sheet: [AppSheet] (+ [PickerSheet], [ConfirmSheet], [PinSheet])
 * - toast: [AppToast] (z-index di atas sheet)
 * - switch/slider/checkbox/radio: ThreadsControls.kt
 * - chip: [Chips]; segmented: [Segment]
 * - picker: [PickerSheet] + DateTimePickers.kt (tanggal/rentang/jam)
 * - loading button: `MaterialButton.setLoading` (LoadingButton.kt)
 * - validasi input: [Validate] + `EditText.check/clearErrorOnType`
 *
 * Semua warna dari token tema standar (bg/surface/surface2/hairline/
 * accent/on_accent/text/muted/faint) sehingga light/dark konsisten dan
 * card selalu beda dari background. Animasi hanya elemen yang disentuh
 * (granular), ringan untuk HP 32-bit.
 */

enum class ThreadsButtonVariant { PRIMARY, OUTLINE, DANGER }

/** Terapkan gaya button Threads ke MaterialButton yang sudah ada (XML/programatik). */
fun MaterialButton.applyThreadsButton(
    variant: ThreadsButtonVariant = ThreadsButtonVariant.PRIMARY
): MaterialButton = apply {
    isAllCaps = false
    setTextAppearance(R.style.Text_Absensi_Button)
    cornerRadius = (999 * resources.displayMetrics.density).toInt()
    elevation = 0f
    stateListAnimator = null
    minHeight = dpInt(52)
    insetTop = 0
    insetBottom = 0
    when (variant) {
        ThreadsButtonVariant.PRIMARY -> {
            backgroundTintList =
                ContextCompat.getColorStateList(context, R.color.btn_primary_bg)
            setTextColor(
                ContextCompat.getColorStateList(context, R.color.btn_primary_text))
            strokeWidth = 0
            rippleColor = ContextCompat.getColorStateList(context, R.color.btn_primary_bg)
        }
        ThreadsButtonVariant.OUTLINE, ThreadsButtonVariant.DANGER -> {
            backgroundTintList =
                ContextCompat.getColorStateList(context, R.color.btn_outline_bg)
            setTextColor(ContextCompat.getColorStateList(context,
                if (variant == ThreadsButtonVariant.DANGER)
                    R.color.btn_danger_text else R.color.btn_outline_text))
            strokeColor =
                ContextCompat.getColorStateList(context, R.color.btn_outline_stroke)
            strokeWidth = dpInt(1)
        }
    }
}

/** Button Threads programatik: pill, press mengecil halus + haptic. */
fun Context.threadsButton(
    text: String,
    variant: ThreadsButtonVariant = ThreadsButtonVariant.PRIMARY,
    onClick: ((MaterialButton) -> Unit)? = null
): MaterialButton = MaterialButton(this).apply {
    this.text = text
    applyThreadsButton(variant)
    setPadding(dpInt(20), 0, dpInt(20), 0)
    if (onClick != null) setOnClickListener {
        Anim.press(it)
        it.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        onClick(this)
    }
}

/**
 * Terapkan gaya input Threads ke EditText yang sudah ada: permukaan bg
 * (beda dari card surface di belakangnya), hairline, radius 12dp,
 * fokus menebalkan garis jadi accent, error inline dari [Validate]
 * hilang saat mengetik. Mengembalikan view yang sama untuk chaining.
 */
fun EditText.applyThreadsInput(multiline: Boolean = false): EditText = apply {
    setBackgroundResource(R.drawable.bg_input)
    setTextAppearance(R.style.Text_Absensi_Body)
    setTextColor(themeColor(R.color.text))
    setHintTextColor(themeColor(R.color.faint))
    setPadding(dpInt(16), if (multiline) dpInt(14) else 0,
        dpInt(16), if (multiline) dpInt(14) else 0)
    gravity = if (multiline) Gravity.TOP or Gravity.START
        else Gravity.CENTER_VERTICAL or Gravity.START
    if (multiline) {
        inputType = InputType.TYPE_CLASS_TEXT or
            InputType.TYPE_TEXT_FLAG_MULTI_LINE or
            InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
    }
    // Fokus: garis accent; lepas fokus: kembali hairline. Hanya
    // background view ini yang berubah (granular).
    val base = background
    setOnFocusChangeListener { _, hasFocus ->
        val drawable = (base?.mutate() as? GradientDrawable) ?: return@setOnFocusChangeListener
        drawable.setStroke(dpInt(if (hasFocus) 2 else 1),
            themeColor(if (hasFocus) R.color.accent else R.color.hairline))
        background = drawable
    }
    clearErrorOnType()
}

/**
 * Wadah mirip input untuk bidang non-EditText (mis. AttachmentField):
 * permukaan bg + hairline yang sama, supaya jelas beda dari card/sheet
 * surface di belakangnya.
 */
fun <T : View> T.applyThreadsInputContainer(): T = apply {
    setBackgroundResource(R.drawable.bg_input)
    clipToOutline = true
}

/** Input Threads programatik (satu baris atau multiline) + batas karakter. */
fun Context.threadsInput(
    hint: String = "",
    multiline: Boolean = false,
    maxLength: Int = 0,
    inputType: Int = InputType.TYPE_CLASS_TEXT
): EditText = EditText(this).apply {
    this.hint = hint
    this.inputType = inputType
    if (maxLength > 0) filters = arrayOf(InputFilter.LengthFilter(maxLength))
    applyThreadsInput(multiline)
    layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT,
        if (multiline) dpInt(96) else dpInt(56))
}

/**
 * Card Threads: permukaan surface (jelas beda dari bg halaman di
 * light maupun dark), hairline, radius 14dp, padding di dalam card
 * (wrapper luar tanpa padding, sesuai aturan layout Dadan).
 */
fun <T : View> T.applyThreadsCard(paddingDp: Int = 16): T = apply {
    setBackgroundResource(R.drawable.bg_card)
    setPadding(dpInt(paddingDp), dpInt(paddingDp), dpInt(paddingDp), dpInt(paddingDp))
    clipToOutline = true
}

/** Card container programatik; isi ditambah pemanggil. */
fun Context.threadsCard(
    orientation: Int = LinearLayout.VERTICAL,
    paddingDp: Int = 16
): LinearLayout = LinearLayout(this).apply {
    this.orientation = orientation
    applyThreadsCard(paddingDp)
    layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
}

/** Label field Threads (caption bold muted) untuk di atas input. */
fun Context.threadsLabel(text: String): TextView = TextView(this).apply {
    this.text = text
    setTextAppearance(R.style.Text_Absensi_Caption)
    setTextColor(themeColor(R.color.muted))
    setTypeface(typeface, Typeface.BOLD)
    layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
}

private fun View.dpInt(value: Int): Int =
    (value * resources.displayMetrics.density).toInt()
