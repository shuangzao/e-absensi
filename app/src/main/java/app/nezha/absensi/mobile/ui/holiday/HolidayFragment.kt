package app.nezha.absensi.mobile.ui.holiday
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.fragment.app.viewModels
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.Holiday
import app.nezha.absensi.mobile.databinding.FragmentHolidayBinding
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.ActionRows
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.detail.DetailFragment
import dagger.hilt.android.AndroidEntryPoint
import java.util.Calendar
import kotlin.math.abs
import kotlinx.coroutines.launch

/**
 * Kalender libur interaktif: grid tanggal (Senin-Minggu), tap tanggal,
 * swipe kiri/kanan ganti bulan, tanda libur/hari ini/dipilih, legenda.
 * Tap hari libur (grid atau daftar) membuka detail + surat edaran.
 */
@AndroidEntryPoint class HolidayFragment : Fragment() {
    private var _binding: FragmentHolidayBinding? = null
    private val binding get() = _binding!!
    private val viewModel: HolidayViewModel by viewModels()
    private var shimmer: android.animation.ObjectAnimator? = null
    private var holidays: List<Holiday> = emptyList()
    private var selectedDay: Int? = null
    private var swipeStartX = 0f

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentHolidayBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition.apply(this, binding.root)) Anim.enter(binding.root)
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener {
            viewModel.refresh { if (_binding != null) binding.swipe.isRefreshing = false }
        }
        binding.prevMonth.setOnClickListener {
            Anim.press(it); moveMonth(-1)
        }
        binding.nextMonth.setOnClickListener {
            Anim.press(it); moveMonth(1)
        }
        buildWeekdayHeader()
        setupSwipe()
        renderMonth()
        renderGrid()
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                launch {
                    viewModel.message.collect { msg ->
                        if (msg != null && _binding != null) {
                            AppToast.show(binding.root, msg, success = false)
                            viewModel.clearMessage()
                        }
                    }
                }
                viewModel.state.collect { ui ->
                    if (_binding == null) return@collect
                    binding.swipe.isRefreshing = false
                    when (ui) {
                        is app.nezha.absensi.mobile.ui.common.UiState.Loading -> {
                            binding.skeleton.root.isVisible = holidays.isEmpty()
                            binding.empty.hideEmptyState()
                        }
                        is app.nezha.absensi.mobile.ui.common.UiState.Error -> {
                            binding.skeleton.root.isVisible = false
                            binding.rows.isVisible = false
                            binding.empty.showEmptyState(
                                "Gagal memuat kalender libur", ui.message,
                                isError = true) { viewModel.refresh() }
                        }
                        is app.nezha.absensi.mobile.ui.common.UiState.Success -> {
                            binding.skeleton.root.isVisible = false
                            holidays = ui.data
                            renderGrid()
                            renderRows(ui.data)
                        }
                    }
                }
            }
        }
    }

    private fun moveMonth(delta: Int) {
        selectedDay = null
        viewModel.moveMonth(delta)
        renderMonth()
        renderGrid()
        binding.selectedInfo.text = ""
    }

    private fun setupSwipe() {
        binding.calendarBox.setOnTouchListener { v, event ->
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> { swipeStartX = event.x; false }
                MotionEvent.ACTION_UP -> {
                    val dx = event.x - swipeStartX
                    if (abs(dx) > dp(72)) {
                        v.performHapticFeedback(
                            android.view.HapticFeedbackConstants.KEYBOARD_TAP)
                        moveMonth(if (dx < 0) 1 else -1)
                        true
                    } else false
                }
                else -> false
            }
        }
    }

    private fun buildWeekdayHeader() {
        binding.weekdayRow.removeAllViews()
        listOf("Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min").forEach { day ->
            binding.weekdayRow.addView(TextView(requireContext()).apply {
                text = day; gravity = Gravity.CENTER; setTextAppearance(R.style.Text_Absensi_MicroStrong)
                setTextColor(themeColor(R.color.faint))
                setTypeface(typeface, Typeface.BOLD)
                layoutParams = LinearLayout.LayoutParams(
                    0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
        }
    }

    private fun holidayOn(date: Calendar): Holiday? {
        val key = "%04d-%02d-%02d".format(
            date.get(Calendar.YEAR), date.get(Calendar.MONTH) + 1,
            date.get(Calendar.DAY_OF_MONTH))
        return holidays.firstOrNull { it.date?.take(10) == key }
    }

    /** Hari kerja pengganti yang ditetapkan perusahaan (kind=workday),
     *  mis. Sabtu masuk mengganti libur; sisanya mengikuti akhir pekan. */
    private fun Holiday.isWorkday(): Boolean =
        kind?.lowercase() == "workday" || type?.lowercase() == "workday"

    private fun renderGrid() {
        if (_binding == null) return
        val month = viewModel.month
        val first = (month.clone() as Calendar).apply {
            set(Calendar.DAY_OF_MONTH, 1)
        }
        // Senin = kolom 0.
        val offset = (first.get(Calendar.DAY_OF_WEEK) + 5) % 7
        val today = Calendar.getInstance()
        val todayKey = "%04d-%02d-%02d".format(
            today.get(Calendar.YEAR), today.get(Calendar.MONTH) + 1,
            today.get(Calendar.DAY_OF_MONTH))
        // Granular: bulan/pilihan/libur sama -> grid tidak dibangun ulang.
        if (Granular.unchanged(binding.calendarGrid,
                "${month.get(Calendar.YEAR)}-${month.get(Calendar.MONTH)}" +
                    "-$selectedDay-$todayKey-${holidays.hashCode()}")) return
        binding.calendarGrid.removeAllViews()
        // SELALU 6 baris (42 sel) supaya tinggi kalender tetap dan
        // tidak gerak-gerak antarbulan; sel di luar bulan diisi
        // tanggal bulan sebelum/sesudahnya dengan warna redup.
        for (rowIndex in 0 until 6) {
            val row = LinearLayout(requireContext()).apply {
                orientation = LinearLayout.HORIZONTAL
            }
            for (col in 0..6) {
                val date = (first.clone() as Calendar).apply {
                    add(Calendar.DAY_OF_MONTH, rowIndex * 7 + col - offset)
                }
                row.addView(dayCell(date, todayKey))
            }
            binding.calendarGrid.addView(row)
        }
    }

    private fun dayCell(date: Calendar, todayKey: String): View {
        val month = viewModel.month
        val day = date.get(Calendar.DAY_OF_MONTH)
        val otherMonth = date.get(Calendar.MONTH) != month.get(Calendar.MONTH) ||
            date.get(Calendar.YEAR) != month.get(Calendar.YEAR)
        val key = "%04d-%02d-%02d".format(
            date.get(Calendar.YEAR), date.get(Calendar.MONTH) + 1, day)
        val holiday = if (otherMonth) null else holidayOn(date)
        val workday = holiday?.isWorkday() == true
        val isToday = key == todayKey
        val isSelected = !otherMonth && day == selectedDay
        val cell = LinearLayout(requireContext()).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(0, dp(44), 1f)
            alpha = if (otherMonth) 0.4f else 1f
        }
        val circle = TextView(requireContext()).apply {
            text = day.toString(); gravity = Gravity.CENTER; setTextAppearance(R.style.Text_Absensi_Body)
            setTypeface(typeface, if (holiday != null || isToday)
                Typeface.BOLD else Typeface.NORMAL)
            // Compact ala Threads: libur = teks merah + titik merah,
            // hari kerja perusahaan = teks hijau + titik hijau,
            // hari ini = lingkaran hijau penuh, dipilih = ring aksen,
            // tanggal bulan lain = redup.
            setTextColor(when {
                isToday && !otherMonth -> Color.WHITE
                otherMonth -> themeColor(R.color.faint)
                workday -> themeColor(R.color.green)
                holiday != null -> themeColor(R.color.live)
                else -> themeColor(R.color.text)
            })
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                when {
                    isToday && !otherMonth ->
                        setColor(requireContext().themeColor(R.color.green))
                    isSelected -> {
                        setColor(Color.TRANSPARENT)
                        setStroke(dp(2), requireContext().themeColor(R.color.accent))
                    }
                    else -> setColor(Color.TRANSPARENT)
                }
            }
            layoutParams = LinearLayout.LayoutParams(dp(34), dp(34))
        }
        cell.addView(circle)
        // Titik penanda: merah libur, hijau hari kerja perusahaan.
        cell.addView(View(requireContext()).apply {
            layoutParams = LinearLayout.LayoutParams(dp(6), dp(6)).apply {
                topMargin = dp(2)
            }
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(when {
                    workday -> themeColor(R.color.green)
                    holiday != null -> themeColor(R.color.live)
                    else -> Color.TRANSPARENT
                })
            }
        })
        cell.isClickable = true
        cell.isFocusable = true
        cell.contentDescription = buildString {
            append("Tanggal $day")
            if (otherMonth) append(" bulan lain")
            if (isToday) append(", hari ini")
            if (holiday != null) append(
                if (workday) ", hari kerja: ${holiday.name}"
                else ", libur: ${holiday.name}")
        }
        if (holiday != null) {
            // Nama deterministik sel kalender (beda dari baris daftar
            // supaya tidak ada dua target bernama sama).
            val transition = "detail_holiday_grid_${holiday.id}_${holiday.date}"
            cell.transitionName = transition
            cell.tag = transition
        }
        cell.setOnClickListener { view ->
            if (otherMonth) {
                // Ketuk tanggal bulan lain: pindah bulan itu.
                Anim.press(view)
                moveMonth(if (date.timeInMillis >
                    (month.clone() as Calendar).apply {
                        set(Calendar.DAY_OF_MONTH, 1) }.timeInMillis) 1 else -1)
                selectedDay = day
                renderGrid()
                return@setOnClickListener
            }
            selectedDay = day
            if (holiday != null) {
                // JANGAN renderGrid() dulu: itu membangun ulang grid dan
                // view sumber shared element jadi terlepas dari layar.
                // Ring pilihan digambar saat kembali (view dibuat ulang).
                binding.selectedInfo.text =
                    "${Format.dateLong(holiday.date)} · ${holiday.name}"
                openDetail(holiday, view)
            } else {
                Anim.press(view)
                renderGrid()
                binding.selectedInfo.text =
                    "${Format.dateLong(Format.dateIso(date))} · " +
                        "tidak ada hari libur pada tanggal ini."
            }
        }
        return cell
    }

    private fun renderRows(list: List<Holiday>) {
        binding.rows.isVisible = true
        if (Granular.unchanged(binding.rows, list.toString())) {
            if (list.isEmpty()) binding.empty.showEmptyState(
                "Tidak ada libur / hari kerja khusus bulan ini",
                "Libur nasional, cuti bersama, libur perusahaan, dan hari kerja pengganti akan tampil di sini.")
            else binding.empty.hideEmptyState()
            return
        }
        binding.rows.removeAllViews()
        list.forEach { holiday ->
            // Kartu daftar pendek dan jelas: nama + tanggal + badge
            // jenis saja. Keterangan panjang dan surat edaran hanya
            // tampil di halaman detail saat kartu diketuk.
            ActionRows.add(
                binding.rows, R.drawable.ic3d_holiday,
                holiday.name,
                Format.dateLong(holiday.date),
                status = holidayBadge(holiday),
                onClick = { /* diganti di bawah dengan view sumber */ })
            val row = binding.rows.getChildAt(binding.rows.childCount - 1)
            val transition = "detail_holiday_row_${holiday.id}_${holiday.date}"
            row.transitionName = transition
            row.tag = transition
            row.setOnClickListener { view ->
                openDetail(holiday, view)
            }
        }
        if (list.isEmpty()) binding.empty.showEmptyState(
            "Tidak ada libur / hari kerja khusus bulan ini",
            "Libur nasional, cuti bersama, libur perusahaan, dan hari kerja pengganti akan tampil di sini.")
        else binding.empty.hideEmptyState()
    }

    private fun openDetail(holiday: Holiday, source: View) {
        // Nama mengikuti view sumbernya (sel grid / baris daftar),
        // supaya arah kembali menyusut ke view yang sama persis.
        val transition = source.tag as? String
            ?: "detail_holiday_row_${holiday.id}_${holiday.date}"
        val detail = DetailFragment.newInstance(
            transitionName = transition,
            kind = if (holiday.isWorkday()) "DETAIL HARI KERJA" else "DETAIL LIBUR",
            icon = R.drawable.ic3d_holiday,
            title = holiday.name,
            subtitle = Format.dateLong(holiday.date),
            badge = holidayLabel(holiday),
            explain = holiday.description,
            // Tanggal sudah di subtitle dan keterangan sudah jadi
            // penjelasan — tidak diulang lagi di rincian.
            rows = listOf(
                "Jenis" to holidayLabel(holiday),
                "Surat edaran" to (holiday.letterName
                    ?: if (!holiday.letterUrl.isNullOrBlank())
                        "Tersedia" else "Tidak ada surat edaran")
            ),
            actionLabel = if (!holiday.letterUrl.isNullOrBlank())
                "Buka Surat Edaran" else null,
            actionUrl = holiday.letterUrl,
            actionSub = holiday.letterName?.let {
                "$it · dibuka di aplikasi/browser untuk diunduh" }
        )
        (activity as? MainActivity)?.openDetail(detail, source, transition)
    }

    private fun renderMonth() { binding.monthLabel.text = viewModel.monthLabel() }
    /** Badge kartu daftar: pendek supaya kolom teks tidak sempit.
     *  Label lengkap tetap dipakai di halaman detail. */
    private fun holidayBadge(holiday: Holiday): String =
        if (holiday.isWorkday()) "Hari kerja"
        else when (holiday.type?.lowercase()) {
            "national", "nasional" -> "Libur nasional"
            "collective", "cuti_bersama", "bersama" -> "Cuti bersama"
            else -> "Libur perusahaan"
        }

    private fun holidayLabel(holiday: Holiday): String? =
        if (holiday.isWorkday()) "Hari kerja perusahaan"
        else holidayTypeLabel(holiday.type) ?: "Hari libur perusahaan"

    private fun holidayTypeLabel(type: String?): String? = when (type?.lowercase()) {
        "national", "nasional" -> "Libur nasional"
        "collective", "cuti_bersama", "bersama" -> "Cuti bersama"
        "company", "perusahaan" -> "Libur perusahaan"
        null, "" -> null
        else -> type.replace('_', ' ').replaceFirstChar { it.uppercaseChar() }
    }
    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()
    override fun onDestroyView() {
        shimmer?.cancel(); super.onDestroyView(); _binding = null
    }
}



