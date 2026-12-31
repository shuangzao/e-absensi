package app.nezha.absensi.mobile.ui.notification
import android.view.LayoutInflater
import android.view.ViewGroup
import androidx.core.view.isVisible
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.RecyclerView
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.AppNotification
import app.nezha.absensi.mobile.databinding.ItemNotificationBinding
import app.nezha.absensi.mobile.ui.common.Granular
import app.nezha.absensi.mobile.ui.common.NotificationIcons

class NotificationAdapter(
    private val onClick: (AppNotification) -> Unit = {}
) : RecyclerView.Adapter<NotificationAdapter.Holder>() {
    private var items: List<AppNotification> = emptyList()
    fun submit(list: List<AppNotification>) {
        val diff = DiffUtil.calculateDiff(object : DiffUtil.Callback() {
            override fun getOldListSize() = items.size
            override fun getNewListSize() = list.size
            override fun areItemsTheSame(o: Int, n: Int) =
                items[o].id == list[n].id && items[o].id != 0L ||
                    items[o].createdAt == list[n].createdAt &&
                    items[o].title == list[n].title
            override fun areContentsTheSame(o: Int, n: Int) = items[o] == list[n]
        })
        items = list
        diff.dispatchUpdatesTo(this)
    }
    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = Holder(
        ItemNotificationBinding.inflate(LayoutInflater.from(parent.context), parent, false))
    override fun getItemCount() = items.size
    override fun onBindViewHolder(holder: Holder, position: Int) {
        val item = items[position]
        holder.binding.icon.setImageResource(
            NotificationIcons.inApp(item.type, item.title))
        holder.binding.title.text = item.title
        holder.binding.body.text = item.body
        holder.binding.body.isVisible = item.body.isNotBlank()
        holder.binding.time.text =
            listOf(Format.dateShort(item.createdAt), Format.timeOf(item.createdAt))
                .filter { it != "–" && it != "––:––" }.joinToString(" · ")
        holder.binding.unreadDot.isVisible = !item.read
        holder.binding.root.setOnClickListener { Anim.press(it); onClick(item) }
        Granular.enterIfNew(
            holder.binding.root.parent as? android.view.View
                ?: holder.binding.root,
            "notif-${item.id}-${item.createdAt}", holder.binding.root,
            (position.coerceAtMost(8) * 40).toLong())
    }
    class Holder(val binding: ItemNotificationBinding) :
        RecyclerView.ViewHolder(binding.root)
}
