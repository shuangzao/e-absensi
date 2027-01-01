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
import androidx.core.widget.NestedScrollView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.DatePickerSheet
import app.nezha.absensi.mobile.ui.common.PickerSheet
import app.nezha.absensi.mobile.ui.common.ThreadsSwitchView
import app.nezha.absensi.mobile.ui.common.Validate
import app.nezha.absensi.mobile.ui.common.applyThreadsButton
import app.nezha.absensi.mobile.ui.common.check
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.threadsInput
import app.nezha.absensi.mobile.ui.common.threadsLabel
import com.google.android.material.button.MaterialButton
import java.util.Calendar

/**
 * Sheet form tambah keluarga / pendidikan (pola HrFormSheet):
 * selector visual + picker tanggal custom, validasi inline,
 * sheet tidak tertutup sebelum terkirim, error tampil di sheet
 * (toast di atas sheet), isian pulih sesudah recreate.
 */
abstract class EmployeeDataFormSheet : AppSheet() {
    protected var errorView: TextView? = null
    protected var submitButton: MaterialButton? = null
    protected var submitting = false

    protected abstract val sheetTitle: String
    protected abstract fun buildFields(content: LinearLayout)
    protected abstract fun submit()
    protected open fun restoreFields(state: Bundle?) {}
    protected open fun saveFields(outState: Bundle) {}

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        saveFields(outState)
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
            text = sheetTitle
            setTextAppearance(R.style.Text_Absensi_Title)
            setTextColor(themeColor(R.color.text))
        })
        buildFields(content)
        restoreFields(state)
        errorView = TextView(ctx).apply {
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.live))
            isVisible = false
            layoutParams = topMargin(12)
        }
        content.addView(errorView)
        submitButton = MaterialButton(ctx).apply {
            text = "Simpan"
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

    protected fun label(content: LinearLayout, text: String) {
        content.addView(requireContext().threadsLabel(text).apply {
            layoutParams = topMargin(16)
        })
    }

    protected fun input(content: LinearLayout, hint: String,
                        type: Int = InputType.TYPE_CLASS_TEXT,
                        maxLength: Int = 120): EditText {
        val field = requireContext().threadsInput(hint,
            maxLength = maxLength, inputType = type)
        field.clearErrorOnType()
        field.layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, dp(56)).apply {
            topMargin = dp(8)
        }
        content.addView(field)
        return field
    }

    /** Baris pemilih visual (bukan ketik manual), pola HrFormSheet. */
    protected fun selectorRow(content: LinearLayout, hint: String,
                              onClick: (TextView) -> Unit): TextView {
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
            setOnClickListener { Anim.press(it); onClick(this) }
        }
        content.addView(row)
        return row
    }

    protected fun pickOption(title: String, options: List<String>,
                             selected: String?, tag: String,
                             onPicked: (String) -> Unit) {
        PickerSheet().apply {
            sheetTitle = title
            compact = true
            items = options.map { it to "" }
            selectedIndex = options.indexOf(selected)
            onPick = { index -> onPicked(options[index]) }
        }.showSafe(parentFragmentManager, tag)
    }

    protected fun showPicked(row: TextView, value: String) {
        row.text = value
        row.setTextColor(row.themeColor(R.color.text))
        row.error = null
    }

    protected fun showError(message: String) {
        errorView?.text = message
        errorView?.isVisible = true
        errorView?.let { Anim.pop(it) }
        view?.let { AppToast.show(it, message, success = false) }
    }

    protected fun updateSubmitting(value: Boolean) {
        submitting = value
        isCancelable = !value
        submitButton?.setLoading(value, "Menyimpan…")
        if (!value) submitButton?.text = "Simpan"
    }

    protected fun topMargin(dpValue: Int): LinearLayout.LayoutParams =
        LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            topMargin = dp(dpValue)
        }

    protected fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()
}

/** Tambah anggota keluarga: nama, hubungan, lahir, pekerjaan, tanggungan. */
class FamilyFormSheet : EmployeeDataFormSheet() {
    override val sheetTitle = "Tambah Keluarga"
    /** (nama, hubungan enum backend, tgl lahir ISO?, pekerjaan?,
     *  tanggungan, selesai) — pemanggil mengirim ke API. */
    var onSubmit: ((name: String, relationship: String,
                    birthDate: String?, occupation: String?,
                    isDependent: Boolean,
                    done: (error: String?) -> Unit) -> Unit)? = null

    private var nameInput: EditText? = null
    private var occupationInput: EditText? = null
    private var relationshipRow: TextView? = null
    private var birthRow: TextView? = null
    private var dependentSwitch: ThreadsSwitchView? = null
    private var relationship: String? = null
    private var birthDate: Calendar? = null

    override fun buildFields(content: LinearLayout) {
        label(content, "Nama")
        nameInput = input(content, "Nama anggota keluarga")
        label(content, "Hubungan")
        relationshipRow = selectorRow(content, "Pilih hubungan") { row ->
            pickOption("Hubungan Keluarga", RELATIONSHIPS, relationship,
                "family-relationship") { picked ->
                relationship = picked
                showPicked(row, picked)
            }
        }
        label(content, "Tanggal lahir (opsional)")
        birthRow = selectorRow(content, "Pilih tanggal lahir") { row ->
            DatePickerSheet().apply {
                sheetTitle = "Tanggal Lahir"
                initial = birthDate
                onPick = { picked ->
                    if (picked.timeInMillis >
                        System.currentTimeMillis()) {
                        showError("Tanggal lahir tidak boleh di masa depan")
                    } else {
                        birthDate = picked
                        showPicked(row,
                            Format.dateShort(Format.dateIso(picked)))
                    }
                }
            }.showSafe(parentFragmentManager, "family-birth")
        }
        birthRow?.setOnLongClickListener {
            birthDate = null
            birthRow?.text = "Pilih tanggal lahir"
            birthRow?.setTextColor(
                requireContext().themeColor(R.color.faint))
            true
        }
        label(content, "Pekerjaan (opsional)")
        occupationInput = input(content, "Pekerjaan")
        val dependentRow = LinearLayout(requireContext()).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = topMargin(16)
        }
        dependentRow.addView(LinearLayout(requireContext()).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            addView(requireContext().threadsLabel("Tanggungan"))
            addView(TextView(requireContext()).apply {
                text = "Dihitung sebagai tanggungan PTKP"
                setTextAppearance(R.style.Text_Absensi_Caption)
                setTextColor(themeColor(R.color.muted))
            })
        })
        dependentSwitch = ThreadsSwitchView(requireContext()).apply {
            layoutParams = LinearLayout.LayoutParams(dp(52), dp(32))
            contentDescription = "Tanggungan"
        }
        dependentRow.addView(dependentSwitch)
        dependentRow.setOnClickListener { dependentSwitch?.toggle() }
        content.addView(dependentRow)
    }

    override fun saveFields(outState: Bundle) {
        outState.putString("fam_name", nameInput?.text?.toString())
        outState.putString("fam_occupation",
            occupationInput?.text?.toString())
        outState.putString("fam_relationship", relationship)
        outState.putLong("fam_birth", birthDate?.timeInMillis ?: -1)
        outState.putBoolean("fam_dependent",
            dependentSwitch?.isChecked == true)
    }

    override fun restoreFields(state: Bundle?) {
        if (state == null) return
        nameInput?.setText(state.getString("fam_name") ?: "")
        occupationInput?.setText(state.getString("fam_occupation") ?: "")
        relationship = state.getString("fam_relationship")
        relationship?.let { relationshipRow?.let { row -> showPicked(row, it) } }
        birthDate = state.getLong("fam_birth", -1).takeIf { it > 0 }
            ?.let { Calendar.getInstance().apply { timeInMillis = it } }
        birthDate?.let {
            birthRow?.let { row ->
                showPicked(row, Format.dateShort(Format.dateIso(it)))
            }
        }
        dependentSwitch?.setChecked(
            state.getBoolean("fam_dependent"), animate = false)
    }

    override fun submit() {
        if (submitting) return
        val name = nameInput?.text?.toString()?.trim().orEmpty()
        if (nameInput?.check(Validate.name(name)) == false) return
        val relation = relationship
        if (relation.isNullOrBlank()) {
            showError("Pilih hubungan keluarga dulu")
            relationshipRow?.requestFocus()
            return
        }
        if (onSubmit == null) { callbackLost(); return }
        updateSubmitting(true)
        onSubmit?.invoke(name,
            relation.lowercase().replace(' ', '_'),
            birthDate?.let { Format.dateIso(it) },
            occupationInput?.text?.toString()?.trim()
                ?.takeIf { it.isNotBlank() },
            dependentSwitch?.isChecked == true) { failure ->
            if (!isAdded) return@invoke
            updateSubmitting(false)
            if (failure == null) dismiss() else showError(failure)
        }
    }

    private companion object {
        // Label tampil -> nilai enum backend (relation).
        val RELATIONSHIPS = listOf("Pasangan", "Anak", "Orang tua",
            "Saudara", "Lainnya")
    }
}

/** Tambah riwayat pendidikan: jenjang, institusi, jurusan, tahun lulus. */
class EducationFormSheet : EmployeeDataFormSheet() {
    override val sheetTitle = "Tambah Pendidikan"
    /** (jenjang enum backend, institusi, jurusan?, tahun lulus?,
     *  selesai) — pemanggil mengirim ke API. */
    var onSubmit: ((level: String, institution: String, major: String?,
                    graduationYear: Long?,
                    done: (error: String?) -> Unit) -> Unit)? = null

    private var institutionInput: EditText? = null
    private var majorInput: EditText? = null
    private var yearInput: EditText? = null
    private var levelRow: TextView? = null
    private var level: String? = null

    override fun buildFields(content: LinearLayout) {
        label(content, "Jenjang")
        levelRow = selectorRow(content, "Pilih jenjang pendidikan") { row ->
            pickOption("Jenjang Pendidikan", LEVELS, level,
                "education-level") { picked ->
                level = picked
                showPicked(row, picked)
            }
        }
        label(content, "Nama sekolah / kampus")
        institutionInput = input(content, "Contoh: Universitas Indonesia")
        label(content, "Jurusan (opsional)")
        majorInput = input(content, "Contoh: Teknik Informatika")
        label(content, "Tahun lulus (opsional)")
        yearInput = input(content, "Contoh: 2022",
            type = InputType.TYPE_CLASS_NUMBER, maxLength = 4)
    }

    override fun saveFields(outState: Bundle) {
        outState.putString("edu_level", level)
        outState.putString("edu_institution",
            institutionInput?.text?.toString())
        outState.putString("edu_major", majorInput?.text?.toString())
        outState.putString("edu_year", yearInput?.text?.toString())
    }

    override fun restoreFields(state: Bundle?) {
        if (state == null) return
        level = state.getString("edu_level")
        level?.let { levelRow?.let { row -> showPicked(row, it) } }
        institutionInput?.setText(state.getString("edu_institution") ?: "")
        majorInput?.setText(state.getString("edu_major") ?: "")
        yearInput?.setText(state.getString("edu_year") ?: "")
    }

    override fun submit() {
        if (submitting) return
        val pickedLevel = level
        if (pickedLevel.isNullOrBlank()) {
            showError("Pilih jenjang pendidikan dulu")
            levelRow?.requestFocus()
            return
        }
        val institution = institutionInput?.text?.toString()
            ?.trim().orEmpty()
        if (institutionInput?.check(when {
                institution.isBlank() ->
                    "Nama sekolah/kampus wajib diisi"
                institution.length < 3 ->
                    "Nama sekolah/kampus minimal 3 karakter"
                else -> null
            }) == false) return
        val yearText = yearInput?.text?.toString()?.trim().orEmpty()
        val year = yearText.toLongOrNull()
        val currentYear = Calendar.getInstance().get(Calendar.YEAR)
        if (yearInput?.check(when {
                yearText.isBlank() -> null
                year == null || year !in 1950..currentYear ->
                    "Tahun lulus harus 1950 sampai $currentYear"
                else -> null
            }) == false) return
        if (onSubmit == null) { callbackLost(); return }
        updateSubmitting(true)
        onSubmit?.invoke(pickedLevel.lowercase(), institution,
            majorInput?.text?.toString()?.trim()
                ?.takeIf { it.isNotBlank() },
            year) { failure ->
            if (!isAdded) return@invoke
            updateSubmitting(false)
            if (failure == null) dismiss() else showError(failure)
        }
    }

    private companion object {
        // Label tampil; dikirim sebagai enum backend huruf kecil
        // (sd/smp/sma/smk/d3/s1/s2/s3/lainnya).
        val LEVELS = listOf("SD", "SMP", "SMA", "SMK", "D3", "S1",
            "S2", "S3", "Lainnya")
    }
}
