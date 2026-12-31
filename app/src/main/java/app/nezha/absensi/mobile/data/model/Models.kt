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
        role?.lowercase() in setOf("admin", "atasan", "supervisor", "hr", "manager", "superadmin")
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
    val type: String? = null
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
    val position: String? = null, val shiftName: String? = null
)
data class ShiftSwap(
    val id: Long = 0, val requesterId: Long? = null,
    val requesterName: String? = null, val targetId: Long? = null,
    val targetName: String? = null, val date: String? = null,
    val reason: String? = null, val status: String? = null,
    val createdAt: String? = null, val incoming: Boolean = false
)
/** Satu item antrean persetujuan atasan; kind: leave/overtime/shift-swap/face-change/attendance. */
data class ApprovalItem(
    val kind: String, val id: Long, val employeeName: String,
    val title: String, val subtitle: String, val status: String? = null
)
data class Recap(
    val month: String? = null, val workingDays: Long? = null,
    val present: Long = 0, val late: Long = 0, val leave: Long = 0,
    val absent: Long = 0, val overtimeHours: Double = 0.0,
    val overtimePay: Double? = null, val breakMinutes: Long? = null
)

/** Bukti pengajuan siap kirim (base64 di body JSON sesuai kontrak). */
data class Attachment(
    val name: String, val mime: String, val base64: String, val sizeBytes: Long = 0
)

