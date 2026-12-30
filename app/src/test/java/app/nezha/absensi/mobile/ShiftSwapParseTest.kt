package app.nezha.absensi.mobile
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.JsonParse
import com.google.gson.JsonParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Regresi: backend mengirim target_user_id + status pending_target;
 *  rekan tujuan harus terdeteksi incoming agar tombol Terima/Tolak tampil. */
class ShiftSwapParseTest {
    private fun swap(myId: Long) = JsonParse.shiftSwap(
        JsonParser.parseString(
            """{"id":7,"requester_id":3,"requester_name":"Budi",
                "target_user_id":9,"target_name":"Sari",
                "date":"2027-01-05","reason":"Acara keluarga",
                "status":"pending_target"}""").asJsonObject, myId)

    @Test fun targetSeesIncomingPendingTarget() {
        val s = swap(9)
        assertTrue(s.incoming)
        assertEquals(9L, s.targetId)
        assertEquals("pending_target", s.status)
        assertEquals("Menunggu rekan", Format.statusLabel(s.status))
    }
    @Test fun requesterSeesOwnSubmission() {
        assertFalse(swap(3).incoming)
    }
    @Test fun pendingApprovalLabel() {
        assertEquals("Menunggu atasan/admin",
            Format.statusLabel("pending_approval"))
    }
}
