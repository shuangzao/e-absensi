package app.nezha.absensi.mobile.ui.request
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Attachment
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
    /** Aksi kirim sedang jalan: sheet menampilkan spinner di tombol. */
    private val _submitting = MutableStateFlow(false)
    val submitting: StateFlow<Boolean> = _submitting
    init {
        repo.cachedLeaves().takeIf { it.isNotEmpty() }
            ?.let { _leaves.value = UiState.Success(it) }
        repo.cachedOvertimes().takeIf { it.isNotEmpty() }
            ?.let { _overtimes.value = UiState.Success(it) }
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
            runCatching { repo.leaves() }
                .onSuccess { _leaves.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_leaves.value !is UiState.Success)
                        _leaves.value = UiState.Error(e.userMessage())
                    else _message.value =
                        "Gagal memperbarui izin/cuti: ${e.userMessage()}" to false
                }
        }
        launch {
            runCatching { repo.overtimes() }
                .onSuccess { _overtimes.value = UiState.Success(it) }
                .onFailure { e ->
                    if (_overtimes.value !is UiState.Success)
                        _overtimes.value = UiState.Error(e.userMessage())
                    else _message.value =
                        "Gagal memperbarui lembur: ${e.userMessage()}" to false
                }
        }
    }
    fun submitLeave(type: String, start: String, end: String, reason: String,
                    attachment: Attachment? = null) {
        if (_submitting.value) return
        _submitting.value = true
        // Optimistic: pengajuan langsung tampil di daftar tanpa refresh;
        // dicabut lagi bila server menolak, diganti data server saat refresh.
        val temp = LeaveRequest(id = -System.currentTimeMillis(), type = type,
            startDate = start, endDate = end, reason = reason, status = "pending",
            attachmentName = attachment?.name)
        val before = (_leaves.value as? UiState.Success)?.data ?: emptyList()
        _leaves.value = UiState.Success(listOf(temp) + before)
        viewModelScope.launch {
            runCatching { repo.createLeave(type, start, end, reason, attachment) }
                .onSuccess {
                    _message.value = "Pengajuan izin/cuti terkirim" to true; refresh()
                }
                .onFailure {
                    _leaves.value = UiState.Success(before)
                    _message.value = it.userMessage() to false
                }
            _submitting.value = false
        }
    }
    fun submitOvertime(date: String, start: String, end: String, reason: String,
                       attachment: Attachment? = null) {
        if (_submitting.value) return
        _submitting.value = true
        val temp = OvertimeRequest(id = -System.currentTimeMillis(), date = date,
            startTime = start, endTime = end, reason = reason, status = "pending",
            attachmentName = attachment?.name)
        val before = (_overtimes.value as? UiState.Success)?.data ?: emptyList()
        _overtimes.value = UiState.Success(listOf(temp) + before)
        viewModelScope.launch {
            runCatching { repo.createOvertime(date, start, end, reason, attachment) }
                .onSuccess {
                    _message.value = "Pengajuan lembur terkirim" to true; refresh()
                }
                .onFailure {
                    _overtimes.value = UiState.Success(before)
                    _message.value = it.userMessage() to false
                }
            _submitting.value = false
        }
    }
    fun clearMessage() { _message.value = null }
}
