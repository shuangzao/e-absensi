package app.nezha.absensi.mobile.ui.common
import app.nezha.absensi.mobile.R

/**
 * Ikon berbeda per type notifikasi (daftar in-app + notifikasi sistem).
 * Type tak dikenal jatuh ke lonceng, bukan ikon salah makna.
 */
object NotificationIcons {
    /** Ikon 3D untuk daftar in-app. */
    fun inApp(type: String?, title: String = ""): Int {
        val t = (type ?: "").lowercase() + " " + title.lowercase()
        return when {
            listOf("attendance", "absen", "check_in", "check_out", "masuk",
                "pulang", "validation", "validasi", "outside").any { it in t } ->
                R.drawable.ic3d_check
            listOf("leave", "izin", "cuti", "sakit").any { it in t } ->
                R.drawable.ic3d_leave
            listOf("overtime", "lembur").any { it in t } -> R.drawable.ic3d_overtime
            listOf("payroll", "gaji", "salary", "slip").any { it in t } ->
                R.drawable.ic3d_payslip
            listOf("wfh", "kerja dari rumah").any { it in t } ->
                R.drawable.ic3d_wfh
            listOf("task", "tugas").any { it in t } -> R.drawable.ic3d_tasks
            listOf("progress").any { it in t } -> R.drawable.ic3d_progress
            listOf("announcement", "pengumuman").any { it in t } ->
                R.drawable.ic3d_announcement
            listOf("document", "dokumen").any { it in t } ->
                R.drawable.ic3d_documents
            listOf("reimbursement", "klaim").any { it in t } ->
                R.drawable.ic3d_reimbursement
            listOf("asset", "aset").any { it in t } -> R.drawable.ic3d_assets
            listOf("survey", "survei").any { it in t } -> R.drawable.ic3d_survey
            listOf("chat", "pesan").any { it in t } -> R.drawable.ic3d_chat
            listOf("swap", "tukar").any { it in t } -> R.drawable.ic3d_swap
            listOf("holiday", "libur").any { it in t } -> R.drawable.ic3d_holiday
            listOf("face", "wajah").any { it in t } -> R.drawable.ic3d_face
            listOf("approval", "persetujuan", "approve", "reject",
                "disetujui", "ditolak").any { it in t } -> R.drawable.ic3d_approval
            listOf("break", "istirahat").any { it in t } -> R.drawable.ic3d_coffee
            listOf("reminder", "pengingat").any { it in t } -> R.drawable.ic3d_reminder
            listOf("update", "pembaruan", "download", "unduh").any { it in t } ->
                R.drawable.ic3d_download
            listOf("late", "telat", "terlambat").any { it in t } -> R.drawable.ic3d_late
            else -> R.drawable.ic3d_bell
        }
    }
    /** Ikon kecil monokrom untuk notifikasi sistem (small icon). */
    fun system(type: String?): Int = when (type?.lowercase()) {
        "check_in", "masuk", "attendance_in", "reminder_in" -> R.drawable.ic_log_in
        "check_out", "pulang", "attendance_out", "reminder_out" -> R.drawable.ic_log_out
        "leave", "izin", "cuti", "sakit" -> R.drawable.ic_file_text
        "overtime", "lembur" -> R.drawable.ic_timer
        "payroll", "gaji", "salary" -> R.drawable.ic_wallet
        "swap", "tukar_shift", "shift_swap" -> R.drawable.ic_calendar
        "holiday", "libur" -> R.drawable.ic_sunrise
        "face", "wajah", "face_change" -> R.drawable.ic_scan_face
        "approval", "persetujuan", "attendance", "validation" -> R.drawable.ic_shield_check
        "break", "istirahat" -> R.drawable.ic_coffee
        "update", "download", "unduhan" -> R.drawable.ic_download
        "late", "telat" -> R.drawable.ic_clock
        "rejected", "ditolak" -> R.drawable.ic_shield_alert
        else -> R.drawable.ic_bell
    }
}
