package app.nezha.absensi.mobile.ui.report
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.MonthlyReport
import app.nezha.absensi.mobile.data.model.Recap
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale
import app.nezha.absensi.mobile.data.model.Payroll
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
@HiltViewModel class ReportViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _report = MutableStateFlow<UiState<MonthlyReport>>(UiState.Loading)
    val report: StateFlow<UiState<MonthlyReport>> = _report
    private val _payroll = MutableStateFlow<UiState<Payroll?>>(UiState.Loading)
    val payroll: StateFlow<UiState<Payroll?>> = _payroll
    private val _recap = MutableStateFlow<Recap?>(null)
    val recap: StateFlow<Recap?> = _recap
    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message
    fun clearMessage() { _message.value = null }
    fun currentMonth(): String =
        SimpleDateFormat("yyyy-MM", Locale.US).format(Calendar.getInstance().time)
    init {
        repo.cachedReport()?.let { _report.value = UiState.Success(it) }
        _recap.value = repo.cachedRecap(currentMonth())
        repo.cachedPayroll()?.let { _payroll.value = UiState.Success(it) }
        refresh()
    }
    private var refreshJob: kotlinx.coroutines.Job? = null
    fun refresh(onDone: () -> Unit = {}) {
        // Spinner pull-refresh berhenti dari callback ini, bukan dari
        // emisi StateFlow: data yang sama persis tidak mengemisi ulang,
        // jadi spinner lama bisa berputar tanpa henti.
        val running = refreshJob
        if (running?.isActive == true) {
            viewModelScope.launch { running.join(); onDone() }; return
        }
        refreshJob = viewModelScope.launch {
            try { refreshNow() } finally { onDone() }
        }
    }
    private suspend fun refreshNow() = kotlinx.coroutines.coroutineScope {
        launch {
            runCatching { repo.recap(currentMonth()) }
                .onSuccess { _recap.value = it }
                .onFailure { e ->
                    // Rekap gagal: laporan bulanan tetap cadangan, tapi
                    // kegagalan tetap bersinyal bila cache tampil.
                    if (_recap.value != null)
                        _message.value =
                            "Gagal memperbarui rekap: ${e.userMessage()}"
                }
        }
        launch {
            runCatching { repo.monthlyReport() }
                .onSuccess { _report.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_report.value !is UiState.Success)
                        _report.value = UiState.Error(e.userMessage())
                    else _message.value =
                        "Gagal memperbarui laporan: ${e.userMessage()}"
                }
        }
        launch {
            runCatching { repo.payroll() }
                .onSuccess { _payroll.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_payroll.value !is UiState.Success)
                        _payroll.value = UiState.Error(e.userMessage())
                    else _message.value =
                        "Gagal memperbarui payroll: ${e.userMessage()}"
                }
        }
    }
}
