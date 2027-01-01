package app.nezha.absensi.mobile.data.model
import com.google.gson.JsonArray
import com.google.gson.JsonElement
import com.google.gson.JsonObject

/**
 * Parser toleran: backend boleh memakai alias kunci yang wajar
 * (check_in/checked_in_at, offices/data, dst) tanpa aplikasi pecah.
 * Kontrak utama tetap endpoint + field sesuai spesifikasi.
 */
object JsonParse {
    fun obj(el: JsonElement?): JsonObject? =
        if (el != null && el.isJsonObject) el.asJsonObject else null

    fun JsonObject?.str(vararg keys: String): String? {
        if (this == null) return null
        for (k in keys) {
            val v = get(k) ?: continue
            if (v.isJsonPrimitive && !v.asString.isNullOrBlank() &&
                v.asString != "null") return v.asString
            if (v.isJsonObject) v.asJsonObject.str("name")?.let { return it }
        }
        return null
    }
    fun JsonObject?.long(vararg keys: String): Long? {
        if (this == null) return null
        for (k in keys) {
            val v = get(k) ?: continue
            if (v.isJsonPrimitive) runCatching { return v.asLong }
        }
        return null
    }
    fun JsonObject?.double(vararg keys: String): Double? {
        if (this == null) return null
        for (k in keys) {
            val v = get(k) ?: continue
            if (v.isJsonPrimitive) runCatching { return v.asDouble }
        }
        return null
    }
    fun JsonObject?.bool(vararg keys: String): Boolean? {
        if (this == null) return null
        for (k in keys) {
            val v = get(k) ?: continue
            if (v.isJsonPrimitive) {
                runCatching { return v.asBoolean }
                if (v.asString == "1") return true
                if (v.asString == "0") return false
            }
        }
        return null
    }
    fun JsonObject?.child(vararg keys: String): JsonObject? {
        if (this == null) return null
        for (k in keys) obj(get(k))?.let { return it }
        return null
    }
    /** Ambil array dari root (array langsung) atau kunci pembungkus. */
    fun array(root: JsonElement?, vararg keys: String): List<JsonObject> {
        if (root == null) return emptyList()
        if (root.isJsonArray) return root.asJsonArray.objects()
        val o = obj(root) ?: return emptyList()
        for (k in keys) {
            val v = o.get(k) ?: continue
            if (v.isJsonArray) return v.asJsonArray.objects()
            if (v.isJsonObject) {
                // Pembungkus paginasi Laravel: data.data
                val inner = v.asJsonObject.get("data")
                if (inner != null && inner.isJsonArray) return inner.asJsonArray.objects()
                return listOf(v.asJsonObject)
            }
        }
        return emptyList()
    }
    private fun JsonArray.objects(): List<JsonObject> =
        mapNotNull { obj(it) }

    fun user(o: JsonObject?): User? {
        if (o == null) return null
        return User(
            id = o.long("id") ?: 0,
            name = o.str("name", "full_name") ?: "",
            email = o.str("email") ?: "",
            username = o.str("username") ?: "",
            role = o.str("role_canonical", "role"),
            position = o.str("position", "jabatan", "job_title"),
            officeName = o.child("office")?.str("name") ?: o.str("office_name", "office"),
            shiftName = o.child("shift")?.str("name") ?: o.str("shift_name", "shift"),
            supervisorId = o.long("supervisor_id", "atasan_id")
                ?: o.child("supervisor", "atasan")?.long("id"),
            supervisorName = o.str("supervisor_name", "atasan_name", "nama_atasan")
                ?: o.child("supervisor", "atasan")?.str("name"),
            subordinateCount = o.long(
                "subordinate_count", "subordinates_count", "bawahan_count") ?: 0,
            isSupervisor = o.bool("is_supervisor", "supervisor", "is_atasan") ?: false,
            employeeNumber = o.str("employee_number", "employee_no", "nip", "nik",
                "nomor_induk", "no_induk") ?: o.long("employee_number")?.toString(),
            avatarUrl = o.str("avatar_url", "avatar", "photo_url", "profile_photo_url"),
            phone = o.str("phone", "phone_number", "telepon", "no_hp", "whatsapp"),
            address = o.str("address", "alamat"),
            division = o.child("division", "divisi", "department")?.str("name")
                ?: o.str("division", "division_name", "divisi", "department")
        )
    }
    fun office(o: JsonObject?): Office? {
        if (o == null) return null
        return Office(
            id = o.long("id") ?: 0,
            name = o.str("name", "office_name") ?: "Kantor",
            address = o.str("address", "alamat"),
            lat = o.double("lat", "latitude"),
            lng = o.double("lng", "lon", "longitude"),
            radius = o.double("radius", "radius_meters", "geofence_radius")
        )
    }
    fun shift(o: JsonObject?): Shift? {
        if (o == null) return null
        return Shift(
            id = o.long("id") ?: 0,
            name = o.str("name", "shift_name") ?: "Shift",
            startTime = o.str("start_time", "check_in_time", "start", "jam_masuk"),
            endTime = o.str("end_time", "check_out_time", "end", "jam_pulang")
        )
    }
    fun today(o: JsonObject?): TodayAttendance? {
        if (o == null) return null
        return TodayAttendance(
            date = o.str("date", "tanggal"),
            checkIn = o.str("check_in", "checked_in_at", "check_in_at", "clock_in", "jam_masuk"),
            checkOut = o.str("check_out", "checked_out_at", "check_out_at", "clock_out", "jam_pulang"),
            status = o.str("status"),
            lateMinutes = o.long("late_minutes", "late", "menit_telat"),
            workMinutes = o.long("work_minutes", "duration_minutes", "total_minutes"),
            breakStart = o.str("break_start", "break_started_at", "break_in", "istirahat_mulai"),
            breakEnd = o.str("break_end", "break_ended_at", "break_out", "istirahat_selesai"),
            breakMinutes = o.long("break_minutes", "break_duration_minutes", "durasi_istirahat"),
            onBreak = o.bool("on_break", "is_on_break", "sedang_istirahat") ?: false,
            approvalStatus = o.str("approval_status", "validation_status"),
            outsideReason = o.str("outside_reason", "outside_hours_reason",
                "alasan_luar_jam")
        )
    }
    fun summary(o: JsonObject?): Summary {
        if (o == null) return Summary()
        return Summary(
            present = o.long("present", "hadir", "present_days", "total_present") ?: 0,
            late = o.long("late", "telat", "late_days", "total_late") ?: 0,
            absent = o.long("absent", "alpha", "absent_days", "total_absent") ?: 0,
            leave = o.long("leave", "izin", "leave_days", "total_leave") ?: 0,
            overtimeHours = o.double("overtime_hours", "lembur_jam", "total_overtime_hours") ?: 0.0
        )
    }
    fun dashboard(root: JsonElement?): Dashboard {
        val o = obj(root) ?: return Dashboard()
        val data = o.child("data") ?: o
        val todayObj = data.child("today", "attendance_today", "today_attendance", "attendance")
        return Dashboard(
            user = user(data.child("user", "me", "employee")),
            today = today(todayObj),
            shift = shift(data.child("shift") ?: data.child("user")?.child("shift")),
            office = office(data.child("office") ?: data.child("user")?.child("office")),
            summary = summary(data.child("summary", "stats", "monthly_summary", "rekap")),
            unreadNotifications = data.long(
                "unread_notifications", "unread_count", "notifications_unread") ?: 0,
            isHoliday = data.bool("is_holiday", "holiday", "libur") ?: false,
            holidayName = data.str("holiday_name", "nama_libur")
                ?: data.child("holiday")?.str("name"),
            pendingApprovals = data.long(
                "pending_approvals", "pending_approval_count", "approvals_pending") ?: 0
        )
    }
    fun attendance(o: JsonObject): AttendanceRecord = AttendanceRecord(
        id = o.long("id") ?: 0,
        date = o.str("date", "tanggal", "created_at"),
        checkIn = o.str("check_in", "checked_in_at", "check_in_at", "clock_in", "jam_masuk"),
        checkOut = o.str("check_out", "checked_out_at", "check_out_at", "clock_out", "jam_pulang"),
        status = o.str("status"),
        lateMinutes = o.long("late_minutes", "menit_telat"),
        workMinutes = o.long("work_minutes", "duration_minutes"),
        note = o.str("note", "catatan"),
        officeName = o.child("office")?.str("name") ?: o.str("office_name"),
        breakStart = o.str("break_start", "break_started_at", "break_in", "istirahat_mulai"),
        breakEnd = o.str("break_end", "break_ended_at", "break_out", "istirahat_selesai"),
        breakMinutes = o.long("break_minutes", "break_duration_minutes", "durasi_istirahat"),
        approvalStatus = o.str("approval_status", "validation_status"),
        outsideReason = o.str("outside_reason", "outside_hours_reason",
            "alasan_luar_jam")
    )
    /** {enrolled|registered|has_face: bool, enrolled_at} boleh terbungkus data/face. */
    fun faceStatus(root: JsonElement?): FaceStatus {
        val o = obj(root) ?: return FaceStatus(false)
        val data = o.child("data", "face") ?: o
        val enrolled = data.bool(
            "enrolled", "registered", "has_face", "face_enrolled",
            "is_enrolled", "terdaftar")
            ?: (data.str("enrolled_at", "face_enrolled_at", "registered_at") != null)
        return FaceStatus(enrolled,
            data.str("enrolled_at", "face_enrolled_at", "registered_at"),
            pinSet = data.bool("pin_set", "has_pin", "pin_terdaftar") ?: false,
            pendingChange = data.bool(
                "pending_change", "change_pending", "menunggu_persetujuan") ?: false)
    }
    /** Pesan penolakan bila server membalas 200 dengan success=false. */
    fun rejectionMessage(root: JsonElement?): String? {
        val o = obj(root) ?: return null
        val ok = o.bool("success", "ok") ?: return null
        if (ok) return null
        return o.str("message", "error")
            ?: "Permintaan ditolak server. Coba lagi."
    }
    fun leave(o: JsonObject): LeaveRequest = LeaveRequest(
        id = o.long("id") ?: 0,
        type = o.str("type", "leave_type", "jenis"),
        startDate = o.str("start_date", "from_date", "tanggal_mulai", "date"),
        endDate = o.str("end_date", "to_date", "tanggal_selesai"),
        reason = o.str("reason", "alasan", "note"),
        status = o.str("status"),
        createdAt = o.str("created_at"),
        attachmentName = o.str("attachment_name", "attachment"),
        attachmentUrl = o.str("attachment_url", "attachment_path")
    )
    fun overtime(o: JsonObject): OvertimeRequest = OvertimeRequest(
        id = o.long("id") ?: 0,
        date = o.str("date", "tanggal"),
        startTime = o.str("start_time", "jam_mulai", "from"),
        endTime = o.str("end_time", "jam_selesai", "to"),
        hours = o.double("hours", "total_hours", "duration_hours", "jam"),
        reason = o.str("reason", "alasan", "note"),
        status = o.str("status"),
        createdAt = o.str("created_at"),
        attachmentName = o.str("attachment_name", "attachment"),
        attachmentUrl = o.str("attachment_url", "attachment_path")
    )
    fun payroll(o: JsonObject?): Payroll? {
        if (o == null) return null
        val components = array(o, "components", "details", "items").mapNotNull { c ->
            val name = c.str("name", "label", "title") ?: return@mapNotNull null
            val raw = c.double("amount", "value", "nominal") ?: return@mapNotNull null
            val amount = if (c.str("type", "kind") == "deduction") -kotlin.math.abs(raw) else raw
            name to amount
        }
        return Payroll(
            period = o.str("period", "periode", "month", "bulan"),
            basicSalary = o.double("basic_salary", "gaji_pokok", "base_salary", "gross_amount"),
            allowance = o.double("allowance", "tunjangan", "total_allowance"),
            overtimePay = o.double("overtime_pay", "upah_lembur", "overtime"),
            deduction = o.double("deduction", "potongan", "total_deduction", "deduction_amount"),
            total = o.double("total", "take_home_pay", "net_salary", "gaji_bersih", "net_amount", "amount"),
            status = o.str("status"),
            payDate = o.str("pay_date", "paid_at", "tanggal_bayar"),
            components = components
        )
    }
    fun monthlyReport(root: JsonElement?): MonthlyReport {
        val o = obj(root)
        val data = o?.child("report", "data", "summary") ?: o
        val s = summary(data)
        val rows = array(root, "rows", "details", "breakdown").mapNotNull { r ->
            val label = r.str("label", "name", "title") ?: return@mapNotNull null
            val value = r.str("value", "total") ?: r.double("value", "total")?.toString()
                ?: return@mapNotNull null
            label to value
        }
        return MonthlyReport(
            month = data?.str("month", "periode", "period", "bulan"),
            present = s.present, late = s.late, absent = s.absent, leave = s.leave,
            overtimeHours = s.overtimeHours,
            totalWorkHours = data?.double("total_work_hours", "work_hours", "jam_kerja"),
            rows = rows
        )
    }
    fun notification(o: JsonObject): AppNotification = AppNotification(
        id = o.long("id") ?: 0,
        title = o.str("title", "judul") ?: "Notifikasi",
        body = o.str("body", "message", "isi", "description") ?: "",
        createdAt = o.str("created_at", "time"),
        read = o.bool("read", "is_read") ?: (o.str("read_at") != null),
        type = o.str("type", "kind", "category", "jenis")
    )

    fun holiday(o: JsonObject): Holiday = Holiday(
        id = o.long("id") ?: 0,
        date = o.str("date", "tanggal", "holiday_date"),
        name = o.str("name", "nama", "title") ?: "Hari libur",
        type = o.str("type", "jenis"),
        kind = o.str("kind"),
        description = o.str("description", "deskripsi", "note", "keterangan"),
        letterName = o.str("letter_name", "surat_name", "document_name"),
        letterUrl = o.str("letter_url", "surat_url", "document_url", "attachment_url")
    )
    fun colleague(o: JsonObject): Colleague = Colleague(
        id = o.long("id", "employee_id", "user_id") ?: 0,
        name = o.str("name", "full_name") ?: "",
        position = o.str("position", "jabatan", "job_title"),
        shiftName = o.child("shift")?.str("name") ?: o.str("shift_name", "shift"),
        division = o.child("division", "divisi", "department")?.str("name")
            ?: o.str("division", "division_name", "divisi", "department")
    )
    fun shiftSwap(o: JsonObject, myId: Long): ShiftSwap {
        val requesterId = o.long("requester_id", "employee_id", "user_id", "from_id")
        val targetId = o.long("target_user_id", "target_id", "colleague_id", "to_id", "swap_with_id")
        return ShiftSwap(
            id = o.long("id") ?: 0,
            requesterId = requesterId,
            requesterName = o.str("requester_name", "employee_name", "from_name")
                ?: o.child("requester", "employee", "from")?.str("name"),
            targetId = targetId,
            targetName = o.str("target_name", "colleague_name", "to_name")
                ?: o.child("target", "colleague", "to")?.str("name"),
            date = o.str("date", "swap_date", "tanggal"),
            reason = o.str("reason", "alasan", "note"),
            status = o.str("status"),
            createdAt = o.str("created_at"),
            incoming = o.bool("incoming", "is_incoming")
                ?: (myId != 0L && targetId == myId && requesterId != myId)
        )
    }
    // ---- workflow persetujuan bertingkat + delegasi ----
    /** Satu tahap `workflow.tasks[]`. */
    fun workflowTask(o: JsonObject): WorkflowTask = WorkflowTask(
        position = o.long("position", "step", "order", "urutan")?.toInt() ?: 0,
        status = o.str("status"),
        assigneeName = o.str("assignee_name", "approver_name")
            ?: o.child("assignee", "approver")?.str("name"),
        assigneePosition = o.str("assignee_position", "approver_position")
            ?: o.child("assignee", "approver")?.str("position", "jabatan"),
        assigneeEmployeeNumber = o.str("assignee_employee_number",
            "assignee_employee_no", "employee_number")
            ?: o.long("assignee_employee_number")?.toString(),
        assigneeRoleLabel = o.str("assignee_role_label", "role_label",
            "assignee_role"),
        dueAt = o.str("due_at", "deadline", "batas_waktu"),
        decidedByName = o.str("decided_by_name", "approved_by_name")
            ?: o.child("decided_by", "approved_by")?.str("name"),
        decidedAt = o.str("decided_at", "approved_at"),
        note = o.str("note", "decision_note", "catatan"),
        onBehalfOfName = o.str("on_behalf_of_name", "on_behalf_of"),
        escalatedToName = o.str("escalated_to_name", "escalated_to")
    )

    /** Objek `workflow` satu item; null bila tidak dikirim server. */
    fun workflow(o: JsonObject?): WorkflowInfo? {
        val w = o?.child("workflow") ?: return null
        return WorkflowInfo(
            status = w.str("status"),
            mode = w.str("mode"),
            currentPosition = w.long("current_position", "current_step")
                ?.toInt(),
            totalSteps = w.long("total_steps", "total", "steps_count")
                ?.toInt(),
            waitingLabel = w.str("waiting_label", "label"),
            canDecide = w.bool("can_decide", "can_approve"),
            tasks = array(w, "tasks", "steps", "tahap")
                .map { workflowTask(it) }
                .sortedBy { it.position }
        )
    }

    /**
     * Label tahap satu item: `workflow_label` server didahulukan;
     * bila kosong, rakit dari objek workflow ("Tahap 1 dari 2 ·
     * Menunggu ...").
     */
    fun workflowLabel(o: JsonObject, workflow: WorkflowInfo? = workflow(o)):
        String? = o.str("workflow_label") ?: workflow?.label

    /** Satu delegasi dari GET api/workflow/delegations. */
    fun delegation(o: JsonObject): Delegation = Delegation(
        id = o.long("id") ?: 0,
        delegatorId = o.long("delegator_id", "from_id", "owner_id"),
        delegatorName = o.str("delegator_name", "from_name")
            ?: o.child("delegator", "from")?.str("name"),
        delegateId = o.long("delegate_id", "to_id", "assignee_id"),
        delegateName = o.str("delegate_name", "to_name")
            ?: o.child("delegate", "to")?.str("name"),
        startsAt = o.str("starts_at", "start_date", "from_date"),
        endsAt = o.str("ends_at", "end_date", "to_date"),
        reason = o.str("reason", "alasan", "note"),
        isActive = o.bool("is_active", "active", "aktif") ?: false
    )

    /** {delegations:[...]} (boleh terbungkus data / array langsung). */
    fun delegations(root: JsonElement?): List<Delegation> {
        val o = obj(root)
        val data = o?.child("data") ?: o
        val items = if (root != null && root.isJsonArray)
            array(root) else array(data, "delegations", "items", "data")
        return items.map { delegation(it) }
            .sortedWith(compareByDescending<Delegation> { it.isActive }
                .thenBy { it.startsAt ?: "" })
    }

    /** Antrean persetujuan: {leave:[],overtime:[],shift_swaps:[],face_changes:[]}. */
    fun approvals(root: JsonElement?): List<ApprovalItem> {
        val o = obj(root) ?: return emptyList()
        val data = o.child("data", "approvals") ?: o
        val items = mutableListOf<ApprovalItem>()
        fun nameOf(item: JsonObject) = item.str("employee_name", "name", "requester_name")
            ?: item.child("employee", "user", "requester")?.str("name") ?: "Karyawan"
        array(data, "leave", "leaves", "leave_requests").forEach { item ->
            val range = listOfNotNull(item.str("start_date", "date"),
                item.str("end_date")).distinct()
                .joinToString(" – ") {
                    app.nezha.absensi.mobile.core.util.Format.dateShort(it) }
            items += ApprovalItem("leave", item.long("id") ?: 0, nameOf(item),
                "Izin / Cuti",
                listOf(range, item.str("reason", "alasan"),
                    item.str("attachment_name")?.let { "Bukti: $it" })
                    .filter { !it.isNullOrBlank() }.joinToString(" · "),
                item.str("status"),
                workflowLabel = workflowLabel(item),
                workflow = workflow(item))
        }
        array(data, "overtime", "overtimes", "overtime_requests").forEach { item ->
            items += ApprovalItem("overtime", item.long("id") ?: 0, nameOf(item),
                "Lembur",
                listOf(item.str("date", "tanggal")?.let {
                        app.nezha.absensi.mobile.core.util.Format.dateShort(it) },
                    listOfNotNull(item.str("start_time"), item.str("end_time"))
                        .joinToString("–") {
                            app.nezha.absensi.mobile.core.util.Format.timeOf(it) }
                        .ifBlank { null },
                    item.str("reason", "alasan"),
                    item.str("attachment_name")?.let { "Bukti: $it" })
                    .filter { !it.isNullOrBlank() }.joinToString(" · "),
                item.str("status"),
                workflowLabel = workflowLabel(item),
                workflow = workflow(item))
        }
        array(data, "shift_swaps", "shift-swaps", "swaps").forEach { item ->
            val target = item.str("target_name", "colleague_name")
            items += ApprovalItem("shift-swap", item.long("id") ?: 0, nameOf(item),
                "Tukar Shift",
                listOf(item.str("date", "swap_date", "tanggal")?.let {
                        app.nezha.absensi.mobile.core.util.Format.dateShort(it) },
                    target?.let { "dengan $it" }, item.str("reason", "alasan"))
                    .filter { !it.isNullOrBlank() }.joinToString(" · "),
                item.str("status"),
                workflowLabel = workflowLabel(item),
                workflow = workflow(item))
        }
        array(data, "attendance", "attendances", "attendance_validations",
            "outside_hours", "validations").forEach { item ->
            val times = listOfNotNull(
                item.str("date", "tanggal")?.let {
                    app.nezha.absensi.mobile.core.util.Format.dateShort(it) },
                item.str("check_in", "checked_in_at")?.let {
                    "masuk ${app.nezha.absensi.mobile.core.util.Format.timeOf(it)}" },
                item.str("check_out", "checked_out_at")?.let {
                    "pulang ${app.nezha.absensi.mobile.core.util.Format.timeOf(it)}" })
                .joinToString(" · ")
            items += ApprovalItem("attendance", item.long("id") ?: 0, nameOf(item),
                "Validasi Absen Luar Jam",
                listOf(times.ifBlank { null },
                    item.str("outside_reason", "outside_hours_reason", "reason",
                        "alasan")?.let { "Alasan: $it" })
                    .filter { !it.isNullOrBlank() }.joinToString(" · "),
                item.str("approval_status", "status") ?: "pending",
                workflowLabel = workflowLabel(item),
                workflow = workflow(item))
        }
        array(data, "face_changes", "face-changes", "face").forEach { item ->
            items += ApprovalItem("face-change", item.long("id") ?: 0, nameOf(item),
                "Ganti Wajah",
                item.str("created_at")?.let {
                    "Diajukan ${app.nezha.absensi.mobile.core.util.Format.dateTimeShort(it)}" }
                    ?: "Permintaan ganti wajah terdaftar",
                item.str("status"),
                workflowLabel = workflowLabel(item),
                workflow = workflow(item))
        }
        return items
    }
    /** Rekap otomatis: {recap:{working_days,present,late,leave,absent,
     *  overtime_hours,overtime_pay,break_minutes}} (boleh tanpa pembungkus). */
    fun recap(root: JsonElement?): Recap {
        val o = obj(root)
        val data = o?.child("recap", "data", "summary", "report") ?: o
        val s = summary(data)
        return Recap(
            month = data?.str("month", "periode", "period", "bulan"),
            workingDays = data?.long("working_days", "hari_kerja", "total_working_days"),
            present = s.present, late = s.late, leave = s.leave, absent = s.absent,
            overtimeHours = s.overtimeHours,
            overtimePay = data?.double("overtime_pay", "upah_lembur", "lembur_rupiah"),
            breakMinutes = data?.long("break_minutes", "total_break_minutes", "istirahat_menit")
        )
    }

    // ---- HR generik v0.2.0 (api/hr/{resource}) ----
    /**
     * Item HR toleran alias. [myId]/[canApproveRole] untuk menghitung
     * tombol Setujui/Tolak bila server tidak mengirim can_approve:
     * hanya item pending milik orang lain dan role supervisor ke atas.
     */
    fun hrItem(o: JsonObject, myId: Long = 0, canApproveRole: Boolean = false): HrItem {
        val fmt = app.nezha.absensi.mobile.core.util.Format
        val status = o.str("status", "approval_status")
        val employeeId = o.long("employee_id", "user_id", "requester_id", "owner_id")
            ?: o.child("employee", "user", "requester", "owner")?.long("id")
        val approver = o.child("approver", "approved_by_user", "decided_by_user")
        val approverName = o.str("approver_name", "approved_by_name", "decided_by_name", "reviewer_name")
            ?: approver?.str("name")
            ?: o.str("approved_by", "decided_by")?.takeIf { it.any { c -> c.isLetter() } }
        val approverPosition = o.str("approver_position", "approved_by_position",
            "approver_jabatan", "reviewer_position") ?: approver?.str("position", "jabatan", "job_title")
        val trail = o.str("decision_label", "approved_by_label", "paid_by_label")
            ?: approvalTrail(status, approverName, approverPosition,
                o.str("approved_at", "decided_at", "approval_at", "reviewed_at")
                    ?.let { fmt.dateTimeShort(it) })
        val attachmentUrl = o.str("attachment_url", "evidence_url")
        val attachmentName = o.str("attachment_name", "evidence_name")
        val attachmentMime = o.str("attachment_mime", "evidence_mime")
        val attachmentSize = o.long("attachment_size", "evidence_size", "size_bytes")
        val paymentProofUrl = o.str("payment_proof_url")
        val paymentProofName = o.str("payment_proof_name")
        val paymentProofSize = o.long("payment_proof_size")
        val returnAttachmentUrl = o.str("return_attachment_url")
        val returnAttachmentName = o.str("return_attachment_name")
        val returnAttachmentSize = o.long("return_attachment_size")
        val questions = surveyQuestions(o)
        val fields = mutableListOf<Pair<String, String>>()
        fun add(label: String, value: String?) {
            if (!value.isNullOrBlank() && value != "null" && value != "–")
                fields += label to value
        }
        fun addDate(label: String, vararg keys: String) =
            add(label, o.str(*keys)?.let { fmt.dateShort(it) })
        fun addDateTime(label: String, vararg keys: String) =
            add(label, o.str(*keys)?.let { fmt.dateTimeShort(it) })
        add("Karyawan", o.str("employee_name", "requester_name", "owner_name")
            ?: o.child("employee", "user", "requester", "owner")?.str("name"))
        add("Jabatan", o.str("employee_position", "position", "jabatan")
            ?: o.child("employee", "user")?.str("position", "jabatan"))
        addDate("Tanggal", "date", "tanggal", "work_date", "expense_date")
        val range = listOfNotNull(o.str("start_date", "from_date", "tanggal_mulai", "starts_at"),
            o.str("end_date", "to_date", "tanggal_selesai", "ends_at"))
            .distinct().joinToString(" – ") { fmt.dateShort(it) }.ifBlank { null }
        add("Rentang tanggal", range)
        val timeRange = listOfNotNull(o.str("start_time", "jam_mulai", "started_at"),
            o.str("end_time", "jam_selesai", "finished_at"))
            .joinToString("–") { fmt.timeOf(it) }.ifBlank { null }
        add("Jam", timeRange)
        add("Kategori", o.str("category_label")
            ?: o.str("category", "kategori")?.let { fmt.categoryLabel(it) })
        o.double("amount", "nominal", "total_amount")?.let {
            add("Nominal", fmt.rupiah(it))
        }
        o.double("progress_percent", "progress", "percent", "persen")?.let {
            add("Progress", "${it.toInt()}%")
        }
        add("Prioritas", o.str("priority", "prioritas")?.let { fmt.priorityLabel(it) })
        add("Audiens", o.str("audience_name")
            ?: o.str("audience_label")
            ?: o.str("audience", "audience_type", "audiens")
                ?.let { fmt.audienceLabel(it) })
        add("Divisi", o.child("division", "divisi", "department")?.str("name")
            ?: o.str("division_name", "divisi", "department")
            ?: o.str("division")?.takeIf { it.any { c -> c.isLetter() } })
        add("Kantor", o.child("office", "kantor")?.str("name")
            ?: o.str("office_name", "kantor"))
        add("Ditujukan ke", o.str("assignee_name", "assigned_to_name", "target_name")
            ?: o.child("assignee", "assigned_to")?.str("name"))
        add("Peminjam", o.str("borrower_name", "holder_name", "current_holder_name")
            ?: o.child("borrower", "holder", "current_holder")?.str("name"))
        add("Tugas terkait", o.str("task_title", "task_name")
            ?: o.child("task")?.str("title", "name"))
        addDateTime("Batas waktu", "deadline", "due_at", "due_date", "tenggat")
        addDateTime("Jadwal tampil", "publish_at", "scheduled_at",
            "published_at")
        addDate("Berlaku mulai", "valid_from", "effective_at",
            "effective_date", "berlaku_mulai")
        addDate("Kedaluwarsa", "expires_at", "expiry_date", "kedaluwarsa")
        addDate("Tanggal pinjam", "borrowed_at", "loan_date", "tanggal_pinjam")
        // due_at aset = batas kembali; pada tugas sudah tampil
        // sebagai Batas waktu di atas (nilai sama, satu baris).
        if (o.str("asset_name", "asset_code") != null ||
            o.long("asset_id") != null) {
            addDate("Batas kembali", "due_at", "return_date")
        }
        addDate("Tanggal kembali", "returned_at", "tanggal_kembali")
        addDate("Rencana lembur", "planned_date")
        val plannedRange = listOfNotNull(
            o.str("planned_start_time"), o.str("planned_end_time"))
            .joinToString("–") { fmt.timeOf(it) }.ifBlank { null }
        add("Jam rencana", plannedRange)
        addDate("Tanggal bayar", "pay_date", "paid_at")
        add("Lokasi", o.str("location", "lokasi", "place"))
        add("Catatan lokasi", o.str("location_note", "catatan_lokasi"))
        add("Kondisi saat pinjam", o.str("condition_out")
            ?.let { fmt.statusLabel(it) })
        add("Kondisi saat kembali", o.str("condition_in")
            ?.let { fmt.statusLabel(it) })
        if (o.str("condition_out", "condition_in") == null) {
            add("Kondisi", o.str("condition", "kondisi")
                ?.let { fmt.statusLabel(it) })
        }
        if (o.bool("overdue") == true) add("Keterlambatan",
            "Terlambat dikembalikan")
        add("Kode aset", o.str("asset_code", "code", "kode"))
        add("Nomor seri", o.str("serial_number"))
        add("Visibilitas", o.str("visibility_label")
            ?: o.str("visibility", "visibilitas")
                ?.let { fmt.visibilityLabel(it) })
        add("Metode pembayaran", o.str("payment_method_label")
            ?: o.str("payment_method", "metode_pembayaran",
                "payout_method")?.let { fmt.paymentMethodLabel(it) })
        o.bool("anonymous", "anonim")?.let {
            add("Anonim", if (it) "Ya, tanpa identitas" else "Tidak")
        }
        o.bool("pinned", "disematkan")?.let {
            if (it) add("Disematkan", "Ya")
        }
        if (questions.isNotEmpty())
            add("Pertanyaan", "${questions.size} pertanyaan")
        add("Lampiran", listOfNotNull(attachmentName,
            fmt.fileSize(attachmentSize).ifBlank { null })
            .joinToString(" · ").ifBlank { null }
            ?: if (attachmentUrl != null) "Ada lampiran" else null)
        add("Bukti pembayaran", listOfNotNull(paymentProofName,
            fmt.fileSize(paymentProofSize).ifBlank { null })
            .joinToString(" · ").ifBlank { null }
            ?: if (paymentProofUrl != null) "Ada bukti pembayaran"
            else null)
        add("Bukti pengembalian", listOfNotNull(returnAttachmentName,
            fmt.fileSize(returnAttachmentSize).ifBlank { null })
            .joinToString(" · ").ifBlank { null }
            ?: if (returnAttachmentUrl != null)
                "Ada bukti pengembalian" else null)
        add("Keterangan", o.str("description", "deskripsi", "reason", "alasan",
            "note", "notes", "catatan", "body", "isi", "content", "detail"))
        add("Catatan persetujuan", o.str("approval_note", "decision_note",
            "review_note", "reject_reason", "alasan_penolakan"))
        addDateTime("Diajukan", "created_at")
        val pending = status?.lowercase() in
            setOf("pending", "menunggu", "waiting", "pending_approval", "submitted")
        val workflow = workflow(o)
        val serverCanApprove = o.bool("can_approve", "can_decide", "approvable")
        return HrItem(
            id = o.long("id") ?: 0,
            title = o.str("title", "judul", "name", "nama", "subject") ?: "Tanpa judul",
            subtitle = o.str("subtitle", "summary", "ringkasan")
                ?: o.str("description", "deskripsi", "reason", "alasan", "body", "isi"),
            status = status,
            employeeId = employeeId,
            employeeName = o.str("employee_name", "requester_name", "owner_name")
                ?: o.child("employee", "user", "requester", "owner")?.str("name"),
            approverName = approverName,
            approverPosition = approverPosition,
            approvalTrail = trail,
            createdAt = o.str("created_at"),
            fileUrl = attachmentUrl
                ?: o.str("file_url", "document_url", "url", "link"),
            fileName = attachmentName
                ?: o.str("file_name", "document_name", "filename"),
            attachmentUrl = attachmentUrl,
            attachmentName = attachmentName,
            attachmentMime = attachmentMime,
            attachmentSize = attachmentSize,
            // can_decide workflow paling otoritatif: hanya penanggung
            // tahap berjalan (atau penerima delegasinya) yang boleh
            // memutuskan, tahap lain tidak menampilkan tombol.
            canApprove = workflow?.canDecide ?: serverCanApprove
                ?: (pending && canApproveRole && employeeId != null && employeeId != myId),
            holderId = o.long("borrower_id", "holder_id", "current_holder_id")
                ?: o.child("borrower", "holder", "current_holder")?.long("id"),
            holderName = o.str("borrower_name", "holder_name", "current_holder_name")
                ?: o.child("borrower", "holder", "current_holder")?.str("name"),
            loanId = o.long("loan_id", "active_loan_id", "asset_loan_id")
                ?: o.child("active_loan", "loan")?.long("id"),
            assetId = o.long("asset_id")
                ?: o.child("asset")?.long("id"),
            borrowedAt = o.str("borrowed_at"),
            dueAt = o.str("due_at", "return_date"),
            returnedAt = o.str("returned_at"),
            conditionOut = o.str("condition_out"),
            conditionIn = o.str("condition_in"),
            paymentProofUrl = paymentProofUrl,
            paymentProofName = paymentProofName,
            paymentProofSize = paymentProofSize,
            returnAttachmentUrl = returnAttachmentUrl,
            returnAttachmentName = returnAttachmentName,
            returnAttachmentSize = returnAttachmentSize,
            questions = questions,
            anonymous = o.bool("anonymous", "anonim") ?: false,
            fields = fields,
            workflowLabel = workflowLabel(o, workflow),
            workflow = workflow
        )
    }

    /** Pertanyaan survei: array objek {text/question,type,options/choices}
     *  atau string JSON; toleran bentuk lama. */
    fun surveyQuestions(o: JsonObject): List<SurveyQuestion> {
        val raw = o.get("questions") ?: o.get("pertanyaan") ?: return emptyList()
        val array = when {
            raw.isJsonArray -> raw.asJsonArray
            raw.isJsonPrimitive && raw.asString.isNotBlank() -> runCatching {
                com.google.gson.JsonParser.parseString(raw.asString)
                    .takeIf { it.isJsonArray }?.asJsonArray
            }.getOrNull() ?: return emptyList()
            else -> return emptyList()
        }
        return array.mapNotNull { el ->
            when {
                el.isJsonPrimitive -> el.asString.takeIf { it.isNotBlank() }
                    ?.let { SurveyQuestion(text = it) }
                el.isJsonObject -> {
                    val q = el.asJsonObject
                    val text = q.str("text", "question", "label", "pertanyaan")
                        ?: return@mapNotNull null
                    val options = listOf("options", "choices", "opsi")
                        .firstNotNullOfOrNull { key ->
                            q.get(key)?.takeIf { it.isJsonArray }?.asJsonArray
                                ?.mapNotNull { opt ->
                                    when {
                                        opt.isJsonPrimitive -> opt.asString
                                        opt.isJsonObject ->
                                            opt.asJsonObject.str("label", "text", "value")
                                        else -> null
                                    }?.takeIf { it.isNotBlank() }
                                }
                        } ?: emptyList()
                    SurveyQuestion(text = text,
                        type = q.str("type", "kind", "tipe") ?: "text",
                        options = options,
                        id = q.str("id", "question_id")
                            ?: q.long("id", "question_id")?.toString(),
                        required = q.bool("required", "wajib") ?: true)
                }
                else -> null
            }
        }
    }

    /** Jejak keputusan atasan: "Disetujui oleh Nama (Jabatan) · tanggal". */
    fun approvalTrail(status: String?, approverName: String?,
                      approverPosition: String?, decidedAt: String? = null): String? {
        if (approverName.isNullOrBlank()) return null
        val verb = when (status?.lowercase()) {
            "approved", "disetujui", "approve", "accepted" -> "Disetujui oleh"
            "rejected", "ditolak", "reject", "declined" -> "Ditolak oleh"
            else -> return null
        }
        val who = if (approverPosition.isNullOrBlank()) approverName
            else "$approverName ($approverPosition)"
        return if (decidedAt.isNullOrBlank()) "$verb $who"
            else "$verb $who · $decidedAt"
    }

    fun payslip(o: JsonObject?): Payslip? {
        if (o == null) return null
        val base = payroll(o)
        return Payslip(
            id = o.long("id") ?: 0,
            period = o.str("period", "periode", "month", "bulan"),
            employeeName = o.str("employee_name", "user_name")
                ?: o.child("employee", "user")?.str("name"),
            attachmentUrl = o.str("attachment_url"),
            attachmentName = o.str("attachment_name"),
            status = o.str("status"),
            payDate = o.str("pay_date", "paid_at", "tanggal_bayar"),
            total = base?.total,
            locked = o.bool("locked", "is_locked", "terkunci")
                ?: (base?.total == null),
            pdfUrl = o.str("pdf_url", "download_url", "file_url", "url"),
            components = base?.components ?: emptyList()
        )
    }


    /** Hasil POST /api/uploads: {url,name,mime,size} / terbungkus data/file. */
    fun uploadedFile(root: JsonElement?): UploadedFile? {
        val o = obj(root) ?: return null
        val data = o.child("data", "file", "upload", "attachment") ?: o
        val url = data.str("url", "attachment_url", "file_url", "path")
            ?: o.str("url", "attachment_url", "file_url") ?: return null
        return UploadedFile(
            url = url,
            name = data.str("name", "attachment_name", "file_name", "filename"),
            mime = data.str("mime", "attachment_mime", "content_type"),
            sizeBytes = data.long("size", "attachment_size", "size_bytes", "bytes")
        )
    }

    /**
     * GET /api/hr/options -> opsi picker. Toleran: root/data terbungkus,
     * item objek {id,value,label/name,title,subtitle,position,division,...}
     * atau string polos; categories/statuses boleh map per-resource.
     */
    fun hrOptions(root: JsonElement?): HrOptions {
        val o = obj(root) ?: return HrOptions()
        val data = o.child("data", "options") ?: o
        fun optionList(el: JsonElement?): List<HrOption> {
            if (el == null || !el.isJsonArray) return emptyList()
            return el.asJsonArray.mapNotNull { item ->
                when {
                    item.isJsonPrimitive -> item.asString
                        .takeIf { it.isNotBlank() && it != "null" }?.let { v ->
                            HrOption(value = v,
                                label = app.nezha.absensi.mobile.core.util.Format
                                    .categoryLabel(v))
                        }
                    item.isJsonObject -> {
                        val obj = item.asJsonObject
                        val id = obj.long("id", "employee_id", "user_id",
                            "division_id", "office_id", "asset_id", "task_id")
                        val value = obj.str("value", "key", "code", "slug")
                            ?: id?.toString() ?: ""
                        val label = obj.str("label", "name", "title", "text")
                            ?: return@mapNotNull null
                        val subtitle = obj.str("subtitle", "description", "detail")
                            ?: listOfNotNull(
                                obj.str("position", "jabatan", "job_title"),
                                obj.child("division", "divisi")?.str("name")
                                    ?: obj.str("division_name", "divisi"),
                                obj.child("office", "kantor")?.str("name")
                                    ?: obj.str("office_name"),
                                obj.str("asset_code", "code")
                                    ?.takeIf { it != value },
                                obj.str("status")?.let {
                                    app.nezha.absensi.mobile.core.util.Format
                                        .statusLabel(it) },
                                obj.str("deadline", "due_date")?.let {
                                    "Batas " + app.nezha.absensi.mobile.core.util
                                        .Format.dateShort(it) }
                            ).filter { it.isNotBlank() && it != "–" }
                                .distinct().joinToString(" · ")
                                .ifBlank { null }
                        HrOption(id = id, value = value, label = label,
                            subtitle = subtitle)
                    }
                    else -> null
                }
            }.distinctBy { it.key + "|" + it.label }
        }
        fun optionMap(el: JsonElement?): Map<String, List<HrOption>> = when {
            el == null -> emptyMap()
            el.isJsonArray -> mapOf("" to optionList(el))
            el.isJsonObject -> el.asJsonObject.entrySet()
                .associate { (key, value) -> key to optionList(value) }
                .filterValues { it.isNotEmpty() }
            else -> emptyMap()
        }
        return HrOptions(
            employees = optionList(data.get("employees")
                ?: data.get("karyawan") ?: data.get("users")),
            divisions = optionList(data.get("divisions") ?: data.get("divisi")),
            offices = optionList(data.get("offices") ?: data.get("kantor")),
            assets = optionList(data.get("assets") ?: data.get("aset")),
            tasks = optionList(data.get("tasks") ?: data.get("tugas")),
            categories = optionMap(data.get("categories") ?: data.get("kategori")),
            statuses = optionMap(data.get("statuses") ?: data.get("status")),
            priorities = optionList(data.get("priorities")
                ?: data.get("prioritas")),
            audiences = optionList(data.get("audiences") ?: data.get("audiens")),
            paymentMethods = optionList(data.get("payment_methods")
                ?: data.get("paymentMethods")),
            documentVisibilities = optionList(
                data.get("document_visibilities")
                    ?: data.get("visibilities")),
            assetConditions = optionList(data.get("asset_conditions")
                ?: data.get("conditions")),
            surveyQuestionTypes = optionList(
                data.get("survey_question_types")
                    ?: data.get("question_types"))
        )
    }

    // ---- lifecycle karyawan (api/me/lifecycle) ----
    /**
     * {employee:{...}, family[], education[], events[]} — boleh
     * terbungkus data, dan field employee boleh rata di root.
     */
    fun lifecycle(root: JsonElement?): EmployeeLifecycle {
        val o = obj(root) ?: return EmployeeLifecycle()
        val data = o.child("data") ?: o
        val e = data.child("employee", "user", "me") ?: data
        return EmployeeLifecycle(
            name = e.str("name", "full_name"),
            employeeNumber = e.str("employee_number", "employee_no",
                "nomor_induk") ?: e.long("employee_number")?.toString(),
            position = e.str("position", "jabatan", "job_title"),
            division = e.child("division", "divisi", "department")
                ?.str("name")
                ?: e.str("division", "division_name", "divisi", "department"),
            nik = e.str("nik") ?: e.long("nik")?.toString(),
            npwp = e.str("npwp") ?: e.long("npwp")?.toString(),
            birthPlace = e.str("birth_place", "tempat_lahir"),
            birthDate = e.str("birth_date", "date_of_birth", "tanggal_lahir"),
            gender = e.str("gender", "jenis_kelamin"),
            maritalStatus = e.str("marital_status", "status_perkawinan",
                "status_pernikahan"),
            religion = e.str("religion", "agama"),
            ptkpStatus = e.str("ptkp_status", "ptkp"),
            joinDate = e.str("join_date", "tanggal_masuk", "hire_date",
                "start_date"),
            employmentType = e.str("employment_type", "jenis_hubungan_kerja",
                "contract_type"),
            contractStart = e.str("contract_start", "kontrak_mulai"),
            contractEnd = e.str("contract_end", "kontrak_selesai",
                "contract_until"),
            probationEnd = e.str("probation_end", "masa_percobaan_selesai"),
            resignDate = e.str("resign_date", "tanggal_resign",
                "termination_date"),
            employmentStatus = e.str("employment_status",
                "status_kepegawaian", "employee_status"),
            bankName = e.str("bank_name", "nama_bank", "bank"),
            bankAccount = e.str("bank_account", "no_rekening",
                "account_number") ?: e.long("bank_account")?.toString(),
            bankHolder = e.str("bank_holder", "account_holder",
                "nama_pemilik_rekening", "atas_nama"),
            bpjsKesehatanNo = e.str("bpjs_kesehatan_no", "bpjs_kes_no",
                "no_bpjs_kesehatan")
                ?: e.long("bpjs_kesehatan_no")?.toString(),
            bpjsKetenagakerjaanNo = e.str("bpjs_ketenagakerjaan_no",
                "bpjs_tk_no", "no_bpjs_ketenagakerjaan")
                ?: e.long("bpjs_ketenagakerjaan_no")?.toString(),
            bpjsKesehatanActive = e.bool("bpjs_kesehatan_active",
                "bpjs_kes_active"),
            bpjsTkActive = e.bool("bpjs_tk_active",
                "bpjs_ketenagakerjaan_active"),
            family = array(data, "family", "families", "keluarga")
                .map { familyMember(it) },
            education = array(data, "education", "educations", "pendidikan")
                .map { educationRecord(it) },
            events = array(data, "events", "lifecycle_events", "riwayat",
                "history").map { lifecycleEvent(it) }
        )
    }

    fun familyMember(o: JsonObject): FamilyMember = FamilyMember(
        id = o.long("id") ?: 0,
        name = o.str("name", "full_name", "nama") ?: "",
        relationship = o.str("relationship", "relation", "hubungan",
            "family_relation"),
        birthDate = o.str("birth_date", "date_of_birth", "tanggal_lahir"),
        gender = o.str("gender", "jenis_kelamin"),
        occupation = o.str("occupation", "job", "pekerjaan"),
        isDependent = o.bool("is_dependent", "dependent", "tanggungan",
            "is_tax_dependent") ?: false
    )

    fun educationRecord(o: JsonObject): EducationRecord = EducationRecord(
        id = o.long("id") ?: 0,
        level = o.str("level", "education_level", "jenjang", "degree"),
        institution = o.str("institution", "school_name", "school",
            "university", "nama_sekolah", "institusi") ?: "",
        major = o.str("major", "field_of_study", "jurusan", "program_studi"),
        graduationYear = o.long("graduation_year", "year_graduated",
            "tahun_lulus", "end_year"),
        gpa = o.double("gpa", "ipk")
    )

    fun lifecycleEvent(o: JsonObject): LifecycleEvent = LifecycleEvent(
        id = o.long("id") ?: 0,
        eventType = o.str("event_type", "type", "jenis", "event"),
        effectiveDate = o.str("effective_date", "date", "tanggal",
            "tanggal_efektif", "created_at"),
        fromValue = o.str("from_value", "from", "nilai_awal", "old_value"),
        toValue = o.str("to_value", "to", "nilai_baru", "new_value"),
        note = o.str("note", "notes", "catatan", "description", "keterangan")
    )

    /** {token,jid,websocket_url,domain} boleh terbungkus data/xmpp. */
    fun xmppToken(root: JsonElement?): XmppToken? {
        val o = obj(root) ?: return null
        val data = o.child("data", "xmpp") ?: o
        val token = data.str("token", "access_token", "jwt") ?: return null
        val jid = data.str("jid", "user_jid", "username") ?: return null
        val ws = data.str("websocket_url", "websocket", "ws_url", "url") ?: return null
        val domain = data.str("domain", "host", "server")
            ?: jid.substringAfter("@", "").ifBlank { return null }
        return XmppToken(token, jid, ws, domain)
    }

    fun xmppContacts(root: JsonElement?): List<XmppContact> {
        val o = obj(root)
        val data = o?.child("data") ?: o
        return array(data, "contacts", "users", "employees", "data")
            .map {
                XmppContact(
                    id = it.long("id", "user_id", "employee_id") ?: 0,
                    name = it.str("name", "full_name") ?: "",
                    position = it.str("position", "jabatan", "job_title"),
                    jid = it.str("jid", "user_jid") ?: ""
                )
            }.filter { it.jid.isNotBlank() && it.name.isNotBlank() }
    }

    fun xmppRooms(root: JsonElement?): List<XmppRoom> {
        val o = obj(root)
        val data = o?.child("data") ?: o
        return array(data, "rooms", "groups", "muc_rooms")
            .map {
                XmppRoom(
                    id = it.long("id") ?: 0,
                    name = it.str("name", "title", "judul") ?: "",
                    jid = it.str("jid", "room_jid") ?: ""
                )
            }.filter { it.jid.isNotBlank() && it.name.isNotBlank() }
    }
}

