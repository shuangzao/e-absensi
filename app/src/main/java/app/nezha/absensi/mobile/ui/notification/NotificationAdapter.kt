package app.nezha.absensi.mobile.ui.notification
import android.view.LayoutInflater
import android.view.ViewGroup
import androidx.core.view.isVisible
import androidx.recyclerview.widget.RecyclerView
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.data.model.AppNotification
import app.nezha.absensi.mobile.databinding.ItemNotificationBinding
import app.nezha.absensi.mobile.ui.common.NotificationIcons

class NotificationAdapter(
    private val onClick: (AppNotification) -> Unit = {}
) : RecyclerView.Adapter<NotificationAdapter.Holder>() {
    private var items: List<AppNotification> = emptyList()
    fun submit(list: List<AppNotification>) { items = list; notifyDataSetChanged() }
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
        Anim.enter(holder.binding.root, (position.coerceAtMost(8) * 40).toLong())
    }
    class Holder(val binding: ItemNotificationBinding) :
        RecyclerView.ViewHolder(binding.root)
}
