package app.nezha.absensi.mobile.data.model

import com.google.gson.JsonArray
import com.google.gson.JsonObject

/**
 * Penyusun jawaban survei (murni, bisa diunit-test).
 *
 * Backend menerima `answers` objek dengan kunci maks 128 karakter
 * dan nilai string/angka/array (objek ditolak). Mengunci jawaban
 * dengan teks pertanyaan rusak untuk pertanyaan panjang (>128)
 * dan duplikat (saling menimpa), jadi kunci utama adalah
 * `q{index}` (+ id pertanyaan bila ada di snapshot). Snapshot
 * teks+tipe ikut di `answer_details` agar pembaca hasil tetap
 * tahu pertanyaan aslinya walau survei berubah. Kunci teks lama
 * tetap dikirim HANYA bila unik dan <=128 karakter, demi
 * kompatibilitas pembaca lama yang membaca answers per teks.
 */
object SurveyAnswers {

    /** Jawaban satu pertanyaan dari UI. */
    sealed interface Answer {
        data class Text(val value: String) : Answer
        data class Single(val value: String) : Answer
        data class Multi(val values: List<String>) : Answer
        data class Scale(val value: Int) : Answer
        data object Empty : Answer
    }

    fun isAnswered(answer: Answer?): Boolean = when (answer) {
        null, Answer.Empty -> false
        is Answer.Text -> answer.value.isNotBlank()
        is Answer.Single -> answer.value.isNotBlank()
        is Answer.Multi -> answer.values.any { it.isNotBlank() }
        is Answer.Scale -> true
    }

    /**
     * Validasi UI sebelum kirim: pertanyaan wajib harus dijawab,
     * pilihan harus dari options pertanyaan itu, skala 1-5,
     * teks maks 2000 karakter (batas backend). Balikan pesan
     * error Indonesia atau null.
     */
    fun validate(questions: List<SurveyQuestion>,
                 answers: Map<Int, Answer>): String? {
        questions.forEachIndexed { index, question ->
            val answer = answers[index]
            if (question.required && !isAnswered(answer)) {
                return "Pertanyaan ${index + 1} wajib dijawab"
            }
            if (!isAnswered(answer)) return@forEachIndexed
            when (question.type.lowercase()) {
                "choice" -> {
                    val value = (answer as? Answer.Single)?.value
                        ?: return "Pertanyaan ${index + 1}: pilih satu jawaban"
                    if (question.options.isNotEmpty() &&
                        value !in question.options) {
                        return "Pertanyaan ${index + 1}: pilihan tidak dikenal"
                    }
                }
                "multiple_choice" -> {
                    val values = (answer as? Answer.Multi)?.values
                        ?: return "Pertanyaan ${index + 1}: " +
                            "pilih minimal satu jawaban"
                    if (question.options.isNotEmpty() &&
                        values.any { it !in question.options }) {
                        return "Pertanyaan ${index + 1}: pilihan tidak dikenal"
                    }
                }
                "yes_no" -> {
                    val value = (answer as? Answer.Single)?.value
                    if (value !in setOf("Ya", "Tidak")) {
                        return "Pertanyaan ${index + 1}: jawab Ya atau Tidak"
                    }
                }
                "scale", "rating" -> {
                    val value = (answer as? Answer.Scale)?.value
                        ?: return "Pertanyaan ${index + 1}: pilih skala 1-5"
                    if (value !in 1..5) {
                        return "Pertanyaan ${index + 1}: skala harus 1-5"
                    }
                }
                else -> {
                    val value = (answer as? Answer.Text)?.value.orEmpty()
                    if (value.length > 2000) {
                        return "Pertanyaan ${index + 1}: jawaban teks " +
                            "maksimal 2000 karakter"
                    }
                }
            }
        }
        return null
    }

    /** Kunci jawaban stabil untuk pertanyaan ke-[index]. */
    fun keyFor(index: Int): String = "q$index"

    /**
     * Body respons survei: survey_id, answers berkunci index
     * (multiple_choice = array), answer_details snapshot, dan
     * ringkasan `answer` teks untuk pembaca lama.
     */
    fun buildBody(surveyId: Long, questions: List<SurveyQuestion>,
                  answers: Map<Int, Answer>): JsonObject {
        val body = JsonObject()
        body.addProperty("survey_id", surveyId)
        val answersObj = JsonObject()
        val details = JsonArray()
        val summaryParts = mutableListOf<String>()
        val textCounts = questions.groupingBy { it.text }.eachCount()
        questions.forEachIndexed { index, question ->
            val answer = answers[index] ?: Answer.Empty
            val detail = JsonObject().apply {
                addProperty("index", index)
                question.id?.takeIf { it.isNotBlank() }
                    ?.let { addProperty("id", it) }
                addProperty("question", question.text)
                addProperty("type", question.type)
                addProperty("required", question.required)
            }
            when (answer) {
                is Answer.Multi -> {
                    val values = answer.values
                        .map { it.trim() }.filter { it.isNotBlank() }
                        .distinct()
                    val array = JsonArray().apply {
                        values.forEach { add(it) }
                    }
                    answersObj.add(keyFor(index), array)
                    detail.add("answer", array.deepCopy())
                    if (legacyTextKeySafe(question, textCounts)) {
                        answersObj.add(question.text, array.deepCopy())
                    }
                    summaryParts += "${question.text}: " +
                        values.joinToString(", ")
                }
                is Answer.Scale -> {
                    answersObj.addProperty(keyFor(index), answer.value)
                    detail.addProperty("answer", answer.value)
                    if (legacyTextKeySafe(question, textCounts)) {
                        answersObj.addProperty(question.text, answer.value)
                    }
                    summaryParts += "${question.text}: ${answer.value}"
                }
                is Answer.Single -> putText(
                    answersObj, detail, index, question, textCounts,
                    answer.value.trim())
                    .also { summaryParts += "${question.text}: $it" }
                is Answer.Text -> putText(
                    answersObj, detail, index, question, textCounts,
                    answer.value.trim())
                    .also { summaryParts += "${question.text}: $it" }
                Answer.Empty -> {
                    // Opsional tak dijawab: tetap catat kosong di
                    // snapshot, jangan karang jawaban di answers.
                    detail.addProperty("answer", "")
                }
            }
            details.add(detail)
        }
        if (questions.isEmpty()) {
            val free = (answers[0] as? Answer.Text)?.value?.trim().orEmpty()
            answersObj.addProperty("answer", free)
            body.addProperty("answer", free)
        } else {
            body.addProperty("answer", summaryParts.joinToString("; "))
        }
        body.add("answers", answersObj)
        body.add("answer_details", details)
        return body
    }

    private fun legacyTextKeySafe(question: SurveyQuestion,
                                  textCounts: Map<String, Int>): Boolean =
        question.text.isNotBlank() && question.text.length <= 128 &&
            textCounts[question.text] == 1

    private fun putText(answersObj: JsonObject, detail: JsonObject,
                        index: Int, question: SurveyQuestion,
                        textCounts: Map<String, Int>,
                        value: String): String {
        answersObj.addProperty(keyFor(index), value)
        detail.addProperty("answer", value)
        if (legacyTextKeySafe(question, textCounts)) {
            answersObj.addProperty(question.text, value)
        }
        return value
    }

    /**
     * Pertanyaan hasil buatan klien: id stabil q1..qn, required
     * eksplisit, options hanya untuk choice/multiple_choice.
     * Backend validate_survey_questions menyimpan apa adanya.
     */
    fun questionJson(index: Int, text: String, type: String,
                     options: List<String>, required: Boolean): JsonObject =
        JsonObject().apply {
            addProperty("id", "q${index + 1}")
            addProperty("text", text.trim())
            addProperty("type", type)
            addProperty("required", required)
            if (type in setOf("choice", "multiple_choice")) {
                add("options", JsonArray().apply {
                    options.map { it.trim() }
                        .filter { it.isNotBlank() }
                        .forEach { add(it) }
                })
            }
        }
}
