package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.data.model.JsonParse
import app.nezha.absensi.mobile.data.model.User
import app.nezha.absensi.mobile.ui.hr.HrFeature
import com.google.gson.JsonParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class HrParseTest {
    @Test fun roleNormalization() {
        assertEquals("owner", User(role = "superadmin").normalizedRole)
        assertEquals("hr", User(role = "admin").normalizedRole)
        assertEquals("manager", User(role = "manajer").normalizedRole)
        assertEquals("supervisor", User(role = "atasan").normalizedRole)
        assertEquals("supervisor",
            User(role = "employee", subordinateCount = 3).normalizedRole)
        assertEquals("employee", User(role = "employee").normalizedRole)
        assertEquals("employee", User().normalizedRole)
    }

    @Test fun featureCreateRoles() {
        val employee = User(role = "employee")
        val hr = User(role = "hr")
        val supervisor = User(role = "supervisor")
        assertTrue(HrFeature.WFH.canCreate(employee))
        assertTrue(HrFeature.REIMBURSEMENTS.canCreate(employee))
        assertFalse(HrFeature.ANNOUNCEMENTS.canCreate(employee))
        assertTrue(HrFeature.ANNOUNCEMENTS.canCreate(hr))
        assertTrue(HrFeature.TASKS.canCreate(supervisor))
        // Karyawan biasa boleh buat tugas untuk diri sendiri.
        assertTrue(HrFeature.TASKS.canCreate(employee))
        // Dokumen sendiri boleh; survei hanya owner/HR (backend).
        assertTrue(HrFeature.DOCUMENTS.canCreate(employee))
        assertFalse(HrFeature.SURVEYS.canCreate(
            User(role = "manager")))
        assertTrue(HrFeature.SURVEYS.canCreate(hr))
        assertEquals(10, HrFeature.visibleFor(employee).size)
        assertTrue(HrFeature.EMPLOYEE_DATA in
            HrFeature.visibleFor(employee))
    }

    @Test fun hrItemApprovalTrail() {
        val root = JsonParser.parseString(
            """{"id":7,"title":"WFH Senin","status":"approved",
               "employee_id":2,"employee_name":"Budi",
               "approver_name":"Sari","approver_position":"Manajer Operasional",
               "start_date":"2027-01-04","end_date":"2027-01-05",
               "reason":"Fokus laporan"}""").asJsonObject
        val item = JsonParse.hrItem(root, myId = 2, canApproveRole = false)
        assertEquals("WFH Senin", item.title)
        assertEquals("Disetujui oleh Sari (Manajer Operasional)",
            item.approvalTrail)
        assertFalse(item.canApprove)
        assertTrue(item.fields.any { it.first == "Karyawan" })
    }

    @Test fun hrItemPendingCanApproveForSupervisor() {
        val root = JsonParser.parseString(
            """{"id":8,"title":"Klaim transport","status":"pending",
               "employee_id":2,"amount":150000}""").asJsonObject
        assertTrue(JsonParse.hrItem(root, myId = 9,
            canApproveRole = true).canApprove)
        // Milik sendiri tidak boleh disetujui sendiri.
        assertFalse(JsonParse.hrItem(root, myId = 2,
            canApproveRole = true).canApprove)
        assertNull(JsonParse.hrItem(root, myId = 9,
            canApproveRole = true).approvalTrail)
    }

    @Test fun payslipLockedWithoutTotal() {
        val root = JsonParser.parseString(
            """{"id":3,"period":"Desember 2026","status":"paid",
               "pay_date":"2026-12-31"}""")
        val slip = JsonParse.payslip(root.asJsonObject)
        assertNotNull(slip)
        assertTrue(slip!!.locked)
        assertNull(slip.total)
    }

    @Test fun xmppTokenAndContacts() {
        val token = JsonParse.xmppToken(JsonParser.parseString(
            """{"token":"abc","jid":"budi@chat.nezha.id",
               "websocket_url":"wss://chat.nezha.id/ws",
               "domain":"chat.nezha.id"}"""))
        assertNotNull(token)
        assertEquals("chat.nezha.id", token!!.domain)
        val contactsRoot = JsonParser.parseString(
            """{"contacts":[{"id":1,"name":"Sari","position":"HR",
               "jid":"sari@chat.nezha.id"}],
               "rooms":[{"id":2,"name":"Semua Karyawan",
               "jid":"semua@conference.chat.nezha.id"}]}""")
        assertEquals(1, JsonParse.xmppContacts(contactsRoot).size)
        assertEquals("Sari", JsonParse.xmppContacts(contactsRoot)[0].name)
        assertEquals(1, JsonParse.xmppRooms(contactsRoot).size)
    }
}
