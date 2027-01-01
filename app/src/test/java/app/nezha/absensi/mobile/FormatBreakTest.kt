package app.nezha.absensi.mobile
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.core.util.OutsideHours
import java.util.Calendar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FormatBreakTest {
    @Test fun breakSameDay() {
        assertEquals(45L, Format.minutesBetween(
            "2026-12-30 12:00:00", "2026-12-30 12:45:00"))
    }
    @Test fun breakCrossMidnightFullTimestamp() {
        assertEquals(20L, Format.minutesBetween(
            "2026-12-30T23:50:00+07:00", "2026-12-31T00:10:00+07:00"))
    }
    @Test fun breakCrossMidnightPlainTime() {
        assertEquals(20L, Format.minutesBetween("23:50", "00:10"))
    }
    @Test fun breakCrossMidnightSameDate() {
        assertEquals(35L, Format.minutesBetween(
            "2026-12-30 23:45:00", "2026-12-30 00:20:00"))
    }
    @Test fun fractionalAndOffsetWithoutColon() {
        assertEquals(30L, Format.minutesBetween(
            "2026-12-30T12:00:00.123456+0700",
            "2026-12-30T12:30:00.999Z".replace("Z", "+07:00")))
    }
    @Test fun zuluTimestamp() {
        val a = Format.epochMillis("2026-12-30T05:00:00Z")
        val b = Format.epochMillis("2026-12-30T12:00:00+07:00")
        assertEquals(a, b)
    }
    @Test fun garbageIsNullNotCrash() {
        assertNull(Format.epochMillis("bukan tanggal"))
        assertNull(Format.minutesBetween("xx", "yy"))
        assertNull(Format.minutesBetween(null, "12:00"))
    }
    @Test fun breakTextNeverEmpty() {
        assertEquals("45 menit", Format.breakDurationText(45, null, null))
        assertEquals("20 menit", Format.breakDurationText(null, "23:50", "00:10"))
        assertEquals("Sedang istirahat",
            Format.breakDurationText(null, "12:00", null))
        assertEquals("Belum istirahat",
            Format.breakDurationText(null, null, null))
    }
    @Test fun durationHumanText() {
        assertEquals("37 menit", Format.duration(37))
        assertEquals("5 jam 37 menit", Format.duration(337))
        assertEquals("5 jam", Format.duration(300))
        assertEquals("1 jam", Format.duration(60))
        assertEquals("1 hari 1 jam", Format.duration(1500))
        assertEquals("–", Format.duration(null))
    }
    @Test fun approvalBadgeText() {
        assertEquals("Menunggu persetujuan atasan",
            Format.approvalBadge("pending"))
        assertTrue(Format.approvalExplain("pending")!!
            .contains("belum final"))
        assertNull(Format.approvalBadge(null))
    }

    private fun at(hour: Int, minute: Int): Calendar =
        Calendar.getInstance().apply {
            set(Calendar.HOUR_OF_DAY, hour); set(Calendar.MINUTE, minute)
            set(Calendar.SECOND, 0); set(Calendar.MILLISECOND, 0)
        }

    @Test fun dayShiftWindows() {
        // Masuk 07:00-16:00: 06:30 normal, 04:00 luar jam.
        assertFalse(OutsideHours.reasonRequired(true, "07:00", "16:00", false, at(6, 30)))
        assertTrue(OutsideHours.reasonRequired(true, "07:00", "16:00", false, at(4, 0)))
        // Pulang 16:30 normal; 13:54 pulang awal (bukan luar jam,
        // tanpa alasan wajib); 20:00 luar jam.
        assertFalse(OutsideHours.reasonRequired(false, "07:00", "16:00", false, at(16, 30)))
        assertEquals(OutsideHours.Kind.EARLY_LEAVE,
            OutsideHours.classify(false, "08:00", "17:00", false, at(13, 54)))
        assertFalse(OutsideHours.reasonRequired(false, "08:00", "17:00", false, at(13, 54)))
        assertTrue(OutsideHours.reasonRequired(false, "07:00", "16:00", false, at(20, 0)))
        // Masuk tepat waktu normal, masuk libur luar jam, pulang
        // tepat waktu pada hari libur tidak ditanya alasan lagi.
        assertEquals(OutsideHours.Kind.NORMAL,
            OutsideHours.classify(true, "08:00", "17:00", false, at(8, 0)))
        assertEquals(OutsideHours.Kind.OUTSIDE,
            OutsideHours.classify(true, "08:00", "17:00", true, at(8, 0)))
        assertEquals(OutsideHours.Kind.NORMAL,
            OutsideHours.classify(false, "08:00", "17:00", true, at(17, 0)))
    }
    @Test fun nightShiftCrossMidnight() {
        assertTrue(OutsideHours.isNightShift("22:00", "06:00"))
        // Masuk 21:30 & 23:00 normal; 18:00 luar jam.
        assertFalse(OutsideHours.reasonRequired(true, "22:00", "06:00", false, at(21, 30)))
        assertFalse(OutsideHours.reasonRequired(true, "22:00", "06:00", false, at(23, 0)))
        assertTrue(OutsideHours.reasonRequired(true, "22:00", "06:00", false, at(18, 0)))
        // Pulang 05:30/06:30 normal; 03:00 pulang awal; 08:00 dan
        // 12:00 siang luar jam.
        assertFalse(OutsideHours.reasonRequired(false, "22:00", "06:00", false, at(5, 30)))
        assertFalse(OutsideHours.reasonRequired(false, "22:00", "06:00", false, at(6, 30)))
        assertTrue(OutsideHours.reasonRequired(false, "22:00", "06:00", false, at(8, 0)))
        assertEquals(OutsideHours.Kind.EARLY_LEAVE,
            OutsideHours.classify(false, "22:00", "06:00", false, at(3, 0)))
        assertTrue(OutsideHours.reasonRequired(false, "22:00", "06:00", false, at(12, 0)))
    }
    @Test fun holidayCheckInOutside() {
        assertTrue(OutsideHours.reasonRequired(true, "07:00", "16:00", true, at(7, 0)))
        assertFalse(OutsideHours.reasonRequired(false, "07:00", "16:00", true, at(16, 0)))
    }
}
