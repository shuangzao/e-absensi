package app.nezha.absensi.mobile.data.remote
import com.google.gson.JsonElement
import com.google.gson.JsonObject
import retrofit2.http.Body
import retrofit2.http.GET
import retrofit2.http.POST

/** Endpoint E-ABSENSI. Respons JsonElement diparsing toleran di JsonParse. */
interface Api {
    @POST("api/auth/register") suspend fun register(@Body body: JsonObject): JsonElement
    @POST("api/auth/login") suspend fun login(@Body body: JsonObject): JsonElement
    @POST("api/auth/google") suspend fun google(@Body body: JsonObject): JsonElement
    @GET("api/me") suspend fun me(): JsonElement
    @GET("api/dashboard") suspend fun dashboard(): JsonElement
    @GET("api/offices") suspend fun offices(): JsonElement
    @GET("api/shifts") suspend fun shifts(): JsonElement
    @POST("api/attendance/check-in") suspend fun checkIn(@Body body: JsonObject): JsonElement
    @POST("api/attendance/check-out") suspend fun checkOut(@Body body: JsonObject): JsonElement
    @POST("api/attendance/break-start") suspend fun breakStart(@Body body: JsonObject): JsonElement
    @POST("api/attendance/break-end") suspend fun breakEnd(@Body body: JsonObject): JsonElement
    @GET("api/attendance/history") suspend fun history(): JsonElement
    @GET("api/face/status") suspend fun faceStatus(): JsonElement
    @POST("api/face/enroll") suspend fun faceEnroll(@Body body: JsonObject): JsonElement
    @POST("api/leave") suspend fun createLeave(@Body body: JsonObject): JsonElement
    @GET("api/leave") suspend fun leaves(): JsonElement
    @POST("api/overtime") suspend fun createOvertime(@Body body: JsonObject): JsonElement
    @GET("api/overtime") suspend fun overtimes(): JsonElement
    @GET("api/payroll") suspend fun payroll(): JsonElement
    @GET("api/reports/monthly") suspend fun monthlyReport(): JsonElement
    @GET("api/notifications") suspend fun notifications(): JsonElement
    @POST("api/notifications/read") suspend fun markNotificationsRead(
        @Body body: JsonObject = JsonObject()): JsonElement
}
