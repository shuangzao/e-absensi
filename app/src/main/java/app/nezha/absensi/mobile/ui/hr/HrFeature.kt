package app.nezha.absensi.mobile.ui.hr

import androidx.annotation.DrawableRes
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.data.model.User

/**
 * Katalog menu layanan v0.2.3 + aturan tampil/buat per role.
 *
 * Dedup menu (tanpa menghilangkan fungsi):
 * - Payroll = Slip Gaji: nama Payroll dihapus; satu layar Slip Gaji
 *   dari menu cepat Home + Profil (terkunci wajah+PIN). Karena itu
 *   PAYSLIPS tidak lagi diduplikat sebagai kartu di hub layanan.
 * - Progress digabung ke tab Laporan (segment Progress Kerja),
 *   tidak lagi kartu terpisah di hub layanan.
 * - Hub layanan satu grid untuk semua role. Sebelumnya owner/HR
 *   melihat kartu yang sama dua kali ("Menu HR" + "Layanan
 *   Karyawan"); sekarang fitur kelola HR ditandai label "Kelola"
 *   pada kartu yang sama.
 * - Lembur (pengajuan, tab Pengajuan) vs Absen Lembur (sesi
 *   selfie+GPS di hub) fungsi berbeda dan saling ditautkan dari
 *   kedua layar, bukan dua menu yang membingungkan.
 * - Persetujuan terpusat (tab/kartu Home) menautkan antrean
 *   layanan HR; keputusan per item tetap di detail tiap menu.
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
        R.drawable.ic3d_chat, null, emptySet()),
    WFH("wfh", "WFH", "Pengajuan kerja dari rumah",
        R.drawable.ic3d_wfh, "wfh", setOf("owner","hr","manager","supervisor","employee"), "Ajukan WFH",
        "Belum ada pengajuan WFH", "Pengajuan WFH kamu tampil di sini."),
    TASKS("tasks", "Tugas", "Tugas saya, bawahan, dan divisi",
        R.drawable.ic3d_tasks, "tasks",
        setOf("owner", "hr", "manager", "supervisor", "employee"), "Buat Tugas",
        "Belum ada tugas", "Tugas yang diberikan tampil di sini."),
    PROGRESS("progress", "Progress", "Laporan progress pekerjaan",
        R.drawable.ic3d_progress, "progress", setOf("owner","hr","manager","supervisor","employee"), "Kirim Progress",
        "Belum ada laporan progress", "Laporan progress tampil di sini."),
    ANNOUNCEMENTS("announcements", "Pengumuman", "Info resmi perusahaan",
        R.drawable.ic3d_announcement, "announcements",
        setOf("owner", "hr", "manager"), "Buat Pengumuman",
        "Belum ada pengumuman", "Pengumuman perusahaan tampil di sini."),
    DOCUMENTS("documents", "Dokumen", "Dokumen dan surat perusahaan",
        R.drawable.ic3d_documents, "documents",
        setOf("owner", "hr", "manager", "supervisor", "employee"), "Tambah Dokumen",
        "Belum ada dokumen", "Dokumen perusahaan tampil di sini."),
    PAYSLIPS("payslips", "Slip Gaji", "Terkunci wajah dan PIN",
        R.drawable.ic3d_payslip, null, setOf("owner", "hr"), "Buat Slip Gaji"),
    EMPLOYEE_DATA("employee-data", "Data Kepegawaian",
        "Data karyawan, keluarga, dan pendidikan",
        R.drawable.ic3d_briefcase, null, emptySet()),
    REIMBURSEMENTS("reimbursements", "Reimbursement", "Klaim biaya operasional",
        R.drawable.ic3d_reimbursement, "reimbursements", setOf("owner","hr","manager","supervisor","employee"), "Ajukan Klaim",
        "Belum ada klaim", "Pengajuan reimbursement tampil di sini."),
    ASSETS("assets", "Aset", "Pinjam, pegang, dan kembalikan aset",
        R.drawable.ic3d_assets, "assets",
        setOf("owner", "hr", "manager", "supervisor", "employee"), "Tambah Aset",
        "Belum ada aset", "Aset yang tercatat tampil di sini."),
    SURVEYS("surveys", "Survei", "Survei internal perusahaan",
        R.drawable.ic3d_survey, "surveys",
        setOf("owner", "hr"), "Buat Survei",
        "Belum ada survei", "Survei aktif tampil di sini."),
    OVERTIME_ATTENDANCE("overtime-attendance", "Absen Lembur",
        "Mulai/selesai sesi lembur selfie + GPS",
        R.drawable.ic3d_overtime_attendance, "overtime-attendance", setOf("owner","hr","manager","supervisor","employee"), "Absen Lembur",
        "Belum ada absen lembur", "Catatan absen lembur tampil di sini.");

    fun canCreate(user: User?): Boolean =
        user != null && user.normalizedRole in createRoles

    companion object {
        fun byKey(key: String?): HrFeature? =
            entries.firstOrNull { it.key == key }

        /**
         * Grid hub layanan: satu kartu per fungsi. Progress ada di
         * tab Laporan, Slip Gaji di menu cepat Home + Profil,
         * jadi keduanya tidak diduplikat di sini.
         */
        val employeeServices: List<HrFeature> = listOf(
            CHAT, WFH, TASKS, ANNOUNCEMENTS, DOCUMENTS,
            REIMBURSEMENTS, ASSETS, SURVEYS, OVERTIME_ATTENDANCE, EMPLOYEE_DATA)

        /** Fitur yang dikelola owner/HR (label "Kelola" di kartu). */
        val hrManaged: Set<HrFeature> = setOf(
            TASKS, ANNOUNCEMENTS, DOCUMENTS, ASSETS, SURVEYS)

        fun isHrAdmin(user: User?): Boolean = user?.isHrAdmin == true

        /** Satu bagian saja: tidak ada kartu ganda untuk owner/HR. */
        fun sectionsFor(user: User?): List<Pair<String, List<HrFeature>>> =
            listOf("Layanan Karyawan" to employeeServices)

        /** Judul hub yang benar per role. */
        fun hubTitle(user: User?): String =
            if (isHrAdmin(user)) "Menu HR" else "Layanan Karyawan"

        fun visibleFor(user: User?): List<HrFeature> = employeeServices
    }
}
