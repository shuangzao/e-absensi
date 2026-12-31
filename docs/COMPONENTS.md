# Komponen reusable E-ABSENSI (Threads, XML + Kotlin)

Siapkan dulu, yang kepakai dipakai (perintah Dadan 2026-12-31).
Semua komponen memakai token tema standar (`bg`, `surface`, `surface2`,
`surface3`, `hairline`, `accent`, `on_accent`, `text`, `muted`, `faint`)
sehingga light/dark konsisten: background halaman beda jelas dari card
surface, input permukaan bg di atas card/sheet surface. Animasi hanya
elemen yang disentuh/berubah (granular), ringan untuk HP 32-bit.

| Komponen | Lokasi | Cara pakai | Status |
|---|---|---|---|
| Button | `ui/common/ThreadsComponents.kt`, style `Widget.Absensi.Button` / `.Outline` / `.Outline.Danger` | XML: `style="@style/Widget.Absensi.Button"`; programatik: `context.threadsButton("Simpan")`, `button.applyThreadsButton(ThreadsButtonVariant.OUTLINE)`; loading: `button.setLoading(true)` (`LoadingButton.kt`) | Terpakai semua halaman/sheet; `applyThreadsButton` dipakai tombol Coba Lagi `ErrorState.kt` |
| Input | `ThreadsComponents.kt`, style `Widget.Absensi.Input`, `Validate.kt` | XML: `style="@style/Widget.Absensi.Input"`; programatik: `context.threadsInput(hint, multiline, maxLength)`, `editText.applyThreadsInput()`; validasi: `editText.check(Validate.reason(v))` | Terpakai semua form; factory dipakai field admin `EditProfileSheet` |
| Card | `ThreadsComponents.kt`, style `Widget.Absensi.Card`, drawable `bg_card` | XML: `style="@style/Widget.Absensi.Card"` / `android:background="@drawable/bg_card"`; programatik: `context.threadsCard()`, `view.applyThreadsCard()` | `bg_card` terpakai di semua halaman; factory disiapkan untuk card dinamis |
| Label field | `ThreadsComponents.kt`, style `Widget.Absensi.Label` | `context.threadsLabel("Nama")` | Terpakai field admin `EditProfileSheet` |
| Sheet | `ui/common/AppSheet.kt` | Turunkan `AppSheet`, isi binding; swipe-close, scroll isi tidak menutup sheet | Terpakai semua form/detail/konfirmasi |
| Toast | `ui/common/AppToast.kt` | `AppToast.show(root, "Pesan", success = true)` — selalu di atas sheet (z-index teratas) | Terpakai semua halaman |
| Switch | `ThreadsSwitchView` (`ThreadsControls.kt`) | XML `<app.nezha.absensi.mobile.ui.common.ThreadsSwitchView .../>`, `setOnCheckedChangeListener`, bisa digeser jari | Terpakai pengingat absen Profil |
| Slider | `ThreadsSliderView` (`ThreadsControls.kt`) | XML, atur `minValue/maxValue/stepValue`, `onValueChanged` | Terpakai "ingatkan sebelum shift" Profil |
| Checkbox | `ThreadsCheckboxView` (`ThreadsControls.kt`) | XML, `setOnCheckedChangeListener`, `setCheckedSilently` untuk revert validasi | Terpakai pengingat masuk/pulang Profil |
| Radio | `ThreadsRadioView` (`ThreadsControls.kt`) | XML di baris pilihan, `isChecked` | Terpakai penanda terpilih `PickerSheet`/`ActionRows` |
| Chip | `ui/common/Chips.kt`, style `Widget.Absensi.Chip`, layout `item_chip.xml` | `Chips(container, labels) { index -> ... }` | Terpakai filter Riwayat, jenis izin |
| Segmented | `ui/common/Segment.kt`, style `Widget.Absensi.Segmented` + `.Item` | `Segment.select(left, right, leftSelected)` | Terpakai Pengajuan, Laporan |
| Picker (pilihan) | `ui/common/PickerSheet.kt` | `PickerSheet().apply { title=...; items=...; onPick=... }` | Terpakai mode tampilan, pilih rekan tukar shift |
| Date picker | `ui/common/DateTimePickers.kt` | `DatePickerSheet` (kalender custom full animated, bukan bawaan) | Terpakai form izin/lembur/tukar shift |
| Date range picker | `ui/common/DateTimePickers.kt` | `DateRangePickerSheet` (pilih mulai–selesai, rentang ter-highlight) | Terpakai form izin |
| Time picker | `ui/common/DateTimePickers.kt` | `TimePickerSheet` (roda jam/menit custom full animated) | Terpakai form lembur |
| PIN sheet | `ui/common/PinSheet.kt` | Keypad bulat custom | Terpakai PIN wajah |
| Attachment field | `ui/common/AttachmentField.kt` | `AttachmentField(context)`, `attach(uri)`, progres persen | Terpakai bukti izin/lembur |
| Empty/error state | `ui/common/ErrorState.kt`, layout `component_empty.xml` | `binding.showEmptyState(...)` / `hideEmptyState()` | Terpakai halaman daftar |
| Skeleton/loading | `ui/common/UiState.kt`, `LoadingButton.kt` | State loading per halaman + tombol loading | Terpakai semua halaman/aksi |

Aturan pakai:

- Jangan buat komponen duplikat; tambah varian di file komponennya.
- Wrapper luar tanpa padding/margin global; spacing di dalam section/card.
- Ikon Lucide (menu boleh 3D, bottom nav Lucide), bukan emoji.
- Setiap aksi ada loading state; sheet tidak tertutup sebelum server
  menjawab; gagal tetap terbuka untuk coba lagi.
- Input selalu divalidasi dulu (`Validate`) sebelum kirim.
