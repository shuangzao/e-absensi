package app.nezha.absensi.mobile.ui.face
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.FaceStatus
import app.nezha.absensi.mobile.ui.common.userMessage
import com.google.gson.JsonArray
import com.google.gson.JsonObject
import dagger.hilt.android.lifecycle.HiltViewModel
import javax.inject.Inject
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

@HiltViewModel class FaceViewModel @Inject constructor(
    private val repo: Repository) : ViewModel() {
    sealed interface EnrollState {
        data object Idle : EnrollState
        data object Sending : EnrollState
        data object Done : EnrollState
        /** Ganti wajah terkirim, menunggu persetujuan admin. */
        data class Pending(val message: String) : EnrollState
        data class Error(val message: String) : EnrollState
    }
    private val _enroll = MutableStateFlow<EnrollState>(EnrollState.Idle)
    val enroll: StateFlow<EnrollState> = _enroll
    private val _status = MutableStateFlow<FaceStatus?>(null)
    val status: StateFlow<FaceStatus?> = _status

    fun loadStatus() {
        viewModelScope.launch {
            runCatching { repo.faceStatus() }
                .onSuccess { _status.value = it }
            // Gagal memuat status: layar memakai mode bawaan (PIN baru
            // bila dari gate, PIN lama bila ganti dari profil).
        }
    }
    fun enroll(template: JsonArray, detail: JsonObject?, selfieBase64: String?,
               pin: String?) {
        if (_enroll.value == EnrollState.Sending) return
        _enroll.value = EnrollState.Sending
        viewModelScope.launch {
            _enroll.value = runCatching {
                val result = repo.faceEnroll(template, detail, selfieBase64, pin)
                if (result.pendingApproval) EnrollState.Pending(
                    result.message
                        ?: "Ganti wajah terkirim dan menunggu persetujuan admin. " +
                            "Wajah lama tetap aktif sampai disetujui.")
                else EnrollState.Done
            }.getOrElse { EnrollState.Error(it.userMessage()) }
        }
    }
    fun resetEnroll() { _enroll.value = EnrollState.Idle }
}
