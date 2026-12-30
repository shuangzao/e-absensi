package app.nezha.absensi.mobile.ui.notification
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.AppNotification
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
@HiltViewModel class NotificationViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _state = MutableStateFlow<UiState<List<AppNotification>>>(UiState.Loading)
    val state: StateFlow<UiState<List<AppNotification>>> = _state
    init {
        repo.cachedNotifications().takeIf { it.isNotEmpty() }
            ?.let { _state.value = UiState.Success(it) }
        refresh()
    }
    fun refresh() { viewModelScope.launch {
        runCatching { repo.notifications() }
            .onSuccess { _state.value = UiState.Success(it) }
            .onFailure { e ->
                if (_state.value !is UiState.Success)
                    _state.value = UiState.Error(e.userMessage())
            }
    } }
    fun markAllRead(onDone: () -> Unit) { viewModelScope.launch {
        runCatching { repo.markNotificationsRead() }
            .onSuccess {
                (_state.value as? UiState.Success)?.let { current ->
                    _state.value = UiState.Success(
                        current.data.map { it.copy(read = true) })
                }
                onDone()
            }
            .onFailure { refresh() }
    } }
}
