package app.nezha.absensi.mobile

import app.nezha.absensi.mobile.core.xmpp.ChatDedup
import app.nezha.absensi.mobile.core.xmpp.XmppStanza
import app.nezha.absensi.mobile.data.model.AttachmentRules
import app.nezha.absensi.mobile.data.model.JsonParse
import app.nezha.absensi.mobile.data.model.SurveyAnswers
import app.nezha.absensi.mobile.data.model.SurveyQuestion
import com.google.gson.JsonParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Gap v0.2.3: lampiran 5 MB, purpose, survei, dedup chat, aset. */
class V023GapTest {

    @Test fun lampiranHrMaks5MbDanJenis() {
        assertNull(AttachmentRules.validate(
            "struk.jpg", "image/jpeg", 1024, chat = false))
        assertNull(AttachmentRules.validate(
            "dokumen.docx", "application/octet-stream", 1024,
            chat = false))
        assertNotNull(AttachmentRules.validate(
            "foto.gif", "image/gif", 1024, chat = false))
        assertNotNull(AttachmentRules.validate(
            "surat.doc", "application/msword", 1024, chat = false))
        assertNotNull(AttachmentRules.validate(
            "besar.pdf", "application/pdf",
            AttachmentRules.MAX_BYTES + 1, chat = false))
        assertNull(AttachmentRules.validate(
            "pas.pdf", "application/pdf",
            AttachmentRules.MAX_BYTES, chat = false))
        // Mime bertentangan ekstensi ditolak (backend juga menolak).
        assertNotNull(AttachmentRules.validate(
            "palsu.pdf", "image/png", 1024, chat = false))
    }

    @Test fun lampiranChatAudioVideo() {
        assertNull(AttachmentRules.validate(
            "suara.mp3", "audio/mpeg", 1024, chat = true))
        assertNull(AttachmentRules.validate(
            "klip.mp4", "video/mp4", 1024, chat = true))
        assertNotNull(AttachmentRules.validate(
            "suara.mp3", "audio/mpeg", 1024, chat = false))
        assertTrue(AttachmentRules.pickerMimes(chat = true)
            .contains("video/mp4"))
        assertFalse(AttachmentRules.pickerMimes(chat = false)
            .contains("image/*"))
    }

    @Test fun purposeKanonikPerResource() {
        assertEquals("task",
            AttachmentRules.purposeForResource("tasks"))
        assertEquals("announcement",
            AttachmentRules.purposeForResource("announcements"))
        assertEquals("document",
            AttachmentRules.purposeForResource("documents"))
        assertEquals("reimbursement",
            AttachmentRules.purposeForResource("reimbursements"))
        assertEquals("asset",
            AttachmentRules.purposeForResource("assets"))
        assertEquals("survey",
            AttachmentRules.purposeForResource("surveys"))
        // Jawaban survei karyawan: purpose generik, bukan survey
        // (survey hanya owner/HR di backend).
        assertEquals("attachment",
            AttachmentRules.purposeForResource("survey-responses"))
        assertEquals("overtime-session",
            AttachmentRules.purposeForResource("overtime-attendance"))
        assertEquals("shift-swap",
            AttachmentRules.purposeForResource("shift-swap"))
        assertEquals("payslip",
            AttachmentRules.purposeForResource("payslips"))
    }

    @Test fun surveiMultipleChoiceArrayDanKunciIndex() {
        val longText = "Pertanyaan ".repeat(30).trim() // >128 char
        val questions = listOf(
            SurveyQuestion(text = longText, type = "multiple_choice",
                options = listOf("A", "B", "C"), id = "q1"),
            SurveyQuestion(text = "Sama?", type = "choice",
                options = listOf("Ya", "Tidak")),
            SurveyQuestion(text = "Sama?", type = "text",
                required = false))
        val answers = mapOf(
            0 to SurveyAnswers.Answer.Multi(listOf("A", "C")),
            1 to SurveyAnswers.Answer.Single("Ya"),
            2 to SurveyAnswers.Answer.Text("catatan"))
        assertNull(SurveyAnswers.validate(questions, answers))
        val body = SurveyAnswers.buildBody(9, questions, answers)
        val answersObj = body.getAsJsonObject("answers")
        // Kunci index, bukan teks panjang/duplikat.
        val multi = answersObj.getAsJsonArray("q0")
        assertEquals(2, multi.size())
        assertEquals("A", multi[0].asString)
        assertEquals("Ya", answersObj.get("q1").asString)
        assertEquals("catatan", answersObj.get("q2").asString)
        assertFalse(answersObj.has(longText))
        assertFalse(answersObj.has("Sama?"))
        // Snapshot index/id/teks/tipe ikut.
        val details = body.getAsJsonArray("answer_details")
        assertEquals(3, details.size())
        assertEquals("q1",
            details[0].asJsonObject.get("id").asString)
        assertEquals(longText,
            details[0].asJsonObject.get("question").asString)
        assertTrue(details[0].asJsonObject
            .getAsJsonArray("answer").size() == 2)
    }

    @Test fun surveiValidasiWajibDanPilihan() {
        val questions = listOf(
            SurveyQuestion(text = "Pilih", type = "multiple_choice",
                options = listOf("A", "B")),
            SurveyQuestion(text = "Opsional", type = "text",
                required = false))
        assertNotNull(SurveyAnswers.validate(questions, emptyMap()))
        assertNull(SurveyAnswers.validate(questions, mapOf(
            0 to SurveyAnswers.Answer.Multi(listOf("B")))))
        assertNotNull(SurveyAnswers.validate(questions, mapOf(
            0 to SurveyAnswers.Answer.Multi(listOf("Z")))))
        // Pembuatan: multiple_choice kirim options + id + required.
        val json = SurveyAnswers.questionJson(
            0, "Pilih", "multiple_choice", listOf("A", " B "), true)
        assertEquals("q1", json.get("id").asString)
        assertTrue(json.get("required").asBoolean)
        assertEquals(2, json.getAsJsonArray("options").size())
    }

    @Test fun chatDedupEchoCarbonMamPantulan() {
        val dedup = ChatDedup()
        val room = "perusahaan@conference.chat.nezha.id"
        // Kirim lokal lalu pantulan MUC id sama: duplikat.
        dedup.recordShown("m1", "m1", room, "Halo semua", null,
            fromMe = true, nowMillis = 1_000)
        assertTrue(dedup.isDuplicate("m1", "m1", room, "Halo semua",
            null, groupChat = true, fromMe = true, nowMillis = 2_000))
        // Carbon perangkat lain id baru: bukan duplikat (tampil
        // sekali sebagai pesan sendiri), lalu MAM id sama: duplikat.
        assertFalse(dedup.isDuplicate("m2", "m2", "user-7@chat.nezha.id",
            "Dari HP lain", null, groupChat = false, fromMe = true,
            nowMillis = 3_000))
        dedup.recordShown("m2", "m2", "user-7@chat.nezha.id",
            "Dari HP lain", null, fromMe = true, nowMillis = 3_000)
        assertTrue(dedup.isDuplicate("m2", "m2", "user-7@chat.nezha.id",
            "Dari HP lain", null, groupChat = false, fromMe = true,
            nowMillis = 4_000))
        // Pantulan tanpa id dikenal: body sama <30 dtk dikonsumsi
        // sekali; pesan identik berikutnya dari rekan tampil.
        dedup.recordShown("m3", "m3", room, "Siap berangkat", null,
            fromMe = true, nowMillis = 10_000)
        assertTrue(dedup.isDuplicate("x1", null, room,
            "Siap berangkat", null, groupChat = true,
            fromMe = false, nowMillis = 12_000))
        assertFalse(dedup.isDuplicate("x2", null, room,
            "Siap berangkat", null, groupChat = true,
            fromMe = false, nowMillis = 13_000))
    }

    @Test fun chatLampiranTanpaBodyDanDelay() {
        val me = "user-42@chat.nezha.id"
        val parsed = XmppStanza.parse(
            "<message from='user-7@chat.nezha.id' type='chat' id='f9'>" +
                "<attachment xmlns='urn:nezha:attachment' " +
                "url='/api/uploads/3/download' name='bukti.pdf'/>" +
                "<delay xmlns='urn:xmpp:delay' " +
                "stamp='2026-12-31T10:00:00Z'/></message>",
            me, "user-42")!!
        assertEquals("Lampiran: bukti.pdf", parsed.body)
        assertEquals("/api/uploads/3/download", parsed.attachmentUrl)
        assertNotNull(parsed.sentAtMillis)
    }

    @Test fun asetLoanStabilDanBuktiTerpisah() {
        val asset = JsonParse.hrItem(JsonParser.parseString(
            """{"id":5,"name":"Laptop","status":"borrowed",
               "loan_id":77,"active_loan_id":77,
               "borrower_id":7,"borrower_name":"Sari",
               "location":"Ruang IT"}""").asJsonObject)
        assertEquals(77L, asset.loanId)
        assertEquals(7L, asset.holderId)
        val loan = JsonParse.hrItem(JsonParser.parseString(
            """{"id":77,"asset_id":5,"asset_name":"Laptop",
               "status":"borrowed","borrower_name":"Sari",
               "borrowed_at":"2026-12-20","due_at":"2026-12-27",
               "condition_out":"baik",
               "attachment_url":"/api/uploads/1/download",
               "attachment_name":"serah.jpg",
               "return_attachment_url":"/api/uploads/2/download",
               "return_attachment_name":"kembali.jpg"}""")
            .asJsonObject)
        assertEquals(5L, loan.assetId)
        assertEquals("2026-12-27", loan.dueAt)
        assertEquals("baik", loan.conditionOut)
        assertEquals("kembali.jpg", loan.returnAttachmentName)
        assertTrue(loan.fields.any { it.first == "Batas kembali" })
        assertTrue(loan.fields.any {
            it.first == "Bukti pengembalian" })
        val claim = JsonParse.hrItem(JsonParser.parseString(
            """{"id":3,"title":"Klaim","status":"paid",
               "payment_method":"ewallet",
               "payment_method_label":"Dompet Digital",
               "attachment_name":"struk.jpg",
               "payment_proof_url":"/api/uploads/9/download",
               "payment_proof_name":"transfer.jpg"}""")
            .asJsonObject)
        assertEquals("transfer.jpg", claim.paymentProofName)
        assertTrue(claim.fields.any {
            it.first == "Metode pembayaran" &&
                it.second == "Dompet Digital" })
        assertTrue(claim.fields.any {
            it.first == "Bukti pembayaran" })
    }

    @Test fun optionsPaymentVisibilityDanSurveyIdRequired() {
        val options = JsonParse.hrOptions(JsonParser.parseString(
            """{"data":{
              "payment_methods":[
                {"value":"transfer","label":"Transfer Bank"},
                {"value":"cash","label":"Tunai"},
                {"value":"ewallet","label":"Dompet Digital"}],
              "document_visibilities":[
                {"value":"private","label":"Pribadi"},
                {"value":"division","label":"Divisi"},
                {"value":"company","label":"Perusahaan"}],
              "asset_conditions":[{"value":"baik","label":"Baik"}],
              "survey_question_types":[
                {"value":"multiple_choice","label":"Pilihan Ganda"}]
            }}"""))
        assertEquals(3, options.paymentMethods.size)
        assertEquals("division", options.documentVisibilities[1].value)
        assertEquals("multiple_choice",
            options.surveyQuestionTypes[0].value)
        val item = JsonParse.hrItem(JsonParser.parseString(
            """{"id":1,"title":"Survei","status":"active",
               "questions":[
                 {"id":"q1","text":"Pilih","type":"multiple_choice",
                  "options":["A","B"],"required":false},
                 {"text":"Saran","type":"text"}]}""").asJsonObject)
        assertEquals("q1", item.questions[0].id)
        assertFalse(item.questions[0].required)
        assertTrue(item.questions[1].required)
    }
}
