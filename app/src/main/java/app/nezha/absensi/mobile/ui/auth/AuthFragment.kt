package app.nezha.absensi.mobile.ui.auth
import android.os.Bundle
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.isVisible
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.exceptions.NoCredentialException
import androidx.fragment.app.Fragment
import androidx.fragment.app.viewModels
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import app.nezha.absensi.mobile.BuildConfig
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.push.PushNotifications
import app.nezha.absensi.mobile.databinding.FragmentAuthBinding
import app.nezha.absensi.mobile.ui.MainActivity
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.UiState
import app.nezha.absensi.mobile.ui.common.Validate
import app.nezha.absensi.mobile.ui.common.check
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.setTextLoading
import com.google.android.libraries.identity.googleid.GetGoogleIdOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.launch

@AndroidEntryPoint class AuthFragment : Fragment() {
    private var _binding: FragmentAuthBinding? = null
    private val binding get() = _binding!!
    private val viewModel: AuthViewModel by viewModels()
    private var registerMode = false
    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, state: Bundle?): View {
        _binding = FragmentAuthBinding.inflate(inflater, container, false); return binding.root
    }
    override fun onViewCreated(view: View, state: Bundle?) {
        Anim.enter(binding.root)
        // Ambil/simpan token FCM sebelum daftar agar backend bisa
        // mengirim notifikasi diterima/ditolak ke HP ini.
        PushNotifications.fetchToken(requireContext()) { }
        binding.toggleMode.setOnClickListener {
            registerMode = !registerMode
            binding.nameInput.isVisible = registerMode
            binding.submit.text = if (registerMode) "Daftar" else "Masuk"
            binding.toggleMode.text =
                if (registerMode) "Sudah punya akun? Masuk" else "Belum punya akun? Daftar"
            if (registerMode) Anim.enter(binding.nameInput)
        }
        listOf(binding.nameInput, binding.emailInput, binding.passwordInput)
            .forEach { it.clearErrorOnType() }
        binding.submit.setOnClickListener {
            Anim.press(it)
            val email = binding.emailInput.text.toString().trim()
            val password = binding.passwordInput.text.toString()
            val name = binding.nameInput.text.toString().trim()
            when {
                registerMode && !binding.nameInput.check(Validate.name(name)) -> Unit
                !binding.emailInput.check(Validate.email(email)) -> Unit
                !binding.passwordInput.check(
                    Validate.password(password, registerMode)) -> Unit
                registerMode -> viewModel.register(name, email, password)
                else -> viewModel.login(email, password)
            }
        }
        binding.googleButton.setOnClickListener { Anim.press(it); loginWithGoogle() }
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                viewModel.state.collect { ui ->
                    val loading = ui is UiState.Loading
                    binding.submit.setLoading(loading,
                        if (registerMode) "Mendaftar…" else "Masuk…")
                    if (!loading) binding.submit.text =
                        if (registerMode) "Daftar" else "Masuk"
                    binding.googleButton.isEnabled = !loading
                    binding.googleButton.alpha = if (loading) 0.5f else 1f
                    binding.googleLabel.setTextLoading(loading, "Memproses…")
                    binding.toggleMode.isEnabled = !loading
                    when (ui) {
                        is UiState.Success -> {
                            AppToast.show(binding.root, "Selamat datang di E-ABSENSI")
                            (activity as? MainActivity)?.onLoggedIn()
                        }
                        is UiState.Error -> showError(ui.message)
                        else -> binding.error.isVisible = false
                    }
                }
            }
        }
        viewLifecycleOwner.lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                viewModel.registration.collect { ui ->
                    val loading = ui is UiState.Loading
                    if (registerMode) {
                        binding.submit.setLoading(loading, "Mendaftar…")
                        if (!loading) binding.submit.text = "Daftar"
                        binding.toggleMode.isEnabled = !loading
                        binding.googleButton.isEnabled = !loading
                    }
                    when (ui) {
                        is UiState.Success -> {
                            // Belum masuk: kembali ke mode login dan
                            // jelaskan menunggu admin + notifikasi.
                            registerMode = false
                            binding.nameInput.isVisible = false
                            binding.submit.text = "Masuk"
                            binding.toggleMode.text = "Belum punya akun? Daftar"
                            binding.error.isVisible = true
                            binding.error.text = ui.data
                            AppToast.show(binding.root, ui.data)
                        }
                        is UiState.Error -> if (registerMode) showError(ui.message)
                        else -> Unit
                    }
                }
            }
        }
    }
    private fun showError(message: String) {
        binding.error.isVisible = true; binding.error.text = message
        AppToast.show(binding.root, message, success = false)
    }
    /** Login Google via Credential Manager; ID token diverifikasi backend.
     *  Bila web client ID belum dikonfigurasi, pesan jujur, bukan diam. */
    private fun loginWithGoogle() {
        val clientId = BuildConfig.GOOGLE_WEB_CLIENT_ID
        if (clientId.isBlank()) {
            AppToast.show(binding.root,
                "Login Google belum dikonfigurasi. Masuk dengan email dulu ya.",
                success = false)
            return
        }
        val option = GetGoogleIdOption.Builder()
            .setFilterByAuthorizedAccounts(false)
            .setServerClientId(clientId)
            .setAutoSelectEnabled(false)
            .build()
        val request = GetCredentialRequest.Builder()
            .addCredentialOption(option).build()
        binding.googleButton.isEnabled = false
        binding.googleButton.alpha = 0.5f
        binding.googleLabel.setTextLoading(true, "Membuka Google…")
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching {
                CredentialManager.create(requireContext())
                    .getCredential(requireActivity(), request)
            }.onSuccess { result ->
                val credential = runCatching {
                    GoogleIdTokenCredential.createFrom(result.credential.data)
                }.getOrNull()
                if (credential != null) viewModel.google(credential.idToken)
                else if (_binding != null) {
                    binding.googleButton.isEnabled = true
                    binding.googleButton.alpha = 1f
                    binding.googleLabel.setTextLoading(false)
                    AppToast.show(binding.root,
                        "Kredensial Google tidak dikenali", success = false)
                }
            }.onFailure { e ->
                if (_binding == null) return@onFailure
                binding.googleButton.isEnabled = true
                binding.googleButton.alpha = 1f
                binding.googleLabel.setTextLoading(false)
                val message = when (e) {
                    is GetCredentialCancellationException ->
                        "Login Google dibatalkan."
                    is NoCredentialException ->
                        "Tidak ada akun Google di HP ini. Tambahkan akun Google dulu, atau masuk dengan email."
                    is GetCredentialException ->
                        "Login Google gagal. Periksa koneksi lalu coba lagi, atau masuk dengan email."
                    else -> "Login Google gagal. Masuk dengan email dulu ya."
                }
                showError(message)
            }
        }
    }
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
