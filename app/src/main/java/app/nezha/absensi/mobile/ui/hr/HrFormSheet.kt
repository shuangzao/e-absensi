package app.nezha.absensi.mobile.ui.hr
import app.nezha.absensi.mobile.ui.common.showSafe

import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.widget.NestedScrollView
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.ui.common.AttachmentField
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.DatePickerSheet
import app.nezha.absensi.mobile.ui.common.DateRangePickerSheet
import app.nezha.absensi.mobile.ui.common.TimePickerSheet
import app.nezha.absensi.mobile.ui.common.applyThreadsButton
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.threadsInput
import app.nezha.absensi.mobile.ui.common.threadsLabel
import com.google.android.material.button.MaterialButton
import com.google.gson.JsonObject
import java.util.Calendar

/**
 * Form sheet generik HR: field menyesuaikan fitur (WFH rentang
 * tanggal, tugas tenggat, progress persen, klaim nominal, survei,
 * absen lembur tanggal+jam, pengumuman/dokumen/aset judul+isi).
 * Tanggal/jam selalu picker visual custom, bukan ketik manual.
 * Sheet tidak tertutup sebelum terkirim; error tampil di sheet.
 */
class HrFormSheet : AppSheet() {
    var feature: HrFeature
        get() = HrFeature.byKey(args().getString("feature")) ?: HrFeature.WFH
        set(v) { args().putString("feature", v.key) }
    /** Survei yang dijawab (mode respons); null = buat data baru. */
    var surveyId: Long?
        get() = args().getLong("survey_id", -1).takeIf { it > 0 }
        set(v) { args().putLong("survey_id", v ?: -1) }
    var surveyTitle: String?
        get() = args().getString("survey_title")
        set(v) { args().putString("survey_title", v) }
    /** (resource, body, selesai) — pemanggil mengirim ke API. */
    var onSubmit: ((resource: String, body: JsonObject,
                    done: (error: String?) -> Unit) -> Unit)? = null

    private var titleInput: EditText? = null
    private var descInput: EditText? = null
    private var amountInput: EditText? = null
    private var percentInput: EditText? = null
    private var categoryInput: EditText? = null
    private var dateValue: TextView? = null
    private var rangeValue: TextView? = null
    private var startTimeValue: TextView? = null
    private var endTimeValue: TextView? = null
    private var errorView: TextView? = null
    private var submitButton: MaterialButton? = null
    private var pickedDate: Calendar? = null
    private var rangeStart: Calendar? = null
    private var rangeEnd: Calendar? = null
    private var startTime: String? = null
    private var endTime: String? = null
    private var submitting = false
    private var attachmentField: AttachmentField? = null
    private val attachmentPicker = registerForActivityResult(
        ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) attachmentField?.attach(uri)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("f_title", titleInput?.text?.toString())
        outState.putString("f_desc", descInput?.text?.toString())
        outState.putString("f_amount", amountInput?.text?.toString())
        outState.putString("f_percent", percentInput?.text?.toString())
        outState.putString("f_category", categoryInput?.text?.toString())
        outState.putLong("f_date", pickedDate?.timeInMillis ?: -1)
        outState.putLong("f_range_start", rangeStart?.timeInMillis ?: -1)
        outState.putLong("f_range_end", rangeEnd?.timeInMillis ?: -1)
        outState.putString("f_start_time", startTime)
        outState.putString("f_end_time", endTime)
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        val ctx = requireContext()
        val content = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.bg_sheet)
            setPadding(dp(16), dp(12), dp(16), dp(20))
        }
        content.addView(View(ctx).apply {
            setBackgroundResource(R.drawable.bg_handle)
            layoutParams = LinearLayout.LayoutParams(dp(40), dp(4)).apply {
                gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(16)
            }
        })
        content.addView(TextView(ctx).apply {
            text = if (surveyId != null) "Isi Survei"
                else if (feature == HrFeature.OVERTIME_ATTENDANCE)
                    "Mulai Absen Lembur"
                else feature.addLabel ?: feature.title
            setTextAppearance(R.style.Text_Absensi_Title)
            setTextColor(themeColor(R.color.text))
        })
        if (surveyId != null && !surveyTitle.isNullOrBlank()) {
            content.addView(TextView(ctx).apply {
                text = surveyTitle
                setTextAppearance(R.style.Text_Absensi_Secondary)
                setTextColor(themeColor(R.color.muted))
                layoutParams = topMargin(4)
            })
        }
        buildFields(content)
        restoreState(state)
        errorView = TextView(ctx).apply {
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.live))
            isVisible = false
            layoutParams = topMargin(12)
        }
        content.addView(errorView)
        submitButton = MaterialButton(ctx).apply {
            text = if (surveyId != null) "Kirim Jawaban" else "Kirim"
            applyThreadsButton()
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(52)).apply {
                topMargin = dp(16)
            }
            setOnClickListener { Anim.press(it); submit() }
        }
        content.addView(submitButton)
        content.addView(TextView(ctx).apply {
            text = "Batal"
            setTextAppearance(R.style.Text_Absensi_Body)
            setTextColor(themeColor(R.color.muted))
            gravity = Gravity.CENTER
            setPadding(dp(16), dp(14), dp(16), dp(6))
            isClickable = true; isFocusable = true
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(4)
            }
            setOnClickListener { if (!submitting) dismiss() }
        })
        return NestedScrollView(ctx).apply {
            isFillViewport = false
            addView(content)
        }
    }

    /** Pulihkan isian + pilihan tanggal/jam sesudah recreate. */
    private fun restoreState(state: Bundle?) {
        if (state == null) return
        titleInput?.setText(state.getString("f_title") ?: "")
        descInput?.setText(state.getString("f_desc") ?: "")
        amountInput?.setText(state.getString("f_amount") ?: "")
        percentInput?.setText(state.getString("f_percent") ?: "")
        categoryInput?.setText(state.getString("f_category") ?: "")
        fun cal(key: String): Calendar? =
            state.getLong(key, -1).takeIf { it > 0 }?.let {
                Calendar.getInstance().apply { timeInMillis = it }
            }
        pickedDate = cal("f_date")
        rangeStart = cal("f_range_start")
        rangeEnd = cal("f_range_end")
        startTime = state.getString("f_start_time")
        endTime = state.getString("f_end_time")
        pickedDate?.let {
            dateValue?.text = Format.dateShort(Format.dateIso(it))
            dateValue?.setTextColor(requireContext().themeColor(R.color.text))
        }
        if (rangeStart != null && rangeEnd != null) {
            rangeValue?.text =
                "${Format.dateShort(Format.dateIso(rangeStart!!))} – " +
                    Format.dateShort(Format.dateIso(rangeEnd!!))
            rangeValue?.setTextColor(requireContext().themeColor(R.color.text))
        }
        startTime?.let {
            startTimeValue?.text = it
            startTimeValue?.setTextColor(requireContext().themeColor(R.color.text))
        }
        endTime?.let {
            endTimeValue?.text = it
            endTimeValue?.setTextColor(requireContext().themeColor(R.color.text))
        }
    }

    private fun buildFields(content: LinearLayout) {
        val ctx = requireContext()
        fun label(text: String) {
            content.addView(ctx.threadsLabel(text).apply {
                layoutParams = topMargin(16)
            })
        }
        fun input(hint: String, multiline: Boolean = false,
                  type: Int = InputType.TYPE_CLASS_TEXT): EditText {
            val field = ctx.threadsInput(hint, multiline = multiline,
                maxLength = if (multiline) 1000 else 160, inputType = type)
            field.layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                if (multiline) dp(96) else dp(56)).apply { topMargin = dp(8) }
            content.addView(field)
            return field
        }
        fun pickerRow(hint: String, onClick: (TextView) -> Unit): TextView {
            val row = TextView(ctx).apply {
                text = hint
                setTextAppearance(R.style.Text_Absensi_Body)
                setTextColor(themeColor(R.color.faint))
                setBackgroundResource(R.drawable.bg_input)
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(16), 0, dp(16), 0)
                isClickable = true; isFocusable = true
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(56)).apply {
                    topMargin = dp(8)
                }
                setOnClickListener { Anim.press(it); onClick(this) }
            }
            content.addView(row)
            return row
        }
        when {
            surveyId != null -> {
                label("Jawaban")
                descInput = input("Tulis jawabanmu", multiline = true)
            }
            feature == HrFeature.WFH -> {
                label("Rentang tanggal WFH")
                rangeValue = pickerRow("Pilih tanggal mulai – selesai") { row ->
                    DateRangePickerSheet().apply {
                        sheetTitle = "Rentang WFH"
                        initialStart = rangeStart
                        initialEnd = rangeEnd
                        onPick = { start, end ->
                            rangeStart = start; rangeEnd = end
                            row.text = "${Format.dateShort(Format.dateIso(start))}" +
                                " – ${Format.dateShort(Format.dateIso(end))}"
                            row.setTextColor(row.themeColor(R.color.text))
                        }
                    }.showSafe(parentFragmentManager, "wfh-range")
                }
                label("Alasan")
                descInput = input("Alasan WFH", multiline = true)
            }
            feature == HrFeature.TASKS -> {
                label("Judul tugas")
                titleInput = input("Judul tugas")
                label("Detail")
                descInput = input("Detail tugas", multiline = true)
                label("Batas waktu")
                dateValue = pickerRow("Pilih batas waktu") { row ->
                    pickDate("Batas Waktu", row) { pickedDate = it }
                }
            }
            feature == HrFeature.PROGRESS -> {
                label("Judul progress")
                titleInput = input("Pekerjaan yang dilaporkan")
                label("Progress (%)")
                percentInput = input("0 – 100",
                    type = InputType.TYPE_CLASS_NUMBER)
                label("Catatan")
                descInput = input("Yang sudah dikerjakan dan kendalanya",
                    multiline = true)
            }
            feature == HrFeature.REIMBURSEMENTS -> {
                label("Judul klaim")
                titleInput = input("Contoh: Transport kunjungan klien")
                label("Kategori")
                categoryInput = input("Transport / Konsumsi / Lainnya")
                label("Nominal (Rp)")
                amountInput = input("Contoh: 150000",
                    type = InputType.TYPE_CLASS_NUMBER)
                label("Tanggal pengeluaran")
                dateValue = pickerRow("Pilih tanggal") { row ->
                    pickDate("Tanggal Pengeluaran", row) { pickedDate = it }
                }
                label("Keterangan")
                descInput = input("Keterangan pengeluaran", multiline = true)
                label("Bukti pengeluaran")
                attachmentField = AttachmentField(ctx).apply {
                    bindScope(viewLifecycleOwner.lifecycleScope)
                    onPickRequested = {
                        attachmentPicker.launch(arrayOf("image/*",
                            "application/pdf",
                            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                            "application/msword"))
                    }
                    setOnLongClickListener { clear(); true }
                    layoutParams = topMargin(8)
                }
                content.addView(attachmentField)
            }
            feature == HrFeature.OVERTIME_ATTENDANCE -> {
                // Sesi lembur: tanggal/jam dicatat server saat
                // mulai/selesai dengan selfie wajah + GPS.
                label("Alasan lembur")
                descInput = input("Pekerjaan yang dilemburkan", multiline = true)
            }
            feature == HrFeature.ASSETS -> {
                label("Nama aset")
                titleInput = input("Contoh: Laptop Lenovo ThinkPad")
                label("Kategori")
                categoryInput = input("Elektronik / Kendaraan / Lainnya")
                label("Keterangan")
                descInput = input("Kondisi dan pemegang aset", multiline = true)
            }
            else -> {
                // Pengumuman, dokumen, survei baru.
                label("Judul")
                titleInput = input("Judul ${feature.title.lowercase()}")
                label(if (feature == HrFeature.DOCUMENTS) "Keterangan"
                    else "Isi")
                descInput = input(
                    if (feature == HrFeature.SURVEYS) "Pertanyaan survei"
                    else "Isi ${feature.title.lowercase()}",
                    multiline = true)
            }
        }
    }

    private fun pickDate(title: String, row: TextView,
                         onPicked: (Calendar) -> Unit) {
        DatePickerSheet().apply {
            sheetTitle = title
            initial = pickedDate
            onPick = { picked ->
                onPicked(picked)
                row.text = Format.dateShort(Format.dateIso(picked))
                row.setTextColor(row.themeColor(R.color.text))
            }
        }.showSafe(parentFragmentManager, "hr-date")
    }

    private fun pickTime(title: String, initialHour: Int,
                         onPicked: (String) -> Unit) {
        TimePickerSheet().apply {
            sheetTitle = title
            this.initialHour = initialHour
            initialMinute = 0
            onPick = onPicked
        }.showSafe(parentFragmentManager, "hr-time")
    }

    private fun submit() {
        if (submitting) return
        val title = titleInput?.text?.toString()?.trim().orEmpty()
        val desc = descInput?.text?.toString()?.trim().orEmpty()
        val error = validate(title, desc)
        if (error != null) {
            showError(error)
            AppToast.show(requireView(), error, success = false)
            return
        }
        val body = JsonObject().apply {
            if (title.isNotBlank()) addProperty("title", title)
            if (desc.isNotBlank()) {
                addProperty("description", desc)
                addProperty("reason", desc)
                addProperty("note", desc)
            }
            categoryInput?.text?.toString()?.trim()
                ?.takeIf { it.isNotBlank() }
                ?.let { addProperty("category", it) }
            amountInput?.text?.toString()?.filter { it.isDigit() }
                ?.toLongOrNull()?.let { addProperty("amount", it) }
            percentInput?.text?.toString()?.toIntOrNull()
                ?.let { addProperty("progress_percent", it) }
            pickedDate?.let {
                val iso = Format.dateIso(it)
                addProperty("date", iso)
                if (feature == HrFeature.TASKS) addProperty("due_date", iso)
                if (feature == HrFeature.REIMBURSEMENTS)
                    addProperty("expense_date", iso)
            }
            // Bukti struk/nota reimbursement (pemilih berkas +
            // progres baca di AttachmentField, progres kirim di
            // tombol + bidang bukti saat submit).
            attachmentField?.attachment?.let {
                addProperty("attachment_name", it.name)
                addProperty("attachment_mime", it.mime)
                addProperty("attachment_base64", it.base64)
            }
            rangeStart?.let { addProperty("start_date", Format.dateIso(it)) }
            rangeEnd?.let { addProperty("end_date", Format.dateIso(it)) }
            startTime?.let { addProperty("start_time", it) }
            endTime?.let { addProperty("end_time", it) }
            surveyId?.let {
                addProperty("survey_id", it)
                addProperty("answer", desc)
            }
        }
        val resource = if (surveyId != null) "survey-responses"
            else feature.resource ?: return
        if (onSubmit == null) { callbackLost(); return }
        setSubmitting(true)
        onSubmit?.invoke(resource, body) { failure ->
            if (!isAdded) return@invoke
            setSubmitting(false)
            if (failure == null) dismiss() else showError(failure)
        }
    }

    private fun validate(title: String, desc: String): String? = when {
        surveyId != null && desc.length < 2 -> "Jawaban wajib diisi"
        feature == HrFeature.WFH && (rangeStart == null || rangeEnd == null) ->
            "Pilih rentang tanggal WFH"
        feature == HrFeature.WFH && desc.length < 5 ->
            "Alasan WFH minimal 5 karakter"
        feature == HrFeature.OVERTIME_ATTENDANCE && desc.length < 5 ->
            "Alasan lembur minimal 5 karakter"
        feature == HrFeature.REIMBURSEMENTS &&
            attachmentField?.preparing == true ->
            "Bukti masih disiapkan, tunggu sebentar"
        feature == HrFeature.REIMBURSEMENTS && pickedDate == null ->
            "Pilih tanggal pengeluaran"
        feature == HrFeature.REIMBURSEMENTS && title.length < 3 ->
            "Judul klaim wajib diisi"
        feature == HrFeature.REIMBURSEMENTS &&
            (amountInput?.text?.toString()?.filter { it.isDigit() }
                ?.toLongOrNull() ?: 0L) <= 0L ->
            "Nominal klaim wajib lebih dari 0"
        feature == HrFeature.PROGRESS && title.length < 3 ->
            "Judul progress wajib diisi"
        feature == HrFeature.PROGRESS &&
            (percentInput?.text?.toString()?.toIntOrNull() ?: -1) !in 0..100 ->
            "Progress harus 0 sampai 100"
        surveyId == null && feature != HrFeature.WFH &&
            feature != HrFeature.OVERTIME_ATTENDANCE && title.length < 3 ->
            "Judul wajib diisi"
        surveyId == null && feature != HrFeature.WFH &&
            feature != HrFeature.OVERTIME_ATTENDANCE && desc.length < 3 ->
            "Isi/keterangan wajib diisi"
        else -> null
    }

    private fun showError(message: String) {
        errorView?.text = message
        errorView?.isVisible = true
        errorView?.let { Anim.pop(it) }
    }

    private fun setSubmitting(value: Boolean) {
        submitting = value
        isCancelable = !value
        attachmentField?.setSending(value)
        submitButton?.setLoading(value, "Mengirim…")
        if (!value) submitButton?.text =
            if (surveyId != null) "Kirim Jawaban" else "Kirim"
    }

    private fun topMargin(dpValue: Int): LinearLayout.LayoutParams =
        LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            topMargin = dp(dpValue)
        }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()
}

