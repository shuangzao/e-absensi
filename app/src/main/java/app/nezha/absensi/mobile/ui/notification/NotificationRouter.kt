package app.nezha.absensi.mobile.ui.notification

import app.nezha.absensi.mobile.data.model.AppNotification
import app.nezha.absensi.mobile.ui.hr.HrFeature

/**
 * Tujuan klik notifikasi: konteks aslinya, bukan daftar umum.
 * Urutan: target_type server -> type -> kata kunci judul/isi
 * (notifikasi lama tanpa target tetap mendarat di konteks benar).
 */
object NotificationRouter {

    sealed interface Destination {
        data object History : Destination
        data class Request(val leave: Boolean) : Destination
        data class HrList(val feature: HrFeature, val targetId: Long?) : Destination
        data object Payslips : Destination
        data object Approvals : Destination
        data object ShiftSwaps : Destination
        data object ChatList : Destination
        data object Profile : Destination
        data object Notifications : Destination
    }

    private val hrByTarget = mapOf(
        "wfh" to HrFeature.WFH, "tasks" to HrFeature.TASKS,
        "task" to HrFeature.TASKS, "progress" to HrFeature.PROGRESS,
        "announcements" to HrFeature.ANNOUNCEMENTS,
        "announcement" to HrFeature.ANNOUNCEMENTS,
        "documents" to HrFeature.DOCUMENTS,
        "document" to HrFeature.DOCUMENTS,
        "reimbursements" to HrFeature.REIMBURSEMENTS,
        "reimbursement" to HrFeature.REIMBURSEMENTS,
        "assets" to HrFeature.ASSETS, "asset" to HrFeature.ASSETS,
        "surveys" to HrFeature.SURVEYS, "survey" to HrFeature.SURVEYS,
        "overtime-attendance" to HrFeature.OVERTIME_ATTENDANCE,
        "overtime_attendance" to HrFeature.OVERTIME_ATTENDANCE,
    )

    fun destination(item: AppNotification): Destination {
        val target = item.targetType?.lowercase()?.trim()
        hrByTarget[target]?.let {
            return Destination.HrList(it, item.targetId)
        }
        when (target) {
            "attendance" -> return Destination.History
            "leave", "leave_requests" -> return Destination.Request(true)
            "overtime", "overtimes" -> return Destination.Request(false)
            "payslip", "payslips" -> return Destination.Payslips
            "shift_swap", "shift-swaps" -> return Destination.ShiftSwaps
            "chat" -> return Destination.ChatList
            "approval" -> return Destination.Approvals
        }
        val type = item.type?.lowercase()?.trim()
        hrByTarget[type]?.let { return Destination.HrList(it, item.targetId) }
        when (type) {
            "attendance" -> return Destination.History
            "leave" -> return Destination.Request(true)
            "overtime" -> return Destination.Request(false)
            "shift_swap" -> return Destination.ShiftSwaps
            "payslip" -> return Destination.Payslips
            "chat" -> return Destination.ChatList
            "registration_approved" -> return Destination.Profile
            "face" -> return Destination.Profile
            "approval" -> return fromKeywords(item)
                ?: Destination.Approvals
        }
        return fromKeywords(item) ?: Destination.Notifications
    }

    /** Notifikasi lama: tebak konteks dari judul/isi secara spesifik. */
    private fun fromKeywords(item: AppNotification): Destination? {
        val text = "${item.title} ${item.body}".lowercase()
        fun has(vararg words: String) = words.any { it in text }
        return when {
            has("tukar shift") -> Destination.ShiftSwaps
            has("slip gaji", "gaji") -> Destination.Payslips
            has("reimbursement", "klaim") ->
                Destination.HrList(HrFeature.REIMBURSEMENTS, item.targetId)
            has("pengumuman") ->
                Destination.HrList(HrFeature.ANNOUNCEMENTS, item.targetId)
            has("tugas") -> Destination.HrList(HrFeature.TASKS, item.targetId)
            has("progress") ->
                Destination.HrList(HrFeature.PROGRESS, item.targetId)
            has("wfh", "kerja dari rumah") ->
                Destination.HrList(HrFeature.WFH, item.targetId)
            has("dokumen", "surat perusahaan") ->
                Destination.HrList(HrFeature.DOCUMENTS, item.targetId)
            has("aset", "pinjam") ->
                Destination.HrList(HrFeature.ASSETS, item.targetId)
            has("survei") -> Destination.HrList(HrFeature.SURVEYS, item.targetId)
            has("absen lembur", "sesi lembur") ->
                Destination.HrList(HrFeature.OVERTIME_ATTENDANCE, item.targetId)
            has("lembur") -> Destination.Request(false)
            has("izin", "cuti", "sakit") -> Destination.Request(true)
            has("absen", "kehadiran", "telat") -> Destination.History
            has("chat", "pesan baru") -> Destination.ChatList
            has("wajah") -> Destination.Profile
            has("persetujuan", "menunggu") -> Destination.Approvals
            else -> null
        }
    }
}
