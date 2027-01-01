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
    private val _busy = MutableStateFlow(false)
    val busy: StateFlow<Boolean> = _busy
    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message
    fun clearMessage() { _message.value = null }
    init {
        repo.cachedNotifications().takeIf { it.isNotEmpty() }
            ?.let { _state.value = UiState.Success(it) }
        refresh()
    }
    private var refreshJob: kotlinx.coroutines.Job? = null
    fun refresh(onDone: () -> Unit = {}) {
        val running = refreshJob
        if (running?.isActive == true) {
            viewModelScope.launch { running.join(); onDone() }; return
        }
        refreshJob = viewModelScope.launch {
            try { refreshNow() } finally { onDone() }
        }
    }
    private suspend fun refreshNow() {

        runCatching { repo.notifications() }
            .onSuccess { _state.value = UiState.Success(it) }
            .onFailure { e ->
                if (_state.value !is UiState.Success)
                    _state.value = UiState.Error(e.userMessage())
                else _message.value =
                    "Gagal memperbarui notifikasi: ${e.userMessage()}"
            }
    }
    /** Tandai satu notifikasi terbaca saat dibuka (optimistic). */
    fun markOneRead(item: AppNotification) {
        if (item.read || item.id <= 0) return
        (_state.value as? UiState.Success)?.let { ui ->
            _state.value = UiState.Success(ui.data.map {
                if (it.id == item.id) it.copy(read = true) else it
            })
        }
        viewModelScope.launch {
            runCatching { repo.markNotificationRead(item.id) }
                .onFailure { refresh() }
        }
    }
    fun markAllRead(onDone: () -> Unit) {
        if (_busy.value) return
        _busy.value = true
        val before = (_state.value as? UiState.Success)?.data
        // Optimistic: semua langsung terlihat terbaca tanpa refresh.
        before?.let { _state.value = UiState.Success(it.map { n -> n.copy(read = true) }) }
        viewModelScope.launch {
            runCatching { repo.markNotificationsRead() }
                .onSuccess { onDone() }
                .onFailure {
                    before?.let { _state.value = UiState.Success(it) }
                    refresh()
                }
            _busy.value = false
        }
    }
}
