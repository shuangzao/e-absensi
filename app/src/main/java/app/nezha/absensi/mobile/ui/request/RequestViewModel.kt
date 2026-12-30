package app.nezha.absensi.mobile.ui.request
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.LeaveRequest
import app.nezha.absensi.mobile.data.model.OvertimeRequest
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
@HiltViewModel class RequestViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _leaves = MutableStateFlow<UiState<List<LeaveRequest>>>(UiState.Loading)
    val leaves: StateFlow<UiState<List<LeaveRequest>>> = _leaves
    private val _overtimes = MutableStateFlow<UiState<List<OvertimeRequest>>>(UiState.Loading)
    val overtimes: StateFlow<UiState<List<OvertimeRequest>>> = _overtimes
    private val _message = MutableStateFlow<Pair<String, Boolean>?>(null)
    val message: StateFlow<Pair<String, Boolean>?> = _message
    init {
        repo.cachedLeaves().takeIf { it.isNotEmpty() }
            ?.let { _leaves.value = UiState.Success(it) }
        repo.cachedOvertimes().takeIf { it.isNotEmpty() }
            ?.let { _overtimes.value = UiState.Success(it) }
        refresh()
    }
    fun refresh() {
        viewModelScope.launch {
            runCatching { repo.leaves() }
                .onSuccess { _leaves.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_leaves.value !is UiState.Success)
                        _leaves.value = UiState.Error(e.userMessage())
                }
        }
        viewModelScope.launch {
            runCatching { repo.overtimes() }
                .onSuccess { _overtimes.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_overtimes.value !is UiState.Success)
                        _overtimes.value = UiState.Error(e.userMessage())
                }
        }
    }
    fun submitLeave(type: String, start: String, end: String, reason: String) {
        viewModelScope.launch {
            runCatching { repo.createLeave(type, start, end, reason) }
                .onSuccess {
                    _message.value = "Pengajuan izin/cuti terkirim" to true; refresh()
                }
                .onFailure { _message.value = it.userMessage() to false }
        }
    }
    fun submitOvertime(date: String, start: String, end: String, reason: String) {
        viewModelScope.launch {
            runCatching { repo.createOvertime(date, start, end, reason) }
                .onSuccess {
                    _message.value = "Pengajuan lembur terkirim" to true; refresh()
                }
                .onFailure { _message.value = it.userMessage() to false }
        }
    }
    fun clearMessage() { _message.value = null }
}
