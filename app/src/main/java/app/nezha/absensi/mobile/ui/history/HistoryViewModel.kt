package app.nezha.absensi.mobile.ui.history
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.AttendanceRecord
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
@HiltViewModel class HistoryViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _state = MutableStateFlow<UiState<List<AttendanceRecord>>>(UiState.Loading)
    val state: StateFlow<UiState<List<AttendanceRecord>>> = _state
    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message
    fun clearMessage() { _message.value = null }
    init {
        repo.cachedHistory().takeIf { it.isNotEmpty() }
            ?.let { _state.value = UiState.Success(it) }
        refresh()
    }
    fun refresh() { viewModelScope.launch {
        runCatching { repo.history() }
            .onSuccess { _state.value = UiState.Success(it) }
            .onFailure { e ->
                if (_state.value !is UiState.Success)
                    _state.value = UiState.Error(e.userMessage())
                else _message.value =
                    "Gagal memperbarui riwayat: ${e.userMessage()}"
            }
    } }
}
