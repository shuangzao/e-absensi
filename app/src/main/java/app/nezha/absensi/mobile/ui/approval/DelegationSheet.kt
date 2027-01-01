package app.nezha.absensi.mobile.ui.approval
import app.nezha.absensi.mobile.ui.common.showSafe
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.Colleague
import app.nezha.absensi.mobile.data.model.Delegation
import app.nezha.absensi.mobile.databinding.BottomSheetDelegationBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.ConfirmSheet
import app.nezha.absensi.mobile.ui.common.DatePickerSheet
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.PickerSheet
import app.nezha.absensi.mobile.ui.common.ThreadsButtonVariant
import app.nezha.absensi.mobile.ui.common.Validate
import app.nezha.absensi.mobile.ui.common.check
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.threadsButton
import java.util.Calendar

/**
 * Delegasi persetujuan: daftar delegasi saya, buat delegasi baru
 * (pilih rekan nama+jabatan, tanggal mulai/selesai picker custom,
 * alasan), dan hapus delegasi. Sheet tidak tertutup sebelum server
 * menjawab; gagal = error inline + toast di atas sheet, form utuh.
 * Daftar diperbarui granular (baris sama tidak dibangun ulang),
 * form tidak disentuh saat daftar dimuat ulang.
 */
class DelegationSheet : AppSheet() {
    /** (delegasi, rekan, error) — pemanggil memanggil API. */
    var onLoad: ((done: (List<Delegation>, List<Colleague>,
                          String?) -> Unit) -> Unit)? = null
    /** (delegateId, mulai, selesai, alasan, selesai(error?)). */
    var onCreate: ((Long, String, String, String,
                    (String?) -> Unit) -> Unit)? = null
    /** (id, selesai(error?)). */
    var onDelete: ((Long, (String?) -> Unit) -> Unit)? = null

    private var _binding: BottomSheetDelegationBinding? = null
    private val binding get() = _binding!!
    private var colleagues: List<Colleague> = emptyList()
    private var selected: Colleague? = null
    private var startDate: Calendar? = null
    private var endDate: Calendar? = null
    private var submitting = false
    private var deletingId: Long? = null
    private var delegations: List<Delegation> = emptyList()

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = BottomSheetDelegationBinding.inflate(
            inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        binding.reason.clearErrorOnType()
        binding.retryLoad.setOnClickListener { Anim.press(it); load() }
        binding.colleague.setOnClickListener {
            if (submitting) return@setOnClickListener
            Anim.press(it)
            PickerSheet().apply {
                sheetTitle = "Pilih Penerima Delegasi"
                items = colleagues.map { colleague ->
                    colleague.name to listOf(
                        colleague.position, colleague.shiftName)
                        .filter { !it.isNullOrBlank() }
                        .joinToString(" · ")
                }
                emptyMessage =
                    "Daftar rekan belum tersedia dari server."
                selectedIndex = colleagues.indexOfFirst {
                    it.id == selected?.id }
                onPick = { index ->
                    selected = colleagues.getOrNull(index)
                    binding.colleagueValue.text =
                        selected?.name ?: "Pilih"
                }
            }.showSafe(parentFragmentManager, "delegation-colleague-picker")
        }
        binding.startDate.setOnClickListener {
            if (submitting) return@setOnClickListener
            Anim.press(it)
            DatePickerSheet().apply {
                sheetTitle = "Tanggal Mulai Delegasi"
                initial = startDate
                minDate = today()
                onPick = { picked ->
                    startDate = picked
                    binding.startDateValue.text =
                        Format.dateShort(Format.dateIso(picked))
                    // Selesai tidak boleh sebelum mulai: geser ikut.
                    if (endDate == null ||
                        endDate!!.before(picked)) {
                        endDate = picked.clone() as Calendar
                        binding.endDateValue.text =
                            Format.dateShort(Format.dateIso(picked))
                    }
                }
            }.showSafe(parentFragmentManager, "delegation-start-picker")
        }
        binding.endDate.setOnClickListener {
            if (submitting) return@setOnClickListener
            Anim.press(it)
            DatePickerSheet().apply {
                sheetTitle = "Tanggal Selesai Delegasi"
                initial = endDate ?: startDate
                minDate = startDate ?: today()
                onPick = { picked ->
                    endDate = picked
                    binding.endDateValue.text =
                        Format.dateShort(Format.dateIso(picked))
                }
            }.showSafe(parentFragmentManager, "delegation-end-picker")
        }
        binding.submit.setOnClickListener {
            Anim.press(it); submit()
        }
        load()
    }

    private fun today(): Calendar = Calendar.getInstance().apply {
        set(Calendar.HOUR_OF_DAY, 0); set(Calendar.MINUTE, 0)
        set(Calendar.SECOND, 0); set(Calendar.MILLISECOND, 0)
    }

    /** Muat delegasi + rekan; hanya bagian daftar yang berubah. */
    private fun load(silent: Boolean = false) {
        val loader = onLoad ?: run { callbackLost(); return }
        if (!silent) {
            binding.loadingRow.isVisible = true
            binding.delegationEmpty.isVisible = false
            binding.loadError.isVisible = false
            binding.retryLoad.isVisible = false
        }
        loader { list, rekan, error ->
            if (!isAdded || _binding == null) return@loader
            colleagues = rekan
            binding.loadingRow.isVisible = false
            if (error != null) {
                // Error fallback: daftar lama tetap tampil bila ada,
                // pesan + tombol coba lagi di bawahnya.
                binding.loadError.text =
                    "Gagal memuat delegasi: $error"
                binding.loadError.isVisible = true
                binding.retryLoad.isVisible = true
                binding.delegationEmpty.isVisible =
                    delegations.isEmpty()
                if (!silent) AppToast.show(binding.root, error,
                    success = false)
            } else {
                binding.loadError.isVisible = false
                binding.retryLoad.isVisible = false
                delegations = list
                renderDelegations()
            }
        }
    }

    private fun renderDelegations() {
        binding.delegationEmpty.isVisible = delegations.isEmpty()
        Granular.reconcile(binding.delegationList,
            delegations.map { delegation ->
                Triple("delegation-${delegation.id}",
                    "$delegation|${deletingId == delegation.id}") {
                    delegationRow(delegation)
                }
            })
    }

    private fun delegationRow(delegation: Delegation): View {
        val ctx = requireContext()
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundResource(R.drawable.bg_card)
            setPadding(dp(14), dp(12), dp(14), dp(12))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                bottomMargin = dp(10)
            }
        }
        val texts = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        texts.addView(TextView(ctx).apply {
            text = delegation.delegateName?.takeIf { it.isNotBlank() }
                ?: "Penerima delegasi"
            setTextAppearance(R.style.Text_Absensi_BodyStrong)
            setTextColor(themeColor(R.color.text))
        })
        val range = listOfNotNull(
            delegation.startsAt?.let { Format.dateShort(it) },
            delegation.endsAt?.let { Format.dateShort(it) })
            .distinct().joinToString(" – ")
        val sub = listOf(range,
            delegation.reason?.takeIf { it.isNotBlank() })
            .filter { !it.isNullOrBlank() }.joinToString(" · ")
        if (sub.isNotBlank()) texts.addView(TextView(ctx).apply {
            text = sub
            setTextAppearance(R.style.Text_Absensi_Caption)
            setTextColor(themeColor(R.color.muted))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(2)
            }
        })
        texts.addView(TextView(ctx).apply {
            text = if (delegation.isActive) "Aktif" else "Tidak aktif"
            setTextAppearance(R.style.Text_Absensi_CaptionStrong)
            setTextColor(themeColor(
                if (delegation.isActive) R.color.green
                else R.color.muted))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(4)
            }
        })
        card.addView(texts)
        val deleting = deletingId == delegation.id
        card.addView(ctx.threadsButton("Hapus",
            ThreadsButtonVariant.DANGER) {
            if (!submitting && deletingId == null)
                confirmDelete(delegation)
        }.apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, dp(42)).apply {
                marginStart = dp(10)
            }
            if (deleting) setLoading(true, "Menghapus…")
        })
        return card
    }

    private fun confirmDelete(delegation: Delegation) {
        val name = delegation.delegateName
            ?.takeIf { it.isNotBlank() } ?: "rekan ini"
        val confirm = ConfirmSheet.newInstance(
            "Hapus Delegasi",
            "Delegasi persetujuan ke $name akan dihapus. " +
                "Sesudah ini $name tidak bisa lagi memutuskan " +
                "persetujuan atas namamu.",
            "Ya, Hapus")
        confirm.onConfirm = {
            val deleter = onDelete
            if (deleter == null) { callbackLost() }
            else {
                deletingId = delegation.id
                renderDelegations()
                deleter(delegation.id) { error ->
                    deletingId = null
                    if (!isAdded) return@deleter
                    if (error == null) {
                        confirm.dismiss()
                        // Granular: baris hilang dari daftar
                        // lokal dulu, lalu sinkron ke server.
                        delegations = delegations.filterNot {
                            it.id == delegation.id }
                        renderDelegations()
                        AppToast.show(binding.root,
                            "Delegasi dihapus", success = true)
                        load(silent = true)
                    } else {
                        renderDelegations()
                        confirm.showError(error)
                    }
                }
            }
        }
        confirm.showSafe(parentFragmentManager,
            "delegation-delete-confirm")
    }

    private fun submit() {
        if (submitting) return
        val reason = binding.reason.text.toString().trim()
        when {
            selected == null -> AppToast.show(binding.root,
                "Pilih penerima delegasi dulu", success = false)
            startDate == null -> AppToast.show(binding.root,
                "Pilih tanggal mulai delegasi", success = false)
            endDate == null -> AppToast.show(binding.root,
                "Pilih tanggal selesai delegasi", success = false)
            endDate!!.before(startDate) -> AppToast.show(binding.root,
                "Tanggal selesai tidak boleh sebelum tanggal mulai",
                success = false)
            !binding.reason.check(
                Validate.reason(reason, "Alasan delegasi")) -> Unit
            else -> {
                val creator = onCreate
                    ?: run { callbackLost(); return }
                setSubmitting(true)
                binding.errorLine.isVisible = false
                creator(selected!!.id, Format.dateIso(startDate!!),
                    Format.dateIso(endDate!!), reason) { error ->
                    if (!isAdded || _binding == null) return@creator
                    setSubmitting(false)
                    if (error == null) {
                        // Sukses: form dibersihkan, sheet tetap
                        // terbuka dan daftar dimuat ulang granular.
                        selected = null; startDate = null
                        endDate = null
                        binding.colleagueValue.text = "Pilih"
                        binding.startDateValue.text = "Pilih"
                        binding.endDateValue.text = "Pilih"
                        binding.reason.text?.clear()
                        AppToast.show(binding.root,
                            "Delegasi tersimpan", success = true)
                        load(silent = true)
                    } else {
                        binding.errorLine.text =
                            "Gagal menyimpan delegasi: $error " +
                                "Periksa lalu ketuk Simpan lagi."
                        binding.errorLine.isVisible = true
                        AppToast.show(binding.root, error,
                            success = false)
                    }
                }
            }
        }
    }

    private fun setSubmitting(value: Boolean) {
        submitting = value
        isCancelable = !value
        _binding?.submit?.setLoading(value, "Menyimpan…")
        if (!value) _binding?.submit?.text = "Simpan Delegasi"
        _binding?.colleague?.isEnabled = !value
        _binding?.startDate?.isEnabled = !value
        _binding?.endDate?.isEnabled = !value
        _binding?.reason?.isEnabled = !value
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()

    override fun onDestroyView() {
        super.onDestroyView(); _binding = null
    }
}
