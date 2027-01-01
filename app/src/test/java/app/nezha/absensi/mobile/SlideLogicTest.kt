package app.nezha.absensi.mobile
import app.nezha.absensi.mobile.ui.common.SlideLogic
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SlideLogicTest {
    @Test fun threshold86() {
        assertFalse(SlideLogic.shouldComplete(0f))
        assertFalse(SlideLogic.shouldComplete(0.85f))
        assertTrue(SlideLogic.shouldComplete(0.86f))
        assertTrue(SlideLogic.shouldComplete(1f))
    }
}
