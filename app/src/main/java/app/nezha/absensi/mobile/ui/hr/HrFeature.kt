package app.nezha.absensi.mobile.ui.hr

import androidx.annotation.DrawableRes
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.data.model.User

/**
 * Katalog menu HR v0.2.0 + aturan tampil/buat per role.
 *
 * Role ternormalisasi: owner/hr/manager/supervisor/employee
 * (lihat User.normalizedRole). Server tetap penentu akhir akses;
 * aturan di sini hanya menyembunyikan menu/aksi yang tidak relevan
 * supaya UI tidak menawarkan yang pasti ditolak.
 *
 * [resource] nama endpoint generik api/hr/{resource}; null untuk
 * layar khusus (chat, slip gaji).
 */
enum class HrFeature(
    val key: String,
    val title: String,
    val subtitle: String,
    @DrawableRes val icon: Int,
    val resource: String?,
    /** Role yang boleh membuat data baru lewat form sheet. */
    val createRoles: Set<String>,
    val addLabel: String? = null,
    val emptyTitle: String = "Belum ada data",
    val emptySub: String = "Data akan tampil di sini."
) {
    CHAT("chat", "Chat", "Rekan dan grup perusahaan",
        R.drawable.ic_message_circle, null, emptySet()),
    WFH("wfh", "WFH", "Pengajuan kerja dari rumah",
        R.drawable.ic_home, "wfh", setOf("owner","hr","manager","supervisor","employee"), "Ajukan WFH",
        "Belum ada pengajuan WFH", "Pengajuan WFH kamu tampil di sini."),
    TASKS("tasks", "Tugas", "Tugas dari atasan dan divisi",
        R.drawable.ic_clipboard_list, "tasks",
        setOf("owner", "hr", "manager", "supervisor"), "Buat Tugas",
        "Belum ada tugas", "Tugas yang diberikan tampil di sini."),
    PROGRESS("progress", "Progress", "Laporan progress pekerjaan",
        R.drawable.ic_trending_up, "progress", setOf("owner","hr","manager","supervisor","employee"), "Kirim Progress",
        "Belum ada laporan progress", "Laporan progress tampil di sini."),
    ANNOUNCEMENTS("announcements", "Pengumuman", "Info resmi perusahaan",
        R.drawable.ic_megaphone, "announcements",
        setOf("owner", "hr", "manager"), "Buat Pengumuman",
        "Belum ada pengumuman", "Pengumuman perusahaan tampil di sini."),
    DOCUMENTS("documents", "Dokumen", "Dokumen dan surat perusahaan",
        R.drawable.ic_folder, "documents",
        setOf("owner", "hr"), "Tambah Dokumen",
        "Belum ada dokumen", "Dokumen perusahaan tampil di sini."),
    PAYSLIPS("payslips", "Slip Gaji", "Terkunci wajah dan PIN",
        R.drawable.ic_receipt, null, emptySet()),
    REIMBURSEMENTS("reimbursements", "Reimbursement", "Klaim biaya operasional",
        R.drawable.ic_wallet, "reimbursements", setOf("owner","hr","manager","supervisor","employee"), "Ajukan Klaim",
        "Belum ada klaim", "Pengajuan reimbursement tampil di sini."),
    ASSETS("assets", "Aset", "Aset perusahaan yang kamu pegang",
        R.drawable.ic_package, "assets",
        setOf("owner", "hr"), "Tambah Aset",
        "Belum ada aset", "Aset yang tercatat tampil di sini."),
    SURVEYS("surveys", "Survei", "Survei internal perusahaan",
        R.drawable.ic_clipboard_check, "surveys",
        setOf("owner", "hr", "manager"), "Buat Survei",
        "Belum ada survei", "Survei aktif tampil di sini."),
    OVERTIME_ATTENDANCE("overtime-attendance", "Absen Lembur",
        "Absen khusus jam lembur",
        R.drawable.ic_timer, "overtime-attendance", setOf("owner","hr","manager","supervisor","employee"), "Absen Lembur",
        "Belum ada absen lembur", "Catatan absen lembur tampil di sini.");

    fun canCreate(user: User?): Boolean =
        user != null && user.normalizedRole in createRoles

    companion object {
        fun byKey(key: String?): HrFeature? =
            entries.firstOrNull { it.key == key }

        /** Layanan karyawan: hak semua role (slip sendiri, chat, WFH,
         *  klaim, absen lembur, dst). Tidak ada menu yatim. */
        val employeeServices: List<HrFeature> = entries.toList()

        /** Pengelolaan HR: hanya owner/HR/admin. Isinya layar yang
         *  sama tetapi dengan hak kelola (buat/ubah) di dalamnya;
         *  backend tetap penegak akhir akses data. */
        val hrManagement: List<HrFeature> = listOf(
            TASKS, ANNOUNCEMENTS, DOCUMENTS, ASSETS, SURVEYS)

        fun isHrAdmin(user: User?): Boolean = user?.isHrAdmin == true

        /**
         * Bagian hub per role: owner/HR/admin melihat "Menu HR"
         * (pengelolaan) + "Layanan Karyawan"; manajer/supervisor/
         * karyawan hanya "Layanan Karyawan" — tidak lagi melihat
         * menu HR yang bukan haknya.
         */
        fun sectionsFor(user: User?): List<Pair<String, List<HrFeature>>> =
            if (isHrAdmin(user)) listOf(
                "Menu HR" to hrManagement,
                "Layanan Karyawan" to employeeServices)
            else listOf("Layanan Karyawan" to employeeServices)

        /** Judul hub yang benar per role. */
        fun hubTitle(user: User?): String =
            if (isHrAdmin(user)) "Menu HR" else "Layanan Karyawan"

        fun visibleFor(user: User?): List<HrFeature> =
            sectionsFor(user).flatMap { it.second }.distinct()
    }
}
