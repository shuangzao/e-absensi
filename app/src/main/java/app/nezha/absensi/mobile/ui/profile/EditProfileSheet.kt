package app.nezha.absensi.mobile.ui.profile
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Bundle
import android.util.Base64
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.isVisible
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.data.model.User
import app.nezha.absensi.mobile.databinding.BottomSheetEditProfileBinding
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.Validate
import app.nezha.absensi.mobile.ui.common.bindAvatar
import app.nezha.absensi.mobile.ui.common.check
import app.nezha.absensi.mobile.ui.common.clearErrorOnType
import app.nezha.absensi.mobile.ui.common.setLoading
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.threadsInput
import app.nezha.absensi.mobile.ui.common.threadsLabel
import java.io.ByteArrayOutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Edit profil: nama/telepon/alamat/avatar bisa diubah; jabatan, divisi,
 * atasan, kantor, shift, nomor induk tampil disabled berlabel
 * "dikelola admin". Avatar: picker, kompres (maks 512px JPEG),
 * progres persen, sheet menunggu sampai tersimpan, gagal tetap terbuka.
 */
class EditProfileSheet : AppSheet() {
    var user: User?
        get() = args().getString("user")?.let {
            runCatching { com.google.gson.Gson().fromJson(it, User::class.java) }
                .getOrNull() }
        set(v) { args().putString("user",
            v?.let { com.google.gson.Gson().toJson(it) }) }
    var officeName: String?
        get() = args().getString("office")
        set(v) { args().putString("office", v) }
    var shiftName: String?
        get() = args().getString("shift")
        set(v) { args().putString("shift", v) }
    /** (name, phone, address, avatarBase64?, avatarMime) */
    var onSave: ((String, String, String, String?, String) -> Unit)? = null

    private var _binding: BottomSheetEditProfileBinding? = null
    private val binding get() = _binding!!
    private var avatarBase64: String? = null
    private var preparingAvatar = false

    private val picker = registerForActivityResult(
        ActivityResultContracts.GetContent()) { uri ->
        if (uri != null && _binding != null) prepareAvatar(uri)
    }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        _binding = BottomSheetEditProfileBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        super.onViewCreated(view, state)
        val u = user ?: User()
        bindAvatar(binding.avatarImage, binding.avatarInitial, u.name, u.avatarUrl)
        binding.nameInput.setText(u.name)
        binding.phoneInput.setText(u.phone.orEmpty())
        binding.addressInput.setText(u.address.orEmpty())
        binding.avatarAction.setOnClickListener {
            Anim.press(it); picker.launch("image/*")
        }
        listOf(binding.nameInput, binding.phoneInput, binding.addressInput)
            .forEach { it.clearErrorOnType() }
        buildAdminFields(u)
        binding.submit.setOnClickListener {
            Anim.press(it)
            val name = binding.nameInput.text.toString().trim()
            when {
                !binding.nameInput.check(Validate.name(name)) -> Unit
                !binding.phoneInput.check(Validate.phone(
                    binding.phoneInput.text.toString().trim())) -> Unit
                !binding.addressInput.check(Validate.address(
                    binding.addressInput.text.toString().trim())) -> Unit
                preparingAvatar -> AppToast.show(binding.root,
                    "Tunggu foto selesai disiapkan dulu ya", success = false)
                else -> {
                    binding.errorLine.isVisible = false
                    if (onSave == null) { callbackLost(); return@setOnClickListener }
                    if (onSave == null) { callbackLost(); return@setOnClickListener }
                    setSubmitting(true)
                    onSave?.invoke(name,
                        binding.phoneInput.text.toString().trim(),
                        binding.addressInput.text.toString().trim(),
                        avatarBase64, "image/jpeg")
                }
            }
        }
    }

    private fun buildAdminFields(u: User) {
        val fields = listOf(
            "Nomor induk" to u.employeeNumber,
            "Jabatan" to u.position,
            "Divisi" to u.division,
            "Atasan" to u.supervisorName,
            "Kantor" to (officeName ?: u.officeName),
            "Shift" to (shiftName ?: u.shiftName)
        )
        binding.adminFields.removeAllViews()
        fields.forEach { (label, value) ->
            val ctx = requireContext()
            binding.adminFields.addView(ctx.threadsLabel(
                "$label · dikelola admin").apply {
                (layoutParams as LinearLayout.LayoutParams).topMargin = dp(12)
            })
            binding.adminFields.addView(ctx.threadsInput().apply {
                setText(value?.takeIf { it.isNotBlank() } ?: "–")
                isEnabled = false
                isFocusable = false
                alpha = 0.55f
                setPadding(dp(18), 0, dp(18), 0)
                setTextColor(requireContext().themeColor(R.color.muted))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(52)).apply {
                    topMargin = dp(6)
                }
                contentDescription = "$label, dikelola admin, tidak bisa diubah"
            })
        }
    }

    /** Baca + kompres avatar dengan progres persen. */
    private fun prepareAvatar(uri: Uri) {
        preparingAvatar = true
        avatarBase64 = null
        binding.avatarProgress.isVisible = true
        binding.avatarProgress.isIndeterminate = false
        setAvatarProgress(10, "Membaca foto… 10%")
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    // Audit v0.2.8: jangan decode full-size (foto galeri
                    // 50MP = ~200MB bitmap, OOM di HP 32-bit). Baca bounds
                    // dulu, decode dengan inSampleSize ke <=1024px.
                    val resolver = requireContext().contentResolver
                    val bounds = BitmapFactory.Options()
                        .apply { inJustDecodeBounds = true }
                    (resolver.openInputStream(uri)
                        ?: throw IllegalArgumentException("Foto tidak bisa dibuka"))
                        .use { BitmapFactory.decodeStream(it, null, bounds) }
                    if (bounds.outWidth <= 0 || bounds.outHeight <= 0)
                        throw IllegalArgumentException(
                            "File bukan gambar yang valid")
                    var sample = 1
                    while (maxOf(bounds.outWidth, bounds.outHeight) /
                        (sample * 2) >= 1024) sample *= 2
                    val input = resolver.openInputStream(uri)
                        ?: throw IllegalArgumentException("Foto tidak bisa dibuka")
                    val original = input.use {
                        BitmapFactory.decodeStream(it, null,
                            BitmapFactory.Options()
                                .apply { inSampleSize = sample })
                    } ?: throw IllegalArgumentException(
                        "File bukan gambar yang valid")
                    withContext(Dispatchers.Main) {
                        setAvatarProgress(45, "Mengompres foto… 45%")
                    }
                    val maxSide = 512
                    val scale = minOf(1f, maxSide.toFloat() /
                        maxOf(original.width, original.height))
                    val scaled = if (scale < 1f) Bitmap.createScaledBitmap(
                        original,
                        (original.width * scale).toInt().coerceAtLeast(1),
                        (original.height * scale).toInt().coerceAtLeast(1),
                        true) else original
                    val out = ByteArrayOutputStream()
                    scaled.compress(Bitmap.CompressFormat.JPEG, 82, out)
                    if (scaled !== original) original.recycle()
                    val bytes = out.toByteArray()
                    withContext(Dispatchers.Main) {
                        setAvatarProgress(80, "Menyiapkan unggahan… 80%")
                    }
                    Base64.encodeToString(bytes, Base64.NO_WRAP) to scaled
                }
            }.onSuccess { (base64, bitmap) ->
                if (_binding == null) return@onSuccess
                preparingAvatar = false
                avatarBase64 = base64
                binding.avatarImage.setImageBitmap(bitmap)
                binding.avatarImage.isVisible = true
                binding.avatarInitial.isVisible = false
                setAvatarProgress(100, "Foto siap diunggah · ketuk Simpan")
                binding.root.postDelayed({
                    if (_binding != null && !preparingAvatar)
                        binding.avatarProgress.isVisible = false
                }, 700)
            }.onFailure { e ->
                if (_binding == null) return@onFailure
                preparingAvatar = false
                binding.avatarProgress.isVisible = false
                binding.avatarStatus.text =
                    e.message ?: "Foto gagal disiapkan. Coba foto lain."
                binding.avatarStatus.setTextColor(requireContext().themeColor(R.color.live))
            }
        }
    }

    private fun setAvatarProgress(percent: Int, text: String) {
        if (_binding == null) return
        binding.avatarProgress.progress = percent
        binding.avatarStatus.text = text
        binding.avatarStatus.setTextColor(requireContext().themeColor(R.color.muted))
    }

    fun setSubmitting(submitting: Boolean) {
        isCancelable = !submitting
        _binding?.submit?.setLoading(submitting, "Menyimpan…")
        _binding?.nameInput?.isEnabled = !submitting
        _binding?.phoneInput?.isEnabled = !submitting
        _binding?.addressInput?.isEnabled = !submitting
        _binding?.avatarAction?.isEnabled = !submitting
        if (submitting && avatarBase64 != null && _binding != null) {
            binding.avatarProgress.isVisible = true
            binding.avatarProgress.isIndeterminate = true
            binding.avatarStatus.text = "Mengunggah foto… jangan tutup dulu"
        }
        if (!submitting && _binding != null) {
            binding.submit.text = "Simpan Perubahan"
            binding.avatarProgress.isIndeterminate = false
            binding.avatarProgress.isVisible = false
        }
    }

    fun showError(message: String) {
        setSubmitting(false)
        _binding?.errorLine?.apply {
            text = "Gagal menyimpan: $message Periksa lalu ketuk Simpan lagi."
            isVisible = true
        }
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()
    override fun onDestroyView() { super.onDestroyView(); _binding = null }
}
