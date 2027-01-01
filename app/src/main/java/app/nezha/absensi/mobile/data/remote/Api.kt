package app.nezha.absensi.mobile.data.remote
import com.google.gson.JsonElement
import com.google.gson.JsonObject
import retrofit2.http.Body
import retrofit2.http.GET
import retrofit2.http.PATCH
import retrofit2.http.POST
import retrofit2.http.Path
import retrofit2.http.Header
import retrofit2.http.Query
import retrofit2.http.Streaming
import retrofit2.http.Multipart
import retrofit2.http.Part
import okhttp3.MultipartBody
import okhttp3.RequestBody
import okhttp3.ResponseBody

/** Endpoint E-ABSENSI. Respons JsonElement diparsing toleran di JsonParse. */
interface Api {
    @POST("api/auth/register") suspend fun register(@Body body: JsonObject): JsonElement
    @POST("api/auth/login") suspend fun login(@Body body: JsonObject): JsonElement
    @POST("api/auth/google") suspend fun google(@Body body: JsonObject): JsonElement
    @GET("api/me") suspend fun me(): JsonElement
    /** Edit profil sendiri: hanya {name,phone,address}. */
    @PATCH("api/me") suspend fun updateMe(@Body body: JsonObject): JsonElement
    /** Unggah avatar: {image_base64,mime}. */
    @POST("api/me/avatar") suspend fun uploadAvatar(@Body body: JsonObject): JsonElement
    @GET("api/dashboard") suspend fun dashboard(): JsonElement
    @GET("api/offices") suspend fun offices(): JsonElement
    @GET("api/shifts") suspend fun shifts(): JsonElement
    @POST("api/attendance/check-in") suspend fun checkIn(@Body body: JsonObject): JsonElement
    @POST("api/attendance/check-out") suspend fun checkOut(@Body body: JsonObject): JsonElement
    @POST("api/attendance/break-start") suspend fun breakStart(@Body body: JsonObject): JsonElement
    @POST("api/attendance/break-end") suspend fun breakEnd(@Body body: JsonObject): JsonElement
    /** Sinkron antrean offline: {events:[...]} -> {results:[...]}. */
    @POST("api/attendance/sync") suspend fun syncAttendance(@Body body: JsonObject): JsonElement
    @GET("api/attendance/history") suspend fun history(): JsonElement
    @GET("api/face/status") suspend fun faceStatus(): JsonElement
    @POST("api/face/enroll") suspend fun faceEnroll(@Body body: JsonObject): JsonElement
    @POST("api/leave") suspend fun createLeave(@Body body: JsonObject): JsonElement
    @GET("api/leave") suspend fun leaves(): JsonElement
    @POST("api/overtime") suspend fun createOvertime(@Body body: JsonObject): JsonElement
    @GET("api/overtime") suspend fun overtimes(): JsonElement
    @GET("api/payroll") suspend fun payroll(): JsonElement
    @GET("api/reports/monthly") suspend fun monthlyReport(
        @Query("month") month: String? = null): JsonElement
    @GET("api/reports/recap") suspend fun recap(
        @Query("month") month: String? = null): JsonElement
    @GET("api/holidays") suspend fun holidays(
        @Query("month") month: String? = null): JsonElement
    /** Daftar rekan untuk tukar shift: {colleagues:[{id,name,position,shift_name}]}. */
    @GET("api/colleagues") suspend fun colleagues(): JsonElement
    @GET("api/shift-swaps") suspend fun shiftSwaps(): JsonElement
    @POST("api/shift-swaps") suspend fun createShiftSwap(@Body body: JsonObject): JsonElement
    @POST("api/shift-swaps/{id}/accept") suspend fun acceptShiftSwap(
        @Path("id") id: Long, @Body body: JsonObject = JsonObject()): JsonElement
    @POST("api/shift-swaps/{id}/reject") suspend fun rejectShiftSwap(
        @Path("id") id: Long, @Body body: JsonObject = JsonObject()): JsonElement
    /** Antrean persetujuan atasan: {leave:[],overtime:[],shift_swaps:[],face_changes:[]}. */
    @GET("api/approvals") suspend fun approvals(): JsonElement
    @POST("api/approvals/{kind}/{id}/{action}") suspend fun approvalAction(
        @Path("kind") kind: String, @Path("id") id: Long,
        @Path("action") action: String, @Body body: JsonObject): JsonElement
    /** Delegasi persetujuan saya: {delegations:[{id,delegator_id,
     *  delegator_name,delegate_id,delegate_name,starts_at,ends_at,
     *  reason,is_active}]}. */
    @GET("api/workflow/delegations") suspend fun delegations(): JsonElement
    /** Buat delegasi: {delegate_id,starts_at,ends_at,reason}
     *  (tanggal "YYYY-MM-DD"). */
    @POST("api/workflow/delegations") suspend fun createDelegation(
        @Body body: JsonObject): JsonElement
    @POST("api/workflow/delegations/{id}/delete") suspend fun deleteDelegation(
        @Path("id") id: Long, @Body body: JsonObject = JsonObject()): JsonElement
    @GET("api/notifications") suspend fun notifications(): JsonElement
    @POST("api/notifications/read") suspend fun markNotificationsRead(
        @Body body: JsonObject = JsonObject()): JsonElement
    /** Daftarkan token FCM perangkat ini: {token,platform,device_id}. */
    @POST("api/push-token") suspend fun registerPushToken(
        @Body body: JsonObject): JsonElement
    /** Lepas token FCM saat keluar: {token}. */
    @POST("api/push-token/unregister") suspend fun unregisterPushToken(
        @Body body: JsonObject): JsonElement

    // ---- HR generik v0.2.0 ----
    /** Daftar resource HR: wfh/tasks/progress/announcements/documents/
     *  reimbursements/assets/surveys/overtime-attendance/dll. */
    @GET("api/hr/{resource}") suspend fun hrList(
        @Path("resource") resource: String,
        @Query("page") page: Int = 1,
        @Query("per_page") perPage: Int = 100): JsonElement
    @POST("api/hr/{resource}") suspend fun hrCreate(
        @Path("resource") resource: String, @Body body: JsonObject): JsonElement
    @POST("api/hr/{resource}/{id}/approve") suspend fun hrApprove(
        @Path("resource") resource: String, @Path("id") id: Long,
        @Body body: JsonObject = JsonObject()): JsonElement
    @POST("api/hr/{resource}/{id}/reject") suspend fun hrReject(
        @Path("resource") resource: String, @Path("id") id: Long,
        @Body body: JsonObject = JsonObject()): JsonElement
    /** Opsi picker: employees/divisions/offices/assets/tasks/
     *  categories/statuses/priorities/audiences (label manusiawi). */
    @GET("api/hr/options") suspend fun hrOptions(): JsonElement
    /** Unggah generik multipart (file + purpose) ->
     *  {url,name,mime,size} (boleh terbungkus data). */
    @Multipart @POST("api/uploads") suspend fun upload(
        @Part file: MultipartBody.Part,
        @Part("purpose") purpose: RequestBody): JsonElement
    /** Pinjam aset: {borrower_id/employee_id,due_at,notes,attachment_url}. */
    @POST("api/assets/{id}/borrow") suspend fun borrowAsset(
        @Path("id") id: Long, @Body body: JsonObject): JsonElement
    /** Kembalikan peminjaman: {condition_in,notes,attachment_url}. */
    @POST("api/asset-loans/{id}/return") suspend fun returnAssetLoan(
        @Path("id") id: Long, @Body body: JsonObject): JsonElement
    @GET("api/asset-loans") suspend fun assetLoans(): JsonElement

    // ---- slip gaji (terkunci wajah+PIN) ----
    @GET("api/payslips") suspend fun payslips(): JsonElement
    /** Buka slip: {pin, face_verified, face_template?}. */
    @POST("api/payslips/{id}/unlock") suspend fun payslipUnlock(
        @Path("id") id: Long, @Body body: JsonObject): JsonElement
    /** Unduh PDF slip sesudah unlock (token unlock bila server minta). */
    /** PDF hanya diunduh dalam app (bearer sesi + unlock_token);
     *  tidak pernah dibuka lewat browser tanpa header (pasti 401). */
    @Streaming @GET("api/payslips/{id}/pdf") suspend fun payslipPdf(
        @Path("id") id: Long,
        @Query("unlock_token") unlockToken: String? = null,
        @Header("X-Unlock-Token") unlockHeader: String? = null): ResponseBody

    // ---- absen lembur sesi (selfie wajah + GPS) ----
    @POST("api/overtime-sessions/start") suspend fun overtimeSessionStart(
        @Body body: JsonObject): JsonElement
    @POST("api/overtime-sessions/finish") suspend fun overtimeSessionFinish(
        @Body body: JsonObject): JsonElement
    @GET("api/overtime-sessions") suspend fun overtimeSessions(): JsonElement

    // ---- data kepegawaian sendiri (lifecycle) ----
    /** {employee:{...}, family[], education[], events[]}. */
    @GET("api/me/lifecycle") suspend fun meLifecycle(): JsonElement
    @POST("api/me/family") suspend fun createFamily(
        @Body body: JsonObject): JsonElement
    @POST("api/me/family/{id}/delete") suspend fun deleteFamily(
        @Path("id") id: Long,
        @Body body: JsonObject = JsonObject()): JsonElement
    @POST("api/me/education") suspend fun createEducation(
        @Body body: JsonObject): JsonElement
    @POST("api/me/education/{id}/delete") suspend fun deleteEducation(
        @Path("id") id: Long,
        @Body body: JsonObject = JsonObject()): JsonElement

    // ---- chat XMPP ----
    /** {token,jid,websocket_url,domain}. */
    @GET("api/xmpp/token") suspend fun xmppToken(): JsonElement
    /** {contacts:[{id,name,position,jid}],rooms:[{id,name,jid}]}. */
    @GET("api/xmpp/contacts") suspend fun xmppContacts(): JsonElement
}
