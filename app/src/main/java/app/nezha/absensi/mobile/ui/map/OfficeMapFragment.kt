package app.nezha.absensi.mobile.ui.map
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.drawable.BitmapDrawable
import android.os.Bundle
import android.preference.PreferenceManager
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.isVisible
import androidx.core.view.updatePadding
import androidx.fragment.app.Fragment
import androidx.lifecycle.lifecycleScope
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.location.LocationHelper
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.Repository
import app.nezha.absensi.mobile.data.model.Office
import app.nezha.absensi.mobile.databinding.FragmentOfficeMapBinding
import app.nezha.absensi.mobile.ui.common.ActionRows
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.userMessage
import com.google.android.material.bottomsheet.BottomSheetBehavior
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject
import kotlin.math.roundToInt
import kotlinx.coroutines.launch
import org.osmdroid.config.Configuration
import org.osmdroid.tileprovider.tilesource.TileSourceFactory
import org.osmdroid.util.BoundingBox
import org.osmdroid.util.GeoPoint
import org.osmdroid.views.overlay.Marker
import org.osmdroid.views.overlay.Polygon

/**
 * Peta semua kantor (OpenStreetMap via osmdroid) full screen dengan info
 * kantor sticky di bottom sheet gaya Gojek: sheet selalu nempel di bawah
 * (peek = kantor terpilih), tarik naik untuk daftar semua kantor.
 * Marker kantor = pin hijau; posisi user = titik biru berhalo, jadi tidak
 * lagi tampak dobel saat user dekat kantor. Kantor berkoordinat sama
 * digabung jadi satu marker. Klik marker/baris memilih kantor (sheet
 * turun ke peek, peta memusat ke kantor itu); tanpa bubble info bawaan.
 * Koordinat kosong / gagal muat -> fallback rapi, sheet tetap tampil.
 */
@AndroidEntryPoint class OfficeMapFragment : Fragment() {
    @Inject lateinit var repo: Repository
    private var _binding: FragmentOfficeMapBinding? = null
    private val binding get() = _binding!!
    private var offices: List<Office> = emptyList()
    private var selectedId: Long? = null
    private var userLat: Double? = null
    private var userLng: Double? = null

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        // Konfigurasi osmdroid wajib sebelum MapView dibuat.
        Configuration.getInstance().apply {
            load(requireContext(),
                PreferenceManager.getDefaultSharedPreferences(requireContext()))
            userAgentValue = requireContext().packageName
        }
        _binding = FragmentOfficeMapBinding.inflate(inflater, container, false)
        return binding.root
    }

    override fun onViewCreated(view: View, state: Bundle?) {
        Anim.enter(binding.root)
        userLat = arguments?.getDouble(ARG_LAT)?.takeIf { it != 0.0 }
        userLng = arguments?.getDouble(ARG_LNG)?.takeIf { it != 0.0 }
        binding.back.setOnClickListener {
            Anim.press(it); parentFragmentManager.popBackStack()
        }
        binding.mapRetry.setOnClickListener { Anim.press(it); load() }
        binding.recenter.setOnClickListener { Anim.press(it); fitMap() }
        applySafeInsets()
        // Sheet sticky: mulai di peek, tidak bisa disembunyikan.
        val sheetBehavior = BottomSheetBehavior.from(binding.officeSheet)
        sheetBehavior.isHideable = false
        sheetBehavior.state = BottomSheetBehavior.STATE_COLLAPSED
        setupMap()
        // Cache dulu supaya peta langsung tampil, lalu segarkan.
        val cached = repo.cachedOffices()
        if (cached.isNotEmpty()) render(cached)
        load()
        if (userLat == null) refreshUserLocation()
    }

    /** Bar atas di bawah status bar; isi sheet di atas gesture bar. */
    private fun applySafeInsets() {
        val topPad = binding.mapTopBar.paddingTop
        ViewCompat.setOnApplyWindowInsetsListener(binding.root) { _, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
            binding.mapTopBar.updatePadding(top = topPad + bars.top)
            binding.officeRows.updatePadding(bottom = dp(28) + bars.bottom)
            insets
        }
    }

    private fun setupMap() {
        binding.mapView.apply {
            setTileSource(TileSourceFactory.MAPNIK)
            setMultiTouchControls(true)
            isTilesScaledToDpi = true
            minZoomLevel = 4.0
            maxZoomLevel = 19.0
            controller.setZoom(15.0)
            // Sembunyikan kontrol zoom bawaan; cubit untuk zoom.
            zoomController.setVisibility(
                org.osmdroid.views.CustomZoomButtonsController.Visibility.NEVER)
        }
    }

    private fun load() {
        binding.mapLoading.isVisible = offices.isEmpty()
        viewLifecycleOwner.lifecycleScope.launch {
            runCatching { repo.offices() }
                .onSuccess { list ->
                    if (_binding == null) return@onSuccess
                    binding.mapLoading.isVisible = false
                    if (list.isEmpty() && offices.isEmpty()) {
                        showFallback("Belum ada data kantor",
                            "Server belum mengirim daftar kantor. " +
                                "Hubungi admin bila ini tidak wajar.")
                    } else render(list.ifEmpty { offices })
                }
                .onFailure { e ->
                    if (_binding == null) return@onFailure
                    binding.mapLoading.isVisible = false
                    if (offices.isEmpty()) {
                        showFallback("Gagal memuat lokasi kantor",
                            e.userMessage() + " Daftar kantor tidak bisa " +
                                "ditampilkan tanpa koneksi ke server.")
                    } else {
                        // Cache tampil, tapi kegagalan refresh tetap bersinyal.
                        AppToast.show(binding.root,
                            "Gagal memperbarui peta: ${e.userMessage()}",
                            success = false)
                        binding.mapNote.isVisible = true
                        binding.mapNote.text =
                            "Menampilkan data kantor terakhir yang tersimpan. " +
                                "Gagal memperbarui: ${e.userMessage()}"
                    }
                }
        }
    }

    private fun refreshUserLocation() {
        viewLifecycleOwner.lifecycleScope.launch {
            val fix = runCatching {
                LocationHelper.currentFix(requireContext(), 6_000)
            }.getOrNull() ?: return@launch
            userLat = fix.lat; userLng = fix.lng
            if (_binding != null && offices.isNotEmpty()) render(offices)
        }
    }

    private fun located(list: List<Office>) = list.filter {
        it.lat != null && it.lng != null && it.lat != 0.0 && it.lng != 0.0
    }

    private fun render(list: List<Office>) {
        offices = list
        binding.mapLoading.isVisible = false
        val located = located(list)
        // Kantor terpilih default: yang terdekat dari user, atau yang pertama.
        if (located.none { it.id == selectedId }) {
            selectedId = nearest(located)?.id ?: located.firstOrNull()?.id
        }
        binding.mapSubtitle.text =
            "${list.size} kantor · ${located.size} punya titik peta"
        renderRows(list, located)
        if (located.isEmpty()) {
            showFallback("Koordinat kantor belum diatur",
                "Admin belum mengatur titik GPS kantor, jadi peta dan " +
                    "radius absen belum bisa ditampilkan. Daftar kantor " +
                    "di bawah tetap bisa kamu lihat.")
            return
        }
        binding.mapFallback.isVisible = false
        binding.mapView.isVisible = true
        binding.mapAttribution.isVisible = true
        binding.recenter.isVisible = true
        binding.mapNote.isVisible = located.size < list.size
        if (located.size < list.size) binding.mapNote.text =
            "${list.size - located.size} kantor belum punya koordinat " +
                "dan tidak tampil di peta."
        drawOverlays(located)
        fitMap()
    }

    private fun nearest(located: List<Office>): Office? {
        val lat = userLat ?: return null
        val lng = userLng ?: return null
        return located.minByOrNull {
            LocationHelper.distanceMeters(lat, lng, it.lat!!, it.lng!!)
        }
    }

    private fun drawOverlays(located: List<Office>) {
        val map = binding.mapView
        map.overlays.clear()
        // Kantor di titik yang sama digabung satu marker (anti dobel).
        val groups = located.groupBy {
            "${(it.lat!! * 1e6).roundToInt()}:${(it.lng!! * 1e6).roundToInt()}"
        }.values
        groups.forEach { group ->
            val office = group.first()
            val point = GeoPoint(office.lat!!, office.lng!!)
            val radius = group.maxOf { it.radius ?: 100.0 }
            // Lingkaran radius geofence; klik lingkaran tidak membuka bubble.
            map.overlays.add(Polygon(map).apply {
                points = Polygon.pointsAsCircle(point, radius)
                fillPaint.color = Color.argb(38, 31, 168, 85)
                outlinePaint.color = Color.parseColor("#1FA855")
                outlinePaint.strokeWidth = 3f
                setOnClickListener { _, _, _ -> true }
            })
            map.overlays.add(Marker(map).apply {
                position = point
                icon = officePinIcon(selected = group.any { it.id == selectedId })
                setAnchor(Marker.ANCHOR_CENTER, Marker.ANCHOR_BOTTOM)
                title = group.joinToString(", ") { it.name }
                // Klik marker memilih kantor di sheet, bukan bubble bawaan.
                setOnMarkerClickListener { _, _ ->
                    selectOffice(office, center = false); true
                }
            })
        }
        val lat = userLat; val lng = userLng
        if (lat != null && lng != null) {
            map.overlays.add(Marker(map).apply {
                position = GeoPoint(lat, lng)
                icon = userDotIcon()
                setAnchor(Marker.ANCHOR_CENTER, Marker.ANCHOR_CENTER)
                title = "Posisimu"
                setOnMarkerClickListener { _, _ -> true }
            })
        }
        map.invalidate()
    }

    /** Pilih kantor: baris terpilih naik ke atas sheet (terlihat di peek),
     *  sheet turun ke peek, marker terpilih lebih besar. */
    private fun selectOffice(office: Office, center: Boolean) {
        selectedId = office.id
        renderRows(offices, located(offices))
        drawOverlays(located(offices))
        collapseSheet()
        if (center && office.lat != null && office.lng != null) {
            val map = binding.mapView
            map.controller.animateTo(
                shiftedForSheet(GeoPoint(office.lat, office.lng), 17.0),
                17.0, 450L)
        }
    }

    private fun collapseSheet() {
        val behavior = BottomSheetBehavior.from(binding.officeSheet)
        if (behavior.state != BottomSheetBehavior.STATE_COLLAPSED) {
            behavior.state = BottomSheetBehavior.STATE_COLLAPSED
        }
    }

    private fun sheetPeekPx(): Int =
        BottomSheetBehavior.from(binding.officeSheet).peekHeight
            .takeIf { it > 0 } ?: dp(204)

    /** Titik pusat digeser ke selatan sejauh setengah peek sheet, supaya
     *  titik tujuan tampil di area peta yang terlihat (di atas sheet). */
    private fun shiftedForSheet(point: GeoPoint, zoom: Double): GeoPoint {
        val metersPerPixel = 156543.03392 *
            kotlin.math.cos(Math.toRadians(point.latitude)) /
            Math.pow(2.0, zoom)
        val shiftMeters = sheetPeekPx() / 2.0 * metersPerPixel
        return GeoPoint(point.latitude - shiftMeters / 111_320.0,
            point.longitude)
    }

    private fun fitMap() {
        if (_binding == null) return
        val points = located(offices)
            .map { GeoPoint(it.lat!!, it.lng!!) }.toMutableList()
        val lat = userLat; val lng = userLng
        if (lat != null && lng != null) points.add(GeoPoint(lat, lng))
        if (points.isEmpty()) return
        val map = binding.mapView
        map.post {
            if (_binding == null) return@post
            if (points.size == 1) {
                map.controller.animateTo(
                    shiftedForSheet(points.first(), 16.0), 16.0, 450L)
            } else {
                runCatching {
                    map.zoomToBoundingBox(
                        BoundingBox.fromGeoPoints(points), true, 90)
                    val center = BoundingBox.fromGeoPoints(points).centerWithDateLine
                    map.controller.animateTo(
                        shiftedForSheet(center, map.zoomLevelDouble),
                        map.zoomLevelDouble, 450L)
                }.onFailure {
                    map.controller.animateTo(
                        shiftedForSheet(points.first(), 14.0), 14.0, 450L)
                }
            }
        }
    }

    private fun renderRows(list: List<Office>, located: List<Office>) {
        binding.officeRows.removeAllViews()
        // Kantor terpilih selalu baris pertama: itulah yang terlihat
        // saat sheet di peek (sticky).
        val ordered = list.sortedByDescending { it.id == selectedId }
        ordered.forEach { office ->
            val hasPoint = office in located
            val distance = if (hasPoint && userLat != null && userLng != null)
                LocationHelper.distanceMeters(userLat!!, userLng!!,
                    office.lat!!, office.lng!!) else null
            val sub = listOfNotNull(
                office.address,
                if (hasPoint) "Radius ${((office.radius ?: 100.0).toInt())} m"
                else "Koordinat belum diatur admin",
                distance?.let { "${Format.distance(it)} dari posisimu" }
            ).joinToString(" · ")
            ActionRows.add(binding.officeRows, R.drawable.ic3d_building,
                office.name, sub,
                status = when {
                    office.id == selectedId && hasPoint -> "Terpilih"
                    hasPoint -> "Di peta"
                    else -> "Tanpa titik"
                },
                onClick = if (hasPoint) ({ selectOffice(office, center = true) })
                    else null)
        }
    }

    private fun showFallback(title: String, sub: String) {
        binding.mapView.isVisible = false
        binding.mapAttribution.isVisible = false
        binding.recenter.isVisible = false
        binding.mapFallback.isVisible = true
        binding.mapFallbackTitle.text = title
        binding.mapFallbackSub.text = sub
    }

    /** Pin kantor hijau; yang terpilih lebih besar dengan ring hitam. */
    private fun officePinIcon(selected: Boolean): BitmapDrawable {
        val w = dp(if (selected) 44 else 36)
        val h = dp(if (selected) 56 else 46)
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val cx = w / 2f
        val r = w * 0.42f
        val cy = r + dp(2)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        // Ekor pin.
        paint.color = Color.parseColor("#1FA855")
        canvas.drawPath(Path().apply {
            moveTo(cx - r * 0.62f, cy + r * 0.72f)
            lineTo(cx + r * 0.62f, cy + r * 0.72f)
            lineTo(cx, h - dp(2).toFloat())
            close()
        }, paint)
        // Kepala pin + ring putih; terpilih ditambah ring hitam luar.
        if (selected) {
            paint.color = Color.BLACK
            canvas.drawCircle(cx, cy, r + dp(2), paint)
        }
        paint.color = Color.WHITE
        canvas.drawCircle(cx, cy, r, paint)
        paint.color = Color.parseColor("#1FA855")
        canvas.drawCircle(cx, cy, r - dp(3), paint)
        paint.color = Color.WHITE
        canvas.drawCircle(cx, cy, r * 0.38f, paint)
        return BitmapDrawable(resources, bmp)
    }

    /** Posisi user: titik biru bering putih + halo, beda total dari pin. */
    private fun userDotIcon(): BitmapDrawable {
        val size = dp(40)
        val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val c = size / 2f
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.color = Color.argb(51, 26, 115, 232)
        canvas.drawCircle(c, c, dp(19).toFloat(), paint)
        paint.color = Color.WHITE
        canvas.drawCircle(c, c, dp(10).toFloat(), paint)
        paint.color = Color.parseColor("#1A73E8")
        canvas.drawCircle(c, c, dp(7).toFloat(), paint)
        return BitmapDrawable(resources, bmp)
    }

    private fun dp(value: Int): Int =
        (value * resources.displayMetrics.density).roundToInt()

    override fun onResume() { super.onResume(); _binding?.mapView?.onResume() }
    override fun onPause() { _binding?.mapView?.onPause(); super.onPause() }
    override fun onDestroyView() {
        _binding?.mapView?.onDetach()
        super.onDestroyView(); _binding = null
    }

    companion object {
        private const val ARG_LAT = "lat"
        private const val ARG_LNG = "lng"
        fun newInstance(lat: Double?, lng: Double?) = OfficeMapFragment().apply {
            arguments = Bundle().apply {
                putDouble(ARG_LAT, lat ?: 0.0)
                putDouble(ARG_LNG, lng ?: 0.0)
            }
        }
    }
}
