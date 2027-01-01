package app.nezha.absensi.mobile.data.model

data class User(
    val id: Long = 0, val name: String = "", val email: String = "",
    val username: String = "", val role: String? = null,
    val position: String? = null, val officeName: String? = null,
    val shiftName: String? = null,
    val supervisorId: Long? = null, val supervisorName: String? = null,
    val subordinateCount: Long = 0, val isSupervisor: Boolean = false,
    val employeeNumber: String? = null, val avatarUrl: String? = null,
    val phone: String? = null, val address: String? = null,
    val division: String? = null
) {
    /** Boleh membuka layar Persetujuan (atasan/admin/HR). */
    val canApprove: Boolean get() = isSupervisor || subordinateCount > 0 ||
        role?.lowercase() in setOf("admin", "atasan", "supervisor", "hr",
            "manager", "superadmin", "owner")

    /**
     * Role ternormalisasi v0.2.0: owner/hr/manager/supervisor/employee.
     * Alias lama dipetakan (superadmin->owner, admin/hrd->hr,
     * atasan->supervisor); atasan struktural (punya bawahan) minimal
     * supervisor walau role server masih employee.
     */
    val normalizedRole: String get() = when (role?.lowercase()?.trim()) {
        "owner", "superadmin", "super_admin" -> "owner"
        "hr", "hrd", "admin", "administrator" -> "hr"
        "manager", "manajer" -> "manager"
        "supervisor", "atasan", "lead", "team_lead" -> "supervisor"
        else -> if (isSupervisor || subordinateCount > 0) "supervisor"
            else "employee"
    }
    /** Label role Bahasa Indonesia untuk chip Menu HR. */
    val roleLabel: String get() = when (normalizedRole) {
        "owner" -> "Owner"
        "hr" -> "HR"
        "manager" -> "Manajer"
        "supervisor" -> "Supervisor"
        else -> "Karyawan"
    }
    val isHrAdmin: Boolean get() = normalizedRole in setOf("owner", "hr")
    val isManagerUp: Boolean get() =
        normalizedRole in setOf("owner", "hr", "manager")
    val isSupervisorUp: Boolean get() =
        normalizedRole in setOf("owner", "hr", "manager", "supervisor")
}
data class Office(
    val id: Long = 0, val name: String = "", val address: String? = null,
    val lat: Double? = null, val lng: Double? = null, val radius: Double? = null
)
data class Shift(
    val id: Long = 0, val name: String = "",
    val startTime: String? = null, val endTime: String? = null
)
data class TodayAttendance(
    val date: String? = null, val checkIn: String? = null,
    val checkOut: String? = null, val status: String? = null,
    val lateMinutes: Long? = null, val workMinutes: Long? = null,
    val breakStart: String? = null, val breakEnd: String? = null,
    val breakMinutes: Long? = null, val onBreak: Boolean = false,
    /** pending/approved/rejected/null: validasi absen luar jam. */
    val approvalStatus: String? = null, val outsideReason: String? = null
) {
    /** Sedang istirahat: sudah mulai, belum selesai (atau flag server). */
    val isOnBreak: Boolean get() =
        onBreak || (!breakStart.isNullOrBlank() && breakEnd.isNullOrBlank())
}
data class Summary(
    val present: Long = 0, val late: Long = 0, val absent: Long = 0,
    val leave: Long = 0, val overtimeHours: Double = 0.0
)
data class Dashboard(
    val user: User? = null, val today: TodayAttendance? = null,
    val shift: Shift? = null, val office: Office? = null,
    val summary: Summary = Summary(), val unreadNotifications: Long = 0,
    val isHoliday: Boolean = false, val holidayName: String? = null,
    val pendingApprovals: Long = 0
)
data class AttendanceRecord(
    val id: Long = 0, val date: String? = null, val checkIn: String? = null,
    val checkOut: String? = null, val status: String? = null,
    val lateMinutes: Long? = null, val workMinutes: Long? = null,
    val note: String? = null, val officeName: String? = null,
    val breakStart: String? = null, val breakEnd: String? = null,
    val breakMinutes: Long? = null,
    val approvalStatus: String? = null, val outsideReason: String? = null
)
data class LeaveRequest(
    val id: Long = 0, val type: String? = null, val startDate: String? = null,
    val endDate: String? = null, val reason: String? = null,
    val status: String? = null, val createdAt: String? = null,
    val attachmentName: String? = null, val attachmentUrl: String? = null
)
data class OvertimeRequest(
    val id: Long = 0, val date: String? = null, val startTime: String? = null,
    val endTime: String? = null, val hours: Double? = null,
    val reason: String? = null, val status: String? = null,
    val createdAt: String? = null,
    val attachmentName: String? = null, val attachmentUrl: String? = null
)
data class Payroll(
    val period: String? = null, val basicSalary: Double? = null,
    val allowance: Double? = null, val overtimePay: Double? = null,
    val deduction: Double? = null, val total: Double? = null,
    val status: String? = null, val payDate: String? = null,
    val components: List<Pair<String, Double>> = emptyList()
)
data class MonthlyReport(
    val month: String? = null, val present: Long = 0, val late: Long = 0,
    val absent: Long = 0, val leave: Long = 0, val overtimeHours: Double = 0.0,
    val totalWorkHours: Double? = null,
    val rows: List<Pair<String, String>> = emptyList()
)
data class AppNotification(
    val id: Long = 0, val title: String = "", val body: String = "",
    val createdAt: String? = null, val read: Boolean = false,
    val type: String? = null,
    /** Target deep link dari server: jenis + id baris tujuan. */
    val targetType: String? = null, val targetId: Long? = null
)

/** Status pendaftaran wajah dari GET api/face/status. */
data class FaceStatus(
    val enrolled: Boolean, val enrolledAt: String? = null,
    val pinSet: Boolean = false, val pendingChange: Boolean = false
)
/** Hasil enroll: pendingApproval=true berarti ganti wajah menunggu admin. */
data class FaceEnrollResult(val pendingApproval: Boolean, val message: String?)
data class Holiday(
    val id: Long = 0, val date: String? = null,
    val name: String = "", val type: String? = null, val kind: String? = null,
    val description: String? = null,
    val letterName: String? = null, val letterUrl: String? = null
)
data class Colleague(
    val id: Long = 0, val name: String = "",
    val position: String? = null, val shiftName: String? = null,
    val division: String? = null
)
data class ShiftSwap(
    val id: Long = 0, val requesterId: Long? = null,
    val requesterName: String? = null, val targetId: Long? = null,
    val targetName: String? = null, val date: String? = null,
    val reason: String? = null, val status: String? = null,
    val createdAt: String? = null, val incoming: Boolean = false
)
/**
 * Satu tahap alur persetujuan bertingkat dari objek `workflow.tasks[]`
 * backend. [position] urutan tahap (1-based), [status] mis.
 * pending/approved/rejected/skipped/waiting. Nama/jabatan/nomor induk
 * penanggung tahap dipakai timeline; [onBehalfOfName] terisi bila
 * diputuskan penerima delegasi, [escalatedToName] bila dieskalasi.
 */
data class WorkflowTask(
    val position: Int = 0,
    val status: String? = null,
    val assigneeName: String? = null,
    val assigneePosition: String? = null,
    val assigneeEmployeeNumber: String? = null,
    val assigneeRoleLabel: String? = null,
    val dueAt: String? = null,
    val decidedByName: String? = null,
    val decidedAt: String? = null,
    val note: String? = null,
    val onBehalfOfName: String? = null,
    val escalatedToName: String? = null
) {
    /** Label status tahap Bahasa Indonesia. */
    val statusLabel: String get() = when (status?.lowercase()) {
        "approved", "disetujui", "approve", "accepted", "done",
        "completed", "selesai" -> "Disetujui"
        "rejected", "ditolak", "reject", "declined" -> "Ditolak"
        "pending", "menunggu", "waiting", "current", "active",
        "in_progress" -> "Menunggu keputusan"
        "skipped", "dilewati", "bypassed" -> "Dilewati"
        "escalated", "dieskalasi" -> "Dieskalasi"
        "delegated", "didelegasikan" -> "Didelegasikan"
        null, "" -> "Menunggu"
        else -> status.replace('_', ' ')
            .replaceFirstChar { it.uppercaseChar() }
    }

    /** Penanggung tahap: "Nama (Jabatan · Nomor induk)" seperlunya. */
    val assigneeLabel: String? get() {
        val detail = listOfNotNull(
            assigneePosition?.takeIf { it.isNotBlank() },
            assigneeRoleLabel?.takeIf { it.isNotBlank() }
                ?.takeIf { it != assigneePosition },
            assigneeEmployeeNumber?.takeIf { it.isNotBlank() })
            .joinToString(" · ")
        return when {
            !assigneeName.isNullOrBlank() && detail.isNotBlank() ->
                "$assigneeName ($detail)"
            !assigneeName.isNullOrBlank() -> assigneeName
            detail.isNotBlank() -> detail
            else -> null
        }
    }

    /**
     * Baris timeline ringkas satu tahap, mis.
     * "Tahap 1 · Disetujui — Sari (Supervisor) · diputuskan Budi
     * atas nama Sari · catatan".
     */
    fun timelineLine(): String {
        val head = if (position > 0) "Tahap $position · $statusLabel"
            else statusLabel
        val parts = mutableListOf(head)
        assigneeLabel?.let { parts += it }
        if (!decidedByName.isNullOrBlank() &&
            decidedByName != assigneeName) {
            parts += "diputuskan $decidedByName" +
                (onBehalfOfName?.takeIf { it.isNotBlank() }
                    ?.let { " atas nama $it" } ?: "")
        } else if (!onBehalfOfName.isNullOrBlank()) {
            parts += "atas nama $onBehalfOfName"
        }
        escalatedToName?.takeIf { it.isNotBlank() }
            ?.let { parts += "dieskalasi ke $it" }
        dueAt?.takeIf { it.isNotBlank() &&
            status?.lowercase() in setOf("pending", "menunggu",
                "waiting", "current", "active", "in_progress") }
            ?.let { parts += "batas $it" }
        note?.takeIf { it.isNotBlank() }?.let { parts += it }
        return parts.joinToString(" · ")
    }
}

/**
 * Alur persetujuan bertingkat satu pengajuan (objek `workflow`
 * backend): tahap berjalan, total tahap, label menunggu, apakah
 * pengguna saat ini boleh memutuskan tahap berjalan, dan timeline
 * semua tahap.
 */
data class WorkflowInfo(
    val status: String? = null,
    val mode: String? = null,
    val currentPosition: Int? = null,
    val totalSteps: Int? = null,
    val waitingLabel: String? = null,
    val canDecide: Boolean? = null,
    val tasks: List<WorkflowTask> = emptyList()
) {
    /**
     * Label tahap siap tampil, mis. "Tahap 1 dari 2 · Menunggu
     * Atasan (Supervisor)". Null bila server tidak memberi apa-apa.
     */
    val label: String? get() {
        val waiting = waitingLabel?.takeIf { it.isNotBlank() }
        val step = if (currentPosition != null && totalSteps != null &&
            totalSteps > 0)
            "Tahap $currentPosition dari $totalSteps" else null
        return listOfNotNull(step, waiting).joinToString(" · ")
            .ifBlank { null }
    }

    /** Timeline ringkas semua tahap, urut posisi. */
    fun timelineLines(): List<String> =
        tasks.sortedBy { it.position }.map { it.timelineLine() }
}

/**
 * Delegasi persetujuan saya (GET api/workflow/delegations): selama
 * [startsAt]..[endsAt] penerima delegasi ([delegateName]) boleh
 * memutuskan persetujuan atas nama pemberi ([delegatorName]).
 */
data class Delegation(
    val id: Long = 0,
    val delegatorId: Long? = null,
    val delegatorName: String? = null,
    val delegateId: Long? = null,
    val delegateName: String? = null,
    val startsAt: String? = null,
    val endsAt: String? = null,
    val reason: String? = null,
    val isActive: Boolean = false
)

/** Satu item antrean persetujuan atasan; kind: leave/overtime/shift-swap/face-change/attendance. */
data class ApprovalItem(
    val kind: String, val id: Long, val employeeName: String,
    val title: String, val subtitle: String, val status: String? = null,
    /** Label tahap alur, mis. "Tahap 1 dari 2 · Menunggu Atasan". */
    val workflowLabel: String? = null,
    val workflow: WorkflowInfo? = null
)
data class Recap(
    val month: String? = null, val workingDays: Long? = null,
    val present: Long = 0, val late: Long = 0, val leave: Long = 0,
    val absent: Long = 0, val overtimeHours: Double = 0.0,
    val overtimePay: Double? = null, val breakMinutes: Long? = null
)

/** Bukti pengajuan siap kirim: hanya URI + metadata, TANPA
 *  Base64 besar di memori/SavedState. Jalur v0.2.3: unggah
 *  multipart ke POST /api/uploads (berkas dibaca dari URI saat
 *  unggah) lalu kirim attachment_url hasil unggahan. URI dari
 *  OpenDocument diambil izin persistable-nya agar tetap bisa
 *  dibaca sesudah recreation/process death. */
data class Attachment(
    val name: String, val mime: String, val uri: String,
    val sizeBytes: Long = 0
)

/** Hasil unggah generik POST /api/uploads {url,name,mime,size}. */
data class UploadedFile(
    val url: String, val name: String? = null,
    val mime: String? = null, val sizeBytes: Long? = null
)

/**
 * Satu pilihan picker dari GET /api/hr/options. [id] untuk entitas
 * (karyawan/divisi/kantor/aset/tugas), [value] untuk enum
 * (kategori/status/prioritas/audiens). Label selalu manusiawi;
 * pengguna tidak pernah mengetik ID manual.
 */
data class HrOption(
    val id: Long? = null,
    val value: String = "",
    val label: String = "",
    val subtitle: String? = null
) {
    val key: String get() = id?.toString() ?: value
}

/** Opsi picker HR; kategori/status boleh per-resource (map) atau umum. */
data class HrOptions(
    val employees: List<HrOption> = emptyList(),
    val divisions: List<HrOption> = emptyList(),
    val offices: List<HrOption> = emptyList(),
    val assets: List<HrOption> = emptyList(),
    val tasks: List<HrOption> = emptyList(),
    val categories: Map<String, List<HrOption>> = emptyMap(),
    val statuses: Map<String, List<HrOption>> = emptyMap(),
    val priorities: List<HrOption> = emptyList(),
    val audiences: List<HrOption> = emptyList(),
    val paymentMethods: List<HrOption> = emptyList(),
    val documentVisibilities: List<HrOption> = emptyList(),
    val assetConditions: List<HrOption> = emptyList(),
    val surveyQuestionTypes: List<HrOption> = emptyList()
) {
    fun categoriesFor(resource: String): List<HrOption> =
        categories[resource] ?: categories[""] ?: emptyList()
    fun statusesFor(resource: String): List<HrOption> =
        statuses[resource] ?: statuses[""] ?: emptyList()
    val isEmpty: Boolean get() = employees.isEmpty() && divisions.isEmpty() &&
        offices.isEmpty() && assets.isEmpty() && tasks.isEmpty() &&
        categories.isEmpty() && statuses.isEmpty() &&
        priorities.isEmpty() && audiences.isEmpty()
}

/** Satu pertanyaan survei terstruktur dari server. [id] stabil
 *  bila server/klien pembuat menyediakannya; jawaban dikunci
 *  index/id, bukan teks (teks panjang/duplikat tetap aman).
 *  [required] default true untuk survei lama tanpa field itu. */
data class SurveyQuestion(
    val text: String = "",
    val type: String = "text",
    val options: List<String> = emptyList(),
    val id: String? = null,
    val required: Boolean = true
)


/**
 * Satu item daftar HR generik (WFH/tugas/progress/pengumuman/dokumen/
 * reimbursement/aset/survei/absen lembur) dari GET api/hr/{resource}.
 * Field ditoleransi alias-nya di JsonParse.hrItem; [fields] baris
 * label-nilai siap tampil di sheet detail, [approvalTrail] jejak
 * "Disetujui oleh Nama (Jabatan)" / "Ditolak oleh ..." bila ada.
 */
data class HrItem(
    val id: Long = 0,
    val title: String = "",
    val subtitle: String? = null,
    val status: String? = null,
    val employeeId: Long? = null,
    val employeeName: String? = null,
    val approverName: String? = null,
    val approverPosition: String? = null,
    val approvalTrail: String? = null,
    val createdAt: String? = null,
    val fileUrl: String? = null,
    val fileName: String? = null,
    /** Lampiran generik v0.2.3 (attachment_url/name/mime/size). */
    val attachmentUrl: String? = null,
    val attachmentName: String? = null,
    val attachmentMime: String? = null,
    val attachmentSize: Long? = null,
    val canApprove: Boolean = false,
    /** Aset: peminjam saat ini + id peminjaman aktif (untuk kembali).
     *  Pencocokan peminjaman HANYA lewat loanId/assetId stabil,
     *  tidak pernah heuristik judul+status. */
    val holderId: Long? = null,
    val holderName: String? = null,
    val loanId: Long? = null,
    /** Peminjaman: aset terkait + jadwal/kondisi serah terima. */
    val assetId: Long? = null,
    val borrowedAt: String? = null,
    val dueAt: String? = null,
    val returnedAt: String? = null,
    val conditionOut: String? = null,
    val conditionIn: String? = null,
    /** Bukti pembayaran reimbursement (terpisah dari bukti klaim). */
    val paymentProofUrl: String? = null,
    val paymentProofName: String? = null,
    val paymentProofSize: Long? = null,
    /** Bukti pengembalian aset (terpisah dari bukti serah terima). */
    val returnAttachmentUrl: String? = null,
    val returnAttachmentName: String? = null,
    val returnAttachmentSize: Long? = null,
    /** Survei: pertanyaan terstruktur + anonim. */
    val questions: List<SurveyQuestion> = emptyList(),
    val anonymous: Boolean = false,
    val fields: List<Pair<String, String>> = emptyList(),
    /** Label tahap alur persetujuan bertingkat bila ada. */
    val workflowLabel: String? = null,
    val workflow: WorkflowInfo? = null
)

/** Slip gaji terkunci dari GET api/payslips; nominal hanya tampil
 *  setelah unlock wajah+PIN (POST api/payslips/{id}/unlock). */
data class Payslip(
    val id: Long = 0,
    val period: String? = null,
    val employeeName: String? = null,
    val attachmentUrl: String? = null,
    val attachmentName: String? = null,
    val status: String? = null,
    val payDate: String? = null,
    val total: Double? = null,
    val locked: Boolean = true,
    val pdfUrl: String? = null,
    val components: List<Pair<String, Double>> = emptyList()
)

/** Data kepegawaian sendiri dari GET api/me/lifecycle. */
data class EmployeeLifecycle(
    val name: String? = null,
    val employeeNumber: String? = null,
    val position: String? = null,
    val division: String? = null,
    val nik: String? = null,
    val npwp: String? = null,
    val birthPlace: String? = null,
    val birthDate: String? = null,
    val gender: String? = null,
    val maritalStatus: String? = null,
    val religion: String? = null,
    val ptkpStatus: String? = null,
    val joinDate: String? = null,
    val employmentType: String? = null,
    val contractStart: String? = null,
    val contractEnd: String? = null,
    val probationEnd: String? = null,
    val resignDate: String? = null,
    val employmentStatus: String? = null,
    val bankName: String? = null,
    val bankAccount: String? = null,
    val bankHolder: String? = null,
    val bpjsKesehatanNo: String? = null,
    val bpjsKetenagakerjaanNo: String? = null,
    val bpjsKesehatanActive: Boolean? = null,
    val bpjsTkActive: Boolean? = null,
    val family: List<FamilyMember> = emptyList(),
    val education: List<EducationRecord> = emptyList(),
    val events: List<LifecycleEvent> = emptyList()
)

data class FamilyMember(
    val id: Long = 0,
    val name: String = "",
    val relationship: String? = null,
    val birthDate: String? = null,
    val gender: String? = null,
    val occupation: String? = null,
    val isDependent: Boolean = false
)

data class EducationRecord(
    val id: Long = 0,
    val level: String? = null,
    val institution: String = "",
    val major: String? = null,
    val graduationYear: Long? = null,
    val gpa: Double? = null
)

/** Satu kejadian riwayat kepegawaian (timeline lifecycle). */
data class LifecycleEvent(
    val id: Long = 0,
    val eventType: String? = null,
    val effectiveDate: String? = null,
    val fromValue: String? = null,
    val toValue: String? = null,
    val note: String? = null
)

/** Hasil unlock slip: slip terbuka + URL/token PDF bila server beri. */
data class PayslipUnlock(
    val payslip: Payslip?,
    val pdfUrl: String? = null,
    val unlockToken: String? = null
)

/** Token XMPP dari GET api/xmpp/token. */
data class XmppToken(
    val token: String,
    val jid: String,
    val websocketUrl: String,
    val domain: String
)

data class XmppContact(
    val id: Long = 0, val name: String = "",
    val position: String? = null, val jid: String = ""
)

data class XmppRoom(
    val id: Long = 0, val name: String = "", val jid: String = ""
)
