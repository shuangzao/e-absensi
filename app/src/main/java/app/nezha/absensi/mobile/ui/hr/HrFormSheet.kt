package app.nezha.absensi.mobile.ui.hr
import app.nezha.absensi.mobile.ui.common.showSafe

import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.isVisible
import androidx.core.widget.NestedScrollView
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Attachment
import app.nezha.absensi.mobile.data.model.HrOption
import app.nezha.absensi.mobile.data.model.HrOptions
import app.nezha.absensi.mobile.data.model.SurveyAnswers
import app.nezha.absensi.mobile.data.model.SurveyQuestion
import app.nezha.absensi.mobile.data.model.User
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.AttachmentField
import app.nezha.absensi.mobile.ui.common.Chips
import app.nezha.absensi.mobile.ui.common.MultiChips
import app.nezha.absensi.mobile.ui.common.DatePickerSheet
import app.nezha.absensi.mobile.ui.common.DateRangePickerSheet
import app.nezha.absensi.mobile.ui.common.PickerSheet
import app.nezha.absensi.mobile.ui.common.ThreadsSliderView
import app.nezha.absensi.mobile.ui.common.ThreadsSwitchView
import app.nezha.absensi.mobile.ui.common.TimePickerSheet
import app.nezha.absensi.mobile.ui.common.applyThreadsButton
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import app.nezha.absensi.mobile.ui.common.fieldError
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.threadsInput
import app.nezha.absensi.mobile.ui.common.threadsLabel
import com.google.android.material.button.MaterialButton
import com.google.gson.Gson
import com.google.gson.JsonArray
import com.google.gson.JsonObject
import dagger.hilt.android.AndroidEntryPoint
import java.util.Calendar
import javax.inject.Inject
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.supervisorScope
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Form sheet layanan lengkap v0.2.3. Semua pilihan orang/divisi/
 * kantor/kategori/status/prioritas/audiens/tanggal/jam/periode
 * memakai picker/select visual (nama+jabatan+divisi), tidak ada
 * ketik ID manual. Opsi dari GET /api/hr/options dengan fallback
 * kompatibel (rekan/kantor/divisi/aset/tugas dari endpoint lama)
 * dan enum bawaan berlabel manusiawi. Lampiran semua menu relevan
 * lewat AttachmentField; unggah generik dilakukan pemanggil
 * (Repository.createHrWithAttachment) sebelum create.
 *
 * Sheet tidak tertutup sebelum server menjawab; error tampil di
 * sheet + toast di atas sheet; anti double-tap; isian + pilihan
 * tersimpan di SavedState/arguments.
 */
@AndroidEntryPoint class HrFormSheet : AppSheet() {
    @Inject lateinit var repo: Repository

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
    var surveyQuestions: List<SurveyQuestion>
        get() = runCatching {
            Gson().fromJson(args().getString("survey_questions") ?: "[]",
                Array<SurveyQuestion>::class.java).toList()
        }.getOrDefault(emptyList())
        set(v) { args().putString("survey_questions", Gson().toJson(v)) }
    /** Aset: "create" | "borrow" | "return". */
    var assetMode: String
        get() = args().getString("asset_mode") ?: "create"
        set(v) { args().putString("asset_mode", v) }
    var assetId: Long?
        get() = args().getLong("asset_id", -1).takeIf { it > 0 }
        set(v) { args().putLong("asset_id", v ?: -1) }
    var assetTitle: String?
        get() = args().getString("asset_title")
        set(v) { args().putString("asset_title", v) }
    var loanId: Long?
        get() = args().getLong("loan_id", -1).takeIf { it > 0 }
        set(v) { args().putLong("loan_id", v ?: -1) }
    /** (resource, body, lampiran, selesai) — pemanggil mengirim ke API. */
    var onSubmit: ((resource: String, body: JsonObject,
                    attachment: Attachment?,
                    done: (error: String?) -> Unit) -> Unit)? = null

    private val me: User? get() = runCatching { repo.cachedMe() }.getOrNull()
    private var options: HrOptions = HrOptions()
    private var optionsLoading = false
    private var optionsLoaded = false
    private var optionsError: String? = null
    private val optionsWaiters = mutableListOf<() -> Unit>()

    private val inputs = mutableMapOf<String, EditText>()
    private val pickerRows = mutableMapOf<String, TextView>()
    private val pickerLabels = mutableMapOf<String, () -> String?>()
    private val chipControls = mutableMapOf<String, Chips>()
    private var errorView: TextView? = null
    private var submitButton: MaterialButton? = null
    private var submitting = false
    private var attachmentField: AttachmentField? = null
    private val attachmentPicker = registerForActivityResult(
        ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) attachmentField?.attach(uri)
    }

    // Pilihan terpilih (objek opsi, bukan ID ketik manual).
    private var selEmployee: HrOption? = null
    private var selDivision: HrOption? = null
    private var selOffice: HrOption? = null
    private var selAsset: HrOption? = null
    private var selTask: HrOption? = null
    private var selCategory: HrOption? = null
    private var selStatus: HrOption? = null
    private var selPriority: HrOption? = null
    private var selAudience: HrOption? = null
    private var selCondition: HrOption? = null
    private var selVisibility: HrOption? = null
    private var selPayment: HrOption? = null
    private var targetMode: String = "self"
    private var periodValue: String? = null
    private var percentValue: Int = 0
    private var anonymousValue: Boolean = false
    private var pinnedValue: Boolean = false
    private var pickedDate: Calendar? = null
    private var secondDate: Calendar? = null
    private var rangeStart: Calendar? = null
    private var rangeEnd: Calendar? = null
    private var startTime: String? = null
    private var endTime: String? = null
    private var percentLabel: TextView? = null
    private var percentSlider: ThreadsSliderView? = null

    private data class QuestionDraft(
        var text: String = "", var type: String = "text",
        var optionsText: String = "", var required: Boolean = true)
    private val questionDrafts = mutableListOf(QuestionDraft())
    private var questionsBox: LinearLayout? = null
    private val answerInputs = mutableMapOf<Int, EditText>()
    private val answerChoices = mutableMapOf<Int, String>()
    private val answerMulti = mutableMapOf<Int, MutableSet<String>>()
    private val answerScales = mutableMapOf<Int, Int>()

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        inputs.forEach { (key, field) ->
            outState.putString("in_$key", field.text?.toString())
        }
        answerInputs.forEach { (index, field) ->
            outState.putString("ans_$index", field.text?.toString())
        }
        fun putOption(key: String, option: HrOption?) =
            outState.putString(key, option?.let { Gson().toJson(it) })
        putOption("sel_employee", selEmployee)
        putOption("sel_division", selDivision)
        putOption("sel_office", selOffice)
        putOption("sel_asset", selAsset)
        putOption("sel_task", selTask)
        putOption("sel_category", selCategory)
        putOption("sel_status", selStatus)
        putOption("sel_priority", selPriority)
        putOption("sel_audience", selAudience)
        putOption("sel_condition", selCondition)
        putOption("sel_visibility", selVisibility)
        putOption("sel_payment", selPayment)
        outState.putString("target_mode", targetMode)
        outState.putString("period", periodValue)
        outState.putInt("percent", percentValue)
        outState.putBoolean("anonymous", anonymousValue)
        outState.putBoolean("pinned", pinnedValue)
        outState.putLong("date", pickedDate?.timeInMillis ?: -1)
        outState.putLong("second_date", secondDate?.timeInMillis ?: -1)
        outState.putLong("range_start", rangeStart?.timeInMillis ?: -1)
        outState.putLong("range_end", rangeEnd?.timeInMillis ?: -1)
        outState.putString("start_time", startTime)
        outState.putString("end_time", endTime)
        syncQuestionDrafts()
        outState.putString("question_drafts", Gson().toJson(questionDrafts))
        outState.putString("answer_choices", Gson().toJson(answerChoices))
        outState.putString("answer_scales", Gson().toJson(answerScales))
        outState.putString("answer_multi", Gson().toJson(
            answerMulti.mapValues { it.value.toList() }))
        attachmentField?.saveState(outState)
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        options = runCatching { repo.cachedHrOptions() }
            .getOrDefault(HrOptions())
        restoreSelections(state)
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
            text = sheetTitleText()
            setTextAppearance(R.style.Text_Absensi_Title)
            setTextColor(themeColor(R.color.text))
        })
        val subtitle = sheetSubtitleText()
        if (subtitle.isNotBlank()) content.addView(TextView(ctx).apply {
            text = subtitle
            setTextAppearance(R.style.Text_Absensi_Secondary)
            setTextColor(themeColor(R.color.muted))
            layoutParams = topMargin(4)
        })
        buildFields(content)
        restoreTexts(state)
        // Lampiran dipulihkan dari SavedState (URI persistable);
        // file/izin hilang tampil pesan pilih ulang di bidangnya.
        attachmentField?.restoreState(state)
        errorView = TextView(ctx).apply {
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.live))
            isVisible = false
            layoutParams = topMargin(12)
        }
        content.addView(errorView)
        submitButton = MaterialButton(ctx).apply {
            text = submitLabel()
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
        refreshPickerRows()
        loadOptions()
        return NestedScrollView(ctx).apply {
            isFillViewport = false
            addView(content)
        }
    }

    private fun sheetTitleText(): String = when {
        surveyId != null -> "Isi Survei"
        feature == HrFeature.ASSETS && assetMode == "borrow" -> "Pinjam Aset"
        feature == HrFeature.ASSETS && assetMode == "return" ->
            "Kembalikan Aset"
        feature == HrFeature.OVERTIME_ATTENDANCE -> "Mulai Absen Lembur"
        else -> feature.addLabel ?: feature.title
    }

    private fun sheetSubtitleText(): String = when {
        surveyId != null -> surveyTitle.orEmpty()
        feature == HrFeature.ASSETS && assetMode != "create" ->
            assetTitle.orEmpty()
        feature == HrFeature.OVERTIME_ATTENDANCE ->
            "Sesi dimulai sekarang dengan selfie wajah + GPS"
        feature == HrFeature.PAYSLIPS ->
            "Slip hanya bisa dibuka karyawan dengan wajah + PIN"
        else -> ""
    }

    private fun submitLabel(): String = when {
        surveyId != null -> "Kirim Jawaban"
        feature == HrFeature.ASSETS && assetMode == "borrow" -> "Pinjam Aset"
        feature == HrFeature.ASSETS && assetMode == "return" ->
            "Kembalikan Aset"
        else -> "Kirim"
    }

    // ---------- opsi picker ----------
    /**
     * Muat opsi dengan state yang jujur: loading hanya selama
     * request benar-benar berjalan, selesai-kosong berbeda dari
     * gagal, dan ketukan pemilih saat loading diantrekan lalu
     * dibuka otomatis begitu data tiba (bug v0.2.4: toast
     * "Memuat pilihan…" muncul terus walau server sudah menjawab
     * 200 dengan daftar kosong di luar lingkup RBAC).
     * Batas total 12 detik; fallback endpoint lama berjalan
     * paralel, bukan berurutan sampai semenit lebih.
     */
    private fun loadOptions(force: Boolean = false,
                            onDone: (() -> Unit)? = null) {
        if (optionsLoading) {
            onDone?.let { optionsWaiters += it }
            return
        }
        if (optionsLoaded && !force) {
            onDone?.invoke()
            return
        }
        optionsLoading = true
        onDone?.let { optionsWaiters += it }
        viewLifecycleOwner.lifecycleScope.launch {
            try {
                val merged = withTimeoutOrNull(12_000) {
                    loadOptionsFromServer()
                }
                if (merged == null) {
                    optionsError = "Pilihan belum bisa dimuat " +
                        "(server lambat/tidak menjawab). " +
                        "Ketuk bidang pilihan untuk mencoba lagi."
                } else {
                    options = merged
                }
                optionsLoaded = true
            } catch (e: Exception) {
                if (e is kotlinx.coroutines.CancellationException) throw e
                optionsLoaded = true
                optionsError = "Pilihan belum bisa dimuat dari server. " +
                    "Ketuk bidang pilihan untuk mencoba lagi."
            } finally {
                optionsLoading = false
                if (isAdded && view != null) refreshPickerRows()
                val waiters = optionsWaiters.toList()
                optionsWaiters.clear()
                waiters.forEach { runCatching { it() } }
            }
        }
    }

    private suspend fun loadOptionsFromServer(): HrOptions {
        var fresh = runCatching { repo.hrOptions() }.getOrNull()
        if (fresh == null) {
            optionsError = "Pilihan belum bisa dimuat dari server. " +
                "Ketuk bidang pilihan untuk mencoba lagi."
            fresh = options
        } else optionsError = null
        // Fallback kompatibel data lama bila options kosong
        // sebagian: rekan/kantor/divisi/aset/tugas endpoint lama,
        // semuanya paralel dalam satu batas waktu loadOptions.
        var merged = fresh
        supervisorScope {
            val jobs = mutableListOf<kotlinx.coroutines.Deferred<() -> HrOptions?>>()
            if (merged.employees.isEmpty()) jobs += async {
                val colleagues = runCatching { repo.colleagues() }
                    .getOrDefault(emptyList())
                if (colleagues.isEmpty()) null else ({ merged.copy(
                    employees = colleagues.map { c ->
                        HrOption(id = c.id, value = c.id.toString(),
                            label = c.name,
                            subtitle = listOfNotNull(c.position, c.division,
                                c.shiftName).joinToString(" · ")
                                .ifBlank { null })
                    }) })
            }
            if (merged.offices.isEmpty()) jobs += async {
                val offices = runCatching { repo.offices() }
                    .getOrDefault(emptyList())
                if (offices.isEmpty()) null else ({ merged.copy(
                    offices = offices.map { o ->
                        HrOption(id = o.id, value = o.id.toString(),
                            label = o.name, subtitle = o.address)
                    }) })
            }
            if (merged.divisions.isEmpty()) jobs += async {
                val divisions = runCatching { repo.hrItems("divisions") }
                    .getOrDefault(emptyList())
                if (divisions.isEmpty()) null else ({ merged.copy(
                    divisions = divisions.filter { it.id > 0 }.map { d ->
                        HrOption(id = d.id, value = d.id.toString(),
                            label = d.title, subtitle = d.subtitle)
                    }) })
            }
            if (merged.assets.isEmpty() &&
                feature == HrFeature.ASSETS && assetMode == "borrow") {
                jobs += async {
                    val assets = runCatching { repo.hrItems("assets") }
                        .getOrDefault(emptyList())
                    if (assets.isEmpty()) null else ({ merged.copy(
                        assets = assets.filter { it.id > 0 }.map { a ->
                            HrOption(id = a.id, value = a.id.toString(),
                                label = a.title,
                                subtitle = a.status?.let {
                                    Format.statusLabel(it) })
                        }) })
                }
            }
            if (merged.tasks.isEmpty() && feature == HrFeature.PROGRESS) {
                jobs += async {
                    val tasks = runCatching { repo.hrItems("tasks") }
                        .getOrDefault(emptyList())
                    if (tasks.isEmpty()) null else ({ merged.copy(
                        tasks = tasks.filter { it.id > 0 }.map { t ->
                            HrOption(id = t.id, value = t.id.toString(),
                                label = t.title,
                                subtitle = listOfNotNull(
                                    t.employeeName,
                                    t.status?.let { Format.statusLabel(it) })
                                    .joinToString(" · ").ifBlank { null })
                        }) })
                }
            }
            // Terapkan hasil fallback satu per satu di atas merged
            // terbaru supaya tidak saling menimpa.
            jobs.awaitAll().forEach { apply ->
                val next = apply?.invoke()
                if (next != null) {
                    merged = merged.copy(
                        employees = next.employees.ifEmpty { merged.employees },
                        divisions = next.divisions.ifEmpty { merged.divisions },
                        offices = next.offices.ifEmpty { merged.offices },
                        assets = next.assets.ifEmpty { merged.assets },
                        tasks = next.tasks.ifEmpty { merged.tasks })
                }
            }
        }
        return merged
    }

    private fun selfOption(): HrOption? {
        val user = me ?: return null
        if (user.id <= 0) return null
        return HrOption(id = user.id, value = user.id.toString(),
            label = "Saya (${user.name.ifBlank { "Karyawan" }})",
            subtitle = listOfNotNull(user.position, user.division)
                .joinToString(" · ").ifBlank { null })
    }

    private fun employeeOptions(includeSelf: Boolean): List<HrOption> {
        val self = selfOption()
        val others = options.employees.filter { it.id != me?.id }
        return if (includeSelf && self != null) listOf(self) + others
            else others
    }

    private fun enumOptions(server: List<HrOption>,
                            fallback: List<Pair<String, String>>): List<HrOption> =
        if (server.isNotEmpty()) server
        else fallback.map { (value, label) -> HrOption(value = value, label = label) }

    private fun priorityOptions(): List<HrOption> = enumOptions(
        options.priorities,
        listOf("low" to "Rendah", "normal" to "Normal",
            "high" to "Tinggi", "urgent" to "Mendesak"))

    private fun audienceOptions(): List<HrOption> {
        val all = enumOptions(options.audiences,
            listOf("all" to "Semua karyawan", "division" to "Divisi",
                "office" to "Kantor"))
        // Manager hanya divisi/kantornya; semua karyawan owner/HR.
        return if (me?.isHrAdmin == true) all
            else all.filter { it.value != "all" }
    }

    private fun categoryOptions(): List<HrOption> {
        val fallback = when (feature) {
            HrFeature.REIMBURSEMENTS -> listOf(
                "umum" to "Umum", "transportasi" to "Transportasi",
                "makan" to "Makan", "akomodasi" to "Akomodasi",
                "kesehatan" to "Kesehatan", "komunikasi" to "Komunikasi",
                "perlengkapan" to "Perlengkapan", "lainnya" to "Lainnya")
            HrFeature.DOCUMENTS -> listOf(
                "umum" to "Umum", "identitas" to "Identitas",
                "kontrak_kerja" to "Kontrak Kerja",
                "sertifikat" to "Sertifikat",
                "kebijakan" to "Kebijakan Perusahaan",
                "surat" to "Surat", "lainnya" to "Lainnya")
            HrFeature.ASSETS -> listOf(
                "umum" to "Umum", "elektronik" to "Elektronik",
                "kendaraan" to "Kendaraan", "furnitur" to "Furnitur",
                "peralatan" to "Peralatan", "lainnya" to "Lainnya")
            else -> listOf("umum" to "Umum")
        }
        return enumOptions(options.categoriesFor(feature.key), fallback)
    }

    private fun statusOptions(): List<HrOption> {
        val fallback = when (feature) {
            HrFeature.ANNOUNCEMENTS -> listOf(
                "published" to "Terbit", "draft" to "Draf",
                "archived" to "Diarsipkan")
            HrFeature.SURVEYS -> listOf(
                "active" to "Aktif", "draft" to "Draf", "closed" to "Ditutup")
            HrFeature.PAYSLIPS -> listOf(
                "published" to "Terbit", "draft" to "Draf", "paid" to "Dibayar")
            HrFeature.TASKS -> listOf(
                "todo" to "Belum Dikerjakan")
            HrFeature.PROGRESS -> listOf(
                "submitted" to "Menunggu Review")
            HrFeature.ASSETS -> listOf(
                "available" to "Tersedia", "maintenance" to "Perawatan",
                "retired" to "Pensiun")
            else -> emptyList()
        }
        val all = enumOptions(options.statusesFor(feature.key), fallback)
        // Status awal yang benar-benar diterima backend create:
        // tugas baru selalu todo, progress masuk menunggu review,
        // aset awal tidak bisa borrowed (lewat peminjaman).
        return when (feature) {
            HrFeature.TASKS -> all.filter { it.value == "todo" }
                .ifEmpty { fallback.map {
                    HrOption(value = it.first, label = it.second) } }
            HrFeature.PROGRESS -> all.filter { it.value == "submitted" }
                .ifEmpty { fallback.map {
                    HrOption(value = it.first, label = it.second) } }
            HrFeature.ASSETS -> all.filter {
                it.value in setOf("available", "maintenance", "retired") }
            else -> all
        }
    }

    private fun conditionOptions(): List<HrOption> = enumOptions(
        options.assetConditions, listOf(
            "baik" to "Baik", "rusak_ringan" to "Rusak Ringan",
            "rusak_berat" to "Rusak Berat", "hilang" to "Hilang"))

    private fun visibilityOptions(): List<HrOption> {
        val all = enumOptions(options.documentVisibilities, listOf(
            "private" to "Pribadi (pemilik + HR)",
            "division" to "Divisi (anggota divisi pemilik)",
            "company" to "Perusahaan (semua karyawan)"))
        // Dokumen perusahaan hanya owner/HR; karyawan tidak
        // ditawari pilihan yang pasti ditolak server.
        return if (me?.isHrAdmin == true) all
        else all.filter { it.value != "company" }
    }

    private fun paymentOptions(): List<HrOption> = enumOptions(
        options.paymentMethods, listOf(
            "transfer" to "Transfer Bank", "cash" to "Tunai",
            "ewallet" to "Dompet Digital"))

    // ---------- komponen bidang ----------
    private fun LinearLayout.label(text: String) {
        addView(requireContext().threadsLabel(text).apply {
            layoutParams = topMargin(16)
        })
    }

    private fun LinearLayout.note(text: String) {
        addView(TextView(requireContext()).apply {
            this.text = text
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            layoutParams = topMargin(6)
        })
    }

    private fun LinearLayout.input(
        key: String, hint: String, multiline: Boolean = false,
        type: Int = InputType.TYPE_CLASS_TEXT, maxLength: Int = 1000
    ): EditText {
        val field = requireContext().threadsInput(hint,
            multiline = multiline,
            maxLength = if (multiline) maxLength else maxOf(maxLength, 160),
            inputType = type)
        field.clearErrorOnType()
        field.layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            if (multiline) dp(96) else dp(56)).apply { topMargin = dp(8) }
        addView(field)
        inputs[key] = field
        return field
    }

    private fun LinearLayout.pickerRow(
        key: String, hint: String, emptyMessage: String,
        provider: () -> List<HrOption>,
        currentLabel: () -> String?,
        onPicked: (HrOption) -> Unit
    ): TextView {
        val row = TextView(requireContext()).apply {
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
            setOnClickListener {
                Anim.press(it)
                fun openPicker() {
                    if (!isAdded || view == null) return
                    val items = provider()
                    if (items.isEmpty()) {
                        // Selesai dimuat tetapi kosong (mis. di luar
                        // lingkup RBAC) bukan "memuat": tampilkan
                        // sebab kosong/gagal apa adanya.
                        AppToast.show(requireView(),
                            optionsError ?: emptyMessage, success = false)
                        return
                    }
                    PickerSheet().apply {
                        sheetTitle = hint
                        this.items = items.map { option ->
                            option.label to (option.subtitle ?: "")
                        }
                        this.emptyMessage = emptyMessage
                        selectedIndex = items.indexOfFirst { option ->
                            option.label == currentLabel()
                        }
                        onPick = { index ->
                            items.getOrNull(index)?.let { picked ->
                                onPicked(picked)
                                refreshPickerRows()
                            }
                        }
                    }.showSafe(parentFragmentManager, "hr-picker-$key")
                }
                when (pickerTapAction(provider().isEmpty(),
                    optionsLoading, optionsLoaded)) {
                    PickerTapAction.OPEN -> openPicker()
                    PickerTapAction.WAIT -> {
                        AppToast.show(requireView(), "Memuat pilihan…",
                            success = false)
                        loadOptions { openPicker() }
                    }
                    PickerTapAction.LOAD_THEN_OPEN -> {
                        // Belum pernah dimuat / percobaan sebelumnya
                        // kosong-gagal: muat (ulang) lalu buka otomatis.
                        AppToast.show(requireView(), "Memuat pilihan…",
                            success = false)
                        loadOptions(force = true) { openPicker() }
                    }
                }
            }
        }
        pickerRows[key] = row
        pickerLabels[key] = currentLabel
        row.tag = hint
        addView(row)
        return row
    }

    private fun refreshPickerRows() {
        pickerRows.forEach { (key, row) ->
            val label = pickerLabels[key]?.invoke()
            if (!label.isNullOrBlank()) {
                row.text = label
                row.setTextColor(row.themeColor(R.color.text))
            } else {
                row.text = row.tag as? String ?: row.text
                row.setTextColor(row.themeColor(R.color.faint))
            }
        }
        pickedDate?.let {
            pickerRows["date"]?.text = Format.dateShort(Format.dateIso(it))
            pickerRows["date"]?.setTextColor(
                requireContext().themeColor(R.color.text))
        }
        secondDate?.let {
            pickerRows["second_date"]?.text =
                Format.dateShort(Format.dateIso(it))
            pickerRows["second_date"]?.setTextColor(
                requireContext().themeColor(R.color.text))
        }
        if (rangeStart != null && rangeEnd != null) {
            pickerRows["range"]?.text =
                "${Format.dateShort(Format.dateIso(rangeStart!!))} – " +
                    Format.dateShort(Format.dateIso(rangeEnd!!))
            pickerRows["range"]?.setTextColor(
                requireContext().themeColor(R.color.text))
        }
        startTime?.let {
            pickerRows["start_time"]?.text = it
            pickerRows["start_time"]?.setTextColor(
                requireContext().themeColor(R.color.text))
        }
        endTime?.let {
            pickerRows["end_time"]?.text = it
            pickerRows["end_time"]?.setTextColor(
                requireContext().themeColor(R.color.text))
        }
        periodValue?.let {
            pickerRows["period"]?.text = Format.periodLabel(it)
            pickerRows["period"]?.setTextColor(
                requireContext().themeColor(R.color.text))
        }
    }

    private fun LinearLayout.chipsRow(
        key: String, optionsList: List<HrOption>,
        initialValue: String?, autoSelectInitial: Boolean = true,
        onSelect: (HrOption) -> Unit
    ) {
        val container = LinearLayout(requireContext()).apply {
            orientation = LinearLayout.HORIZONTAL
        }
        val scroll = HorizontalScrollView(requireContext()).apply {
            isHorizontalScrollBarEnabled = false
            layoutParams = topMargin(8)
            addView(container)
        }
        addView(scroll)
        val foundIndex = optionsList.indexOfFirst {
            it.value == initialValue
        }
        val initialIndex = if (autoSelectInitial)
            foundIndex.coerceAtLeast(0) else foundIndex
        if (autoSelectInitial && optionsList.isNotEmpty())
            onSelect(optionsList[initialIndex.coerceAtLeast(0)])
        chipControls[key] = Chips(container,
            optionsList.map { it.label }) { index ->
            optionsList.getOrNull(index)?.let(onSelect)
        }.apply { select(initialIndex) }
    }

    private fun LinearLayout.switchRow(
        title: String, subtitle: String, initial: Boolean,
        onChange: (Boolean) -> Unit
    ) {
        val row = LinearLayout(requireContext()).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundResource(R.drawable.bg_input)
            setPadding(dp(16), dp(12), dp(16), dp(12))
            layoutParams = topMargin(8)
        }
        val texts = LinearLayout(requireContext()).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        texts.addView(TextView(requireContext()).apply {
            text = title
            setTextAppearance(R.style.Text_Absensi_Body)
            setTextColor(themeColor(R.color.text))
        })
        texts.addView(TextView(requireContext()).apply {
            text = subtitle
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
        })
        row.addView(texts)
        row.addView(ThreadsSwitchView(requireContext()).apply {
            setCheckedSilently(initial, animate = false)
            setOnCheckedChangeListener { _, checked -> onChange(checked) }
        })
        addView(row)
    }

    private fun LinearLayout.attachmentRow(label: String,
                                           required: Boolean = false) {
        label(label)
        attachmentField = AttachmentField(requireContext()).apply {
            bindScope(viewLifecycleOwner.lifecycleScope)
            fieldLabel = label
            this.required = required
            onPickRequested = {
                attachmentPicker.launch(pickerMimes())
            }
            setOnLongClickListener { clear(); true }
            layoutParams = topMargin(8)
        }
        addView(attachmentField)
    }

    private fun LinearLayout.dateRow(label: String, hint: String,
                                     second: Boolean = false) {
        label(label)
        val key = if (second) "second_date" else "date"
        val row = pickerRow(key, hint, "Tanggal belum tersedia",
            provider = { emptyList() },
            currentLabel = { null }, onPicked = {})
        row.setOnClickListener {
            Anim.press(it)
            DatePickerSheet().apply {
                sheetTitle = label
                initial = if (second) secondDate else pickedDate
                onPick = { picked ->
                    if (second) secondDate = picked else pickedDate = picked
                    refreshPickerRows()
                }
            }.showSafe(parentFragmentManager, "hr-date-$key")
        }
    }

    private fun LinearLayout.rangeRow(label: String, hint: String) {
        label(label)
        val row = pickerRow("range", hint, "Tanggal belum tersedia",
            provider = { emptyList() },
            currentLabel = { null }, onPicked = {})
        row.setOnClickListener {
            Anim.press(it)
            DateRangePickerSheet().apply {
                sheetTitle = label
                initialStart = rangeStart
                initialEnd = rangeEnd
                onPick = { start, end ->
                    rangeStart = start; rangeEnd = end
                    refreshPickerRows()
                }
            }.showSafe(parentFragmentManager, "hr-range")
        }
    }

    private fun LinearLayout.timeRow(label: String, hint: String,
                                     end: Boolean = false,
                                     defaultHour: Int = 17) {
        label(label)
        val key = if (end) "end_time" else "start_time"
        val row = pickerRow(key, hint, "Jam belum tersedia",
            provider = { emptyList() },
            currentLabel = { null }, onPicked = {})
        row.setOnClickListener {
            Anim.press(it)
            val current = if (end) endTime else startTime
            TimePickerSheet().apply {
                sheetTitle = label
                initialHour = current?.substring(0, 2)?.toIntOrNull()
                    ?: defaultHour
                initialMinute = current?.substring(3, 5)?.toIntOrNull() ?: 0
                onPick = { picked ->
                    if (end) endTime = picked else startTime = picked
                    refreshPickerRows()
                }
            }.showSafe(parentFragmentManager, "hr-time-$key")
        }
    }

    private fun LinearLayout.periodRow() {
        label("Periode gaji")
        val months = (0 until 24).map { offset ->
            val cal = Calendar.getInstance().apply {
                add(Calendar.MONTH, -offset)
            }
            val value = String.format(java.util.Locale.US, "%04d-%02d",
                cal.get(Calendar.YEAR), cal.get(Calendar.MONTH) + 1)
            HrOption(value = value, label = Format.periodLabel(value))
        }
        if (periodValue == null) periodValue = months.first().value
        pickerRow("period", "Pilih periode bulan dan tahun",
            "Periode belum tersedia",
            provider = { months },
            currentLabel = { periodValue?.let { Format.periodLabel(it) } },
            onPicked = { periodValue = it.value })
    }

    // ---------- field per menu ----------
    private fun buildFields(content: LinearLayout) {
        when {
            surveyId != null -> buildSurveyRespond(content)
            feature == HrFeature.WFH -> with(content) {
                rangeRow("Rentang tanggal WFH", "Pilih tanggal mulai – selesai")
                label("Alasan")
                input("desc", "Alasan WFH", multiline = true)
                label("Lokasi kerja (catatan)")
                input("location", "Contoh: Rumah, Sumedang")
                label("Kantor asal")
                pickerRow("office", "Pilih kantor asal",
                    "Daftar kantor belum tersedia dari server.",
                    provider = { options.offices },
                    currentLabel = { selOffice?.label },
                    onPicked = { selOffice = it })
                attachmentRow("Lampiran pendukung")
            }
            feature == HrFeature.TASKS -> with(content) {
                label("Ditujukan ke")
                val modes = if (me?.isSupervisorUp == true) listOf(
                    HrOption(value = "self", label = "Saya"),
                    HrOption(value = "subordinate", label = "Bawahan"),
                    HrOption(value = "division", label = "Divisi"))
                else listOf(HrOption(value = "self", label = "Saya"))
                chipsRow("target", modes, targetMode) { targetMode = it.value }
                note("Karyawan biasa hanya membuat tugas untuk diri " +
                    "sendiri. Atasan dapat memberi tugas ke bawahan/divisi.")
                label("Penerima tugas")
                pickerRow("employee", "Pilih nama penerima",
                    "Belum ada bawahan/anggota divisi dalam lingkup Anda. " +
                        "Pilih Saya atau Divisi, atau minta HR mengatur " +
                        "atasan/divisi Anda.",
                    provider = { employeeOptions(includeSelf = false) },
                    currentLabel = { selEmployee?.label },
                    onPicked = {
                        selEmployee = it; targetMode = "subordinate"
                        chipControls["target"]?.select(1)
                    })
                label("Divisi tujuan")
                pickerRow("division", "Pilih divisi tujuan",
                    "Daftar divisi belum tersedia dari server.",
                    provider = { options.divisions },
                    currentLabel = { selDivision?.label },
                    onPicked = {
                        selDivision = it; targetMode = "division"
                        chipControls["target"]?.select(2)
                    })
                label("Judul tugas")
                input("title", "Judul tugas")
                label("Deskripsi")
                input("desc", "Detail tugas", multiline = true, maxLength = 5000)
                label("Prioritas")
                chipsRow("priority", priorityOptions(),
                    selPriority?.value ?: "normal") { selPriority = it }
                dateRow("Deadline tanggal", "Pilih tanggal deadline")
                timeRow("Deadline jam", "Pilih jam deadline",
                    defaultHour = 17)
                label("Status awal")
                chipsRow("status", statusOptions(),
                    selStatus?.value ?: "todo") { selStatus = it }
                attachmentRow("Lampiran tugas")
            }
            feature == HrFeature.PROGRESS -> with(content) {
                label("Tugas terkait")
                pickerRow("task", "Pilih tugas (atau kosongkan)",
                    "Belum ada tugas yang bisa dipilih. Isi judul " +
                        "progress di bawah untuk laporan bebas.",
                    provider = { options.tasks },
                    currentLabel = { selTask?.label },
                    onPicked = { selTask = it })
                label("Judul progress")
                input("title", "Pekerjaan yang dilaporkan")
                label("Progress")
                percentLabel = TextView(requireContext()).apply {
                    text = "$percentValue%"
                    setTextAppearance(R.style.Text_Absensi_Title)
                    setTextColor(themeColor(R.color.text))
                    layoutParams = topMargin(4)
                }
                addView(percentLabel)
                percentSlider = ThreadsSliderView(requireContext()).apply {
                    minValue = 0; maxValue = 100; stepValue = 5
                    setValue(percentValue, animate = false)
                    onValueChanged = { value, _ ->
                        percentValue = value
                        percentLabel?.text = "$value%"
                    }
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, dp(40))
                }
                addView(percentSlider)
                label("Status")
                chipsRow("status", statusOptions(),
                    selStatus?.value ?: "in_progress") { selStatus = it }
                dateRow("Tanggal laporan", "Pilih tanggal laporan")
                label("Hasil / catatan")
                input("desc", "Yang sudah dikerjakan, hasil, dan kendalanya",
                    multiline = true, maxLength = 2000)
                attachmentRow("Lampiran bukti")
            }
            feature == HrFeature.ANNOUNCEMENTS -> with(content) {
                label("Audiens")
                chipsRow("audience", audienceOptions(),
                    selAudience?.value
                        ?: if (me?.isHrAdmin == true) "all" else "division"
                ) { selAudience = it }
                label("Divisi tujuan")
                pickerRow("division", "Pilih divisi tujuan",
                    "Daftar divisi belum tersedia dari server.",
                    provider = { options.divisions },
                    currentLabel = { selDivision?.label },
                    onPicked = { selDivision = it })
                label("Kantor tujuan")
                pickerRow("office", "Pilih kantor tujuan",
                    "Daftar kantor belum tersedia dari server.",
                    provider = { options.offices },
                    currentLabel = { selOffice?.label },
                    onPicked = { selOffice = it })
                label("Judul")
                input("title", "Judul pengumuman")
                label("Isi pengumuman")
                input("desc", "Isi pengumuman", multiline = true,
                    maxLength = 10000)
                label("Prioritas")
                chipsRow("priority", priorityOptions(),
                    selPriority?.value ?: "normal") { selPriority = it }
                label("Status")
                chipsRow("status", statusOptions(),
                    selStatus?.value ?: "published") { selStatus = it }
                switchRow("Sematkan pengumuman",
                    "Tampil paling atas di daftar", pinnedValue) {
                    pinnedValue = it
                }
                dateRow("Jadwal tampil", "Pilih tanggal mulai tampil")
                timeRow("Jam tampil", "Pilih jam mulai tampil",
                    defaultHour = 8)
                dateRow("Tanggal kedaluwarsa", "Pilih tanggal kedaluwarsa",
                    second = true)
                attachmentRow("Lampiran pengumuman")
            }
            feature == HrFeature.DOCUMENTS -> with(content) {
                if (me?.isHrAdmin == true) {
                    label("Pemilik dokumen")
                    pickerRow("employee", "Pilih nama pemilik",
                        "Daftar karyawan belum tersedia dari server.",
                        provider = { employeeOptions(includeSelf = true) },
                        currentLabel = { selEmployee?.label },
                        onPicked = { selEmployee = it })
                } else {
                    label("Pemilik dokumen")
                    note("Saya (${me?.name ?: "Karyawan"})" +
                        listOfNotNull(me?.position, me?.division)
                            .joinToString(" · ", prefix = " · ")
                            .takeIf { it.length > 3 }.orEmpty())
                }
                label("Kategori")
                chipsRow("category", categoryOptions(),
                    selCategory?.value ?: "umum") { selCategory = it }
                label("Judul dokumen")
                input("title", "Judul dokumen")
                label("Deskripsi")
                input("desc", "Keterangan dokumen", multiline = true)
                dateRow("Tanggal berlaku", "Pilih tanggal berlaku")
                dateRow("Tanggal kedaluwarsa", "Pilih tanggal kedaluwarsa",
                    second = true)
                label("Visibilitas")
                chipsRow("visibility", visibilityOptions(),
                    selVisibility?.value ?: "private") { selVisibility = it }
                attachmentRow("Berkas dokumen", required = true)
            }
            feature == HrFeature.PAYSLIPS -> with(content) {
                label("Karyawan")
                pickerRow("employee", "Pilih nama karyawan",
                    "Daftar karyawan belum tersedia dari server.",
                    provider = { employeeOptions(includeSelf = true) },
                    currentLabel = { selEmployee?.label },
                    onPicked = { selEmployee = it })
                periodRow()
                label("Gaji bruto (Rp)")
                input("gross", "Contoh: 5000000",
                    type = InputType.TYPE_CLASS_NUMBER)
                label("Tunjangan (Rp)")
                input("allowance", "Contoh: 500000",
                    type = InputType.TYPE_CLASS_NUMBER)
                label("Potongan (Rp)")
                input("deduction", "Contoh: 100000",
                    type = InputType.TYPE_CLASS_NUMBER)
                label("Status")
                chipsRow("status", statusOptions(),
                    selStatus?.value ?: "published") { selStatus = it }
                dateRow("Tanggal bayar", "Pilih tanggal bayar")
                attachmentRow("Lampiran slip (PDF pendukung)")
            }
            feature == HrFeature.REIMBURSEMENTS -> with(content) {
                label("Judul klaim")
                input("title", "Contoh: Transport kunjungan klien")
                label("Kategori")
                chipsRow("category", categoryOptions(),
                    selCategory?.value ?: "transportasi") { selCategory = it }
                dateRow("Tanggal pengeluaran", "Pilih tanggal pengeluaran")
                label("Nominal (Rp)")
                input("amount", "Contoh: 150000",
                    type = InputType.TYPE_CLASS_NUMBER)
                label("Metode pembayaran kembali")
                chipsRow("payment", paymentOptions(),
                    selPayment?.value ?: "transfer") { selPayment = it }
                label("Deskripsi")
                input("desc", "Keterangan pengeluaran", multiline = true,
                    maxLength = 2000)
                attachmentRow("Bukti pengeluaran")
                note("Bukti struk/nota dianjurkan agar atasan mudah " +
                    "menilai; aturan server saat ini tidak mewajibkannya.")
            }
            feature == HrFeature.ASSETS && assetMode == "borrow" ->
                with(content) {
                    label("Aset")
                    pickerRow("asset", "Pilih aset",
                        "Daftar aset belum tersedia dari server.",
                        provider = { options.assets },
                        currentLabel = { selAsset?.label ?: assetTitle },
                        onPicked = { selAsset = it })
                    if (me?.isSupervisorUp == true) {
                        label("Peminjam")
                        pickerRow("employee", "Pilih nama peminjam",
                            "Daftar karyawan belum tersedia dari server.",
                            provider = { employeeOptions(includeSelf = true) },
                            currentLabel = { selEmployee?.label },
                            onPicked = { selEmployee = it })
                    } else {
                        label("Peminjam")
                        note("Saya (${me?.name ?: "Karyawan"})")
                    }
                    label("Kondisi saat pinjam")
                    chipsRow("condition", conditionOptions(),
                        selCondition?.value ?: "baik") { selCondition = it }
                    dateRow("Tanggal pinjam", "Pilih tanggal pinjam")
                    dateRow("Tanggal kembali", "Pilih tanggal kembali",
                        second = true)
                    label("Catatan")
                    input("desc", "Catatan peminjaman", multiline = true)
                    attachmentRow("Foto/lampiran serah terima")
                }
            feature == HrFeature.ASSETS && assetMode == "return" ->
                with(content) {
                    label("Kondisi saat kembali")
                    chipsRow("condition", conditionOptions(),
                        selCondition?.value ?: "baik") { selCondition = it }
                    dateRow("Tanggal kembali", "Pilih tanggal kembali")
                    label("Catatan")
                    input("desc", "Catatan pengembalian", multiline = true)
                    attachmentRow("Foto/lampiran serah terima")
                }
            feature == HrFeature.ASSETS -> with(content) {
                label("Nama aset")
                input("title", "Contoh: Laptop Lenovo ThinkPad")
                label("Kategori")
                chipsRow("category", categoryOptions(),
                    selCategory?.value ?: "elektronik") { selCategory = it }
                label("Nomor seri")
                input("serial", "Nomor seri aset (bila ada)")
                label("Kondisi")
                chipsRow("condition", conditionOptions(),
                    selCondition?.value ?: "baik") { selCondition = it }
                label("Status")
                chipsRow("status", statusOptions(),
                    selStatus?.value ?: "available") { selStatus = it }
                label("Lokasi aset")
                input("location", "Contoh: Ruang IT lantai 2")
                label("Catatan")
                input("desc", "Keterangan aset", multiline = true)
                attachmentRow("Foto/lampiran aset")
            }
            feature == HrFeature.SURVEYS -> with(content) {
                label("Judul survei")
                input("title", "Judul survei")
                label("Deskripsi")
                input("desc", "Deskripsi survei", multiline = true,
                    maxLength = 5000)
                switchRow("Jawaban anonim",
                    "Identitas penjawab tidak disimpan", anonymousValue) {
                    anonymousValue = it
                }
                rangeRow("Rentang tanggal survei",
                    "Pilih tanggal mulai – selesai")
                label("Status")
                chipsRow("status", statusOptions(),
                    selStatus?.value ?: "active") { selStatus = it }
                label("Pertanyaan")
                questionsBox = LinearLayout(requireContext()).apply {
                    orientation = LinearLayout.VERTICAL
                }
                addView(questionsBox)
                renderQuestionDrafts()
                addView(TextView(requireContext()).apply {
                    text = "+ Tambah pertanyaan"
                    setTextAppearance(R.style.Text_Absensi_BodyStrong)
                    setTextColor(themeColor(R.color.accent))
                    setPadding(dp(4), dp(12), dp(4), dp(12))
                    isClickable = true; isFocusable = true
                    setOnClickListener {
                        Anim.press(it)
                        syncQuestionDrafts()
                        if (questionDrafts.size >= 100) {
                            AppToast.show(requireView(),
                                "Maksimal 100 pertanyaan", success = false)
                        } else {
                            questionDrafts += QuestionDraft()
                            renderQuestionDrafts()
                        }
                    }
                })
                attachmentRow("Lampiran survei")
            }
            feature == HrFeature.OVERTIME_ATTENDANCE -> with(content) {
                dateRow("Tanggal lembur", "Pilih tanggal lembur")
                timeRow("Jam mulai rencana", "Pilih jam mulai",
                    defaultHour = 17)
                timeRow("Jam selesai rencana", "Pilih jam selesai",
                    end = true, defaultHour = 20)
                label("Alasan lembur")
                input("desc", "Pekerjaan yang dilemburkan", multiline = true)
                label("Lokasi lembur (catatan)")
                input("location", "Contoh: Kantor / lokasi klien")
                note("Absen sebenarnya dicatat server saat sesi dimulai " +
                    "dengan selfie wajah + GPS.")
                attachmentRow("Lampiran pendukung")
            }
            else -> with(content) {
                label("Judul")
                input("title", "Judul ${feature.title.lowercase()}")
                label("Isi")
                input("desc", "Isi ${feature.title.lowercase()}",
                    multiline = true)
                attachmentRow("Lampiran")
            }
        }
    }

    private fun renderQuestionDrafts() {
        val box = questionsBox ?: return
        box.removeAllViews()
        questionDrafts.forEachIndexed { index, draft ->
            val card = LinearLayout(requireContext()).apply {
                orientation = LinearLayout.VERTICAL
                setBackgroundResource(R.drawable.bg_card)
                setPadding(dp(14), dp(12), dp(14), dp(12))
                layoutParams = topMargin(10)
            }
            card.addView(TextView(requireContext()).apply {
                text = "Pertanyaan ${index + 1}"
                setTextAppearance(R.style.Text_Absensi_BodyStrong)
                setTextColor(themeColor(R.color.text))
            })
            val questionInput = requireContext().threadsInput(
                "Tulis pertanyaan", maxLength = 500)
            questionInput.setText(draft.text)
            questionInput.tag = "q_text_$index"
            questionInput.clearErrorOnType()
            questionInput.layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(56)).apply {
                topMargin = dp(8)
            }
            card.addView(questionInput)
            val types = listOf(
                HrOption(value = "text", label = "Teks Bebas"),
                HrOption(value = "choice", label = "Pilihan Tunggal"),
                HrOption(value = "multiple_choice", label = "Pilihan Ganda"),
                HrOption(value = "scale", label = "Skala 1-5"),
                HrOption(value = "rating", label = "Rating 1-5"),
                HrOption(value = "yes_no", label = "Ya/Tidak"))
            val typeContainer = LinearLayout(requireContext()).apply {
                orientation = LinearLayout.HORIZONTAL
            }
            card.addView(HorizontalScrollView(requireContext()).apply {
                isHorizontalScrollBarEnabled = false
                layoutParams = topMargin(8)
                addView(typeContainer)
            })
            val optionsInput = requireContext().threadsInput(
                "Opsi jawaban, satu per baris", multiline = true,
                maxLength = 1000)
            optionsInput.setText(draft.optionsText)
            optionsInput.tag = "q_options_$index"
            optionsInput.layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(80)).apply {
                topMargin = dp(8)
            }
            optionsInput.isVisible =
                draft.type in setOf("choice", "multiple_choice")
            Chips(typeContainer, types.map { it.label }) { picked ->
                draft.type = types[picked].value
                optionsInput.isVisible =
                    draft.type in setOf("choice", "multiple_choice")
            }.select(types.indexOfFirst { it.value == draft.type }
                .coerceAtLeast(0))
            card.addView(optionsInput)
            val requiredRow = LinearLayout(requireContext()).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                layoutParams = topMargin(8)
            }
            requiredRow.addView(TextView(requireContext()).apply {
                text = "Wajib dijawab"
                setTextAppearance(R.style.Text_Absensi_Body)
                setTextColor(themeColor(R.color.text))
                layoutParams = LinearLayout.LayoutParams(
                    0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
            requiredRow.addView(
                app.nezha.absensi.mobile.ui.common.ThreadsSwitchView(
                    requireContext()).apply {
                    setCheckedSilently(draft.required, animate = false)
                    setOnCheckedChangeListener { _, checked ->
                        draft.required = checked
                    }
                })
            card.addView(requiredRow)
            if (questionDrafts.size > 1) {
                card.addView(TextView(requireContext()).apply {
                    text = "Hapus pertanyaan"
                    setTextAppearance(R.style.Text_Absensi_CaptionStrong)
                    setTextColor(themeColor(R.color.live))
                    setPadding(dp(4), dp(10), dp(4), dp(4))
                    isClickable = true; isFocusable = true
                    setOnClickListener {
                        Anim.press(it)
                        syncQuestionDrafts()
                        questionDrafts.removeAt(index)
                        renderQuestionDrafts()
                    }
                })
            }
            box.addView(card)
        }
    }

    private fun syncQuestionDrafts() {
        val box = questionsBox ?: return
        fun findTagged(root: View, tag: String): EditText? {
            if (root.tag == tag && root is EditText) return root
            if (root is ViewGroup) {
                for (i in 0 until root.childCount) {
                    findTagged(root.getChildAt(i), tag)?.let { return it }
                }
            }
            return null
        }
        questionDrafts.forEachIndexed { index, draft ->
            findTagged(box, "q_text_$index")?.let {
                draft.text = it.text.toString()
            }
            findTagged(box, "q_options_$index")?.let {
                draft.optionsText = it.text.toString()
            }
        }
    }

    private fun buildSurveyRespond(content: LinearLayout) {
        val questions = surveyQuestions
        with(content) {
            if (questions.isEmpty()) {
                label("Jawaban")
                val field = input("desc", "Tulis jawabanmu", multiline = true)
                answerInputs[0] = field
            } else {
                questions.forEachIndexed { index, question ->
                    label("${index + 1}. ${question.text}" +
                        if (question.required) " (wajib)"
                        else " (opsional)")
                    when (question.type.lowercase()) {
                        "multiple_choice" -> {
                            val opts = question.options
                            if (opts.isEmpty()) {
                                note("Pilihan jawaban belum tersedia " +
                                    "dari server untuk pertanyaan ini.")
                            } else {
                                note("Boleh pilih lebih dari satu.")
                                val container = LinearLayout(
                                    requireContext()).apply {
                                    orientation = LinearLayout.HORIZONTAL
                                }
                                addView(HorizontalScrollView(
                                    requireContext()).apply {
                                    isHorizontalScrollBarEnabled = false
                                    layoutParams = topMargin(8)
                                    addView(container)
                                })
                                val current = answerMulti
                                    .getOrPut(index) { mutableSetOf() }
                                MultiChips(container, opts,
                                    opts.indices.filter {
                                        opts[it] in current }.toSet()
                                ) { picked ->
                                    current.clear()
                                    picked.forEach { current += opts[it] }
                                }
                            }
                        }
                        "choice" -> {
                            val opts = question.options.ifEmpty {
                                listOf("Ya", "Tidak")
                            }.map { HrOption(value = it, label = it) }
                            chipsRow("answer_$index", opts,
                                answerChoices[index],
                                autoSelectInitial = false) {
                                answerChoices[index] = it.value
                            }
                        }
                        "scale", "rating" -> {
                            val valueLabel = TextView(requireContext()).apply {
                                text = "${answerScales[index] ?: 3} dari 5"
                                setTextAppearance(R.style.Text_Absensi_BodyStrong)
                                setTextColor(themeColor(R.color.text))
                                layoutParams = topMargin(4)
                            }
                            addView(valueLabel)
                            addView(ThreadsSliderView(requireContext()).apply {
                                minValue = 1; maxValue = 5; stepValue = 1
                                setValue(answerScales[index] ?: 3,
                                    animate = false)
                                answerScales[index] = answerScales[index] ?: 3
                                onValueChanged = { value, _ ->
                                    answerScales[index] = value
                                    valueLabel.text = "$value dari 5"
                                }
                                layoutParams = LinearLayout.LayoutParams(
                                    ViewGroup.LayoutParams.MATCH_PARENT, dp(40))
                            })
                        }
                        "yes_no" -> {
                            val opts = listOf(
                                HrOption(value = "Ya", label = "Ya"),
                                HrOption(value = "Tidak", label = "Tidak"))
                            chipsRow("answer_$index", opts,
                                answerChoices[index],
                                autoSelectInitial = false) {
                                answerChoices[index] = it.value
                            }
                        }
                        else -> {
                            val field = input("answer_$index",
                                "Tulis jawabanmu", multiline = true,
                                maxLength = 2000)
                            answerInputs[index] = field
                        }
                    }
                }
            }
            attachmentRow("Lampiran jawaban")
        }
    }

    // ---------- pulihkan state ----------
    private fun restoreSelections(state: Bundle?) {
        if (state == null) return
        fun option(key: String): HrOption? = state.getString(key)?.let {
            runCatching { Gson().fromJson(it, HrOption::class.java) }.getOrNull()
        }
        selEmployee = option("sel_employee")
        selDivision = option("sel_division")
        selOffice = option("sel_office")
        selAsset = option("sel_asset")
        selTask = option("sel_task")
        selCategory = option("sel_category")
        selStatus = option("sel_status")
        selPriority = option("sel_priority")
        selAudience = option("sel_audience")
        selCondition = option("sel_condition")
        selVisibility = option("sel_visibility")
        selPayment = option("sel_payment")
        targetMode = state.getString("target_mode") ?: "self"
        periodValue = state.getString("period")
        percentValue = state.getInt("percent", 0)
        anonymousValue = state.getBoolean("anonymous", false)
        pinnedValue = state.getBoolean("pinned", false)
        fun cal(key: String): Calendar? =
            state.getLong(key, -1).takeIf { it > 0 }?.let {
                Calendar.getInstance().apply { timeInMillis = it }
            }
        pickedDate = cal("date")
        secondDate = cal("second_date")
        rangeStart = cal("range_start")
        rangeEnd = cal("range_end")
        startTime = state.getString("start_time")
        endTime = state.getString("end_time")
        state.getString("question_drafts")?.let { json ->
            runCatching {
                Gson().fromJson(json, Array<QuestionDraft>::class.java)
                    .toList()
            }.getOrNull()?.takeIf { it.isNotEmpty() }?.let { drafts ->
                questionDrafts.clear()
                questionDrafts += drafts
            }
        }
        state.getString("answer_choices")?.let { json ->
            runCatching {
                val type = object :
                    com.google.gson.reflect.TypeToken<Map<Int, String>>() {}.type
                Gson().fromJson<Map<Int, String>>(json, type)
            }.getOrNull()?.let { answerChoices.putAll(it) }
        }
        state.getString("answer_multi")?.let { json ->
            runCatching {
                val type = object :
                    com.google.gson.reflect.TypeToken<
                        Map<Int, List<String>>>() {}.type
                Gson().fromJson<Map<Int, List<String>>>(json, type)
            }.getOrNull()?.forEach { (index, values) ->
                answerMulti[index] = values.toMutableSet()
            }
        }
        state.getString("answer_scales")?.let { json ->
            runCatching {
                val type = object :
                    com.google.gson.reflect.TypeToken<Map<Int, Int>>() {}.type
                Gson().fromJson<Map<Int, Int>>(json, type)
            }.getOrNull()?.let { answerScales.putAll(it) }
        }
    }

    private fun restoreTexts(state: Bundle?) {
        if (state == null) return
        inputs.forEach { (key, field) ->
            state.getString("in_$key")?.let { field.setText(it) }
        }
        answerInputs.forEach { (index, field) ->
            state.getString("ans_$index")?.let { field.setText(it) }
        }
        percentSlider?.setValue(percentValue, animate = false)
        percentLabel?.text = "$percentValue%"
    }

    // ---------- kirim ----------
    private fun text(key: String): String =
        inputs[key]?.text?.toString()?.trim().orEmpty()

    private fun amount(key: String): Long =
        text(key).filter { it.isDigit() }.toLongOrNull() ?: 0L

    private fun submit() {
        if (submitting) return
        val error = validate()
        if (error != null) {
            showError(error)
            AppToast.show(requireView(), error, success = false)
            return
        }
        val body = buildBody()
        val resource = when {
            surveyId != null -> "survey-responses"
            feature == HrFeature.ASSETS && assetMode == "borrow" ->
                "asset-borrow:${selAsset?.id ?: assetId}"
            feature == HrFeature.ASSETS && assetMode == "return" ->
                "asset-return:$loanId"
            feature == HrFeature.PAYSLIPS -> "payslips"
            else -> feature.resource ?: return
        }
        if (onSubmit == null) { callbackLost(); return }
        setSubmitting(true)
        onSubmit?.invoke(resource, body, attachmentField?.attachment) { failure ->
            if (!isAdded) return@invoke
            setSubmitting(false)
            if (failure == null) dismiss() else showError(failure)
        }
    }

    private fun validate(): String? {
        if (attachmentField?.preparing == true)
            return "Lampiran masih diperiksa, tunggu sebentar"
        if (attachmentField?.hasLostAttachment == true)
            return "Lampiran tidak bisa diakses lagi. Pilih ulang " +
                "file-nya atau tekan lama bidang lampiran untuk " +
                "menghapusnya. Isian lain tetap aman."
        val title = text("title")
        val desc = text("desc")
        fun requireTitle(min: Int = 3): String? {
            if (title.length < min) {
                inputs["title"]?.fieldError("Judul wajib diisi")
                return "Judul wajib diisi"
            }
            return null
        }
        fun requireDesc(min: Int = 3, label: String = "Isi/keterangan"): String? {
            if (desc.length < min) {
                inputs["desc"]?.fieldError("$label wajib diisi")
                return "$label wajib diisi"
            }
            return null
        }
        return when {
            surveyId != null -> validateSurveyRespond()
            feature == HrFeature.WFH -> when {
                rangeStart == null || rangeEnd == null ->
                    "Pilih rentang tanggal WFH"
                rangeEnd!!.before(rangeStart) ->
                    "Tanggal selesai sebelum tanggal mulai"
                else -> requireDesc(5, "Alasan WFH")
            }
            feature == HrFeature.TASKS -> when {
                targetMode == "subordinate" && selEmployee?.id == null ->
                    "Pilih nama bawahan penerima tugas"
                targetMode == "division" && selDivision?.id == null ->
                    "Pilih divisi tujuan tugas"
                pickedDate == null -> "Pilih deadline tanggal tugas"
                else -> requireTitle() ?: requireDesc(3, "Deskripsi tugas")
            }
            feature == HrFeature.PROGRESS -> when {
                selTask?.id == null && title.length < 3 ->
                    "Pilih tugas terkait atau isi judul progress"
                pickedDate == null -> "Pilih tanggal laporan"
                else -> requireDesc(3, "Hasil/catatan progress")
            }
            feature == HrFeature.ANNOUNCEMENTS -> when {
                selAudience?.value == "division" && selDivision?.id == null ->
                    "Pilih divisi tujuan pengumuman"
                selAudience?.value == "office" && selOffice?.id == null ->
                    "Pilih kantor tujuan pengumuman"
                pickedDate != null && secondDate != null &&
                    secondDate!!.before(pickedDate) ->
                    "Tanggal kedaluwarsa sebelum jadwal tampil"
                else -> requireTitle() ?: requireDesc(3, "Isi pengumuman")
            }
            feature == HrFeature.DOCUMENTS -> when {
                me?.isHrAdmin == true && selEmployee?.id == null ->
                    "Pilih nama pemilik dokumen"
                attachmentField?.attachment == null ->
                    "Berkas dokumen wajib dilampirkan"
                pickedDate != null && secondDate != null &&
                    secondDate!!.before(pickedDate) ->
                    "Tanggal kedaluwarsa sebelum tanggal berlaku"
                else -> requireTitle()
            }
            feature == HrFeature.PAYSLIPS -> when {
                selEmployee?.id == null -> "Pilih nama karyawan"
                periodValue.isNullOrBlank() -> "Pilih periode gaji"
                amount("gross") + amount("allowance") <= 0 ->
                    "Gaji bruto/tunjangan wajib lebih dari 0"
                amount("deduction") >
                    amount("gross") + amount("allowance") ->
                    "Potongan tidak boleh melebihi penghasilan"
                else -> null
            }
            feature == HrFeature.REIMBURSEMENTS -> when {
                pickedDate == null -> "Pilih tanggal pengeluaran"
                amount("amount") <= 0 -> "Nominal klaim wajib lebih dari 0"
                else -> requireTitle() ?: requireDesc(3, "Deskripsi klaim")
            }
            feature == HrFeature.ASSETS && assetMode == "borrow" -> when {
                (selAsset?.id ?: assetId) == null -> "Pilih aset yang dipinjam"
                me?.isSupervisorUp == true && selEmployee?.id == null ->
                    "Pilih nama peminjam"
                secondDate == null -> "Pilih tanggal kembali"
                pickedDate != null && secondDate!!.before(pickedDate) ->
                    "Tanggal kembali sebelum tanggal pinjam"
                else -> null
            }
            feature == HrFeature.ASSETS && assetMode == "return" -> when {
                loanId == null ->
                    "Peminjaman aktif tidak ditemukan. Muat ulang daftar aset."
                pickedDate == null -> "Pilih tanggal kembali"
                else -> null
            }
            feature == HrFeature.ASSETS -> requireTitle()
            feature == HrFeature.SURVEYS -> {
                syncQuestionDrafts()
                when {
                    rangeStart == null || rangeEnd == null ->
                        "Pilih rentang tanggal survei"
                    questionDrafts.any { it.text.trim().length < 3 } ->
                        "Setiap pertanyaan survei wajib diisi"
                    questionDrafts.any { it.text.trim().length > 500 } ->
                        "Pertanyaan survei maksimal 500 karakter"
                    questionDrafts.any {
                        it.type in setOf("choice", "multiple_choice") &&
                            it.optionsText.lines().count { line ->
                                line.isNotBlank()
                            } < 2
                    } -> "Pertanyaan pilihan wajib punya minimal 2 opsi"
                    questionDrafts.any {
                        it.type in setOf("choice", "multiple_choice") &&
                            it.optionsText.lines().count { line ->
                                line.isNotBlank()
                            } > 20
                    } -> "Opsi pertanyaan maksimal 20 pilihan"
                    questionDrafts.any {
                        it.optionsText.lines().any { line ->
                            line.trim().length > 200 }
                    } -> "Setiap opsi maksimal 200 karakter"
                    else -> requireTitle()
                }
            }
            feature == HrFeature.OVERTIME_ATTENDANCE -> when {
                pickedDate == null -> "Pilih tanggal lembur"
                startTime == null || endTime == null ->
                    "Pilih jam mulai dan selesai rencana"
                else -> requireDesc(5, "Alasan lembur")
            }
            else -> requireTitle() ?: requireDesc()
        }
    }

    /** Jawaban UI -> model SurveyAnswers per index pertanyaan. */
    private fun surveyAnswers(): Map<Int, SurveyAnswers.Answer> {
        val questions = surveyQuestions
        if (questions.isEmpty()) {
            return mapOf(0 to SurveyAnswers.Answer.Text(text("desc")))
        }
        return questions.mapIndexed { index, question ->
            index to when (question.type.lowercase()) {
                "multiple_choice" -> SurveyAnswers.Answer.Multi(
                    answerMulti[index]?.toList() ?: emptyList())
                "choice", "yes_no" -> SurveyAnswers.Answer.Single(
                    answerChoices[index].orEmpty())
                "scale", "rating" -> answerScales[index]
                    ?.let { SurveyAnswers.Answer.Scale(it) }
                    ?: SurveyAnswers.Answer.Empty
                else -> SurveyAnswers.Answer.Text(
                    answerInputs[index]?.text?.toString()?.trim()
                        .orEmpty())
            }
        }.toMap()
    }

    private fun validateSurveyRespond(): String? {
        val questions = surveyQuestions
        if (questions.isEmpty()) {
            return if (text("desc").length < 2) "Jawaban wajib diisi"
                else null
        }
        return SurveyAnswers.validate(questions, surveyAnswers())
    }

    private fun buildBody(): JsonObject {
        val body = JsonObject()
        val title = text("title")
        val desc = text("desc")
        fun put(key: String, value: String?) {
            if (!value.isNullOrBlank()) body.addProperty(key, value)
        }
        fun putId(key: String, option: HrOption?) {
            option?.id?.let { body.addProperty(key, it) }
        }
        if (surveyId != null) {
            // Kunci index/id + snapshot; multiple_choice array.
            // Lampiran jawaban disisipkan pemanggil sebagai
            // attachment_* purpose generik (karyawan boleh unggah).
            return SurveyAnswers.buildBody(
                surveyId!!, surveyQuestions, surveyAnswers())
        }
        when (feature) {
            HrFeature.WFH -> {
                put("start_date", rangeStart?.let { Format.dateIso(it) })
                put("end_date", rangeEnd?.let { Format.dateIso(it) })
                put("reason", desc)
                put("location_note", text("location"))
                putId("office_id", selOffice)
            }
            HrFeature.TASKS -> {
                put("title", title)
                put("description", desc)
                put("priority", selPriority?.value ?: "normal")
                // Tugas baru selalu todo (backend menolak status lain).
                put("status", "todo")
                val deadlineDate = pickedDate?.let { Format.dateIso(it) }
                val deadline = if (deadlineDate != null &&
                    !startTime.isNullOrBlank())
                    "$deadlineDate $startTime" else deadlineDate
                put("deadline", deadline)
                put("due_date", deadline)
                put("deadline_time", startTime)
                put("target_type", targetMode)
                when (targetMode) {
                    "subordinate" -> putId("assignee_id", selEmployee)
                    "division" -> putId("division_id", selDivision)
                    else -> me?.id?.takeIf { it > 0 }?.let {
                        body.addProperty("assignee_id", it)
                    }
                }
            }
            HrFeature.PROGRESS -> {
                putId("task_id", selTask)
                put("title", title.ifBlank { selTask?.label })
                body.addProperty("progress_percent", percentValue)
                put("status", "submitted")
                put("date", pickedDate?.let { Format.dateIso(it) })
                put("report_date", pickedDate?.let { Format.dateIso(it) })
                put("note", desc)
                put("description", desc)
            }
            HrFeature.ANNOUNCEMENTS -> {
                put("title", title)
                put("body", desc)
                put("description", desc)
                put("audience", selAudience?.value ?: "all")
                put("audience_type", selAudience?.value ?: "all")
                if (selAudience?.value == "division") {
                    putId("division_id", selDivision)
                    putId("audience_id", selDivision)
                }
                if (selAudience?.value == "office") {
                    putId("office_id", selOffice)
                    putId("audience_id", selOffice)
                }
                put("priority", selPriority?.value ?: "normal")
                put("status", selStatus?.value ?: "published")
                body.addProperty("pinned", pinnedValue)
                val publishDate = pickedDate?.let { Format.dateIso(it) }
                val publishAt = if (publishDate != null &&
                    !startTime.isNullOrBlank())
                    "$publishDate $startTime" else publishDate
                put("publish_at", publishAt)
                put("scheduled_at", publishAt)
                put("expires_at", secondDate?.let { Format.dateIso(it) })
            }
            HrFeature.DOCUMENTS -> {
                if (me?.isHrAdmin == true) {
                    putId("user_id", selEmployee)
                    putId("employee_id", selEmployee)
                    putId("owner_id", selEmployee)
                } else me?.id?.takeIf { it > 0 }?.let {
                    body.addProperty("user_id", it)
                    body.addProperty("employee_id", it)
                    body.addProperty("owner_id", it)
                }
                put("title", title)
                put("category", selCategory?.value ?: "umum")
                put("description", desc)
                put("valid_from", pickedDate?.let { Format.dateIso(it) })
                put("effective_at", pickedDate?.let { Format.dateIso(it) })
                put("effective_date", pickedDate?.let { Format.dateIso(it) })
                put("expires_at", secondDate?.let { Format.dateIso(it) })
                put("visibility", selVisibility?.value ?: "private")
            }
            HrFeature.PAYSLIPS -> {
                putId("user_id", selEmployee)
                putId("employee_id", selEmployee)
                putId("owner_id", selEmployee)
                put("period", periodValue)
                val components = JsonArray()
                fun component(name: String, type: String, value: Long) {
                    if (value <= 0) return
                    components.add(JsonObject().apply {
                        addProperty("name", name)
                        addProperty("type", type)
                        addProperty("amount", value)
                    })
                }
                component("Gaji pokok", "earning", amount("gross"))
                component("Tunjangan", "earning", amount("allowance"))
                component("Potongan", "deduction", amount("deduction"))
                body.add("components", components)
                body.addProperty("gross_amount",
                    amount("gross") + amount("allowance"))
                body.addProperty("deduction_amount", amount("deduction"))
                put("status", selStatus?.value ?: "published")
                put("pay_date", pickedDate?.let { Format.dateIso(it) })
            }
            HrFeature.REIMBURSEMENTS -> {
                put("title", title)
                put("category", selCategory?.value ?: "umum")
                body.addProperty("amount", amount("amount"))
                put("expense_date", pickedDate?.let { Format.dateIso(it) })
                put("date", pickedDate?.let { Format.dateIso(it) })
                put("description", desc)
                put("payment_method", selPayment?.value ?: "transfer")
            }
            HrFeature.ASSETS -> when (assetMode) {
                "borrow" -> {
                    val borrower = selEmployee?.id ?: me?.id
                    borrower?.takeIf { it > 0 }?.let {
                        body.addProperty("borrower_id", it)
                        body.addProperty("employee_id", it)
                        body.addProperty("user_id", it)
                    }
                    put("condition", selCondition?.value ?: "baik")
                    put("condition_out", selCondition?.value ?: "baik")
                    put("borrowed_at", pickedDate?.let { Format.dateIso(it) })
                    put("due_at", secondDate?.let { Format.dateIso(it) })
                    put("return_date", secondDate?.let { Format.dateIso(it) })
                    put("notes", desc)
                }
                "return" -> {
                    put("condition_in", selCondition?.value ?: "baik")
                    put("condition", selCondition?.value ?: "baik")
                    put("returned_at", pickedDate?.let { Format.dateIso(it) })
                    put("return_date", pickedDate?.let { Format.dateIso(it) })
                    put("notes", desc)
                }
                else -> {
                    put("name", title)
                    put("title", title)
                    put("category", selCategory?.value ?: "umum")
                    put("serial_number", text("serial"))
                    put("condition", selCondition?.value ?: "baik")
                    put("status", selStatus?.value ?: "available")
                    put("location", text("location"))
                    put("notes", desc)
                    put("description", desc)
                }
            }
            HrFeature.SURVEYS -> {
                syncQuestionDrafts()
                put("title", title)
                put("description", desc)
                body.addProperty("anonymous", anonymousValue)
                put("starts_at", rangeStart?.let { Format.dateIso(it) })
                put("ends_at", rangeEnd?.let { Format.dateIso(it) })
                put("status", selStatus?.value ?: "active")
                val questions = JsonArray()
                questionDrafts.forEachIndexed { index, draft ->
                    questions.add(SurveyAnswers.questionJson(
                        index, draft.text, draft.type,
                        draft.optionsText.lines(), draft.required))
                }
                body.addProperty("is_anonymous", anonymousValue)
                body.add("questions", questions)
            }
            HrFeature.OVERTIME_ATTENDANCE -> {
                put("reason", desc)
                put("location_note", text("location"))
                put("date", pickedDate?.let { Format.dateIso(it) })
                put("planned_date", pickedDate?.let { Format.dateIso(it) })
                put("planned_start_time", startTime)
                put("planned_end_time", endTime)
                put("start_time", startTime)
                put("end_time", endTime)
            }
            else -> {
                put("title", title)
                put("description", desc)
                put("reason", desc)
                put("note", desc)
            }
        }
        return body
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
        if (!value) submitButton?.text = submitLabel()
    }

    private fun topMargin(dpValue: Int): LinearLayout.LayoutParams =
        LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            topMargin = dp(dpValue)
        }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()
}

/** Keputusan ketukan pemilih HR (murni, teruji unit). */
enum class PickerTapAction { OPEN, WAIT, LOAD_THEN_OPEN }

fun pickerTapAction(itemsEmpty: Boolean, loading: Boolean,
                    loaded: Boolean): PickerTapAction = when {
    !itemsEmpty -> PickerTapAction.OPEN
    loading -> PickerTapAction.WAIT
    // Kosong sesudah selesai dimuat tetap dimuat ulang sekali
    // lalu pesan kosong/gagal ditampilkan apa adanya oleh
    // openPicker — tidak pernah terjebak label "memuat".
    else -> PickerTapAction.LOAD_THEN_OPEN
}
