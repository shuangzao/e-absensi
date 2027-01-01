package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.ui.hr.PickerTapAction
import app.nezha.absensi.mobile.ui.hr.pickerTapAction
import org.junit.Assert.assertEquals
import org.junit.Test

/** Regresi v0.2.4: pemilih kosong tidak boleh terjebak "Memuat pilihan…". */
class PickerLoadStateTest {
    @Test fun adaDataLangsungBuka() {
        assertEquals(PickerTapAction.OPEN,
            pickerTapAction(itemsEmpty = false, loading = false, loaded = true))
        assertEquals(PickerTapAction.OPEN,
            pickerTapAction(itemsEmpty = false, loading = true, loaded = false))
    }

    @Test fun kosongSaatLoadingMenungguLaluBukaOtomatis() {
        assertEquals(PickerTapAction.WAIT,
            pickerTapAction(itemsEmpty = true, loading = true, loaded = false))
    }

    @Test fun kosongSesudahSelesaiDimuatUlangBukanMemuatTerus() {
        assertEquals(PickerTapAction.LOAD_THEN_OPEN,
            pickerTapAction(itemsEmpty = true, loading = false, loaded = true))
        assertEquals(PickerTapAction.LOAD_THEN_OPEN,
            pickerTapAction(itemsEmpty = true, loading = false, loaded = false))
    }
}
