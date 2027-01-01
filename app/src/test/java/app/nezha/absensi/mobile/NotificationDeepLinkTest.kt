package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.AppNotification
import app.nezha.absensi.mobile.ui.hr.HrFeature
import app.nezha.absensi.mobile.ui.notification.NotificationRouter
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NotificationDeepLinkTest {
    private fun dest(item: AppNotification) =
        NotificationRouter.destination(item)

    @Test fun targetTypeMenang() {
        val d = dest(AppNotification(type = "approval",
            targetType = "reimbursements", targetId = 9,
            title = "Reimbursement disetujui"))
        assertTrue(d is NotificationRouter.Destination.HrList)
        d as NotificationRouter.Destination.HrList
        assertEquals(HrFeature.REIMBURSEMENTS, d.feature)
        assertEquals(9L, d.targetId)
    }

    @Test fun absensiKeRiwayat() {
        assertEquals(NotificationRouter.Destination.History,
            dest(AppNotification(type = "attendance",
                title = "Absen masuk berhasil",
                body = "Absen masuk tercatat pukul 13:52:02 WIB (telat 5 jam 37 menit).")))
    }

    @Test fun izinDanLemburKePengajuan() {
        assertEquals(NotificationRouter.Destination.Request(true),
            dest(AppNotification(type = "leave", title = "Pengajuan terkirim")))
        assertEquals(NotificationRouter.Destination.Request(false),
            dest(AppNotification(type = "overtime", title = "Lembur disetujui")))
    }

    @Test fun lamaTanpaTargetDariJudul() {
        val d = dest(AppNotification(type = "approval",
            title = "Pengumuman baru", body = "Libur bersama"))
        assertTrue(d is NotificationRouter.Destination.HrList)
        assertEquals(HrFeature.ANNOUNCEMENTS,
            (d as NotificationRouter.Destination.HrList).feature)
        assertEquals(NotificationRouter.Destination.Payslips,
            dest(AppNotification(type = "system", title = "Slip gaji terbit")))
        assertEquals(NotificationRouter.Destination.ShiftSwaps,
            dest(AppNotification(type = "system", title = "Permintaan tukar shift")))
    }

    @Test fun jamNotifikasiWib() {
        // created_at UTC naive 06:52 = 13:52 WIB.
        assertEquals("1 Jan 2027 · 13:52",
            Format.notificationDateTime("2027-01-01 06:52:02"))
    }

    @Test fun durasiLamaManusiawi() {
        assertEquals("telat 5 jam 37 menit",
            Format.humanizeMinutesInText("telat 337 menit"))
        assertEquals("telat 37 menit",
            Format.humanizeMinutesInText("telat 37 menit"))
    }
}
