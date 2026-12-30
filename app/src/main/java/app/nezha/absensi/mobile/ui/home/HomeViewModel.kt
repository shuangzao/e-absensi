package app.nezha.absensi.mobile.ui.home
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.core.location.Fix
import app.nezha.absensi.mobile.data.OfflineQueuedException
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Dashboard
import app.nezha.absensi.mobile.data.model.Office
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import com.google.gson.JsonArray
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

@HiltViewModel class HomeViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _state = MutableStateFlow<UiState<Dashboard>>(UiState.Loading)
    val state: StateFlow<UiState<Dashboard>> = _state
    private val _message = MutableStateFlow<Pair<String, Boolean>?>(null)
    val message: StateFlow<Pair<String, Boolean>?> = _message
    private val _submitting = MutableStateFlow(false)
    val submitting: StateFlow<Boolean> = _submitting
    @Volatile var office: Office? = null
        private set
    /** (menunggu, ditolak) antrean absen offline. */
    private val _queue = MutableStateFlow(0 to 0)
    val queue: StateFlow<Pair<Int, Int>> = _queue
    fun refreshQueue() {
        _queue.value = repo.offlineQueue.pendingCount() to
            repo.offlineQueue.rejectedCount()
    }
    fun queueEvents() = repo.offlineQueue.all()
    fun clearRejectedQueue() {
        repo.offlineQueue.clearRejected(); refreshQueue()
    }
    /** Sinkronkan antrean offline; hasil ditampilkan, lalu dashboard segar. */
    fun syncQueue() {
        viewModelScope.launch {
            runCatching { repo.syncOfflineQueue() }
                .onSuccess { summary ->
                    refreshQueue()
                    summary.message()?.let {
                        _message.value = it to summary.rejected.isEmpty()
                    }
                    if (summary.changed) refresh()
                }
                .onFailure {
                    refreshQueue()
                    _message.value =
                        "Sinkronisasi gagal. Antrean tetap tersimpan di HP." to false
                }
        }
    }

    init {
        // Cache dulu: beranda tampil seketika, lalu disegarkan server.
        repo.cachedDashboard()?.let { _state.value = UiState.Success(it); office = it.office }
        refreshQueue()
        refresh()
    }
    fun refresh() {
        // Dashboard refresh sekaligus mencoba mengirim antrean offline.
        viewModelScope.launch {
            runCatching { repo.syncOfflineQueue() }
                .onSuccess { summary ->
                    refreshQueue()
                    summary.message()?.let {
                        _message.value = it to summary.rejected.isEmpty()
                    }
                }
        }
        viewModelScope.launch {
            runCatching { repo.dashboard() }
                .onSuccess { dash ->
                    office = dash.office ?: office
                    _state.value = UiState.Success(dash)
                    if (office?.lat == null) loadOfficeFallback()
                }
                .onFailure { e ->
                    if (_state.value !is UiState.Success)
                        _state.value = UiState.Error(e.userMessage())
                    else _message.value = e.userMessage() to false
                }
        }
    }
    private fun loadOfficeFallback() {
        viewModelScope.launch {
            val cached = repo.cachedOffices().firstOrNull()
            if (cached != null) office = cached
            runCatching { repo.offices() }.onSuccess { list ->
                list.firstOrNull()?.let { office = it }
            }
        }
    }
    /** Cek pendaftaran wajah sebelum absen masuk.
     *  true = terdaftar, false = belum (arahkan daftar),
     *  null = tidak bisa memeriksa (server yang memutuskan saat kirim). */
    suspend fun faceEnrolled(): Boolean? =
        runCatching { repo.faceStatus().enrolled }.getOrNull()

    fun submitBreak(start: Boolean) {
        if (_submitting.value) return
        _submitting.value = true
        viewModelScope.launch {
            runCatching {
                if (start) repo.breakStart() else repo.breakEnd()
            }.onSuccess {
                _message.value =
                    (if (start) "Istirahat dimulai" else "Istirahat selesai") to true
                refresh()
            }.onFailure { e ->
                refreshQueue()
                _message.value = e.userMessage() to false
            }
            _submitting.value = false
        }
    }
    fun submitAttendance(checkIn: Boolean, fix: Fix, selfie: String?, note: String?,
                         faceTemplate: JsonArray? = null,
                         outsideReason: String? = null,
                         onDone: () -> Unit) {
        if (_submitting.value) return
        _submitting.value = true
        viewModelScope.launch {
            runCatching {
                if (checkIn) repo.checkIn(fix, selfie, note, faceTemplate, outsideReason)
                else repo.checkOut(fix, selfie, note, faceTemplate, outsideReason)
            }.onSuccess {
                _message.value =
                    (if (checkIn) "Absen masuk tercatat" else "Absen pulang tercatat") to true
                onDone(); refresh()
            }.onFailure { e ->
                refreshQueue()
                if (e is OfflineQueuedException) onDone()
                _message.value = e.userMessage() to false
            }
            _submitting.value = false
        }
    }
    fun clearMessage() { _message.value = null }
}
