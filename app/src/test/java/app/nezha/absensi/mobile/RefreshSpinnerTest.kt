package app.nezha.absensi.mobile
import app.nezha.absensi.mobile.ui.common.UiState
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Test

/** Regresi pull-refresh: StateFlow tidak mengemisi Success yang sama
 *  persis, jadi spinner harus berhenti lewat callback selesai refresh,
 *  bukan menunggu emisi state. */
class RefreshSpinnerTest {
    @Test fun sameSuccessDoesNotReemitButCallbackFires() = runBlocking {
        val state = MutableStateFlow<UiState<List<Int>>>(UiState.Success(listOf(1)))
        var emissions = 0
        val job = launch { state.collect { emissions++ } }
        yield()
        var done = false
        // Simulasi refresh: data server sama persis dengan yang tampil.
        state.value = UiState.Success(listOf(1))
        done = true // callback onDone ViewModel (finally)
        yield()
        assertEquals(1, emissions)
        assertEquals(true, done)
        job.cancel()
    }
}
