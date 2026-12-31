package app.nezha.absensi.mobile.ui.holiday
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Holiday
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

@HiltViewModel class HolidayViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _state = MutableStateFlow<UiState<List<Holiday>>>(UiState.Loading)
    val state: StateFlow<UiState<List<Holiday>>> = _state
    /** Bulan tampil (awal bulan). */
    val month: Calendar = Calendar.getInstance().apply {
        set(Calendar.DAY_OF_MONTH, 1)
    }
    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message
    fun clearMessage() { _message.value = null }
    init {
        repo.cachedHolidays(monthKey()).takeIf { it.isNotEmpty() }
            ?.let { _state.value = UiState.Success(it) }
        refresh()
    }
    fun monthKey(): String =
        SimpleDateFormat("yyyy-MM", Locale.US).format(month.time)
    fun monthLabel(): String =
        SimpleDateFormat("MMMM yyyy", Locale("id", "ID")).format(month.time)
            .replaceFirstChar { it.uppercaseChar() }
    fun moveMonth(delta: Int) {
        month.add(Calendar.MONTH, delta)
        val cached = repo.cachedHolidays(monthKey())
        _state.value = if (cached.isNotEmpty()) UiState.Success(cached)
            else UiState.Loading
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
        val key = monthKey()

            runCatching { repo.holidays(key) }
                .onSuccess { if (key == monthKey()) _state.value = UiState.Success(it) }
                .onFailure { e ->
                    if (key != monthKey()) return@onFailure
                    if (_state.value !is UiState.Success)
                        _state.value = UiState.Error(e.userMessage())
                    else _message.value =
                        "Gagal memperbarui kalender libur: ${e.userMessage()}"
                }
    }
}
