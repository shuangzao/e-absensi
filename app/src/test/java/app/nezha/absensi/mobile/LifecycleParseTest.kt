package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.data.model.JsonParse
import app.nezha.absensi.mobile.ui.hr.employmentStatusLabel
import app.nezha.absensi.mobile.ui.hr.employmentTypeLabel
import app.nezha.absensi.mobile.ui.hr.eventLabel
import app.nezha.absensi.mobile.ui.hr.tenureLabel
import com.google.gson.JsonParser
import java.util.Calendar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Parse data kepegawaian sendiri (lifecycle) tanpa payroll. */
class LifecycleParseTest {
    @Test fun lifecycleParse() {
        val root = JsonParser.parseString(
            """{"employee":{"name":"Budi","employee_number":"EMP-1",
                 "nik":"3201234567890001","npwp":"12.345.678.9-012.000",
                 "join_date":"2023-04-01","employment_type":"pkwtt",
                 "employment_status":"aktif","ptkp_status":"K/1",
                 "bank_name":"BCA","bank_account":"1234567890",
                 "bank_holder":"Budi","bpjs_kesehatan_no":"000123",
                 "bpjs_kesehatan_active":true},
               "family":[{"id":1,"name":"Sari","relation":"pasangan",
                          "birth_date":"1995-05-01","gender":"female",
                          "is_dependent":true}],
               "education":[{"id":2,"level":"s1",
                             "institution":"Universitas Indonesia",
                             "major":"Teknik Informatika",
                             "graduation_year":2020}],
               "events":[{"id":3,"event_type":"promotion",
                          "effective_date":"2026-01-01",
                          "from_value":"Staf","to_value":"Senior",
                          "note":"Kinerja baik"}]}""")
        val data = JsonParse.lifecycle(root)
        assertEquals("3201234567890001", data.nik)
        assertEquals("K/1", data.ptkpStatus)
        assertEquals(true, data.bpjsKesehatanActive)
        assertEquals(1, data.family.size)
        assertTrue(data.family[0].isDependent)
        assertEquals(1, data.education.size)
        assertEquals(2020L, data.education[0].graduationYear)
        assertEquals(1, data.events.size)
        assertEquals("Promosi", eventLabel(data.events[0].eventType))
        assertEquals("PKWTT (tetap)",
            employmentTypeLabel(data.employmentType))
        assertEquals("Aktif", employmentStatusLabel(data.employmentStatus))
    }

    @Test fun tenureComputed() {
        val now = Calendar.getInstance().apply {
            set(2026, Calendar.DECEMBER, 31)
        }
        assertEquals("3 tahun 8 bulan",
            tenureLabel("2023-04-01", null, now))
        assertEquals("5 bulan", tenureLabel("2026-07-15", null, now))
        assertNull(tenureLabel(null, null, now))
        assertNull(tenureLabel("bukan-tanggal", null, now))
    }
}
