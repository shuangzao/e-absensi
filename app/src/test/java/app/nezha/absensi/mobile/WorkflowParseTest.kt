package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.data.model.JsonParse
import com.google.gson.JsonParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WorkflowParseTest {
    private val workflowJson = """
        "workflow_label":"Tahap 1 dari 2 · Menunggu Atasan (Supervisor)",
        "workflow":{"status":"pending","mode":"sequential",
          "current_position":1,"total_steps":2,
          "waiting_label":"Menunggu Atasan (Supervisor)",
          "can_decide":true,
          "tasks":[
            {"position":1,"status":"pending",
             "assignee_name":"Sari","assignee_position":"Supervisor",
             "assignee_employee_number":"EMP-01",
             "assignee_role_label":"Atasan",
             "due_at":"2027-01-05 17:00"},
            {"position":2,"status":"waiting",
             "assignee_name":"Rina","assignee_position":"Manajer",
             "assignee_role_label":"Manajer"}]}
    """.trimIndent()

    @Test fun approvalItemCarriesWorkflow() {
        val root = JsonParser.parseString(
            """{"leave":[{"id":11,"employee_name":"Budi",
               "start_date":"2027-01-04","end_date":"2027-01-05",
               "reason":"Urusan keluarga","status":"pending",
               $workflowJson}]}""")
        val items = JsonParse.approvals(root)
        assertEquals(1, items.size)
        val item = items[0]
        assertEquals(
            "Tahap 1 dari 2 · Menunggu Atasan (Supervisor)",
            item.workflowLabel)
        assertNotNull(item.workflow)
        assertEquals(1, item.workflow!!.currentPosition)
        assertEquals(2, item.workflow!!.totalSteps)
        assertEquals(true, item.workflow!!.canDecide)
        assertEquals(2, item.workflow!!.tasks.size)
        val first = item.workflow!!.tasks[0]
        assertEquals("Sari", first.assigneeName)
        assertEquals("EMP-01", first.assigneeEmployeeNumber)
        assertEquals("Menunggu keputusan", first.statusLabel)
        val lines = item.workflow!!.timelineLines()
        assertTrue(lines[0].startsWith("Tahap 1 · Menunggu keputusan"))
        assertTrue(lines[0].contains("Sari"))
        assertTrue(lines[1].startsWith("Tahap 2"))
    }

    @Test fun workflowLabelBuiltFromWorkflowObject() {
        // Tanpa workflow_label: label dirakit dari objek workflow.
        val root = JsonParser.parseString(
            """{"overtime":[{"id":12,"employee_name":"Budi",
               "date":"2027-01-04","status":"pending",
               "workflow":{"status":"pending","current_position":2,
                 "total_steps":3,
                 "waiting_label":"Menunggu HR",
                 "can_decide":false,"tasks":[]}}]}""")
        val item = JsonParse.approvals(root)[0]
        assertEquals("Tahap 2 dari 3 · Menunggu HR", item.workflowLabel)
        assertEquals(false, item.workflow!!.canDecide)
    }

    @Test fun approvalWithoutWorkflowStaysNull() {
        val root = JsonParser.parseString(
            """{"leave":[{"id":13,"employee_name":"Budi",
               "status":"pending"}]}""")
        val item = JsonParse.approvals(root)[0]
        assertNull(item.workflowLabel)
        assertNull(item.workflow)
    }

    @Test fun hrItemWorkflowAndCanDecide() {
        val root = JsonParser.parseString(
            """{"id":21,"title":"WFH Senin","status":"pending",
               "employee_id":2,"employee_name":"Budi",
               $workflowJson}""").asJsonObject
        val item = JsonParse.hrItem(root, myId = 9, canApproveRole = true)
        assertEquals(
            "Tahap 1 dari 2 · Menunggu Atasan (Supervisor)",
            item.workflowLabel)
        assertTrue(item.canApprove)
        assertEquals(2, item.workflow!!.tasks.size)
    }

    @Test fun hrItemCanDecideFalseHidesApprove() {
        // Bukan penanggung tahap berjalan: tombol tidak tampil,
        // walau role supervisor dan item pending milik orang lain.
        val root = JsonParser.parseString(
            """{"id":22,"title":"Klaim transport","status":"pending",
               "employee_id":2,
               "workflow":{"status":"pending","current_position":2,
                 "total_steps":2,"waiting_label":"Menunggu Manajer",
                 "can_decide":false,"tasks":[]}}""").asJsonObject
        val item = JsonParse.hrItem(root, myId = 9, canApproveRole = true)
        assertFalse(item.canApprove)
        assertEquals("Tahap 2 dari 2 · Menunggu Manajer",
            item.workflowLabel)
    }

    @Test fun workflowTaskDecidedOnBehalfAndEscalated() {
        val root = JsonParser.parseString(
            """{"id":23,"title":"Lembur","status":"approved",
               "employee_id":2,
               "workflow":{"status":"approved","current_position":2,
                 "total_steps":2,"can_decide":false,
                 "tasks":[
                   {"position":1,"status":"approved",
                    "assignee_name":"Sari",
                    "assignee_position":"Supervisor",
                    "decided_by_name":"Dedi",
                    "decided_at":"2027-01-03 10:00",
                    "on_behalf_of_name":"Sari",
                    "note":"Sudah dicek"},
                   {"position":2,"status":"approved",
                    "assignee_name":"Rina",
                    "escalated_to_name":"Agus"}]}}""").asJsonObject
        val item = JsonParse.hrItem(root, myId = 2, canApproveRole = false)
        val lines = item.workflow!!.timelineLines()
        assertTrue(lines[0].contains("Disetujui"))
        assertTrue(lines[0].contains("diputuskan Dedi atas nama Sari"))
        assertTrue(lines[0].contains("Sudah dicek"))
        assertTrue(lines[1].contains("dieskalasi ke Agus"))
    }

    @Test fun delegationsParse() {
        val root = JsonParser.parseString(
            """{"delegations":[
              {"id":5,"delegator_id":9,"delegator_name":"Saya",
               "delegate_id":3,"delegate_name":"Dedi",
               "starts_at":"2027-01-10","ends_at":"2027-01-12",
               "reason":"Cuti","is_active":false},
              {"id":6,"delegator_id":9,"delegator_name":"Saya",
               "delegate_id":4,"delegate_name":"Eka",
               "starts_at":"2027-01-02","ends_at":"2027-01-20",
               "reason":"Dinas luar","is_active":true}]}""")
        val list = JsonParse.delegations(root)
        assertEquals(2, list.size)
        // Aktif tampil duluan.
        assertEquals(6L, list[0].id)
        assertTrue(list[0].isActive)
        assertEquals("Eka", list[0].delegateName)
        assertEquals("2027-01-02", list[0].startsAt)
        assertEquals("2027-01-20", list[0].endsAt)
        assertEquals("Dinas luar", list[0].reason)
        assertEquals(9L, list[0].delegatorId)
        assertFalse(list[1].isActive)
    }

    @Test fun delegationsEmptyAndWrapped() {
        assertTrue(JsonParse.delegations(
            JsonParser.parseString("""{"delegations":[]}""")).isEmpty())
        assertTrue(JsonParse.delegations(null).isEmpty())
        val wrapped = JsonParser.parseString(
            """{"data":{"delegations":[{"id":7,"delegate_id":3,
               "delegate_name":"Dedi","starts_at":"2027-02-01",
               "ends_at":"2027-02-03","is_active":true}]}}""")
        assertEquals(1, JsonParse.delegations(wrapped).size)
        assertEquals("Dedi",
            JsonParse.delegations(wrapped)[0].delegateName)
    }
}
