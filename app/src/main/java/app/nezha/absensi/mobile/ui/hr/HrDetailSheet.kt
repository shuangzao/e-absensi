package app.nezha.absensi.mobile.ui.hr
import app.nezha.absensi.mobile.ui.common.showSafe

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.isVisible
import androidx.core.widget.NestedScrollView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.HrItem
import app.nezha.absensi.mobile.ui.common.AppSheet
import app.nezha.absensi.mobile.ui.common.AppToast
import app.nezha.absensi.mobile.ui.common.ThreadsButtonVariant
import app.nezha.absensi.mobile.ui.common.resolveServerUrl
import app.nezha.absensi.mobile.ui.common.themeColor
import app.nezha.absensi.mobile.ui.common.threadsButton

/**
 * Detail satu item HR: status, baris field, jejak persetujuan
 * "Disetujui oleh Nama (Jabatan)", tombol Setujui/Tolak untuk
 * atasan, isi survei, dan buka berkas dokumen.
 */
class HrDetailSheet : AppSheet() {
    var feature: HrFeature
        get() = HrFeature.byKey(args().getString("feature")) ?: HrFeature.WFH
        set(v) { args().putString("feature", v.key) }
    /** Item di arguments (JSON) agar detail utuh sesudah recreate. */
    var item: HrItem?
        get() = args().getString("item")?.let {
            runCatching {
                com.google.gson.Gson().fromJson(it, HrItem::class.java)
            }.getOrNull()
        }
        set(v) {
            args().putString("item",
                v?.let { com.google.gson.Gson().toJson(it) })
        }
    /** (setujui, catatan, selesai) — pemanggil memanggil API. */
    var onDecide: ((approve: Boolean, note: String?,
                    done: (error: String?) -> Unit) -> Unit)? = null
    var onRespondSurvey: ((HrItem) -> Unit)? = null
    var onBorrowAsset: ((HrItem) -> Unit)? = null
    var onReturnAsset: ((HrItem) -> Unit)? = null
    var canReturnAsset: Boolean
        get() = args().getBoolean("can_return_asset")
        set(v) { args().putBoolean("can_return_asset", v) }

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?,
                              state: Bundle?): View {
        val ctx = requireContext()
        val data = item ?: HrItem()
        val content = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.bg_sheet)
            setPadding(dp(16), dp(12), dp(16), dp(20))
        }
        content.addView(View(ctx).apply {
            setBackgroundResource(R.drawable.bg_handle)
            layoutParams = LinearLayout.LayoutParams(dp(40), dp(4)).apply {
                gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(16)
            }
        })
        content.addView(TextView(ctx).apply {
            text = feature.title.uppercase()
            setTextAppearance(R.style.Text_Absensi_Eyebrow)
            setTextColor(themeColor(R.color.muted))
        })
        content.addView(TextView(ctx).apply {
            text = data.title
            setTextAppearance(R.style.Text_Absensi_Title)
            setTextColor(themeColor(R.color.text))
            layoutParams = topMargin(6)
        })
        if (!data.status.isNullOrBlank()) {
            content.addView(TextView(ctx).apply {
                text = Format.statusLabel(data.status)
                setTextAppearance(R.style.Text_Absensi_CaptionStrong)
                setTextColor(themeColor(when (data.status.lowercase()) {
                    "approved", "disetujui", "paid", "dibayar", "completed",
                    "selesai", "active", "aktif" -> R.color.green
                    "rejected", "ditolak" -> R.color.live
                    "pending", "menunggu", "waiting", "pending_approval" ->
                        R.color.amber
                    else -> R.color.muted
                }))
                setBackgroundResource(R.drawable.bg_chip)
                setPadding(dp(12), dp(6), dp(12), dp(6))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                    topMargin = dp(10)
                }
            })
        }
        // Jejak persetujuan atasan selalu tampil bila sudah diputuskan.
        if (!data.approvalTrail.isNullOrBlank()) {
            content.addView(TextView(ctx).apply {
                text = data.approvalTrail
                setTextAppearance(R.style.Text_Absensi_SecondaryStrong)
                setTextColor(themeColor(
                    if (data.status?.lowercase() in
                        setOf("rejected", "ditolak")) R.color.live
                    else R.color.green))
                setBackgroundResource(R.drawable.bg_card)
                setPadding(dp(14), dp(12), dp(14), dp(12))
                layoutParams = topMargin(14)
            })
        }
        // Alur persetujuan bertingkat: label tahap berjalan +
        // timeline semua tahap (penanggung, status, delegasi,
        // eskalasi, catatan) bila server mengirim workflow.
        val workflowLines = data.workflow?.timelineLines().orEmpty()
        if (!data.workflowLabel.isNullOrBlank() ||
            workflowLines.isNotEmpty()) {
            val flowCard = LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                setBackgroundResource(R.drawable.bg_card)
                setPadding(dp(14), dp(12), dp(14), dp(12))
                layoutParams = topMargin(14)
            }
            flowCard.addView(TextView(ctx).apply {
                text = "Alur persetujuan"
                setTextAppearance(R.style.Text_Absensi_CaptionStrong)
                setTextColor(themeColor(R.color.muted))
            })
            if (!data.workflowLabel.isNullOrBlank()) {
                flowCard.addView(TextView(ctx).apply {
                    text = data.workflowLabel
                    setTextAppearance(
                        R.style.Text_Absensi_SecondaryStrong)
                    setTextColor(themeColor(R.color.text))
                    layoutParams = topMargin(4)
                })
            }
            workflowLines.forEach { line ->
                flowCard.addView(TextView(ctx).apply {
                    text = line
                    setTextAppearance(R.style.Text_Absensi_Secondary)
                    setTextColor(themeColor(R.color.muted))
                    layoutParams = topMargin(6)
                })
            }
            content.addView(flowCard)
        }
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(R.drawable.bg_card)
            setPadding(dp(14), dp(6), dp(14), dp(6))
            layoutParams = topMargin(14)
        }
        val allRows = data.fields.ifEmpty {
            listOfNotNull(data.subtitle?.let { "Keterangan" to it })
        }
        // Teks panjang (isi pengumuman, keterangan, catatan) bukan
        // nilai rata-kanan di kartu metadata: blok penuh tersendiri
        // dengan line-height longgar supaya jelas terbaca.
        val longLabels = setOf("Keterangan", "Isi", "Catatan",
            "Alasan", "Deskripsi", "Catatan persetujuan")
        val (longRows, rows) = allRows.partition { (label, value) ->
            label in longLabels || value.length > 90
        }
        rows.forEachIndexed { index, (label, value) ->
            if (index > 0) card.addView(View(ctx).apply {
                setBackgroundColor(themeColor(R.color.hairline))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, 1)
            })
            val row = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(0, dp(10), 0, dp(10))
            }
            row.addView(TextView(ctx).apply {
                text = label
                setTextAppearance(R.style.Text_Absensi_Secondary)
                setTextColor(themeColor(R.color.muted))
                layoutParams = LinearLayout.LayoutParams(0,
                    ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
            row.addView(TextView(ctx).apply {
                text = value
                setTextAppearance(R.style.Text_Absensi_SecondaryStrong)
                setTextColor(themeColor(R.color.text))
                gravity = Gravity.END
                layoutParams = LinearLayout.LayoutParams(0,
                    ViewGroup.LayoutParams.WRAP_CONTENT, 1.4f).apply {
                    marginStart = dp(12)
                }
            })
            card.addView(row)
        }
        if (rows.isNotEmpty()) content.addView(card)
        longRows.forEach { (label, value) ->
            val block = LinearLayout(ctx).apply {
                orientation = LinearLayout.VERTICAL
                setBackgroundResource(R.drawable.bg_card)
                setPadding(dp(16), dp(14), dp(16), dp(16))
                layoutParams = topMargin(12)
            }
            block.addView(TextView(ctx).apply {
                text = label.uppercase()
                setTextAppearance(R.style.Text_Absensi_Eyebrow)
                setTextColor(themeColor(R.color.muted))
            })
            block.addView(TextView(ctx).apply {
                text = value
                setTextAppearance(R.style.Text_Absensi_BodyText)
                setTextColor(themeColor(R.color.text))
                layoutParams = topMargin(8)
            })
            content.addView(block)
        }

        if (data.questions.isNotEmpty()) {
            content.addView(TextView(ctx).apply {
                text = "Pertanyaan survei"
                setTextAppearance(R.style.Text_Absensi_BodyStrong)
                setTextColor(themeColor(R.color.text))
                layoutParams = topMargin(16)
            })
            data.questions.forEachIndexed { index, question ->
                content.addView(TextView(ctx).apply {
                    text = "${index + 1}. ${question.text}" +
                        (if (question.required) " (wajib)"
                        else " (opsional)") +
                        if (question.options.isNotEmpty())
                            "\nPilihan: ${question.options.joinToString(", ")}"
                        else ""
                    setTextAppearance(R.style.Text_Absensi_Secondary)
                    setTextColor(themeColor(R.color.muted))
                    setBackgroundResource(R.drawable.bg_card)
                    setPadding(dp(14), dp(10), dp(14), dp(10))
                    layoutParams = topMargin(8)
                })
            }
        }
        // Bukti utama, bukti pembayaran, dan bukti pengembalian
        // adalah berkas terpisah: tombolnya pun terpisah, tetapi
        // labelnya cukup "Buka Lampiran" (perintah Dadan
        // 2027-01-01): tanpa nama file dan tanpa ukuran, yang
        // membuat tombol membungkus beberapa baris.
        fun fileButton(url: String?) {
            val resolved = resolveServerUrl(url) ?: return
            content.addView(ctx.threadsButton(
                "Buka Lampiran",
                ThreadsButtonVariant.OUTLINE) {
                runCatching {
                    startActivity(Intent(Intent.ACTION_VIEW,
                        Uri.parse(resolved)))
                }.onFailure {
                    AppToast.show(requireView(),
                        "Tidak ada aplikasi untuk membuka berkas ini",
                        success = false)
                }
            }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(52)).apply {
                    topMargin = dp(12)
                }
            })
        }
        fileButton(data.attachmentUrl ?: data.fileUrl)
        fileButton(data.paymentProofUrl)
        fileButton(data.returnAttachmentUrl)
        if (feature == HrFeature.ASSETS) {
            val borrowed = data.status?.lowercase() in
                setOf("borrowed", "dipinjam", "loaned")
            if (canReturnAsset) {
                content.addView(ctx.threadsButton("Kembalikan Aset") {
                    dismiss()
                    onReturnAsset?.invoke(data)
                        ?: AppToast.show(requireView(),
                            "Layar dimuat ulang. Buka lagi ya.",
                            success = false)
                }.apply {
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, dp(52)).apply {
                        topMargin = dp(16)
                    }
                })
            } else if (!borrowed) {
                content.addView(ctx.threadsButton("Pinjam Aset Ini") {
                    dismiss()
                    onBorrowAsset?.invoke(data)
                        ?: AppToast.show(requireView(),
                            "Layar dimuat ulang. Buka lagi ya.",
                            success = false)
                }.apply {
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, dp(52)).apply {
                        topMargin = dp(16)
                    }
                })
            }
        }
        if (feature == HrFeature.SURVEYS) {
            content.addView(ctx.threadsButton("Isi Survei") {
                dismiss()
                onRespondSurvey?.invoke(data)
            }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(52)).apply {
                    topMargin = dp(16)
                }
            })
        }
        if (data.canApprove) {
            val actions = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                layoutParams = topMargin(16)
            }
            actions.addView(ctx.threadsButton("Tolak",
                ThreadsButtonVariant.DANGER) {
                decide(approve = false)
            }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    0, dp(52), 1f)
            })
            actions.addView(ctx.threadsButton("Setujui") {
                decide(approve = true)
            }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    0, dp(52), 1f).apply { marginStart = dp(10) }
            })
            content.addView(actions)
        }
        return NestedScrollView(ctx).apply { addView(content) }
    }

    private fun decide(approve: Boolean) {
        val data = item ?: return
        app.nezha.absensi.mobile.ui.common.ApprovalNoteSheet().apply {
            sheetTitle = if (approve) "Setujui ${feature.title}"
                else "Tolak ${feature.title}"
            sheetMessage = listOfNotNull(
                data.title +
                    (data.employeeName?.let { " · $it" } ?: ""),
                data.workflowLabel?.takeIf { it.isNotBlank() })
                .joinToString("\n")
            confirmLabel = if (approve) "Setujui" else "Tolak"
            onConfirm = { note ->
                onDecide?.invoke(approve, note) { error ->
                    if (!isAdded) return@invoke
                    if (error == null) {
                        dismiss()
                        this@HrDetailSheet.dismiss()
                    } else showError(error)
                } ?: dismiss()
            }
        }.showSafe(parentFragmentManager, "hr-approval-note")
    }

    private fun topMargin(dpValue: Int): LinearLayout.LayoutParams =
        LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.WRAP_CONTENT).apply {
            topMargin = dp(dpValue)
        }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density).toInt()
}
