package app.nezha.absensi.mobile.ui.hr
import app.nezha.absensi.mobile.ui.common.showSafe

import android.graphics.Typeface
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.EducationRecord
import app.nezha.absensi.mobile.data.model.EmployeeLifecycle
import app.nezha.absensi.mobile.data.model.FamilyMember
import app.nezha.absensi.mobile.data.model.LifecycleEvent
import app.nezha.absensi.mobile.databinding.FragmentHrListBinding
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.ConfirmSheet
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.ThreadsButtonVariant
import app.nezha.absensi.mobile.ui.common.hideEmptyState
import app.nezha.absensi.mobile.ui.common.setTextIfChanged
import app.nezha.absensi.mobile.ui.common.showEmptyState
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.threadsButton
import app.nezha.absensi.mobile.ui.common.userMessage
import com.google.android.material.button.MaterialButton
import dagger.hilt.android.AndroidEntryPoint
import java.util.Calendar
import javax.inject.Inject
import kotlinx.coroutines.launch

/**
 * Data Kepegawaian Saya (GET api/me/lifecycle): data lifecycle
 * sendiri (NIK/NPWP/kontrak/PTKP/bank/BPJS/masa kerja), keluarga
 * dan pendidikan yang bisa ditambah/dihapus sendiri, serta
 * timeline riwayat kepegawaian. Data sensitif tidak di-cache.
 * Bagian dirender granular: refresh hanya membangun ulang bagian
 * yang isinya berubah.
 */
@AndroidEntryPoint class EmployeeDataFragment : Fragment() {
    @Inject lateinit var repo: Repository
    private var _binding: FragmentHrListBinding? = null
    private val binding get() = _binding!!
    private var data: EmployeeLifecycle? = null
    private var loadedOnce = false
    private var shimmer: android.animation.ObjectAnimator? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = FragmentHrListBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        if (!app.nezha.absensi.mobile.ui.common.SharedTransition
                .apply(this, binding.root)) Anim.enter(binding.root)
        binding.title.setTextIfChanged("Data Kepegawaian Saya")
        binding.subtitle.isVisible = true
        binding.subtitle.setTextIfChanged(
            "Data karyawan, keluarga, pendidikan, dan riwayat")
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.addButton.isVisible = false
        binding.swipe.setColorSchemeResources(R.color.accent)
        binding.swipe.setProgressBackgroundColorSchemeResource(R.color.surface2)
        binding.swipe.setOnRefreshListener { refresh() }
        shimmer = Anim.shimmer(binding.skeleton.root)
        binding.skeleton.root.isVisible = true
        refresh()
    }

    private fun refresh() {
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching { repo.lifecycle() }
                .onSuccess { fresh ->
                    if (_binding == null) return@onSuccess
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    data = fresh; loadedOnce = true
                    render(fresh)
                }
                .onFailure { e ->
                    if (_binding == null) return@onFailure
                    binding.swipe.isRefreshing = false
                    binding.skeleton.root.isVisible = false
                    if (!loadedOnce || data == null) {
                        binding.list.removeAllViews()
                        binding.empty.showEmptyState(
                            "Data kepegawaian belum bisa dimuat",
                            e.userMessage(), isError = true) { refresh() }
                    } else AppToast.show(binding.root, e.userMessage(),
                        success = false)
                }
        }
    }

    private fun render(current: EmployeeLifecycle) {
        if (_binding == null) return
        binding.empty.hideEmptyState()
        Granular.reconcile(binding.list, listOf(
            Triple("emp-summary", summarySignature(current)) {
                summaryCard(current)
            },
            Triple("emp-detail", detailSignature(current)) {
                detailSection(current)
            },
            Triple("emp-family", familySignature(current)) {
                familySection(current)
            },
            Triple("emp-education", educationSignature(current)) {
                educationSection(current)
            },
            Triple("emp-events", eventsSignature(current)) {
                eventsSection(current)
            }
        ))
    }

    // ---- ringkasan ----
    private fun summarySignature(d: EmployeeLifecycle) = listOf(
        d.name, d.employeeNumber, d.position, d.division,
        d.employmentStatus, d.joinDate, d.resignDate
    ).joinToString("|")

    private fun summaryCard(d: EmployeeLifecycle): View {
        val ctx = requireContext()
        val me = repo.cachedMe()
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundResource(R.drawable.bg_card)
            setPadding(dp(16), dp(16), dp(16), dp(16))
            layoutParams = sectionParams(first = true)
        }
        card.addView(ImageView(ctx).apply {
            setImageResource(R.drawable.ic3d_briefcase)
            layoutParams = LinearLayout.LayoutParams(dp(52), dp(52))
            contentDescription = null
        })
        val texts = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = dp(14)
            }
        }
        texts.addView(TextView(ctx).apply {
            text = d.name?.takeIf { it.isNotBlank() }
                ?: me?.name?.takeIf { it.isNotBlank() } ?: "Karyawan"
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
        })
        val sub = listOfNotNull(
            d.employeeNumber?.takeIf { it.isNotBlank() }
                ?.let { "No. induk $it" },
            d.position?.takeIf { it.isNotBlank() },
            d.division?.takeIf { it.isNotBlank() }
        ).joinToString(" · ")
        if (sub.isNotBlank()) texts.addView(caption(sub, topDp = 2))
        val tenure = tenureLabel(d.joinDate, d.resignDate)
        val statusLine = listOfNotNull(
            employmentStatusLabel(d.employmentStatus),
            tenure?.let { "Masa kerja $it" }
        ).joinToString(" · ")
        if (statusLine.isNotBlank())
            texts.addView(caption(statusLine, topDp = 2))
        card.addView(texts)
        return card
    }

    // ---- data kepegawaian ----
    private fun detailRows(d: EmployeeLifecycle): List<Pair<String, String>> {
        fun row(label: String, value: String?) =
            label to (value?.takeIf { it.isNotBlank() } ?: "Belum diisi")
        val contract = when {
            !d.contractStart.isNullOrBlank() && !d.contractEnd.isNullOrBlank() ->
                "${Format.dateShort(d.contractStart)} – " +
                    Format.dateShort(d.contractEnd)
            !d.contractEnd.isNullOrBlank() ->
                "Sampai ${Format.dateShort(d.contractEnd)}"
            !d.contractStart.isNullOrBlank() ->
                "Mulai ${Format.dateShort(d.contractStart)}"
            else -> null
        }
        val birth = listOfNotNull(
            d.birthPlace?.takeIf { it.isNotBlank() },
            d.birthDate?.let { Format.dateShort(it) }
        ).joinToString(", ").ifBlank { null }
        val bank = listOfNotNull(
            d.bankName?.takeIf { it.isNotBlank() },
            d.bankAccount?.takeIf { it.isNotBlank() },
            d.bankHolder?.takeIf { it.isNotBlank() }
                ?.let { "a.n. $it" }
        ).joinToString(" · ").ifBlank { null }
        fun bpjs(no: String?, active: Boolean?): String? {
            val number = no?.takeIf { it.isNotBlank() }
            return when {
                number != null && active == true -> "$number · Aktif"
                number != null && active == false -> "$number · Tidak aktif"
                number != null -> number
                active == true -> "Aktif"
                active == false -> "Tidak aktif"
                else -> null
            }
        }
        return listOf(
            row("NIK", d.nik),
            row("NPWP", d.npwp),
            row("Tempat, tanggal lahir", birth),
            row("Jenis kelamin", genderLabel(d.gender)),
            row("Status perkawinan", maritalLabel(d.maritalStatus)),
            row("Agama", d.religion?.let { humanize(it) }),
            row("Tanggal masuk",
                d.joinDate?.let { Format.dateShort(it) }),
            row("Masa kerja", tenureLabel(d.joinDate, d.resignDate)),
            row("Jenis hubungan kerja",
                employmentTypeLabel(d.employmentType)),
            row("Kontrak", contract),
            row("Selesai masa percobaan",
                d.probationEnd?.let { Format.dateShort(it) }),
            row("Status kepegawaian",
                employmentStatusLabel(d.employmentStatus)),
            row("Tanggal keluar",
                d.resignDate?.let { Format.dateShort(it) }),
            row("Status PTKP", d.ptkpStatus),
            row("Bank & rekening", bank),
            row("BPJS Kesehatan",
                bpjs(d.bpjsKesehatanNo, d.bpjsKesehatanActive)),
            row("BPJS Ketenagakerjaan",
                bpjs(d.bpjsKetenagakerjaanNo, d.bpjsTkActive))
        )
    }

    private fun detailSignature(d: EmployeeLifecycle) =
        detailRows(d).joinToString(";") { "${it.first}=${it.second}" }

    private fun detailSection(d: EmployeeLifecycle): View =
        section("Data Kepegawaian", null) { card ->
            detailRows(d).forEachIndexed { index, (label, value) ->
                if (index > 0) card.addView(hairline())
                card.addView(infoRow(label, value,
                    mutedValue = value == "Belum diisi"))
            }
        }

    // ---- keluarga ----
    private fun familySignature(d: EmployeeLifecycle) =
        d.family.joinToString(";") {
            "${it.id}:${it.name}:${it.relationship}:${it.birthDate}:" +
                "${it.gender}:${it.occupation}:${it.isDependent}"
        }

    private fun familySection(d: EmployeeLifecycle): View =
        section("Keluarga", "Tambah Keluarga",
            onAdd = { openFamilyForm() }) { card ->
            if (d.family.isEmpty()) {
                card.addView(emptyText(
                    "Belum ada data keluarga. Ketuk Tambah Keluarga " +
                        "untuk menambahkan pasangan, anak, atau orang tua."))
            } else d.family.forEachIndexed { index, member ->
                if (index > 0) card.addView(hairline())
                card.addView(familyRow(member))
            }
        }

    private fun familyRow(member: FamilyMember): View {
        val ctx = requireContext()
        val row = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, dp(10), 0, dp(10))
        }
        val texts = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        texts.addView(TextView(ctx).apply {
            text = member.name.ifBlank { "Anggota keluarga" }
            setTextAppearance(R.style.Text_Absensi_SecondaryStrong)
            setTextColor(themeColor(R.color.text))
        })
        val sub = listOfNotNull(
            relationshipLabel(member.relationship),
            genderLabel(member.gender),
            member.birthDate?.let { "Lahir ${Format.dateShort(it)}" },
            member.occupation?.takeIf { it.isNotBlank() },
            if (member.isDependent) "Tanggungan" else null
        ).joinToString(" · ")
        if (sub.isNotBlank()) texts.addView(caption(sub, topDp = 2))
        row.addView(texts)
        row.addView(deleteButton("Hapus ${member.name}") {
            confirmDelete(
                "Hapus anggota keluarga?",
                "${member.name.ifBlank { "Anggota keluarga ini" }} " +
                    "akan dihapus dari data keluargamu.") { done ->
                deleteFamily(member.id, done)
            }
        })
        return row
    }

    private fun openFamilyForm() {
        FamilyFormSheet().apply {
            onSubmit = { name, relationship, birthDate,
                         occupation, isDependent, done ->
                viewLifecycleOwner.lifecycleScope.launch {
                    runCatching {
                        repo.addFamily(name, relationship, birthDate,
                            occupation, isDependent)
                    }.onSuccess {
                        done(null)
                        if (_binding != null) {
                            AppToast.show(binding.root,
                                "Anggota keluarga ditambahkan")
                            refresh()
                        }
                    }.onFailure { e -> done(e.userMessage()) }
                }
            }
        }.showSafe(parentFragmentManager, "family-form")
    }

    private fun deleteFamily(id: Long, done: (String?) -> Unit) {
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching { repo.deleteFamily(id) }
                .onSuccess {
                    done(null)
                    if (_binding != null) {
                        AppToast.show(binding.root,
                            "Anggota keluarga dihapus")
                        refresh()
                    }
                }
                .onFailure { e -> done(e.userMessage()) }
        }
    }

    // ---- pendidikan ----
    private fun educationSignature(d: EmployeeLifecycle) =
        d.education.joinToString(";") {
            "${it.id}:${it.level}:${it.institution}:${it.major}:" +
                "${it.graduationYear}:${it.gpa}"
        }

    private fun educationSection(d: EmployeeLifecycle): View =
        section("Pendidikan", "Tambah Pendidikan",
            onAdd = { openEducationForm() }) { card ->
            if (d.education.isEmpty()) {
                card.addView(emptyText(
                    "Belum ada data pendidikan. Ketuk Tambah " +
                        "Pendidikan untuk menambahkan riwayat sekolah " +
                        "atau kuliah."))
            } else d.education.forEachIndexed { index, record ->
                if (index > 0) card.addView(hairline())
                card.addView(educationRow(record))
            }
        }

    private fun educationRow(record: EducationRecord): View {
        val ctx = requireContext()
        val row = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, dp(10), 0, dp(10))
        }
        val texts = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        texts.addView(TextView(ctx).apply {
            text = listOfNotNull(
                record.level?.takeIf { it.isNotBlank() }
                    ?.let { educationLevelLabel(it) },
                record.institution.takeIf { it.isNotBlank() }
            ).joinToString(" · ").ifBlank { "Pendidikan" }
            setTextAppearance(R.style.Text_Absensi_SecondaryStrong)
            setTextColor(themeColor(R.color.text))
        })
        val sub = listOfNotNull(
            record.major?.takeIf { it.isNotBlank() },
            record.graduationYear?.let { "Lulus $it" },
            record.gpa?.let {
                "IPK " + String.format(
                    java.util.Locale("id", "ID"), "%.2f", it)
            }
        ).joinToString(" · ")
        if (sub.isNotBlank()) texts.addView(caption(sub, topDp = 2))
        row.addView(texts)
        row.addView(deleteButton("Hapus pendidikan ${record.institution}") {
            confirmDelete(
                "Hapus data pendidikan?",
                "${record.institution.ifBlank { "Data pendidikan ini" }} " +
                    "akan dihapus dari riwayat pendidikanmu.") { done ->
                deleteEducation(record.id, done)
            }
        })
        return row
    }

    private fun openEducationForm() {
        EducationFormSheet().apply {
            onSubmit = { level, institution, major, year, done ->
                viewLifecycleOwner.lifecycleScope.launch {
                    runCatching {
                        repo.addEducation(level, institution, major,
                            year)
                    }.onSuccess {
                        done(null)
                        if (_binding != null) {
                            AppToast.show(binding.root,
                                "Data pendidikan ditambahkan")
                            refresh()
                        }
                    }.onFailure { e -> done(e.userMessage()) }
                }
            }
        }.showSafe(parentFragmentManager, "education-form")
    }

    private fun deleteEducation(id: Long, done: (String?) -> Unit) {
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching { repo.deleteEducation(id) }
                .onSuccess {
                    done(null)
                    if (_binding != null) {
                        AppToast.show(binding.root,
                            "Data pendidikan dihapus")
                        refresh()
                    }
                }
                .onFailure { e -> done(e.userMessage()) }
        }
    }

    // ---- riwayat ----
    private fun eventsSignature(d: EmployeeLifecycle) =
        d.events.joinToString(";") {
            "${it.id}:${it.eventType}:${it.effectiveDate}:" +
                "${it.fromValue}:${it.toValue}:${it.note}"
        }

    private fun eventsSection(d: EmployeeLifecycle): View =
        section("Riwayat Kepegawaian", null) { card ->
            if (d.events.isEmpty()) {
                card.addView(emptyText(
                    "Belum ada riwayat kepegawaian. Perubahan " +
                        "jabatan, kontrak, dan status akan tampil di sini."))
            } else d.events
                .sortedByDescending { it.effectiveDate ?: "" }
                .forEachIndexed { index, event ->
                    card.addView(eventRow(event,
                        last = index == d.events.lastIndex))
                }
        }

    private fun eventRow(event: LifecycleEvent, last: Boolean): View {
        val ctx = requireContext()
        val row = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(0, dp(8), 0, if (last) dp(8) else 0)
        }
        val rail = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                dp(24), ViewGroup.LayoutParams.MATCH_PARENT)
        }
        rail.addView(View(ctx).apply {
            setBackgroundResource(R.drawable.bg_dot_green)
            layoutParams = LinearLayout.LayoutParams(dp(10), dp(10))
                .apply { topMargin = dp(5) }
        })
        if (!last) rail.addView(View(ctx).apply {
            setBackgroundColor(themeColor(R.color.hairline))
            layoutParams = LinearLayout.LayoutParams(dp(2), 0, 1f)
                .apply { topMargin = dp(4) }
        })
        row.addView(rail)
        val texts = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, 0, 0, if (last) 0 else dp(14))
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = dp(6)
            }
        }
        texts.addView(TextView(ctx).apply {
            text = eventLabel(event.eventType)
            setTextAppearance(R.style.Text_Absensi_SecondaryStrong)
            setTextColor(themeColor(R.color.text))
        })
        val change = when {
            !event.fromValue.isNullOrBlank() &&
                !event.toValue.isNullOrBlank() ->
                "${event.fromValue} → ${event.toValue}"
            !event.toValue.isNullOrBlank() -> event.toValue
            !event.fromValue.isNullOrBlank() -> event.fromValue
            else -> null
        }
        val sub = listOfNotNull(
            event.effectiveDate?.let { Format.dateShort(it) },
            change,
            event.note?.takeIf { it.isNotBlank() }
        ).joinToString(" · ")
        if (sub.isNotBlank()) texts.addView(caption(sub, topDp = 2))
        row.addView(texts)
        return row
    }

    // ---- komponen bersama ----
    private fun section(title: String, addLabel: String?,
                        onAdd: (() -> Unit)? = null,
                        fill: (LinearLayout) -> Unit): View {
        val ctx = requireContext()
        val wrapper = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = sectionParams()
        }
        val header = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        header.addView(TextView(ctx).apply {
            text = title
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(themeColor(R.color.text))
            setTypeface(typeface, Typeface.BOLD)
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        if (addLabel != null && onAdd != null) {
            lateinit var add: MaterialButton
            add = ctx.threadsButton(addLabel,
                ThreadsButtonVariant.OUTLINE) {
                Anim.press(add); onAdd()
            }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, dp(40))
                setPadding(dp(14), 0, dp(14), 0)
            }
            header.addView(add)
        }
        wrapper.addView(header)
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.bg_card)
            setPadding(dp(14), dp(6), dp(14), dp(6))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(10)
            }
        }
        fill(card)
        wrapper.addView(card)
        return wrapper
    }

    private fun sectionParams(first: Boolean = false) =
        LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            if (!first) topMargin = dp(20)
        }

    private fun infoRow(label: String, value: String,
                        mutedValue: Boolean): View {
        val ctx = requireContext()
        val row = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, dp(10), 0, dp(10))
        }
        row.addView(TextView(ctx).apply {
            text = label
            setTextAppearance(R.style.Text_Absensi_Secondary)
            setTextColor(themeColor(R.color.muted))
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        row.addView(TextView(ctx).apply {
            text = value
            setTextAppearance(R.style.Text_Absensi_SecondaryStrong)
            setTextColor(themeColor(
                if (mutedValue) R.color.faint else R.color.text))
            gravity = Gravity.END
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1.2f).apply {
                marginStart = dp(12)
            }
        })
        return row
    }

    private fun deleteButton(description: String,
                             onClick: () -> Unit): View =
        ImageView(requireContext()).apply {
            setImageResource(R.drawable.ic_x)
            setBackgroundResource(R.drawable.bg_circle)
            setPadding(dp(9), dp(9), dp(9), dp(9))
            layoutParams = LinearLayout.LayoutParams(dp(38), dp(38))
                .apply { marginStart = dp(10) }
            contentDescription = description
            isClickable = true; isFocusable = true
            setOnClickListener { Anim.press(it); onClick() }
        }

    private fun confirmDelete(title: String, message: String,
                              action: (done: (String?) -> Unit) -> Unit) {
        ConfirmSheet.newInstance(title, message, "Hapus").apply {
            val sheet = this
            onConfirm = {
                action { error ->
                    if (error == null) sheet.dismiss()
                    else sheet.showError(error)
                }
            }
        }.showSafe(parentFragmentManager, "employee-data-delete")
    }

    private fun caption(text: String, topDp: Int = 0): TextView =
        TextView(requireContext()).apply {
            this.text = text
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(topDp)
            }
        }

    private fun emptyText(text: String): TextView =
        TextView(requireContext()).apply {
            this.text = text
            setTextAppearance(R.style.Text_Absensi_Secondary)
            setTextColor(themeColor(R.color.muted))
            setPadding(0, dp(12), 0, dp(12))
        }

    private fun hairline(): View = View(requireContext()).apply {
        setBackgroundColor(themeColor(R.color.hairline))
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, 1)
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    override fun onDestroyView() {
        shimmer?.cancel()
        super.onDestroyView(); _binding = null
    }
}

// ---- label Indonesia data lifecycle ----

/** "pkwt" -> "PKWT (kontrak)"; nilai asing dirapikan, bukan raw. */
internal fun employmentTypeLabel(value: String?): String? =
    when (value?.lowercase()?.trim()) {
        null, "" -> null
        "pkwt" -> "PKWT (kontrak)"
        "pkwtt" -> "PKWTT (tetap)"
        "harian_lepas", "harian" -> "Harian lepas"
        "magang", "internship", "intern" -> "Magang"
        else -> humanize(value)
    }

internal fun employmentStatusLabel(value: String?): String? =
    when (value?.lowercase()?.trim()) {
        null, "" -> null
        "probation" -> "Masa percobaan"
        "aktif", "active" -> "Aktif"
        "nonaktif", "inactive" -> "Nonaktif"
        "resign", "resigned" -> "Mengundurkan diri"
        "pensiun", "retired" -> "Pensiun"
        "phk", "terminated" -> "PHK"
        else -> humanize(value)
    }

internal fun genderLabel(value: String?): String? =
    when (value?.lowercase()?.trim()) {
        null, "" -> null
        "male", "laki-laki", "laki_laki", "l", "pria" -> "Laki-laki"
        "female", "perempuan", "p", "wanita" -> "Perempuan"
        else -> humanize(value)
    }

internal fun maritalLabel(value: String?): String? =
    when (value?.lowercase()?.trim()) {
        null, "" -> null
        "single", "belum_kawin", "belum kawin", "lajang" -> "Belum kawin"
        "married", "kawin", "menikah" -> "Kawin"
        "divorced", "cerai", "cerai_hidup" -> "Cerai hidup"
        "widowed", "cerai_mati", "janda", "duda" -> "Cerai mati"
        else -> humanize(value)
    }

internal fun relationshipLabel(value: String?): String? =
    when (value?.lowercase()?.trim()) {
        null, "" -> null
        "spouse", "pasangan", "suami", "istri" -> "Pasangan"
        "child", "anak" -> "Anak"
        "father", "ayah" -> "Ayah"
        "mother", "ibu" -> "Ibu"
        "sibling", "saudara" -> "Saudara"
        "parent", "orang_tua", "orang tua" -> "Orang tua"
        else -> humanize(value)
    }

/** Label timeline riwayat kepegawaian. */
internal fun eventLabel(value: String?): String =
    when (value?.lowercase()?.trim()) {
        null, "" -> "Perubahan data"
        "join", "joined", "hire", "hired", "masuk", "onboarding" ->
            "Mulai bekerja"
        "probation_end", "probation_completed", "probation_passed" ->
            "Selesai masa percobaan"
        "promotion", "promosi" -> "Promosi"
        "demotion", "demosi" -> "Demosi"
        "mutation", "mutasi", "transfer" -> "Mutasi"
        "position_change", "jabatan" -> "Perubahan jabatan"
        "division_change", "divisi" -> "Perubahan divisi"
        "salary_change", "gaji", "penyesuaian_gaji" ->
            "Penyesuaian gaji"
        "contract_renewal", "perpanjangan_kontrak" ->
            "Perpanjangan kontrak"
        "contract_end", "kontrak_selesai" -> "Kontrak selesai"
        "status_change", "status" -> "Perubahan status kepegawaian"
        "employment_type_change" -> "Perubahan jenis hubungan kerja"
        "ptkp_change", "ptkp" -> "Perubahan status PTKP"
        "bank_change", "bank" -> "Perubahan rekening bank"
        "resign", "resigned", "resignation", "pengunduran_diri" ->
            "Mengundurkan diri"
        "rehire", "rehired" -> "Diangkat kembali"
        "retirement", "pensiun" -> "Pensiun"
        "phk", "termination", "terminated" -> "PHK (pemutusan hubungan kerja)"
        "leave", "cuti" -> "Cuti"
        "warning", "peringatan", "sp" -> "Surat peringatan"
        else -> humanize(value)
    }

/** Jenjang enum backend ("s1") -> label tampil ("S1"). */
internal fun educationLevelLabel(value: String): String =
    when (value.lowercase().trim()) {
        "sd" -> "SD"; "smp" -> "SMP"; "sma" -> "SMA"; "smk" -> "SMK"
        "d1" -> "D1"; "d2" -> "D2"; "d3" -> "D3"; "d4" -> "D4"
        "s1" -> "S1"; "s2" -> "S2"; "s3" -> "S3"
        "lainnya" -> "Lainnya"
        else -> humanize(value)
    }

/** "status_change" -> "Status change" (tidak pernah raw snake_case). */
internal fun humanize(value: String): String =
    value.trim().replace('_', ' ').replace('-', ' ')
        .replaceFirstChar { it.uppercaseChar() }

/**
 * Masa kerja dari tanggal masuk sampai hari ini (atau tanggal
 * keluar bila sudah lewat): "3 tahun 4 bulan" / "5 bulan" /
 * "12 hari". Null bila tanggal masuk tidak terbaca.
 */
internal fun tenureLabel(joinDate: String?, resignDate: String?,
                         now: Calendar = Calendar.getInstance()): String? {
    val start = Format.parseDate(joinDate) ?: return null
    val end = Format.parseDate(resignDate)
        ?.takeIf { it.timeInMillis < now.timeInMillis } ?: now
    if (end.timeInMillis < start.timeInMillis) return null
    var years = end.get(Calendar.YEAR) - start.get(Calendar.YEAR)
    var months = end.get(Calendar.MONTH) - start.get(Calendar.MONTH)
    var days = end.get(Calendar.DAY_OF_MONTH) -
        start.get(Calendar.DAY_OF_MONTH)
    if (days < 0) {
        months--
        val prev = (end.clone() as Calendar).apply {
            add(Calendar.MONTH, -1)
        }
        days += prev.getActualMaximum(Calendar.DAY_OF_MONTH)
    }
    if (months < 0) { years--; months += 12 }
    return when {
        years > 0 && months > 0 -> "$years tahun $months bulan"
        years > 0 -> "$years tahun"
        months > 0 -> "$months bulan"
        days > 0 -> "$days hari"
        else -> "Baru mulai hari ini"
    }
}
