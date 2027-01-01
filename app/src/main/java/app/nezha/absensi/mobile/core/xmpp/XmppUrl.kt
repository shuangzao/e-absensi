package app.nezha.absensi.mobile.core.xmpp

/**
 * Normalisasi URL WebSocket XMPP dari server (api/xmpp/token).
 *
 * Server lama memberi ws:// ke IP:8082 (env XMPP_WEBSOCKET_URL).
 * Sejak HTTPS neza-workforce live, klien wajib WSS: URL ws/http
 * atau host IP lama ditulis ulang ke
 * wss://api-neza-workforce.nurqalam.my.id + path yang sama
 * (bawaan /xmpp-websocket, di-proxy nginx ke ejabberd).
 * URL wss ke host lain dibiarkan apa adanya.
 * Murni tanpa Android supaya bisa diunit-test.
 */
object XmppUrl {
    const val SECURE_HOST = "api-neza-workforce.nurqalam.my.id"
    private const val LEGACY_HOST = "109.123.235.168"
    private const val DEFAULT_PATH = "/xmpp-websocket"

    fun normalize(raw: String?): String {
        val url = raw?.trim().orEmpty()
        if (url.isBlank()) return url
        val schemeEnd = url.indexOf("://")
        if (schemeEnd < 0) return url
        val scheme = url.substring(0, schemeEnd).lowercase()
        val rest = url.substring(schemeEnd + 3)
        val pathStart = rest.indexOf('/')
        val authority = if (pathStart < 0) rest else rest.substring(0, pathStart)
        val path = if (pathStart < 0) "" else rest.substring(pathStart)
        val host = authority.substringBefore(':').lowercase()
        val securePath = path.ifBlank { DEFAULT_PATH }
        return when {
            // Sudah WSS ke host publik: pakai apa adanya.
            scheme == "wss" && host != LEGACY_HOST -> url
            // HTTPS endpoint yang sama: skema WebSocket-nya wss.
            scheme == "https" && host == SECURE_HOST ->
                "wss://$SECURE_HOST$securePath"
            // ws/http apa pun, atau host IP lama: paksa WSS domain neza.
            scheme == "ws" || scheme == "http" || host == LEGACY_HOST ->
                "wss://$SECURE_HOST$securePath"
            else -> url
        }
    }
}
