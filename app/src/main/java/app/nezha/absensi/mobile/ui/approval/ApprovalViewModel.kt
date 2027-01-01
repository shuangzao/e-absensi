package app.nezha.absensi.mobile.ui.approval
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.ApprovalItem
import app.nezha.absensi.mobile.data.model.Colleague
import app.nezha.absensi.mobile.data.model.Delegation
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

@HiltViewModel class ApprovalViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _state = MutableStateFlow<UiState<List<ApprovalItem>>>(UiState.Loading)
    val state: StateFlow<UiState<List<ApprovalItem>>> = _state
    private val _message = MutableStateFlow<Pair<String, Boolean>?>(null)
    val message: StateFlow<Pair<String, Boolean>?> = _message
    private val _busy = MutableStateFlow(false)
    val busy: StateFlow<Boolean> = _busy
    init {
        repo.cachedApprovals().takeIf { it.isNotEmpty() }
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

        runCatching { repo.approvals() }
            .onSuccess { _state.value = UiState.Success(it) }
            .onFailure { e ->
                if (_state.value !is UiState.Success)
                    _state.value = UiState.Error(e.userMessage())
                else _message.value = e.userMessage() to false
            }
    }
    fun act(item: ApprovalItem, approve: Boolean, note: String?) {
        if (_busy.value) return
        _busy.value = true
        // Optimistic: item langsung hilang dari antrean; kembali bila gagal.
        val before = (_state.value as? UiState.Success)?.data ?: emptyList()
        _state.value = UiState.Success(
            before.filterNot { it.kind == item.kind && it.id == item.id })
        viewModelScope.launch {
            runCatching { repo.approvalAction(item.kind, item.id, approve, note) }
                .onSuccess {
                    _message.value = (if (approve) "Disetujui" else "Ditolak") +
                        ": ${item.title} ${item.employeeName}" to true
                    refresh()
                }
                .onFailure {
                    _state.value = UiState.Success(before)
                    _message.value = it.userMessage() to false
                }
            _busy.value = false
        }
    }
    fun clearMessage() { _message.value = null }

    // ---- delegasi persetujuan ----
    private var delegationBusy = false

    /**
     * Muat delegasi saya + daftar rekan untuk picker (diri sendiri
     * dikeluarkan). Rekan gagal dimuat -> pakai cache rekan bila ada,
     * delegasi tetap tampil; error hanya bila delegasi gagal.
     */
    fun loadDelegations(
        done: (delegations: List<Delegation>, colleagues: List<Colleague>,
               error: String?) -> Unit
    ) {
        viewModelScope.launch {
            val myId = repo.cachedMe()?.id ?: 0
            val colleagues = runCatching { repo.colleagues() }
                .getOrElse { repo.cachedColleagues() }
                .filter { it.id != myId }
            runCatching { repo.delegations() }
                .onSuccess { done(it, colleagues, null) }
                .onFailure { done(emptyList(), colleagues, it.userMessage()) }
        }
    }

    /** Buat delegasi; [done] null = sukses (sheet tetap terbuka
     *  sampai server menjawab, lalu daftar dimuat ulang). */
    fun createDelegation(delegateId: Long, startsAt: String,
                         endsAt: String, reason: String,
                         done: (error: String?) -> Unit) {
        if (delegationBusy) return
        delegationBusy = true
        viewModelScope.launch {
            runCatching {
                repo.createDelegation(delegateId, startsAt, endsAt, reason)
            }.onSuccess { done(null) }
                .onFailure { done(it.userMessage()) }
            delegationBusy = false
        }
    }

    fun deleteDelegation(id: Long, done: (error: String?) -> Unit) {
        if (delegationBusy) return
        delegationBusy = true
        viewModelScope.launch {
            runCatching { repo.deleteDelegation(id) }
                .onSuccess { done(null) }
                .onFailure { done(it.userMessage()) }
            delegationBusy = false
        }
    }
}
