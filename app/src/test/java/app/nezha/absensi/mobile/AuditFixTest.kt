package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.data.model.JsonParse
import app.nezha.absensi.mobile.data.model.User
import app.nezha.absensi.mobile.ui.hr.HrFeature
import com.google.gson.JsonParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Regresi audit v0.2.0 sisi Android. */
class AuditFixTest {
    @Test fun menuHrHanyaOwnerHr() {
        val employee = User(role = "employee")
        val manager = User(role = "manager")
        val hr = User(role = "admin")
        val owner = User(role = "owner")
        // Dedup v0.2.3 + lifecycle v0.2.4: satu grid layanan (10 kartu;
        // Progress di Laporan, Slip Gaji di menu cepat/Profil).
        assertEquals(listOf("Layanan Karyawan"),
            HrFeature.sectionsFor(employee).map { it.first })
        assertEquals(10, HrFeature.visibleFor(employee).size)
        assertEquals("Layanan Karyawan", HrFeature.hubTitle(manager))
        // Owner/HR: judul Menu HR, kartu sama tanpa duplikat,
        // fitur kelola ditandai hrManaged.
        assertEquals(listOf("Layanan Karyawan"),
            HrFeature.sectionsFor(hr).map { it.first })
        assertEquals("Menu HR", HrFeature.hubTitle(owner))
        assertTrue(HrFeature.hrManaged.isNotEmpty())
        assertTrue(HrFeature.PROGRESS !in HrFeature.visibleFor(employee))
        assertTrue(HrFeature.PAYSLIPS !in HrFeature.visibleFor(employee))
    }

    @Test fun slipUnlockFieldBackend() {
        // Field asli backend: net/gross/deduction_amount, komponen
        // deduction tampil negatif, total dari net_amount.
        val root = JsonParser.parseString(
            """{"id":5,"period":"2026-12","status":"paid",
               "gross_amount":6000000,"deduction_amount":500000,
               "net_amount":5500000,
               "components":[
                 {"name":"Gaji pokok","type":"earning","amount":6000000},
                 {"name":"BPJS","type":"deduction","amount":500000}]}"""
        ).asJsonObject
        val slip = JsonParse.payslip(root)!!
        assertEquals(5500000.0, slip.total!!, 0.0)
        assertEquals(6000000.0, slip.components[0].second, 0.0)
        assertEquals(-500000.0, slip.components[1].second, 0.0)
    }

    @Test fun jejakDanAliasHr() {
        val root = JsonParser.parseString(
            """{"id":9,"title":"Klaim","status":"approved",
               "employee_id":2,"expense_date":"2026-12-20",
               "evidence_url":"/uploads/bukti.jpg","notes":"Transport",
               "decision_label":"Disetujui oleh Sari (HR)",
               "reviewer_name":"Sari","reviewer_position":"HR",
               "serial_number":"SN-1","location_note":"Gudang",
               "started_at":"2026-12-20 17:00",
               "finished_at":"2026-12-20 20:00"}""").asJsonObject
        val item = JsonParse.hrItem(root, myId = 2, canApproveRole = false)
        assertEquals("Disetujui oleh Sari (HR)", item.approvalTrail)
        // Tanggal tampil manusiawi, bukan metadata mentah ISO.
        assertTrue(item.fields.any {
            it.first == "Tanggal" && it.second.contains("2026") &&
                !it.second.contains("2026-12-20") })
        assertTrue(item.fields.any { it.first == "Nomor seri" })
        assertTrue(item.fields.any { it.first == "Catatan lokasi" })
        assertEquals("/uploads/bukti.jpg", item.fileUrl)
    }

    @Test fun roleCanonicalDidahulukan() {
        val root = JsonParser.parseString(
            """{"id":1,"name":"Sari","role":"karyawan",
               "role_canonical":"hr"}""").asJsonObject
        assertEquals("hr", JsonParse.user(root)!!.normalizedRole)
    }
}
