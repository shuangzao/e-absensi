package app.nezha.absensi.mobile.ui.swap
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Colleague
import app.nezha.absensi.mobile.data.model.ShiftSwap
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

@HiltViewModel class ShiftSwapViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _state = MutableStateFlow<UiState<List<ShiftSwap>>>(UiState.Loading)
    val state: StateFlow<UiState<List<ShiftSwap>>> = _state
    private val _colleagues = MutableStateFlow<List<Colleague>>(emptyList())
    val colleagues: StateFlow<List<Colleague>> = _colleagues
    private val _message = MutableStateFlow<Pair<String, Boolean>?>(null)
    val message: StateFlow<Pair<String, Boolean>?> = _message
    private val _submitting = MutableStateFlow(false)
    val submitting: StateFlow<Boolean> = _submitting
    init {
        repo.cachedShiftSwaps().takeIf { it.isNotEmpty() }
            ?.let { _state.value = UiState.Success(it) }
        _colleagues.value = repo.cachedColleagues()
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
            runCatching { repo.shiftSwaps() }
                .onSuccess { _state.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_state.value !is UiState.Success)
                        _state.value = UiState.Error(e.userMessage())
                    else _message.value = e.userMessage() to false
                }
        }
        launch {
            runCatching { repo.colleagues() }
                .onSuccess { _colleagues.value = it }
        }
    }
    fun submit(colleagueId: Long, date: String, reason: String,
               attachment: app.nezha.absensi.mobile.data.model.Attachment? = null) {
        if (_submitting.value) return
        _submitting.value = true
        val temp = ShiftSwap(id = -System.currentTimeMillis(),
            targetId = colleagueId,
            targetName = _colleagues.value.firstOrNull { it.id == colleagueId }?.name,
            date = date, reason = reason, status = "pending", incoming = false)
        val before = (_state.value as? UiState.Success)?.data ?: emptyList()
        _state.value = UiState.Success(listOf(temp) + before)
        viewModelScope.launch {
            runCatching { repo.createShiftSwap(colleagueId, date, reason, attachment) }
                .onSuccess {
                    _message.value = "Permintaan tukar shift terkirim" to true
                    refresh()
                }
                .onFailure {
                    _state.value = UiState.Success(before)
                    _message.value = it.userMessage() to false
                }
            _submitting.value = false
        }
    }
    fun respond(swap: ShiftSwap, accept: Boolean) {
        if (_submitting.value) return
        _submitting.value = true
        val before = (_state.value as? UiState.Success)?.data ?: emptyList()
        _state.value = UiState.Success(before.map {
            if (it.id == swap.id) it.copy(
                status = if (accept) "approved" else "rejected") else it
        })
        viewModelScope.launch {
            runCatching { repo.respondShiftSwap(swap.id, accept) }
                .onSuccess {
                    _message.value = (if (accept)
                        "Tukar shift diterima" else "Tukar shift ditolak") to true
                    refresh()
                }
                .onFailure {
                    _state.value = UiState.Success(before)
                    _message.value = it.userMessage() to false
                }
            _submitting.value = false
        }
    }
    fun clearMessage() { _message.value = null }
}
