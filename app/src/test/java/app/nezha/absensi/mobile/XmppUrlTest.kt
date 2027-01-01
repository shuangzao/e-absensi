package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.core.xmpp.XmppUrl
import org.junit.Assert.assertEquals
import org.junit.Test

/** WSS wajib sejak v0.2.4: ws/http/IP lama tidak boleh lolos. */
class XmppUrlTest {
    @Test fun legacyWsIpRewrittenToWss() {
        assertEquals(
            "wss://api-neza-workforce.nurqalam.my.id/xmpp-websocket",
            XmppUrl.normalize("ws://109.123.235.168:8082/xmpp-websocket"))
    }

    @Test fun wsDomainRewrittenToWss() {
        assertEquals(
            "wss://api-neza-workforce.nurqalam.my.id/xmpp-websocket",
            XmppUrl.normalize("ws://api-neza-workforce.nurqalam.my.id/xmpp-websocket"))
    }

    @Test fun wssKeptAsIs() {
        val url = "wss://api-neza-workforce.nurqalam.my.id/xmpp-websocket"
        assertEquals(url, XmppUrl.normalize(url))
    }

    @Test fun httpsEndpointBecomesWss() {
        assertEquals(
            "wss://api-neza-workforce.nurqalam.my.id/xmpp-websocket",
            XmppUrl.normalize("https://api-neza-workforce.nurqalam.my.id/xmpp-websocket"))
    }

    @Test fun missingPathGetsDefault() {
        assertEquals(
            "wss://api-neza-workforce.nurqalam.my.id/xmpp-websocket",
            XmppUrl.normalize("ws://109.123.235.168:8082"))
    }

    @Test fun blankStaysBlank() {
        assertEquals("", XmppUrl.normalize("  "))
        assertEquals("", XmppUrl.normalize(null))
    }
}
