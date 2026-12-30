package app.nezha.absensi.mobile.ui.map
import android.graphics.Color
import android.os.Bundle
import android.preference.PreferenceManager
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.core.view.isVisible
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
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject
import kotlinx.coroutines.launch
import org.osmdroid.config.Configuration
import org.osmdroid.tileprovider.tilesource.TileSourceFactory
import org.osmdroid.util.BoundingBox
import org.osmdroid.util.GeoPoint
import org.osmdroid.views.overlay.Marker
import org.osmdroid.views.overlay.Polygon

/**
 * Peta semua kantor (OpenStreetMap via osmdroid): marker tiap kantor,
 * lingkaran radius geofence, posisi user bila ada, atribusi OSM.
 * Koordinat kosong / gagal muat -> fallback rapi + daftar kantor tetap
 * tampil + tombol coba lagi.
 */
@AndroidEntryPoint class OfficeMapFragment : Fragment() {
    @Inject lateinit var repo: Repository
    private var _binding: FragmentOfficeMapBinding? = null
    private val binding get() = _binding!!
    private var offices: List<Office> = emptyList()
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
        setupMap()
        // Cache dulu supaya peta langsung tampil, lalu segarkan.
        val cached = repo.cachedOffices()
        if (cached.isNotEmpty()) render(cached)
        load()
        if (userLat == null) refreshUserLocation()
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

    private fun render(list: List<Office>) {
        offices = list
        binding.mapLoading.isVisible = false
        val located = list.filter { it.lat != null && it.lng != null &&
            it.lat != 0.0 && it.lng != 0.0 }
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
        binding.mapNote.isVisible = located.size < list.size
        if (located.size < list.size) binding.mapNote.text =
            "${list.size - located.size} kantor belum punya koordinat " +
                "dan tidak tampil di peta."
        drawOverlays(located)
        fitMap()
    }

    private fun drawOverlays(located: List<Office>) {
        val map = binding.mapView
        map.overlays.clear()
        located.forEach { office ->
            val point = GeoPoint(office.lat!!, office.lng!!)
            val radius = office.radius ?: 100.0
            // Lingkaran radius geofence.
            map.overlays.add(Polygon(map).apply {
                points = Polygon.pointsAsCircle(point, radius)
                fillPaint.color = Color.argb(38, 31, 168, 85)
                outlinePaint.color = Color.parseColor("#1FA855")
                outlinePaint.strokeWidth = 3f
                title = "${office.name} · radius ${radius.toInt()} m"
            })
            map.overlays.add(Marker(map).apply {
                position = point
                setAnchor(Marker.ANCHOR_CENTER, Marker.ANCHOR_BOTTOM)
                title = office.name
                snippet = listOfNotNull(office.address,
                    "Radius absen ${radius.toInt()} m")
                    .joinToString("\n")
            })
        }
        val lat = userLat; val lng = userLng
        if (lat != null && lng != null) {
            map.overlays.add(Marker(map).apply {
                position = GeoPoint(lat, lng)
                setAnchor(Marker.ANCHOR_CENTER, Marker.ANCHOR_CENTER)
                title = "Posisimu"
                snippet = "Lokasi GPS terakhir"
            })
        }
        map.invalidate()
    }

    private fun fitMap() {
        if (_binding == null) return
        val points = offices.filter { it.lat != null && it.lng != null }
            .map { GeoPoint(it.lat!!, it.lng!!) }.toMutableList()
        val lat = userLat; val lng = userLng
        if (lat != null && lng != null) points.add(GeoPoint(lat, lng))
        if (points.isEmpty()) return
        val map = binding.mapView
        map.post {
            if (_binding == null) return@post
            if (points.size == 1) {
                map.controller.setZoom(16.0)
                map.controller.animateTo(points.first())
            } else {
                runCatching {
                    map.zoomToBoundingBox(
                        BoundingBox.fromGeoPoints(points), true, 90)
                }.onFailure {
                    map.controller.setZoom(14.0)
                    map.controller.animateTo(points.first())
                }
            }
        }
    }

    private fun renderRows(list: List<Office>, located: List<Office>) {
        binding.officeRows.removeAllViews()
        list.forEach { office ->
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
                status = if (hasPoint) "Di peta" else "Tanpa titik",
                onClick = if (hasPoint) ({
                    binding.mapView.controller.animateTo(
                        GeoPoint(office.lat!!, office.lng!!))
                    binding.mapView.controller.setZoom(17.0)
                }) else null)
        }
    }

    private fun showFallback(title: String, sub: String) {
        binding.mapView.isVisible = false
        binding.mapFallback.isVisible = true
        binding.mapFallbackTitle.text = title
        binding.mapFallbackSub.text = sub
    }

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
