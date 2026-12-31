package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.core.xmpp.XmppStanza
import app.nezha.absensi.mobile.data.model.JsonParse
import com.google.gson.JsonParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Regresi v0.2.3: chat duplikat, options picker, upload, label. */
class V023Test {

    private val me = "user-42@chat.nezha.id"

    @Test fun chatMucReflectionSendiri() {
        val frame = "<message from='perusahaan@conference.chat.nezha.id/user-42' " +
            "to='$me' type='groupchat' id='abc'><body>Halo semua</body></message>"
        val parsed = XmppStanza.parse(frame, me, ownNick = "user-42")!!
        assertTrue(parsed.fromMe)
        assertEquals("perusahaan@conference.chat.nezha.id",
            parsed.conversationJid)
    }

    @Test fun chatMucDariRekan() {
        val frame = "<message from='perusahaan@conference.chat.nezha.id/user-7' " +
            "type='groupchat' id='def'><body>Halo juga</body>" +
            "<x xmlns='http://jabber.org/protocol/muc#user'>" +
            "<item jid='user-7@chat.nezha.id/phone'/></x></message>"
        val parsed = XmppStanza.parse(frame, me, ownNick = "user-42")!!
        assertFalse(parsed.fromMe)
        assertEquals("user-7", parsed.senderNick)
        assertEquals("user-7@chat.nezha.id", parsed.senderJid)
    }

    @Test fun chatCarbonSentEcho() {
        // Carbon terkirim: stanza luar dari diri sendiri, stanza
        // dalam ke lawan. Parser lama bisa meloloskannya sebagai
        // pesan masuk; sekarang ditandai fromMe.
        val frame = "<message from='$me' to='$me/e-absensi' type='chat'>" +
            "<sent xmlns='urn:xmpp:carbons:2'>" +
            "<forwarded xmlns='urn:xmpp:forward:0'>" +
            "<message from='$me' to='user-7@chat.nezha.id' type='chat' " +
            "id='m1'><body>Sampai jumpa</body></message>" +
            "</forwarded></sent></message>"
        val parsed = XmppStanza.parse(frame, me, ownNick = "user-42")!!
        assertTrue(parsed.fromMe)
        assertEquals("user-7@chat.nezha.id", parsed.conversationJid)
        assertEquals("m1", parsed.stanzaId)
    }

    @Test fun chatCarbonReceivedDariRekan() {
        val frame = "<message from='$me' to='$me/e-absensi' type='chat'>" +
            "<received xmlns='urn:xmpp:carbons:2'>" +
            "<forwarded xmlns='urn:xmpp:forward:0'>" +
            "<message from='user-7@chat.nezha.id' to='$me' type='chat' " +
            "id='m2'><body>Siap</body></message>" +
            "</forwarded></received></message>"
        val parsed = XmppStanza.parse(frame, me, ownNick = "user-42")!!
        assertFalse(parsed.fromMe)
        assertEquals("user-7@chat.nezha.id", parsed.conversationJid)
    }

    @Test fun chatMamPesanSendiri() {
        val frame = "<message from='$me' to='$me/e-absensi'>" +
            "<result xmlns='urn:xmpp:mam:2' id='r1'>" +
            "<forwarded xmlns='urn:xmpp:forward:0'>" +
            "<message from='$me' to='user-7@chat.nezha.id' type='chat' " +
            "id='m3'><body>Arsip saya</body></message>" +
            "</forwarded></result></message>"
        val parsed = XmppStanza.parse(frame, me, ownNick = "user-42")!!
        assertTrue(parsed.fromMe)
        assertEquals("user-7@chat.nezha.id", parsed.conversationJid)
    }

    @Test fun chatSelfDanLampiran() {
        val self = XmppStanza.parse(
            "<message from='$me/phone' to='$me' type='chat' id='s1'>" +
                "<body>catatan</body></message>", me, "user-42")!!
        assertTrue(self.fromMe)
        val withFile = XmppStanza.parse(
            "<message from='user-7@chat.nezha.id' type='chat' id='f1'>" +
                "<body>Lampiran: bukti.pdf</body>" +
                "<attachment xmlns='urn:nezha:attachment' " +
                "url='/uploads/bukti.pdf' name='bukti.pdf'/></message>",
            me, "user-42")!!
        assertFalse(withFile.fromMe)
        assertEquals("/uploads/bukti.pdf", withFile.attachmentUrl)
        assertEquals("bukti.pdf", withFile.attachmentName)
    }

    @Test fun optionsPickerManusiawi() {
        val root = JsonParser.parseString(
            """{"data":{
              "employees":[{"id":7,"name":"Sari","position":"HR",
                            "division_name":"SDM"}],
              "divisions":[{"id":2,"name":"Operasional"}],
              "offices":[{"id":1,"name":"Kantor Pusat"}],
              "assets":[{"id":9,"name":"Laptop","status":"available"}],
              "tasks":[{"id":5,"title":"Laporan","status":"in_progress"}],
              "categories":{"reimbursements":[
                {"value":"transport","label":"Transportasi"}]},
              "statuses":{"surveys":[{"value":"active","label":"Aktif"}]},
              "priorities":[{"value":"high","label":"Tinggi"}],
              "audiences":[{"value":"division","label":"Divisi"}]
            }}""")
        val options = JsonParse.hrOptions(root)
        assertEquals("Sari", options.employees[0].label)
        assertEquals(7L, options.employees[0].id)
        assertTrue(options.employees[0].subtitle!!.contains("HR"))
        assertEquals("Operasional", options.divisions[0].label)
        assertEquals("Transportasi",
            options.categoriesFor("reimbursements")[0].label)
        assertEquals("Aktif", options.statusesFor("surveys")[0].label)
        assertEquals("Tinggi", options.priorities[0].label)
        assertEquals("Divisi", options.audiences[0].label)
    }

    @Test fun uploadTerbungkusDanPolos() {
        val plain = JsonParse.uploadedFile(JsonParser.parseString(
            """{"url":"/uploads/a.pdf","name":"a.pdf",
                "mime":"application/pdf","size":1234}"""))
        assertEquals("/uploads/a.pdf", plain!!.url)
        assertEquals(1234L, plain.sizeBytes)
        val wrapped = JsonParse.uploadedFile(JsonParser.parseString(
            """{"data":{"url":"/uploads/b.jpg","name":"b.jpg",
                "mime":"image/jpeg","size":99}}"""))
        assertEquals("/uploads/b.jpg", wrapped!!.url)
        assertNull(JsonParse.uploadedFile(
            JsonParser.parseString("""{"message":"gagal"}""")))
    }

    @Test fun hrItemLampiranDanLabel() {
        val root = JsonParser.parseString(
            """{"id":11,"title":"Klaim","status":"pending",
               "category":"transport","priority":"high",
               "expense_date":"2026-12-20","amount":150000,
               "attachment_url":"/uploads/struk.jpg",
               "attachment_name":"struk.jpg",
               "attachment_mime":"image/jpeg","attachment_size":2048,
               "created_at":"2026-12-20T10:00:00+07:00"}""").asJsonObject
        val item = JsonParse.hrItem(root, myId = 2, canApproveRole = false)
        assertEquals("/uploads/struk.jpg", item.attachmentUrl)
        assertEquals("struk.jpg", item.attachmentName)
        assertTrue(item.fields.any {
            it.first == "Kategori" && it.second == "Transportasi" })
        assertTrue(item.fields.any {
            it.first == "Prioritas" && it.second == "Tinggi" })
        assertTrue(item.fields.none { it.second.contains("2026-12-20") })
        assertTrue(item.fields.none { it.second == "null" })
    }

    @Test fun surveyQuestionsParse() {
        val root = JsonParser.parseString(
            """{"id":3,"title":"Survei","status":"active","anonymous":true,
               "questions":[
                 {"text":"Puas?","type":"choice","options":["Ya","Tidak"]},
                 {"text":"Saran","type":"text"}]}""").asJsonObject
        val item = JsonParse.hrItem(root)
        assertTrue(item.anonymous)
        assertEquals(2, item.questions.size)
        assertEquals(listOf("Ya", "Tidak"), item.questions[0].options)
    }

    @Test fun labelManusiawi() {
        assertEquals("Desember 2026", Format.periodLabel("2026-12"))
        assertEquals("Berjalan", Format.statusLabel("in_progress"))
        assertEquals("Tersedia", Format.statusLabel("available"))
        assertEquals("Mendesak", Format.priorityLabel("urgent"))
        assertEquals("Semua karyawan", Format.audienceLabel("all"))
        assertEquals("–", Format.dateShort("bukan-tanggal"))
        assertNotNull(Format.dateTimeShort("2026-12-31T10:00:00+07:00"))
    }
}
