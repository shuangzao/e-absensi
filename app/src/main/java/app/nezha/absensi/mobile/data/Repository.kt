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
import dagger.hilt.android.qualifiers.ApplicationContext
import javax.inject.Inject
import javax.inject.Singleton

@Singleton class Repository @Inject constructor(
    @ApplicationContext private val context: Context,
    private val api: Api,
    private val session: SessionStore,
    private val cache: CacheStore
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
    suspend fun register(name: String, email: String, password: String): User {
        val body = JsonObject().apply {
            addProperty("name", name); addProperty("email", email)
            addProperty("username", email.substringBefore("@"))
            addProperty("password", password)
            addProperty("device_id", deviceId)
        }
        return saveAuth(api.register(body))
    }
    suspend fun googleLogin(idToken: String): User {
        val body = JsonObject().apply {
            addProperty("id_token", idToken)
            addProperty("device_id", deviceId)
        }
        return saveAuth(api.google(body))
    }
    private suspend fun saveAuth(root: JsonElement): User {
        val o = JsonParse.obj(root)
        val data = o?.let { JsonParse.run { it.child("data") } } ?: o
        val token = JsonParse.run { data?.str("token", "access_token") }
            ?: error("Token tidak diterima dari server")
        session.save(token)
        cache.clear()
        return JsonParse.user(JsonParse.run { data?.child("user", "me", "employee") })
            ?: User()
    }
    suspend fun me(): User {
        val root = api.me()
        cache.save("me", root)
        val o = JsonParse.obj(root)
        val data = JsonParse.run { o?.child("data") } ?: o
        return JsonParse.user(JsonParse.run { data?.child("user", "me", "employee") } ?: data)
            ?: error("Data pengguna kosong")
    }
    fun cachedMe(): User? {
        val o = JsonParse.obj(cache.load("me")) ?: return null
        val data = JsonParse.run { o.child("data") } ?: o
        return JsonParse.user(JsonParse.run { data?.child("user", "me", "employee") } ?: data)
    }
    suspend fun logout() { session.clear(); cache.clear() }

    // ---- dashboard / master ----
    suspend fun dashboard(): Dashboard {
        val root = api.dashboard(); cache.save("dashboard", root)
        return JsonParse.dashboard(root)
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
                        faceTemplate: JsonArray? = null): JsonElement =
        api.checkIn(attendanceBody(fix, selfieBase64, note, faceTemplate))
            .also { rejectIfFailed(it) }
    suspend fun checkOut(fix: Fix, selfieBase64: String?, note: String?,
                         faceTemplate: JsonArray? = null): JsonElement =
        api.checkOut(attendanceBody(fix, selfieBase64, note, faceTemplate))
            .also { rejectIfFailed(it) }
    private fun attendanceBody(fix: Fix, selfieBase64: String?, note: String?,
                               faceTemplate: JsonArray?) =
        JsonObject().apply {
            addProperty("lat", fix.lat)
            addProperty("lng", fix.lng)
            addProperty("accuracy", fix.accuracy)
            addProperty("is_mock", fix.isMock)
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
        }
    /** Server membalas 200 tetapi success=false -> anggap gagal. */
    private fun rejectIfFailed(root: JsonElement) {
        JsonParse.rejectionMessage(root)?.let { error(it) }
    }

    // ---- jam istirahat ----
    suspend fun breakStart(): JsonElement = api.breakStart(breakBody())
        .also { rejectIfFailed(it) }
    suspend fun breakEnd(): JsonElement = api.breakEnd(breakBody())
        .also { rejectIfFailed(it) }
    private fun breakBody() = JsonObject().apply {
        addProperty("timestamp", Format.isoNow())
        addProperty("device_id", deviceId)
    }

    // ---- wajah ----
    suspend fun faceStatus(): FaceStatus = JsonParse.faceStatus(api.faceStatus())
    /** Daftarkan template wajah (landmark/kontur ternormalisasi ML Kit). */
    suspend fun faceEnroll(template: JsonArray, detail: JsonObject?,
                           selfieBase64: String?) {
        val body = JsonObject().apply {
            add("template", template)
            add("face_template", template)
            if (detail != null) add("detail", detail)
            if (!selfieBase64.isNullOrBlank())
                addProperty("selfie_base64", selfieBase64)
            addProperty("device_id", deviceId)
            addProperty("timestamp", Format.isoNow())
        }
        rejectIfFailed(api.faceEnroll(body))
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
    suspend fun createLeave(type: String, startDate: String, endDate: String, reason: String) {
        api.createLeave(JsonObject().apply {
            addProperty("type", type); addProperty("start_date", startDate)
            addProperty("end_date", endDate); addProperty("reason", reason)
        })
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
    suspend fun createOvertime(date: String, start: String, end: String, reason: String) {
        api.createOvertime(JsonObject().apply {
            addProperty("date", date); addProperty("start_time", start)
            addProperty("end_time", end); addProperty("reason", reason)
        })
    }

    // ---- payroll / laporan / notifikasi ----
    suspend fun payroll(): Payroll? {
        val root = api.payroll(); cache.save("payroll", root)
        return parsePayroll(root)
    }
    fun cachedPayroll(): Payroll? = cache.load("payroll")?.let { parsePayroll(it) }
    private fun parsePayroll(root: JsonElement): Payroll? {
        val list = JsonParse.array(root, "payrolls", "payroll", "data")
        if (list.isNotEmpty()) return JsonParse.payroll(list.first())
        val o = JsonParse.obj(root)
        return JsonParse.payroll(JsonParse.run { o?.child("payroll", "data") } ?: o)
    }
    suspend fun monthlyReport(): MonthlyReport {
        val root = api.monthlyReport(); cache.save("report", root)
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
}
