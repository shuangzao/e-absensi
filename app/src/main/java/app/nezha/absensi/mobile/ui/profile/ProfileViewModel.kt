package app.nezha.absensi.mobile.ui.profile
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Dashboard
import app.nezha.absensi.mobile.data.model.FaceStatus
import app.nezha.absensi.mobile.data.model.User
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
@HiltViewModel class ProfileViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _state = MutableStateFlow<UiState<Pair<User, Dashboard?>>>(UiState.Loading)
    val state: StateFlow<UiState<Pair<User, Dashboard?>>> = _state
    private val _face = MutableStateFlow<FaceStatus?>(null)
    val face: StateFlow<FaceStatus?> = _face
    private val _saving = MutableStateFlow(false)
    val saving: StateFlow<Boolean> = _saving
    private val _message = MutableStateFlow<Pair<String, Boolean>?>(null)
    val message: StateFlow<Pair<String, Boolean>?> = _message
    fun clearMessage() { _message.value = null }
    init {
        repo.cachedMe()?.let {
            _state.value = UiState.Success(it to repo.cachedDashboard()) }
        refresh()
    }
    fun refresh() { viewModelScope.launch {
        runCatching {
            val user = repo.me()
            val dash = runCatching { repo.dashboard() }.getOrNull()
            user to dash
        }.onSuccess {
            _state.value = UiState.Success(it)
            viewModelScope.launch {
                runCatching { repo.faceStatus() }
                    .onSuccess { status -> _face.value = status }
            }
        }
            .onFailure { e ->
                if (_state.value !is UiState.Success)
                    _state.value = UiState.Error(e.userMessage())
                else _message.value =
                    "Gagal memperbarui profil: ${e.userMessage()}" to false
            }
    } }
    /**
     * Simpan edit profil: PATCH api/me lalu POST avatar bila ada foto
     * baru. Sukses -> state segar + pesan; gagal -> pesan error dan
     * sheet tetap terbuka (fragment yang memutuskan).
     */
    fun saveProfile(name: String, phone: String, address: String,
                    avatarBase64: String?, avatarMime: String,
                    onDone: (Boolean) -> Unit) {
        if (_saving.value) return
        _saving.value = true
        viewModelScope.launch {
            runCatching {
                var user = repo.updateProfile(name, phone, address)
                if (!avatarBase64.isNullOrBlank())
                    user = repo.uploadAvatar(avatarBase64, avatarMime)
                val dash = runCatching { repo.dashboard() }.getOrNull()
                    ?: (_state.value as? UiState.Success)?.data?.second
                user to dash
            }.onSuccess {
                _state.value = UiState.Success(it)
                _message.value = "Profil tersimpan" to true
                onDone(true)
            }.onFailure { e ->
                _message.value = e.userMessage() to false
                onDone(false)
            }
            _saving.value = false
        }
    }
    fun logout(onDone: () -> Unit) { viewModelScope.launch {
        repo.logout(); onDone()
    } }
}
