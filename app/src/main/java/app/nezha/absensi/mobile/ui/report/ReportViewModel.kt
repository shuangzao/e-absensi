package app.nezha.absensi.mobile.ui.report
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.MonthlyReport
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
    init {
        repo.cachedReport()?.let { _report.value = UiState.Success(it) }
        repo.cachedPayroll()?.let { _payroll.value = UiState.Success(it) }
        refresh()
    }
    fun refresh() {
        viewModelScope.launch {
            runCatching { repo.monthlyReport() }
                .onSuccess { _report.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_report.value !is UiState.Success)
                        _report.value = UiState.Error(e.userMessage())
                }
        }
        viewModelScope.launch {
            runCatching { repo.payroll() }
                .onSuccess { _payroll.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_payroll.value !is UiState.Success)
                        _payroll.value = UiState.Error(e.userMessage())
                }
        }
    }
}
