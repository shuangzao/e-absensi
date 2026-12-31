package app.nezha.absensi.mobile.ui.common

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.ViewConfiguration
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.LayoutInflater
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewGroup
import android.view.animation.DecelerateInterpolator
import android.view.animation.OvershootInterpolator
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Date picker, date range picker, dan time picker custom Threads —
 * bukan bawaan Android. Semua digambar dari token tema (light/dark
 * konsisten), full animated: geser bulan mengikuti arah, pilihan
 * pop, roda jam mengalir dengan snap + haptic, dan hanya elemen
 * yang berubah yang bergerak (granular).
 */

private fun View.dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()
private fun Calendar.dayKey(): Int =
    get(Calendar.YEAR) * 10000 + get(Calendar.MONTH) * 100 + get(Calendar.DAY_OF_MONTH)
private fun Calendar.atMidnight(): Calendar = (clone() as Calendar).apply {
    set(Calendar.HOUR_OF_DAY, 0); set(Calendar.MINUTE, 0)
    set(Calendar.SECOND, 0); set(Calendar.MILLISECOND, 0)
}
private val idLocale = Locale("id", "ID")

/** Kerangka sheet picker: handle, judul, ringkasan, isi, tombol. */
private fun pickerRoot(
    context: Context, title: String, summary: TextView, content: View,
    confirmText: String, onConfirm: () -> Unit, onCancel: () -> Unit
): View {
    val root = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setBackgroundResource(R.drawable.bg_sheet)
        setPadding(dp(16), dp(12), dp(16), dp(20))
    }
    root.addView(View(context).apply {
        setBackgroundResource(R.drawable.bg_handle)
        layoutParams = LinearLayout.LayoutParams(dp(40), dp(4)).apply {
            gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(16)
        }
    })
    root.addView(TextView(context).apply {
        text = title; textSize = 19f; typeface = Typeface.DEFAULT_BOLD
        setTextColor(themeColor(R.color.text))
    })
    summary.apply {
        textSize = 13.5f; setTextColor(themeColor(R.color.muted))
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply { topMargin = dp(3); bottomMargin = dp(6) }
    }
    root.addView(summary)
    // Isi bisa di-scroll bila layar pendek (kalender 6 baris);
    // tombol konfirmasi di bawah tetap selalu terlihat.
    root.addView(androidx.core.widget.NestedScrollView(context).apply {
        isVerticalScrollBarEnabled = false
        addView(content)
    })
    val confirm = TextView(context).apply {
        text = confirmText; textSize = 15.5f; typeface = Typeface.DEFAULT_BOLD
        gravity = Gravity.CENTER
        setTextColor(themeColor(R.color.on_accent))
        setBackgroundResource(R.drawable.bg_button)
        isClickable = true
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, dp(52)
        ).apply { topMargin = dp(16) }
        setOnClickListener { Anim.press(it); onConfirm() }
    }
    root.addView(confirm)
    root.addView(TextView(context).apply {
        text = "Batal"; textSize = 14.5f; gravity = Gravity.CENTER
        setTextColor(themeColor(R.color.muted)); isClickable = true
        setPadding(0, dp(12), 0, dp(2))
        setOnClickListener { Anim.press(it); onCancel() }
    })
    return root
}

/** Chip cepat (Hari ini, Besok, jam populer) gaya Threads. */
private fun quickChips(context: Context, labels: List<String>,
                       onTap: (Int) -> Unit): View {
    val row = LinearLayout(context).apply {
        orientation = LinearLayout.HORIZONTAL
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply { topMargin = dp(12) }
    }
    labels.forEachIndexed { index, label ->
        row.addView(TextView(context).apply {
            text = label; textSize = 13f; gravity = Gravity.CENTER
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(themeColor(R.color.text))
            background = GradientDrawable().apply {
                cornerRadius = dp(999).toFloat()
                setColor(themeColor(R.color.surface2))
            }
            setPadding(dp(14), dp(8), dp(14), dp(8))
            isClickable = true
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { if (index > 0) marginStart = dp(8) }
            setOnClickListener {
                Anim.press(it)
                it.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                onTap(index)
            }
        })
    }
    return row
}

/**
 * Kalender sebulan yang bisa digeser (swipe + tombol chevron).
 * Mode tunggal: satu tanggal terpilih. Mode rentang: awal + akhir
 * dengan pita di antaranya. Render ulang hanya grid bulan ini.
 */
private class CalendarGridView(context: Context) : LinearLayout(context) {
    var minDate: Calendar? = null
    var rangeMode: Boolean = false
    var selected: Calendar? = null
    var rangeStart: Calendar? = null
    var rangeEnd: Calendar? = null
    var onDayTap: ((Calendar) -> Unit)? = null
    private var shown: Calendar = Calendar.getInstance().atMidnight()
        .apply { set(Calendar.DAY_OF_MONTH, 1) }
    private val monthLabel = TextView(context)
    private val gridHost = FrameLayout(context)
    private var grid: LinearLayout? = null

    init {
        orientation = LinearLayout.VERTICAL
        // Header bulan: chevron kiri, label, chevron kanan.
        val header = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
        }
        fun chevron(icon: Int, delta: Int) = FrameLayout(context).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL; setColor(themeColor(R.color.surface2))
            }
            isClickable = true
            layoutParams = LinearLayout.LayoutParams(dp(36), dp(36))
            addView(ImageView(context).apply {
                setImageResource(icon)
                layoutParams = FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER)
            })
            setOnClickListener {
                Anim.press(it)
                it.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                moveMonth(delta)
            }
            // Tekan lama chevron: lompat setahun sekaligus.
            setOnLongClickListener {
                it.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                moveMonth(delta * 12); true
            }
            contentDescription =
                if (delta < 0) "Bulan sebelumnya, tekan lama tahun sebelumnya"
                else "Bulan berikutnya, tekan lama tahun berikutnya"
        }
        header.addView(chevron(R.drawable.ic_chevron_left, -1))
        monthLabel.apply {
            textSize = 16f; typeface = Typeface.DEFAULT_BOLD; gravity = Gravity.CENTER
            setTextColor(themeColor(R.color.text))
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        // Ketuk label bulan: kembali ke bulan ini.
        monthLabel.isClickable = true
        monthLabel.contentDescription = "Kembali ke bulan ini"
        monthLabel.setOnClickListener {
            it.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            val now = Calendar.getInstance().atMidnight()
                .apply { set(Calendar.DAY_OF_MONTH, 1) }
            val diff = (now.get(Calendar.YEAR) - shown.get(Calendar.YEAR)) * 12 +
                now.get(Calendar.MONTH) - shown.get(Calendar.MONTH)
            if (diff != 0) { shown = now; render(if (diff > 0) 1 else -1) }
        }
        header.addView(monthLabel)
        header.addView(chevron(R.drawable.ic_chevron_right, 1))
        addView(header)
        // Nama hari, Senin dulu.
        val weekdays = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(12) }
        }
        listOf("Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min").forEachIndexed { i, name ->
            weekdays.addView(TextView(context).apply {
                text = name; textSize = 11.5f; gravity = Gravity.CENTER
                typeface = Typeface.DEFAULT_BOLD
                setTextColor(themeColor(if (i == 6) R.color.live else R.color.faint))
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
        }
        addView(weekdays)
        gridHost.layoutParams = LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply { topMargin = dp(4) }
        addView(gridHost)
        render(0)
    }

    // Geser kiri/kanan: grid mengikuti jari dan gestur dikunci dari
    // parent (NestedScrollView + BottomSheet) begitu gerakan terbukti
    // horizontal, jadi sheet TIDAK ikut tertutup — sama seperti sheet
    // lain yang hanya menutup lewat tarikan vertikal dari atas.
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop
    private var downX = 0f
    private var downY = 0f
    private var draggingMonth = false
    private var thresholdTicked = false
    private var tracker: VelocityTracker? = null

    override fun onInterceptTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = event.x; downY = event.y
                draggingMonth = false; thresholdTicked = false
                tracker?.recycle()
                tracker = VelocityTracker.obtain().apply { addMovement(event) }
            }
            MotionEvent.ACTION_MOVE -> {
                tracker?.addMovement(event)
                val dx = event.x - downX
                val dy = event.y - downY
                if (!draggingMonth && abs(dx) > touchSlop &&
                    abs(dx) > abs(dy) * 1.2f) {
                    draggingMonth = true
                    // Kunci gestur: parent tidak boleh mengambil alih,
                    // sheet tidak menutup di tengah geser bulan.
                    parent?.requestDisallowInterceptTouchEvent(true)
                    return true
                }
                if (draggingMonth) return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                tracker?.recycle(); tracker = null
            }
        }
        return false
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!draggingMonth) return super.onTouchEvent(event)
        tracker?.addMovement(event)
        val dx = event.x - downX
        when (event.actionMasked) {
            MotionEvent.ACTION_MOVE -> {
                // Grid + label mengikuti jari dengan tahanan halus.
                grid?.animate()?.cancel()
                grid?.translationX = dx * 0.55f
                grid?.alpha = 1f - (abs(dx) / width.coerceAtLeast(1) * 0.35f)
                    .coerceAtMost(0.35f)
                monthLabel.translationX = dx * 0.12f
                if (!thresholdTicked && abs(dx) > dp(72)) {
                    thresholdTicked = true
                    performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                val vx = tracker?.apply { computeCurrentVelocity(1000) }
                    ?.xVelocity ?: 0f
                tracker?.recycle(); tracker = null
                parent?.requestDisallowInterceptTouchEvent(false)
                draggingMonth = false
                val fling = abs(vx) > 650f && (vx < 0) == (dx < 0)
                if (event.actionMasked == MotionEvent.ACTION_UP &&
                    (abs(dx) > dp(72) || fling)) {
                    // Lewat ambang / fling: bulan berganti mengikuti
                    // arah geseran (kiri = bulan berikutnya).
                    performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                    moveMonth(if (dx < 0) 1 else -1, fromDrag = true)
                } else {
                    // Belum lewat ambang: pegas kembali ke posisi semula.
                    grid?.animate()?.translationX(0f)?.alpha(1f)
                        ?.setDuration(240)
                        ?.setInterpolator(OvershootInterpolator(1.4f))?.start()
                    monthLabel.animate().translationX(0f).setDuration(240)
                        .setInterpolator(Anim.EASE_OUT).start()
                }
            }
        }
        return true
    }

    fun showMonthOf(cal: Calendar) {
        shown = cal.atMidnight().apply { set(Calendar.DAY_OF_MONTH, 1) }
        render(0)
    }

    fun refresh() = render(0)

    private fun moveMonth(delta: Int, fromDrag: Boolean = false) {
        shown = (shown.clone() as Calendar).apply { add(Calendar.MONTH, delta) }
        render(delta, fromDrag)
    }

    private fun render(direction: Int, fromDrag: Boolean = false) {
        monthLabel.text = SimpleDateFormat("MMMM yyyy", idLocale).format(shown.time)
        val newGrid = buildGrid()
        val old = grid
        grid = newGrid
        gridHost.addView(newGrid)
        if (direction != 0 && old != null) {
            // Grid baru meluncur masuk dari arah tujuan, lama keluar
            // ke arah sebaliknya — hanya grid yang bergerak.
            val shift = dp(if (fromDrag) 84 else 36).toFloat() * direction
            newGrid.alpha = 0f; newGrid.translationX = shift
            newGrid.animate().alpha(1f).translationX(0f).setDuration(260)
                .setInterpolator(Anim.EASE_OUT).start()
            old.animate().alpha(0f)
                .translationX(old.translationX - shift).setDuration(220)
                .setInterpolator(Anim.EASE_OUT)
                .withEndAction { gridHost.removeView(old) }.start()
            monthLabel.translationY = dp(6).toFloat(); monthLabel.alpha = 0.4f
            monthLabel.animate().translationY(0f).translationX(0f).alpha(1f)
                .setDuration(240)
                .setInterpolator(Anim.EASE_OUT).start()
        } else {
            old?.let { gridHost.removeView(it) }
        }
    }

    private fun buildGrid(): LinearLayout {
        val container = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
        val first = shown.clone() as Calendar
        // Senin = kolom 0. Calendar: Minggu=1 .. Sabtu=7.
        val lead = (first.get(Calendar.DAY_OF_WEEK) + 5) % 7
        val shownMonth = first.get(Calendar.MONTH)
        val shownYear = first.get(Calendar.YEAR)
        val todayKey = Calendar.getInstance().dayKey()
        val minKey = minDate?.dayKey()
        val selKey = selected?.dayKey()
        val startKey = rangeStart?.dayKey()
        val endKey = rangeEnd?.dayKey()
        // SELALU 6 baris (42 sel): tinggi kalender tidak berubah
        // antarbulan (tidak gerak-gerak/naik-turun). Sel sebelum
        // tanggal 1 diisi tanggal bulan sebelumnya dan sel sesudah
        // akhir bulan diisi tanggal bulan berikutnya, warnanya
        // redup (faint) supaya jelas bukan bulan yang ditampilkan.
        for (rowIndex in 0 until 6) {
            val row = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(46))
            }
            for (col in 0..6) {
                val cell = FrameLayout(context).apply {
                    layoutParams = LinearLayout.LayoutParams(0, dp(46), 1f)
                }
                val cellIndex = rowIndex * 7 + col
                val date = (first.clone() as Calendar).apply {
                    add(Calendar.DAY_OF_MONTH, cellIndex - lead)
                }
                val day = date.get(Calendar.DAY_OF_MONTH)
                val otherMonth = date.get(Calendar.MONTH) != shownMonth ||
                    date.get(Calendar.YEAR) != shownYear
                val key = date.dayKey()
                val disabled = minKey != null && key < minKey
                val isStart = rangeMode && key == startKey
                val isEnd = rangeMode && key == endKey
                val inRange = rangeMode && startKey != null && endKey != null &&
                    key in startKey..endKey
                val isSelected = if (rangeMode) isStart || isEnd else key == selKey
                // Pita rentang di belakang lingkaran ujung.
                if (inRange && startKey != endKey) {
                    cell.addView(View(context).apply {
                        setBackgroundColor(
                            (themeColor(R.color.accent) and 0x00FFFFFF) or 0x22000000)
                        val left = if (isStart) dp(23) else 0
                        val right = if (isEnd) dp(23) else 0
                        layoutParams = FrameLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT, dp(40),
                            Gravity.CENTER_VERTICAL
                        ).apply { marginStart = left; marginEnd = right }
                    })
                }
                val bubble = FrameLayout(context).apply {
                    layoutParams = FrameLayout.LayoutParams(dp(40), dp(40), Gravity.CENTER)
                    background = GradientDrawable().apply {
                        shape = GradientDrawable.OVAL
                        when {
                            isSelected -> setColor(themeColor(R.color.accent))
                            key == todayKey && !otherMonth -> {
                                setColor(0)
                                setStroke(dp(1), themeColor(R.color.hairline))
                            }
                            else -> setColor(0)
                        }
                    }
                }
                bubble.addView(TextView(context).apply {
                    text = day.toString(); textSize = 14.5f; gravity = Gravity.CENTER
                    typeface = if (isSelected || key == todayKey)
                        Typeface.DEFAULT_BOLD else Typeface.DEFAULT
                    setTextColor(themeColor(when {
                        isSelected -> R.color.on_accent
                        // Bulan lain: redup, Minggu tetap kemerahan redup.
                        otherMonth && col == 6 -> R.color.live
                        otherMonth -> R.color.faint
                        col == 6 -> R.color.live
                        else -> R.color.text
                    }))
                    layoutParams = FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT, Gravity.CENTER)
                })
                if (key == todayKey && !isSelected && !otherMonth) {
                    bubble.addView(View(context).apply {
                        background = GradientDrawable().apply {
                            shape = GradientDrawable.OVAL
                            setColor(themeColor(R.color.green))
                        }
                        layoutParams = FrameLayout.LayoutParams(dp(4), dp(4),
                            Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
                        ).apply { bottomMargin = dp(4) }
                    })
                }
                cell.addView(bubble)
                cell.alpha = when {
                    disabled -> 0.28f
                    otherMonth && !isSelected -> 0.45f
                    else -> 1f
                }
                cell.contentDescription =
                    SimpleDateFormat("EEEE, d MMMM yyyy", idLocale).format(date.time) +
                        if (otherMonth) ", bulan lain" else ""
                if (!disabled) {
                    cell.isClickable = true
                    cell.setOnClickListener {
                        it.performHapticFeedback(
                            HapticFeedbackConstants.KEYBOARD_TAP)
                        bubble.scaleX = 0.7f; bubble.scaleY = 0.7f
                        bubble.animate().scaleX(1f).scaleY(1f)
                            .setDuration(280)
                            .setInterpolator(OvershootInterpolator(2.2f)).start()
                        if (otherMonth) {
                            // Ketuk tanggal bulan lain: pindah ke bulan
                            // itu sekalian memilih tanggalnya.
                            val dir = if (date.timeInMillis > first.timeInMillis) 1 else -1
                            shown = date.atMidnight()
                                .apply { set(Calendar.DAY_OF_MONTH, 1) }
                            render(dir)
                        }
                        onDayTap?.invoke(date.atMidnight())
                    }
                }
                row.addView(cell)
            }
            container.addView(row)
        }
        return container
    }
}

/** Date picker custom: satu tanggal, chip Hari ini/Besok. */
class DatePickerSheet : AppSheet() {
    override val swipeToDismiss: Boolean = false
    var sheetTitle: String
        get() = args().getString("title") ?: "Pilih Tanggal"
        set(v) { args().putString("title", v) }
    var initial: Calendar?
        get() = args().getLong("initial", -1).takeIf { it > 0 }
            ?.let { Calendar.getInstance().apply { timeInMillis = it } }
        set(v) { args().putLong("initial", v?.timeInMillis ?: -1) }
    var minDate: Calendar?
        get() = args().getLong("min", -1).takeIf { it > 0 }
            ?.let { Calendar.getInstance().apply { timeInMillis = it } }
        set(v) { args().putLong("min", v?.timeInMillis ?: -1) }
    var onPick: ((Calendar) -> Unit)? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        val ctx = requireContext()
        var picked = (initial ?: Calendar.getInstance()).atMidnight()
        val summary = TextView(ctx)
        fun updateSummary() {
            summary.text = Format.dateLong(Format.dateIso(picked))
        }
        val calendar = CalendarGridView(ctx).apply {
            minDate = this@DatePickerSheet.minDate
            selected = picked
            showMonthOf(picked)
            onDayTap = { date ->
                picked = date; selected = date; refresh(); updateSummary()
            }
        }
        val content = LinearLayout(ctx).apply { orientation = LinearLayout.VERTICAL }
        content.addView(calendar)
        content.addView(quickChips(ctx, listOf("Hari ini", "Besok")) { index ->
            val date = Calendar.getInstance().atMidnight()
                .apply { add(Calendar.DAY_OF_MONTH, index) }
            if (minDate == null || date.dayKey() >= minDate!!.dayKey()) {
                picked = date; calendar.selected = date
                calendar.showMonthOf(date); updateSummary()
            }
        })
        updateSummary()
        return pickerRoot(ctx, sheetTitle, summary, content, "Pilih Tanggal",
            onConfirm = {
                val callback = onPick; onPick = null
                if (callback == null) callbackLost() else {
                    dismiss(); parentFragmentManager.executePendingTransactions()
                    callback.invoke(picked)
                }
            },
            onCancel = { dismiss() })
    }
}

/**
 * Date range picker custom: ketuk awal lalu akhir, pita rentang
 * teranimasi, ringkasan jumlah hari, chip rentang cepat.
 */
class DateRangePickerSheet : AppSheet() {
    override val swipeToDismiss: Boolean = false
    var sheetTitle: String
        get() = args().getString("title") ?: "Pilih Rentang Tanggal"
        set(v) { args().putString("title", v) }
    var initialStart: Calendar?
        get() = args().getLong("start", -1).takeIf { it > 0 }
            ?.let { Calendar.getInstance().apply { timeInMillis = it } }
        set(v) { args().putLong("start", v?.timeInMillis ?: -1) }
    var initialEnd: Calendar?
        get() = args().getLong("end", -1).takeIf { it > 0 }
            ?.let { Calendar.getInstance().apply { timeInMillis = it } }
        set(v) { args().putLong("end", v?.timeInMillis ?: -1) }
    var onPick: ((start: Calendar, end: Calendar) -> Unit)? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        val ctx = requireContext()
        var start = (initialStart ?: Calendar.getInstance()).atMidnight()
        var end: Calendar? = initialEnd?.atMidnight()
        var pickingEnd = end != null
        val summary = TextView(ctx)
        fun updateSummary() {
            val e = end
            summary.text = if (e == null) {
                "${Format.dateShort(Format.dateIso(start))} — ketuk tanggal selesai"
            } else {
                val days = ((e.timeInMillis - start.timeInMillis) /
                    (24L * 60 * 60 * 1000)).toInt() + 1
                "${Format.dateShort(Format.dateIso(start))} – " +
                    "${Format.dateShort(Format.dateIso(e))} · $days hari"
            }
            summary.animate().cancel()
            summary.alpha = 0.4f
            summary.animate().alpha(1f).setDuration(200)
                .setInterpolator(Anim.EASE_OUT).start()
        }
        val calendar = CalendarGridView(ctx).apply {
            rangeMode = true
            rangeStart = start; rangeEnd = end
            showMonthOf(start)
            onDayTap = { date ->
                when {
                    !pickingEnd || end != null -> {
                        // Mulai rentang baru.
                        start = date; end = null; pickingEnd = true
                    }
                    date.before(start) -> {
                        // Ketuk sebelum awal: jadikan awal baru.
                        start = date
                    }
                    else -> end = date
                }
                rangeStart = start; rangeEnd = end
                refresh(); updateSummary()
            }
        }
        val content = LinearLayout(ctx).apply { orientation = LinearLayout.VERTICAL }
        content.addView(calendar)
        content.addView(quickChips(ctx,
            listOf("Hari ini", "3 hari", "1 minggu")) { index ->
            val today = Calendar.getInstance().atMidnight()
            start = today
            end = (today.clone() as Calendar).apply {
                add(Calendar.DAY_OF_MONTH, when (index) { 0 -> 0; 1 -> 2; else -> 6 })
            }
            pickingEnd = true
            calendar.rangeStart = start; calendar.rangeEnd = end
            calendar.showMonthOf(start); updateSummary()
        })
        updateSummary()
        return pickerRoot(ctx, sheetTitle, summary, content, "Pilih Rentang",
            onConfirm = {
                val callback = onPick; onPick = null
                val finalEnd = end ?: start
                if (callback == null) callbackLost() else {
                    dismiss(); parentFragmentManager.executePendingTransactions()
                    callback.invoke(start, finalEnd)
                }
            },
            onCancel = { dismiss() })
    }
}

/**
 * Roda angka mengalir: seret/fling, snap ke nilai terdekat,
 * memutar (wrap), angka menjauh dari tengah mengecil dan memudar,
 * haptic tick tiap nilai berubah. Hanya roda ini yang invalidate.
 */
private class WheelView(context: Context, private val count: Int,
                        initial: Int) : View(context) {
    var onValueChanged: ((Int) -> Unit)? = null
    private var offset: Float = initial.toFloat()
    private var lastTick: Int = initial
    private val itemH: Float = dp(48).toFloat()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
    }
    private var animator: ValueAnimator? = null
    private var lastY = 0f
    private var downY = 0f
    private var tracker: VelocityTracker? = null

    val value: Int get() = ((offset.roundToInt() % count) + count) % count

    init { isClickable = true }

    override fun onMeasure(w: Int, h: Int) {
        setMeasuredDimension(MeasureSpec.getSize(w), dp(48) * 5)
    }

    override fun onDraw(canvas: Canvas) {
        val centerY = height / 2f
        val center = offset.roundToInt()
        for (i in center - 3..center + 3) {
            val distance = i - offset
            val y = centerY + distance * itemH
            val ratio = abs(distance).coerceAtMost(2.5f) / 2.5f
            paint.textSize = dp(26) - ratio * dp(9)
            paint.typeface = if (abs(distance) < 0.5f)
                Typeface.DEFAULT_BOLD else Typeface.DEFAULT
            paint.color = themeColor(R.color.text)
            paint.alpha = (255 - ratio * 190).toInt()
            val v = ((i % count) + count) % count
            val baseline = y - (paint.descent() + paint.ascent()) / 2
            canvas.drawText(String.format(Locale.US, "%02d", v),
                width / 2f, baseline, paint)
        }
    }

    private fun setOffset(v: Float) {
        offset = v
        val current = value
        if (current != lastTick) {
            lastTick = current
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            onValueChanged?.invoke(current)
        }
        invalidate()
    }

    fun animateTo(target: Int) {
        animator?.cancel()
        // Jalur memutar terpendek menuju target.
        var delta = (target - value).toFloat()
        if (delta > count / 2) delta -= count
        if (delta < -count / 2) delta += count
        val from = offset
        animator = ValueAnimator.ofFloat(from, from + delta).apply {
            duration = 420
            interpolator = DecelerateInterpolator(1.6f)
            addUpdateListener { setOffset(it.animatedValue as Float) }
            start()
        }
    }

    private fun snap(velocityY: Float) {
        animator?.cancel()
        // Fling: lemparan diteruskan lalu berhenti di nilai bulat.
        val fling = (-velocityY / itemH * 0.28f).coerceIn(-count.toFloat(), count.toFloat())
        val target = (offset + fling).roundToInt().toFloat()
        val from = offset
        animator = ValueAnimator.ofFloat(from, target).apply {
            duration = (260 + abs(target - from) * 55).toLong().coerceAtMost(900)
            interpolator = DecelerateInterpolator(1.8f)
            addUpdateListener { setOffset(it.animatedValue as Float) }
            start()
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                animator?.cancel()
                lastY = event.y; downY = event.y
                tracker = VelocityTracker.obtain().apply { addMovement(event) }
                parent?.requestDisallowInterceptTouchEvent(true)
            }
            MotionEvent.ACTION_MOVE -> {
                tracker?.addMovement(event)
                setOffset(offset - (event.y - lastY) / itemH)
                lastY = event.y
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                tracker?.apply {
                    addMovement(event); computeCurrentVelocity(1000)
                    snap(if (abs(event.y - downY) < dp(4)) 0f else yVelocity)
                    recycle()
                }
                tracker = null
                parent?.requestDisallowInterceptTouchEvent(false)
                performClick()
            }
        }
        return true
    }

    override fun performClick(): Boolean {
        super.performClick(); return true
    }
}

/**
 * Time picker custom: roda jam + menit mengalir, tampilan besar
 * yang ikut berubah, chip jam populer.
 */
class TimePickerSheet : AppSheet() {
    override val swipeToDismiss: Boolean = false
    var sheetTitle: String
        get() = args().getString("title") ?: "Pilih Jam"
        set(v) { args().putString("title", v) }
    var initialHour: Int
        get() = args().getInt("hour", 17)
        set(v) { args().putInt("hour", v) }
    var initialMinute: Int
        get() = args().getInt("minute", 0)
        set(v) { args().putInt("minute", v) }
    var onPick: ((String) -> Unit)? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        val ctx = requireContext()
        var hour = initialHour.coerceIn(0, 23)
        var minute = initialMinute.coerceIn(0, 59)
        val summary = TextView(ctx).apply {
            text = "Geser roda jam dan menit"
        }
        val bigTime = TextView(ctx).apply {
            textSize = 42f; typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
            setTextColor(themeColor(R.color.text))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(4) }
        }
        fun updateBig() {
            bigTime.text = String.format(Locale.US, "%02d:%02d", hour, minute)
        }
        val hourWheel = WheelView(ctx, 24, hour).apply {
            onValueChanged = { hour = it; updateBig() }
            contentDescription = "Jam"
        }
        val minuteWheel = WheelView(ctx, 60, minute).apply {
            onValueChanged = { minute = it; updateBig() }
            contentDescription = "Menit"
        }
        val wheels = FrameLayout(ctx)
        // Pita tengah penanda nilai terpilih + hairline atas/bawah.
        wheels.addView(View(ctx).apply {
            background = GradientDrawable().apply {
                cornerRadius = dp(16).toFloat()
                setColor(themeColor(R.color.surface2))
            }
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(48), Gravity.CENTER)
        })
        val wheelRow = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER
        }
        hourWheel.layoutParams =
            LinearLayout.LayoutParams(hourWheel.dp(88), ViewGroup.LayoutParams.WRAP_CONTENT)
        minuteWheel.layoutParams =
            LinearLayout.LayoutParams(minuteWheel.dp(88), ViewGroup.LayoutParams.WRAP_CONTENT)
        wheelRow.addView(hourWheel)
        wheelRow.addView(TextView(ctx).apply {
            text = ":"; textSize = 26f; typeface = Typeface.DEFAULT_BOLD
            setTextColor(themeColor(R.color.muted))
        })
        wheelRow.addView(minuteWheel)
        wheels.addView(wheelRow)
        // Label Jam / Menit di atas roda.
        val labels = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER
        }
        listOf("Jam", "Menit").forEachIndexed { i, label ->
            labels.addView(TextView(ctx).apply {
                text = label; textSize = 11.5f; gravity = Gravity.CENTER
                typeface = Typeface.DEFAULT_BOLD
                setTextColor(themeColor(R.color.faint))
                layoutParams = LinearLayout.LayoutParams(dp(88),
                    ViewGroup.LayoutParams.WRAP_CONTENT)
                    .apply { if (i == 1) marginStart = dp(14) }
            })
        }
        val content = LinearLayout(ctx).apply { orientation = LinearLayout.VERTICAL }
        content.addView(bigTime)
        content.addView(labels)
        content.addView(wheels)
        val quick = listOf(7 to 0, 12 to 0, 17 to 0, 20 to 0)
        content.addView(quickChips(ctx,
            quick.map { String.format(Locale.US, "%02d:%02d", it.first, it.second) }
        ) { index ->
            hourWheel.animateTo(quick[index].first)
            minuteWheel.animateTo(quick[index].second)
        })
        updateBig()
        return pickerRoot(ctx, sheetTitle, summary, content, "Pilih Jam",
            onConfirm = {
                val callback = onPick; onPick = null
                val value = String.format(Locale.US, "%02d:%02d",
                    hourWheel.value, minuteWheel.value)
                if (callback == null) callbackLost() else {
                    dismiss(); parentFragmentManager.executePendingTransactions()
                    callback.invoke(value)
                }
            },
            onCancel = { dismiss() })
    }
}

