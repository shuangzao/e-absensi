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
            }
    } }
    fun logout(onDone: () -> Unit) { viewModelScope.launch {
        repo.logout(); onDone()
    } }
}
