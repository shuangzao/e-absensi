package app.nezha.absensi.mobile.ui.common
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.databinding.BottomSheetPickerBinding

/** Sheet pilihan daftar (mis. pilih rekan tukar shift). */
class PickerSheet : AppSheet() {
    var sheetTitle: String = "Pilih"
    var items: List<Pair<String, String>> = emptyList() // judul to subjudul
    var emptyMessage: String = "Tidak ada pilihan tersedia."
    var onPick: ((Int) -> Unit)? = null
    var icons: List<Int> = emptyList()
    /** Indeks terpilih: ditandai radio Threads teranimasi; -1 = tanpa tanda. */
    var selectedIndex: Int = -1
    /** Sheet ringkas: ikon kecil, padding rapat (mis. Mode Tampilan). */
    var compact: Boolean = false
    private var _binding: BottomSheetPickerBinding? = null
    private val binding get() = _binding!!
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = BottomSheetPickerBinding.inflate(inflater, container, false)
        return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        binding.title.text = sheetTitle
        if (items.isEmpty()) {
            ActionRows.add(binding.rows, R.drawable.ic3d_info,
                "Kosong", emptyMessage)
        }
        items.forEachIndexed { index, (title, subtitle) ->
            ActionRows.add(binding.rows, icons.getOrElse(index) { R.drawable.ic3d_person }, title, subtitle,
                onClick = {
                    // Klik ganda / klik setelah detach tidak boleh jalan
                    // dua kali atau menyentuh fragment yang sudah lepas.
                    val callback = onPick ?: return@add
                    onPick = null
                    // Tutup tuntas dulu sebelum callback: ganti theme
                    // me-recreate activity, sheet yang belum ter-dismiss
                    // akan ter-restore dan muncul lagi sesudah theme
                    // berubah. Callback wajib memakai context yang
                    // ditangkap pemanggil sebelum sheet ditutup, bukan
                    // requireContext() sheet ini (sudah detach).
                    dismiss()
                    parentFragmentManager.executePendingTransactions()
                    callback.invoke(index)
                },
                selected = if (selectedIndex >= 0) index == selectedIndex else null,
                compact = compact)
        }
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
