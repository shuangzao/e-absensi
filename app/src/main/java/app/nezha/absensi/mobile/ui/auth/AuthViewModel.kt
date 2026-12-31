package app.nezha.absensi.mobile.ui.auth
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.User
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.userMessage
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
@HiltViewModel class AuthViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    private val _state = MutableStateFlow<UiState<User>?>(null)
    val state: StateFlow<UiState<User>?> = _state
    fun login(email: String, password: String) = run { repo.login(email, password) }
    fun google(idToken: String) = run { repo.googleLogin(idToken) }
    private val _registration = MutableStateFlow<UiState<String>?>(null)
    val registration: StateFlow<UiState<String>?> = _registration
    fun register(name: String, email: String, password: String) {
        viewModelScope.launch {
            _registration.value = UiState.Loading
            _registration.value = runCatching {
                UiState.Success(repo.register(name, email, password))
            }.getOrElse { UiState.Error(it.userMessage(context = "login")) }
        }
    }
    private fun run(block: suspend () -> User) { viewModelScope.launch {
        _state.value = UiState.Loading
        _state.value = runCatching { UiState.Success(block()) }
            .getOrElse { UiState.Error(it.userMessage(context = "login")) }
    } }
}
