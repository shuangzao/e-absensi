package app.nezha.absensi.mobile.ui.home
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.core.location.Fix
import app.nezha.absensi.mobile.data.OfflineQueuedException
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Dashboard
import app.nezha.absensi.mobile.data.model.Office
import app.nezha.absensi.mobile.data.model.TodayAttendance
import app.nezha.absensi.mobile.core.util.Format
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
        if (_submitting.value) return
        _submitting.value = true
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
            _submitting.value = false
        }
    }

    init {
        // Cache dulu: beranda tampil seketika, lalu disegarkan server.
        repo.cachedDashboard()?.let { _state.value = UiState.Success(it); office = it.office }
        refreshQueue()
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
            runCatching { repo.syncOfflineQueue() }
                .onSuccess { summary ->
                    refreshQueue()
                    summary.message()?.let {
                        _message.value = it to summary.rejected.isEmpty()
                    }
                }
        }
        launch {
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
        // Optimistic: status istirahat di beranda berubah seketika.
        val before = (_state.value as? UiState.Success)?.data
        before?.let { dash ->
            val today = dash.today ?: TodayAttendance()
            _state.value = UiState.Success(dash.copy(today = if (start)
                today.copy(breakStart = Format.isoNow(), breakEnd = null,
                    breakMinutes = null, onBreak = true)
            else {
                val end = Format.isoNow()
                // Optimistic durasi langsung terisi (termasuk lewat
                // tengah malam), bukan kosong menunggu refresh server.
                today.copy(breakEnd = end, onBreak = false,
                    breakMinutes = Format.minutesBetween(today.breakStart, end)
                        ?: today.breakMinutes)
            }))
        }
        viewModelScope.launch {
            runCatching {
                if (start) repo.breakStart() else repo.breakEnd()
            }.onSuccess {
                _message.value =
                    (if (start) "Istirahat dimulai" else "Istirahat selesai") to true
                refresh()
            }.onFailure { e ->
                before?.let { _state.value = UiState.Success(it) }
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
        // Optimistic: status absen hari ini langsung berubah di beranda.
        val before = (_state.value as? UiState.Success)?.data
        before?.let { dash ->
            val today = dash.today ?: TodayAttendance()
            val approval = if (!outsideReason.isNullOrBlank()) "pending"
                else today.approvalStatus
            _state.value = UiState.Success(dash.copy(today = if (checkIn)
                today.copy(checkIn = Format.isoNow(),
                    approvalStatus = approval, outsideReason = outsideReason
                        ?: today.outsideReason)
            else today.copy(checkOut = Format.isoNow(),
                approvalStatus = approval, outsideReason = outsideReason
                    ?: today.outsideReason)))
        }
        viewModelScope.launch {
            runCatching {
                if (checkIn) repo.checkIn(fix, selfie, note, faceTemplate, outsideReason)
                else repo.checkOut(fix, selfie, note, faceTemplate, outsideReason)
            }.onSuccess {
                _message.value = (when {
                    !outsideReason.isNullOrBlank() ->
                        "Absen terkirim, menunggu persetujuan atasan (belum final)"
                    checkIn -> "Absen masuk tercatat"
                    else -> "Absen pulang tercatat"
                }) to outsideReason.isNullOrBlank()
                onDone(); refresh()
            }.onFailure { e ->
                // Antrean offline: status optimistic dipertahankan karena
                // absen tersimpan dan akan terkirim; penolakan server rollback.
                if (e !is OfflineQueuedException)
                    before?.let { _state.value = UiState.Success(it) }
                refreshQueue()
                if (e is OfflineQueuedException) onDone()
                _message.value = e.userMessage() to false
            }
            _submitting.value = false
        }
    }
    fun clearMessage() { _message.value = null }
}
