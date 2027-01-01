package app.nezha.absensi.mobile.data
import android.content.Context
import app.nezha.absensi.mobile.core.device.DeviceId
import app.nezha.absensi.mobile.core.location.Fix
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.*
import app.nezha.absensi.mobile.data.remote.Api
import com.google.gson.JsonElement
import com.google.gson.JsonArray
import com.google.gson.JsonObject
import app.nezha.absensi.mobile.core.push.PushNotifications
import app.nezha.absensi.mobile.core.reminder.ReminderScheduler
import app.nezha.absensi.mobile.widget.AbsensiWidgetProvider
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.IOException
import java.util.UUID
import javax.inject.Inject
import javax.inject.Singleton
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.RequestBody.Companion.toRequestBody

@Singleton class Repository @Inject constructor(
    @ApplicationContext private val context: Context,
    private val api: Api,
    private val session: SessionStore,
    private val cache: CacheStore,
    val offlineQueue: OfflineQueue
) {
    /** ID perangkat stabil (anti nitip); dikirim di login, absen,
     *  istirahat, dan pendaftaran wajah. */
    val deviceId: String get() = DeviceId.get(context)

    // ---- auth ----
    suspend fun login(email: String, password: String): User {
        val body = JsonObject().apply {
            addProperty("email", email); addProperty("username", email)
            addProperty("password", password)
            addProperty("device_id", deviceId)
        }
        return saveAuth(api.login(body))
    }
    /** Daftar tidak langsung masuk: akun pending sampai admin
     *  perusahaan menerima. Token FCM ikut dikirim agar notifikasi
     *  diterima/ditolak sampai sebelum pengguna bisa login. */
    suspend fun register(name: String, email: String, password: String): String {
        val body = JsonObject().apply {
            addProperty("name", name); addProperty("email", email)
            addProperty("username", email.substringBefore("@"))
            addProperty("password", password)
            addProperty("device_id", deviceId)
            PushNotifications.savedToken(context)?.let {
                addProperty("push_token", it)
            }
        }
        val root = api.register(body)
        rejectIfFailed(root)
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        return JsonParse.run { data?.str("message") }
            ?: "Pendaftaran diterima dan menunggu persetujuan admin perusahaan."
    }
    suspend fun googleLogin(idToken: String): User {
        val body = JsonObject().apply {
            addProperty("id_token", idToken)
            addProperty("device_id", deviceId)
            PushNotifications.savedToken(context)?.let {
                addProperty("push_token", it)
            }
        }
        val root = api.google(body)
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        val status = JsonParse.run { data?.str("account_status", "status") }
        if (status == "pending") {
            error(JsonParse.run { data?.str("message") }
                ?: "Pendaftaran menunggu persetujuan admin perusahaan.")
        }
        return saveAuth(root)
    }
    private suspend fun saveAuth(root: JsonElement): User {
        val o = JsonParse.obj(root)
        val data = o?.let { JsonParse.run { it.child("data") } } ?: o
        val token = JsonParse.run { data?.str("token", "access_token") }
            ?: error("Token tidak diterima dari server")
        session.save(token)
        cache.clear()
        val user = JsonParse.user(
            JsonParse.run { data?.child("user", "me", "employee") }) ?: User()
        cache.setUserScope(user.id, user.normalizedRole)
        return user
    }
    suspend fun me(): User {
        val root = api.me()
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        val user = JsonParse.user(
            JsonParse.run { data?.child("user", "me", "employee") } ?: data)
            ?: error("Data pengguna kosong")
        cache.setUserScope(user.id, user.normalizedRole)
        cache.save("me", root)
        return user
    }
    fun cachedMe(): User? {
        val o = JsonParse.obj(cache.load("me")) ?: return null
        val data = JsonParse.run { o.child("data") } ?: o
        return JsonParse.user(
            JsonParse.run { data?.child("user", "me", "employee") } ?: data)
            ?.also { cache.setUserScope(it.id, it.normalizedRole) }
    }
    /** Daftarkan token FCM ke backend (idempoten, upsert per token). */
    suspend fun registerPushToken(token: String) {
        if (token.isBlank() || session.cachedToken.isNullOrBlank()) return
        runCatching {
            api.registerPushToken(JsonObject().apply {
                addProperty("token", token)
                addProperty("platform", "android")
                addProperty("device_id", deviceId)
            })
        }
    }
    suspend fun logout() {
        // Lepas token push dulu selagi sesi masih sah, agar HP ini
        // tidak menerima notifikasi akun berikutnya.
        app.nezha.absensi.mobile.core.push.PushNotifications.savedToken(context)
            ?.let { token ->
                runCatching {
                    api.unregisterPushToken(JsonObject().apply {
                        addProperty("token", token)
                    })
                }
            }
        session.clear(); cache.clear(); offlineQueue.clear()
    }

    /** PATCH api/me {name,phone,address}; balikan user terbaru (atau me()). */
    suspend fun updateProfile(name: String, phone: String, address: String): User {
        val root = api.updateMe(JsonObject().apply {
            addProperty("name", name)
            addProperty("phone", phone)
            addProperty("address", address)
        })
        rejectIfFailed(root)
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        val user = JsonParse.user(
            JsonParse.run { data?.child("user", "me", "employee") } ?: data)
        return if (user != null && (user.id != 0L || user.name.isNotBlank())) {
            // Cache me ikut segar supaya Profil/Home langsung berubah.
            runCatching { me() }.getOrDefault(user)
        } else me()
    }
    /** POST api/me/avatar {image_base64,mime}; balikan user dgn avatar_url. */
    suspend fun uploadAvatar(imageBase64: String, mime: String): User {
        val root = api.uploadAvatar(JsonObject().apply {
            addProperty("image_base64", imageBase64)
            addProperty("mime", mime)
        })
        rejectIfFailed(root)
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        val user = JsonParse.user(
            JsonParse.run { data?.child("user", "me", "employee") } ?: data)
        return if (user != null && !user.avatarUrl.isNullOrBlank()) {
            runCatching { me() }.getOrDefault(user)
        } else me()
    }

    // ---- dashboard / master ----
    suspend fun dashboard(): Dashboard {
        val root = api.dashboard(); cache.save("dashboard", root)
        return JsonParse.dashboard(root).also { dash ->
            // Jam shift + status hari ini untuk pengingat & widget.
            AppPrefs.updateFromDashboard(context, dash)
            ReminderScheduler.schedule(context)
            AbsensiWidgetProvider.refreshAll(context)
        }
    }
    fun cachedDashboard(): Dashboard? = cache.load("dashboard")?.let { JsonParse.dashboard(it) }
    suspend fun offices(): List<Office> {
        val root = api.offices(); cache.save("offices", root)
        return JsonParse.array(root, "offices", "data").mapNotNull { JsonParse.office(it) }
    }
    fun cachedOffices(): List<Office> =
        JsonParse.array(cache.load("offices"), "offices", "data")
            .mapNotNull { JsonParse.office(it) }
    suspend fun shifts(): List<Shift> {
        val root = api.shifts(); cache.save("shifts", root)
        return JsonParse.array(root, "shifts", "data").mapNotNull { JsonParse.shift(it) }
    }

    // ---- absensi ----
    /** Body persis spesifikasi: lat, lng, accuracy, is_mock, timestamp,
     *  selfie_base64, note. Flag mock + akurasi untuk anti fake GPS. */
    suspend fun checkIn(fix: Fix, selfieBase64: String?, note: String?,
                        faceTemplate: JsonArray? = null,
                        outsideReason: String? = null): JsonElement =
        submitOrQueue("check_in",
            attendanceBody(fix, selfieBase64, note, faceTemplate, outsideReason)) {
            api.checkIn(it)
        }
    suspend fun checkOut(fix: Fix, selfieBase64: String?, note: String?,
                         faceTemplate: JsonArray? = null,
                         outsideReason: String? = null): JsonElement =
        submitOrQueue("check_out",
            attendanceBody(fix, selfieBase64, note, faceTemplate, outsideReason)) {
            api.checkOut(it)
        }
    /**
     * Kirim event absen; bila jaringan gagal (IOException) simpan ke
     * antrean offline dan lempar OfflineQueuedException. Penolakan
     * server (HTTP/success=false) TIDAK diantrekan.
     */
    private suspend fun submitOrQueue(
        type: String, body: JsonObject,
        send: suspend (JsonObject) -> JsonElement
    ): JsonElement {
        val eventId = UUID.randomUUID().toString()
        val recordedAt = Format.isoNow()
        body.addProperty("client_event_id", eventId)
        body.addProperty("recorded_at", recordedAt)
        return try {
            send(body).also { rejectIfFailed(it) }
        } catch (e: IOException) {
            val event = JsonObject().apply {
                addProperty("client_event_id", eventId)
                addProperty("type", type)
                addProperty("recorded_at", recordedAt)
                addProperty("state", OfflineQueue.STATE_PENDING)
                add("payload", body)
            }
            offlineQueue.add(event)
            throw OfflineQueuedException(
                "Tidak ada koneksi. ${OfflineQueue.typeLabel(type)} tersimpan " +
                    "di HP dan akan dikirim otomatis saat koneksi kembali.")
        }
    }
    /**
     * Sinkronkan antrean offline ke api/attendance/sync. Event yang
     * diterima/duplikat dihapus; yang ditolak ditandai + alasannya
     * disimpan untuk ditampilkan. Gagal jaringan: antrean utuh.
     */
    suspend fun syncOfflineQueue(): SyncSummary {
        val pending = offlineQueue.pending()
        if (pending.isEmpty()) return SyncSummary()
        val events = JsonArray()
        pending.forEach { event ->
            val payload = event.getAsJsonObject("payload") ?: JsonObject()
            val merged = JsonObject()
            payload.entrySet().forEach { (k, v) -> merged.add(k, v) }
            merged.addProperty("client_event_id", OfflineQueue.idOf(event))
            merged.addProperty("type",
                event.get("type")?.takeIf { it.isJsonPrimitive }?.asString)
            merged.addProperty("recorded_at",
                event.get("recorded_at")?.takeIf { it.isJsonPrimitive }?.asString)
            events.add(merged)
        }
        val root = api.syncAttendance(JsonObject().apply { add("events", events) })
        var accepted = 0; var duplicates = 0
        val rejected = mutableListOf<String>()
        val removeIds = mutableSetOf<String>()
        val results = JsonParse.array(root, "results", "data")
        if (results.isEmpty()) {
            // Server menerima tanpa rincian per event: anggap semua terkirim
            // hanya bila tidak ada penolakan success=false.
            rejectIfFailed(root)
            offlineQueue.remove(pending.map { OfflineQueue.idOf(it) }.toSet())
            return SyncSummary(accepted = pending.size)
        }
        results.forEach { result ->
            val id = JsonParse.run { result.str("client_event_id", "id") } ?: return@forEach
            val status = JsonParse.run { result.str("status") }?.lowercase() ?: ""
            val message = JsonParse.run { result.str("message", "error") }
            when {
                status in setOf("duplicate", "duplikat", "already_exists", "exists") -> {
                    duplicates++; removeIds += id
                }
                status in setOf("accepted", "ok", "success", "diterima", "created",
                    "synced", "approved") -> {
                    accepted++; removeIds += id
                }
                else -> {
                    offlineQueue.markRejected(id, message)
                    rejected += message ?: "Event ditolak server"
                }
            }
        }
        offlineQueue.remove(removeIds)
        return SyncSummary(accepted, duplicates, rejected)
    }
    private fun attendanceBody(fix: Fix, selfieBase64: String?, note: String?,
                               faceTemplate: JsonArray?,
                               outsideReason: String? = null) =
        JsonObject().apply {
            addProperty("lat", fix.lat)
            addProperty("lng", fix.lng)
            addProperty("accuracy", fix.accuracy)
            addProperty("is_mock", fix.isMock)
            // Timestamp fix GPS asli (bukan waktu kirim) agar server
            // bisa menolak lokasi basi/replay.
            addProperty("location_timestamp_ms", fix.timeMs)
            addProperty("location_provider", fix.provider ?: "unknown")
            addProperty("liveness", "blink")
            addProperty("face_locked", true)
            addProperty("timestamp", Format.isoNow())
            addProperty("device_id", deviceId)
            if (!selfieBase64.isNullOrBlank()) addProperty("selfie_base64", selfieBase64)
            // Template wajah untuk verifikasi server (anti nitip):
            // wajah tidak cocok = server menolak dengan pesan jelas.
            if (faceTemplate != null) {
                add("face_template", faceTemplate)
                add("template", faceTemplate)
            }
            if (!note.isNullOrBlank()) addProperty("note", note)
            if (!outsideReason.isNullOrBlank()) {
                addProperty("outside_reason", outsideReason)
                addProperty("outside_hours_reason", outsideReason)
            }
        }
    /** Server membalas 200 tetapi success=false -> anggap gagal. */
    private fun rejectIfFailed(root: JsonElement) {
        JsonParse.rejectionMessage(root)?.let { error(it) }
    }

    // ---- jam istirahat ----
    suspend fun breakStart(): JsonElement =
        submitOrQueue("break_start", breakBody()) { api.breakStart(it) }
    suspend fun breakEnd(): JsonElement =
        submitOrQueue("break_end", breakBody()) { api.breakEnd(it) }
    private fun breakBody() = JsonObject().apply {
        addProperty("timestamp", Format.isoNow())
        addProperty("device_id", deviceId)
    }

    // ---- wajah ----
    suspend fun faceStatus(): FaceStatus = JsonParse.faceStatus(api.faceStatus())
    /**
     * Daftarkan/ganti template wajah. Enroll pertama membawa PIN baru
     * 6 digit; ganti wajah wajib PIN yang sama dan hasilnya bisa
     * {pending_approval:true} (menunggu admin, wajah lama tetap aktif).
     */
    suspend fun faceEnroll(template: JsonArray, detail: JsonObject?,
                           selfieBase64: String?,
                           pin: String? = null,
                           formal: Boolean = true): FaceEnrollResult {
        val body = JsonObject().apply {
            add("template", template)
            add("face_template", template)
            // Foto pendaftaran formal (lurus, mata terbuka, senyum
            // wajar, mulut tertutup) divalidasi klien; flag ini agar
            // server tahu standar yang dipakai dan bisa menolak ulang.
            addProperty("formal", formal)
            addProperty("formal_face", formal)
            if (detail != null) add("detail", detail)
            if (!selfieBase64.isNullOrBlank())
                addProperty("selfie_base64", selfieBase64)
            if (!pin.isNullOrBlank()) addProperty("pin", pin)
            addProperty("device_id", deviceId)
            addProperty("liveness", "blink")
            addProperty("face_locked", true)
            addProperty("timestamp", Format.isoNow())
        }
        val root = api.faceEnroll(body)
        rejectIfFailed(root)
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        val pending = JsonParse.run {
            data?.bool("pending_approval", "pending", "menunggu_persetujuan")
        } ?: false
        val message = JsonParse.run { data?.str("message") }
        return FaceEnrollResult(pending, message)
    }
    suspend fun history(): List<AttendanceRecord> {
        val root = api.history(); cache.save("history", root)
        return parseHistory(root)
    }
    fun cachedHistory(): List<AttendanceRecord> =
        cache.load("history")?.let { parseHistory(it) } ?: emptyList()
    private fun parseHistory(root: JsonElement) =
        JsonParse.array(root, "history", "attendances", "attendance", "data", "records")
            .map { JsonParse.attendance(it) }

    // ---- pengajuan ----
    suspend fun leaves(): List<LeaveRequest> {
        val root = api.leaves(); cache.save("leave", root)
        return parseLeaves(root)
    }
    fun cachedLeaves(): List<LeaveRequest> =
        cache.load("leave")?.let { parseLeaves(it) } ?: emptyList()
    private fun parseLeaves(root: JsonElement) =
        JsonParse.array(root, "leaves", "leave", "leave_requests", "data")
            .map { JsonParse.leave(it) }
    suspend fun createLeave(type: String, startDate: String, endDate: String,
                            reason: String, attachment: Attachment? = null) {
        val body = JsonObject().apply {
            addProperty("type", type); addProperty("start_date", startDate)
            addProperty("end_date", endDate); addProperty("reason", reason)
        }
        attachToBody(body, attachment, purpose = "leave")
        rejectIfFailed(api.createLeave(body))
    }
    suspend fun overtimes(): List<OvertimeRequest> {
        val root = api.overtimes(); cache.save("overtime", root)
        return parseOvertimes(root)
    }
    fun cachedOvertimes(): List<OvertimeRequest> =
        cache.load("overtime")?.let { parseOvertimes(it) } ?: emptyList()
    private fun parseOvertimes(root: JsonElement) =
        JsonParse.array(root, "overtimes", "overtime", "overtime_requests", "data")
            .map { JsonParse.overtime(it) }
    suspend fun createOvertime(date: String, start: String, end: String,
                               reason: String, attachment: Attachment? = null) {
        val body = JsonObject().apply {
            addProperty("date", date); addProperty("start_time", start)
            addProperty("end_time", end); addProperty("reason", reason)
        }
        attachToBody(body, attachment, purpose = "overtime")
        rejectIfFailed(api.createOvertime(body))
    }

    // ---- payroll / laporan / notifikasi ----
    /**
     * Metadata payroll untuk Laporan: nominal gaji TIDAK dikembalikan
     * ke UI dan TIDAK masuk cache. Angka hanya tampil di Slip Gaji
     * sesudah unlock wajah+PIN (audit v0.2.0 kritis #6).
     */
    suspend fun payroll(): Payroll? {
        val root = api.payroll()
        val locked = stripPayAmounts(root)
        cache.save("payroll", locked)
        return parsePayroll(locked)?.lockedCopy()
    }
    fun cachedPayroll(): Payroll? =
        cache.load("payroll")?.let { parsePayroll(stripPayAmounts(it))?.lockedCopy() }

    private fun Payroll.lockedCopy() = copy(
        basicSalary = null, allowance = null, overtimePay = null,
        deduction = null, total = null, components = emptyList())

    /** Hapus rekursif semua field nominal gaji dari JSON sebelum
     *  cache/tampil. Berlaku juga untuk cache lama bila terbaca. */
    private fun stripPayAmounts(element: JsonElement): JsonElement {
        val copy = element.deepCopy()
        fun walk(node: JsonElement) {
            when {
                node.isJsonObject -> {
                    val obj = node.asJsonObject
                    PAY_AMOUNT_KEYS.forEach { obj.remove(it) }
                    obj.entrySet().forEach { walk(it.value) }
                }
                node.isJsonArray -> node.asJsonArray.forEach { walk(it) }
            }
        }
        walk(copy)
        return copy
    }
    private fun parsePayroll(root: JsonElement): Payroll? {
        val list = JsonParse.array(root, "payrolls", "payroll", "data")
        if (list.isNotEmpty()) return JsonParse.payroll(list.first())
        val o = JsonParse.obj(root)
        return JsonParse.payroll(JsonParse.run { o?.child("payroll", "data") } ?: o)
    }
    suspend fun monthlyReport(month: String? = null): MonthlyReport {
        val root = api.monthlyReport(month); cache.save("report", root)
        return JsonParse.monthlyReport(root)
    }
    fun cachedReport(): MonthlyReport? =
        cache.load("report")?.let { JsonParse.monthlyReport(it) }
    suspend fun notifications(): List<AppNotification> {
        val root = api.notifications(); cache.save("notifications", root)
        return parseNotifications(root)
    }
    fun cachedNotifications(): List<AppNotification> =
        cache.load("notifications")?.let { parseNotifications(it) } ?: emptyList()
    private fun parseNotifications(root: JsonElement) =
        JsonParse.array(root, "notifications", "data").map { JsonParse.notification(it) }
    suspend fun markNotificationsRead() { api.markNotificationsRead() }
    suspend fun markNotificationRead(id: Long) {
        if (id <= 0) return
        api.markNotificationsRead(com.google.gson.JsonObject().apply {
            addProperty("id", id)
        })
    }

    // ---- kalender libur ----
    suspend fun holidays(month: String): List<Holiday> {
        val root = api.holidays(month); cache.save("holidays_$month", root)
        return parseHolidays(root)
    }
    fun cachedHolidays(month: String): List<Holiday> =
        cache.load("holidays_$month")?.let { parseHolidays(it) } ?: emptyList()
    private fun parseHolidays(root: JsonElement) =
        JsonParse.array(root, "holidays", "data", "libur")
            .map { JsonParse.holiday(it) }
            .sortedBy { it.date ?: "" }

    // ---- tukar shift ----
    suspend fun colleagues(): List<Colleague> {
        val root = api.colleagues(); cache.save("colleagues", root)
        return parseColleagues(root)
    }
    fun cachedColleagues(): List<Colleague> =
        cache.load("colleagues")?.let { parseColleagues(it) } ?: emptyList()
    private fun parseColleagues(root: JsonElement) =
        JsonParse.array(root, "colleagues", "employees", "data", "rekan")
            .map { JsonParse.colleague(it) }
            .filter { it.id != 0L && it.name.isNotBlank() }
    suspend fun shiftSwaps(): List<ShiftSwap> {
        val root = api.shiftSwaps(); cache.save("shift_swaps", root)
        return parseShiftSwaps(root)
    }
    fun cachedShiftSwaps(): List<ShiftSwap> =
        cache.load("shift_swaps")?.let { parseShiftSwaps(it) } ?: emptyList()
    private fun parseShiftSwaps(root: JsonElement): List<ShiftSwap> {
        val myId = cachedMe()?.id ?: 0
        // Bentuk {incoming:[],outgoing:[]} juga diterima.
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        val incoming = JsonParse.array(data, "incoming", "masuk")
            .map { JsonParse.shiftSwap(it, myId).copy(incoming = true) }
        val outgoing = JsonParse.array(data, "outgoing", "keluar", "mine", "saya")
            .map { JsonParse.shiftSwap(it, myId).copy(incoming = false) }
        if (incoming.isNotEmpty() || outgoing.isNotEmpty()) return incoming + outgoing
        return JsonParse.array(root, "shift_swaps", "swaps", "data")
            .map { JsonParse.shiftSwap(it, myId) }
    }
    suspend fun createShiftSwap(colleagueId: Long, date: String, reason: String,
                                attachment: Attachment? = null) {
        val body = JsonObject().apply {
            addProperty("target_id", colleagueId)
            addProperty("colleague_id", colleagueId)
            addProperty("date", date)
            addProperty("swap_date", date)
            addProperty("reason", reason)
        }
        // Lampiran pendukung tukar shift lewat unggah generik;
        // tanpa endpoint upload, error jujur (bukan diam-diam hilang).
        attachToBody(body, attachment, purpose = "shift-swap")
        rejectIfFailed(api.createShiftSwap(body))
    }
    suspend fun respondShiftSwap(id: Long, accept: Boolean) {
        val root = if (accept) api.acceptShiftSwap(id) else api.rejectShiftSwap(id)
        rejectIfFailed(root)
    }

    // ---- persetujuan atasan ----
    suspend fun approvals(): List<ApprovalItem> {
        val root = api.approvals(); cache.save("approvals", root)
        return JsonParse.approvals(root)
    }
    fun cachedApprovals(): List<ApprovalItem> =
        cache.load("approvals")?.let { JsonParse.approvals(it) } ?: emptyList()
    suspend fun approvalAction(kind: String, id: Long, approve: Boolean,
                               note: String?) {
        val body = JsonObject().apply {
            if (!note.isNullOrBlank()) addProperty("note", note)
        }
        rejectIfFailed(api.approvalAction(
            kind, id, if (approve) "approve" else "reject", body))
    }

    // ---- delegasi persetujuan (workflow bertingkat) ----
    /** Delegasi saya dari server (tidak di-cache: status aktif
     *  bergantung tanggal server, harus selalu segar). */
    suspend fun delegations(): List<Delegation> {
        val root = api.delegations()
        rejectIfFailed(root)
        return JsonParse.delegations(root)
    }
    suspend fun createDelegation(delegateId: Long, startsAt: String,
                                 endsAt: String, reason: String) {
        val body = JsonObject().apply {
            addProperty("delegate_id", delegateId)
            addProperty("starts_at", startsAt)
            addProperty("ends_at", endsAt)
            addProperty("reason", reason)
        }
        rejectIfFailed(api.createDelegation(body))
    }
    suspend fun deleteDelegation(id: Long) {
        rejectIfFailed(api.deleteDelegation(id))
    }

    // ---- rekap otomatis ----
    /** GET api/reports/recap; bila endpoint belum ada, fallback monthly. */
    suspend fun recap(month: String): Recap {
        return try {
            val root = api.recap(month); cache.save("recap_$month", root)
            JsonParse.recap(root)
        } catch (e: retrofit2.HttpException) {
            if (e.code() == 404 || e.code() == 405) {
                val report = monthlyReport(month)
                Recap(month = report.month ?: month, present = report.present,
                    late = report.late, leave = report.leave,
                    absent = report.absent, overtimeHours = report.overtimeHours)
            } else throw e
        }
    }
    fun cachedRecap(month: String): Recap? =
        cache.load("recap_$month")?.let { JsonParse.recap(it) }

    // ---- HR generik v0.2.0 ----
    /**
     * GET api/hr/{resource} dengan pagination nyata: halaman diambil
     * sampai meta.total_pages habis (item 51+ tidak hilang lagi).
     * Parsing + gabung halaman di background thread. Cache per
     * resource (terenkripsi, TTL pendek); nominal slip dipotong.
     */
    suspend fun hrItems(resource: String): List<HrItem> {
        val pages = mutableListOf<JsonElement>()
        var page = 1
        var totalPages = 1
        while (page <= totalPages && page <= MAX_HR_PAGES) {
            val root = api.hrList(resource, page = page, perPage = HR_PER_PAGE)
            rejectIfFailed(root)
            pages += root
            totalPages = JsonParse.run {
                JsonParse.obj(root)?.child("meta")?.long("total_pages")
            }?.toInt() ?: 1
            page++
        }
        return kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) {
            val merged = JsonObject()
            val items = JsonArray()
            pages.forEach { root ->
                JsonParse.array(root, "items", "data", "records", "list")
                    .forEach { items.add(it) }
            }
            merged.add("items", items)
            val cacheable = if (resource == "payslips")
                stripPayAmounts(merged) else merged
            cache.save("hr_$resource", cacheable)
            parseHrItems(merged)
        }
    }
    fun cachedHrItems(resource: String): List<HrItem> =
        cache.load("hr_$resource")?.let { parseHrItems(it) } ?: emptyList()
    private fun parseHrItems(root: JsonElement): List<HrItem> {
        val me = cachedMe()
        return JsonParse.array(root, "items", "data", "records", "list")
            .map { JsonParse.hrItem(it, me?.id ?: 0, me?.isSupervisorUp == true) }
    }
    suspend fun createHr(resource: String, body: JsonObject) {
        rejectIfFailed(api.hrCreate(resource, body))
    }

    /** Opsi picker HR (GET /api/hr/options), cache untuk tampil instan. */
    suspend fun hrOptions(): HrOptions {
        val root = api.hrOptions()
        rejectIfFailed(root)
        cache.save("hr_options", root)
        return JsonParse.hrOptions(root)
    }
    fun cachedHrOptions(): HrOptions =
        JsonParse.hrOptions(cache.load("hr_options"))

    /**
     * Unggah lampiran generik POST /api/uploads (multipart file +
     * purpose kanonik). Berkas dibaca dari URI saat unggah
     * (maks 5 MB, tanpa Base64 yang disimpan). Izin/file hilang
     * = error jujur pilih ulang, bukan lampiran hilang diam-diam.
     * Balikan wajib punya url; tanpa url = gagal jujur.
     */
    suspend fun uploadAttachment(attachment: Attachment,
                                 purpose: String): UploadedFile {
        val bytes = kotlinx.coroutines.withContext(
            kotlinx.coroutines.Dispatchers.IO) {
            val uri = android.net.Uri.parse(attachment.uri)
            val input = runCatching {
                context.contentResolver.openInputStream(uri)
            }.getOrNull() ?: error(
                "Lampiran tidak bisa diakses lagi " +
                    "(izin/file hilang). Pilih ulang file-nya.")
            input.use { stream ->
                val output = java.io.ByteArrayOutputStream()
                val buffer = ByteArray(32 * 1024)
                var total = 0L
                while (true) {
                    val n = stream.read(buffer)
                    if (n < 0) break
                    total += n
                    if (total > AttachmentRules.MAX_BYTES) {
                        error("Lampiran terlalu besar. Maksimal 5 MB.")
                    }
                    output.write(buffer, 0, n)
                }
                if (total == 0L) error("Lampiran kosong. Pilih file lain.")
                output.toByteArray()
            }
        }
        val mediaType = attachment.mime.toMediaTypeOrNull()
            ?: "application/octet-stream".toMediaTypeOrNull()
        val filePart = okhttp3.MultipartBody.Part.createFormData(
            "file", attachment.name, bytes.toRequestBody(mediaType))
        val purposeBody = purpose.toRequestBody(
            "text/plain".toMediaTypeOrNull())
        val root = try {
            api.upload(filePart, purposeBody)
        } catch (e: retrofit2.HttpException) {
            if (e.code() in setOf(404, 405, 501)) {
                error("Upload lampiran belum tersedia di server " +
                    "(${e.code()}). Hapus lampiran atau coba lagi nanti.")
            } else throw e
        }
        rejectIfFailed(root)
        return JsonParse.uploadedFile(root)
            ?: error("Server tidak mengembalikan alamat lampiran. " +
                "Lampiran belum terkirim, coba lagi.")
    }

    /**
     * Sisipkan lampiran ke body sebagai {prefix}_url/name/mime/
     * size hasil unggah generik (unggah dulu, baru create).
     * Prefix "attachment" untuk bukti utama; bukti pengembalian
     * aset memakai "return_attachment" agar tidak menimpa bukti
     * serah terima pinjam. Tanpa fallback Base64.
     */
    suspend fun attachToBody(body: JsonObject, attachment: Attachment?,
                             purpose: String,
                             prefix: String = "attachment") {
        if (attachment == null) return
        val uploaded = uploadAttachment(attachment, purpose)
        body.addProperty("${prefix}_url", uploaded.url)
        body.addProperty("${prefix}_name",
            uploaded.name ?: attachment.name)
        body.addProperty("${prefix}_mime",
            uploaded.mime ?: attachment.mime)
        body.addProperty("${prefix}_size",
            uploaded.sizeBytes ?: attachment.sizeBytes)
    }

    /** Buat resource HR + lampiran (purpose kanonik per resource). */
    suspend fun createHrWithAttachment(resource: String, body: JsonObject,
                                       attachment: Attachment?) {
        attachToBody(body, attachment,
            purpose = AttachmentRules.purposeForResource(resource))
        rejectIfFailed(api.hrCreate(resource, body))
    }

    /** Pinjam aset terpilih untuk peminjam terpilih (picker nama).
     *  Lampiran = bukti serah terima (attachment_*). */
    suspend fun borrowAsset(assetId: Long, body: JsonObject,
                            attachment: Attachment?) {
        attachToBody(body, attachment, purpose = "asset-loan")
        rejectIfFailed(api.borrowAsset(assetId, body))
    }
    /** Kembalikan peminjaman aktif: bukti pengembalian terpisah
     *  (return_attachment_*) dari bukti serah terima pinjam. */
    suspend fun returnAssetLoan(loanId: Long, body: JsonObject,
                                attachment: Attachment?) {
        attachToBody(body, attachment, purpose = "asset-loan",
            prefix = "return_attachment")
        rejectIfFailed(api.returnAssetLoan(loanId, body))
    }
    /** Peminjaman aset saya (untuk tombol Kembalikan yang tepat). */
    suspend fun assetLoans(): List<HrItem> {
        val root = api.assetLoans()
        rejectIfFailed(root)
        val me = cachedMe()
        return JsonParse.array(root, "loans", "asset_loans", "items", "data")
            .map { JsonParse.hrItem(it, me?.id ?: 0, me?.isSupervisorUp == true) }
    }
    suspend fun approveHr(resource: String, id: Long, note: String?) {
        rejectIfFailed(api.hrApprove(resource, id, JsonObject().apply {
            if (!note.isNullOrBlank()) addProperty("note", note)
        }))
    }
    suspend fun rejectHr(resource: String, id: Long, note: String?) {
        rejectIfFailed(api.hrReject(resource, id, JsonObject().apply {
            if (!note.isNullOrBlank()) {
                addProperty("note", note)
                addProperty("reason", note)
            }
        }))
    }

    // ---- slip gaji terkunci ----
    /** Daftar slip (metadata; nominal bisa kosong sampai unlock).
     *  Sengaja tidak di-cache: data gaji sensitif. */
    suspend fun payslips(): List<Payslip> {
        val root = api.payslips()
        rejectIfFailed(root)
        return JsonParse.array(root, "payslips", "data", "items")
            .mapNotNull { JsonParse.payslip(it) }
    }
    /**
     * Buka slip sesudah verifikasi wajah (liveness kedip) + PIN.
     * [faceTemplate] ikut dikirim agar server bisa mencocokkan wajah,
     * bukan sekadar percaya flag face_verified dari klien.
     */
    suspend fun unlockPayslip(id: Long, pin: String, faceVerified: Boolean,
                              faceTemplate: JsonArray? = null): PayslipUnlock {
        val body = JsonObject().apply {
            addProperty("pin", pin)
            addProperty("face_verified", faceVerified)
            addProperty("liveness", "blink")
            addProperty("device_id", deviceId)
            if (faceTemplate != null) add("face_template", faceTemplate)
        }
        val root = api.payslipUnlock(id, body)
        rejectIfFailed(root)
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        val slipObj = JsonParse.run { data?.child("payslip", "slip") } ?: data
        return PayslipUnlock(
            payslip = JsonParse.payslip(slipObj),
            pdfUrl = JsonParse.run {
                data?.str("pdf_url", "download_url", "file_url")
            } ?: JsonParse.payslip(slipObj)?.pdfUrl,
            unlockToken = JsonParse.run {
                data?.str("unlock_token", "pdf_token", "token")
            }
        )
    }
    /** Unduh PDF slip dari api/payslips/{id}/pdf (streaming). */
    suspend fun downloadPayslipPdf(id: Long, unlockToken: String?): ByteArray =
        api.payslipPdf(id, unlockToken, unlockToken).use { it.bytes() }

    // ---- data kepegawaian sendiri (lifecycle) ----
    /**
     * GET api/me/lifecycle. Sengaja tidak di-cache: memuat NIK,
     * NPWP, dan nomor rekening — sama sensitifnya dengan slip gaji.
     */
    suspend fun lifecycle(): EmployeeLifecycle {
        val root = api.meLifecycle()
        rejectIfFailed(root)
        return JsonParse.lifecycle(root)
    }
    /** [relationship] enum backend: pasangan/anak/orang_tua/
     *  saudara/lainnya. */
    suspend fun addFamily(name: String, relationship: String,
                          birthDate: String?, occupation: String?,
                          isDependent: Boolean) {
        rejectIfFailed(api.createFamily(JsonObject().apply {
            addProperty("name", name)
            addProperty("relationship", relationship)
            addProperty("relation", relationship)
            if (!birthDate.isNullOrBlank()) addProperty("birth_date", birthDate)
            if (!occupation.isNullOrBlank())
                addProperty("occupation", occupation)
            addProperty("is_dependent", isDependent)
            addProperty("dependent", isDependent)
        }))
    }
    suspend fun deleteFamily(id: Long) {
        rejectIfFailed(api.deleteFamily(id))
    }
    /** [level] enum backend huruf kecil: sd/smp/sma/smk/d3/s1/dst. */
    suspend fun addEducation(level: String, institution: String,
                             major: String?, graduationYear: Long?) {
        rejectIfFailed(api.createEducation(JsonObject().apply {
            addProperty("level", level)
            addProperty("education_level", level)
            addProperty("institution", institution)
            addProperty("school_name", institution)
            if (!major.isNullOrBlank()) {
                addProperty("major", major)
                addProperty("field_of_study", major)
            }
            graduationYear?.let {
                addProperty("graduation_year", it)
                addProperty("year_graduated", it)
            }
        }))
    }
    suspend fun deleteEducation(id: Long) {
        rejectIfFailed(api.deleteEducation(id))
    }

    // ---- chat XMPP ----
    suspend fun xmppToken(): XmppToken {
        val root = api.xmppToken()
        rejectIfFailed(root)
        return JsonParse.xmppToken(root)
            ?: error("Token chat tidak diterima dari server")
    }
    suspend fun xmppContacts(): Pair<List<XmppContact>, List<XmppRoom>> {
        val root = api.xmppContacts()
        rejectIfFailed(root)
        cache.save("xmpp_contacts", root)
        return withoutSelf(JsonParse.xmppContacts(root)) to
            JsonParse.xmppRooms(root)
    }
    fun cachedXmppContacts(): Pair<List<XmppContact>, List<XmppRoom>> {
        val root = cache.load("xmpp_contacts")
        return withoutSelf(JsonParse.xmppContacts(root)) to
            JsonParse.xmppRooms(root)
    }
    /** Kontak chat tidak memuat diri sendiri (id user aktif). */
    private fun withoutSelf(contacts: List<XmppContact>): List<XmppContact> {
        val myId = cachedMe()?.id ?: 0
        return contacts.filter { it.id == 0L || it.id != myId }
            .distinctBy { it.jid.ifBlank { it.id.toString() } }
    }

    // ---- absen lembur sesi (selfie wajah liveness + GPS) ----
    /**
     * Mulai sesi lembur: alasan + GPS (mock ditolak server) + selfie
     * wajah terkunci liveness kedip + template. Kontrak sama dengan
     * daftar sesi backend, jadi data baru langsung muncul.
     */
    suspend fun startOvertimeSession(reason: String, fix: Fix,
                                     selfieBase64: String?,
                                     faceTemplate: JsonArray?,
                                     attachment: Attachment? = null,
                                     locationNote: String? = null,
                                     plannedDate: String? = null,
                                     plannedStartTime: String? = null,
                                     plannedEndTime: String? = null) {
        val body = overtimeSessionBody(fix, selfieBase64, faceTemplate)
        body.addProperty("reason", reason)
        if (!plannedDate.isNullOrBlank()) {
            body.addProperty("planned_date", plannedDate)
            body.addProperty("date", plannedDate)
        }
        if (!plannedStartTime.isNullOrBlank())
            body.addProperty("planned_start_time", plannedStartTime)
        if (!plannedEndTime.isNullOrBlank())
            body.addProperty("planned_end_time", plannedEndTime)
        if (!locationNote.isNullOrBlank())
            body.addProperty("location_note", locationNote)
        attachToBody(body, attachment, purpose = "overtime-session")
        rejectIfFailed(api.overtimeSessionStart(body))
    }
    suspend fun finishOvertimeSession(fix: Fix, selfieBase64: String?,
                                      faceTemplate: JsonArray?,
                                      attachment: Attachment? = null,
                                      note: String? = null) {
        val body = overtimeSessionBody(fix, selfieBase64, faceTemplate)
        if (!note.isNullOrBlank()) body.addProperty("note", note)
        attachToBody(body, attachment, purpose = "overtime-session")
        rejectIfFailed(api.overtimeSessionFinish(body))
    }
    private fun overtimeSessionBody(fix: Fix, selfieBase64: String?,
                                    faceTemplate: JsonArray?) =
        JsonObject().apply {
            addProperty("lat", fix.lat)
            addProperty("lng", fix.lng)
            addProperty("accuracy", fix.accuracy)
            addProperty("is_mock", fix.isMock)
            addProperty("location_timestamp_ms", fix.timeMs)
            addProperty("location_provider", fix.provider ?: "unknown")
            addProperty("liveness", "blink")
            addProperty("face_locked", true)
            addProperty("timestamp", Format.isoNow())
            addProperty("device_id", deviceId)
            if (!selfieBase64.isNullOrBlank())
                addProperty("selfie_base64", selfieBase64)
            if (faceTemplate != null) {
                add("face_template", faceTemplate)
                add("template", faceTemplate)
            }
        }
    /** Sesi lembur saya + sesi aktif (null bila tidak ada). */
    suspend fun overtimeSessions(): Pair<List<HrItem>, HrItem?> {
        val root = api.overtimeSessions()
        rejectIfFailed(root)
        val me = cachedMe()
        val items = JsonParse.array(root, "overtime_sessions", "items", "data")
            .map { JsonParse.hrItem(it, me?.id ?: 0, me?.isSupervisorUp == true) }
        val activeObj = JsonParse.run {
            JsonParse.obj(root)?.child("active")
        }
        val active = activeObj?.let {
            JsonParse.hrItem(it, me?.id ?: 0, me?.isSupervisorUp == true)
        }
        return items to active
    }

    private companion object {
        const val HR_PER_PAGE = 100
        const val MAX_HR_PAGES = 20
        val PAY_AMOUNT_KEYS = listOf(
            "components", "details", "gross_amount", "deduction_amount",
            "net_amount", "basic_salary", "gaji_pokok", "base_salary",
            "allowance", "tunjangan", "total_allowance", "overtime_pay",
            "upah_lembur", "deduction", "potongan", "total_deduction",
            "total", "take_home_pay", "net_salary", "gaji_bersih",
            "amount", "file_path",
            // Breakdown payroll Indonesia: nominal tidak masuk cache
            // daftar/laporan, hanya tampil sesudah unlock wajah+PIN.
            "components_json", "calculation", "calculation_json",
            "fixed_allowance", "variable_income", "overtime_amount",
            "thr_amount", "bonus_amount", "tax_allowance",
            "gross_taxable", "bpjs_kes_employee", "bpjs_kes_employer",
            "bpjs_kesehatan_employee", "bpjs_kesehatan_employer",
            "jht_employee", "jht_employer", "jp_employee", "jp_employer",
            "jkk_employer", "jkm_employer", "pph21", "pph_21",
            "other_deduction", "employer_cost")
    }
}
