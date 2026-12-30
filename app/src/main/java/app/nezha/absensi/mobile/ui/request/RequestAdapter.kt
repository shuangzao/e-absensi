package app.nezha.absensi.mobile.ui.request
import android.view.LayoutInflater
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import app.nezha.absensi.mobile.R
import app.nezha.absensi.mobile.core.animation.Anim
import app.nezha.absensi.mobile.core.util.Format
import app.nezha.absensi.mobile.databinding.ItemRequestBinding

data class RequestRow(val icon: Int, val title: String, val subtitle: String,
                      val status: String?)
class RequestAdapter : RecyclerView.Adapter<RequestAdapter.Holder>() {
    private var items: List<RequestRow> = emptyList()
    fun submit(list: List<RequestRow>) { items = list; notifyDataSetChanged() }
    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = Holder(
        ItemRequestBinding.inflate(LayoutInflater.from(parent.context), parent, false))
    override fun getItemCount() = items.size
    override fun onBindViewHolder(holder: Holder, position: Int) {
        val item = items[position]
        holder.binding.icon.setImageResource(item.icon)
        holder.binding.title.text = item.title
        holder.binding.subtitle.text = item.subtitle
        holder.binding.status.text = Format.statusLabel(item.status)
        Anim.enter(holder.binding.root, (position.coerceAtMost(8) * 40).toLong())
    }
    class Holder(val binding: ItemRequestBinding) :
        RecyclerView.ViewHolder(binding.root)
    companion object {
        val ICON_LEAVE = R.drawable.ic3d_leave
        val ICON_OVERTIME = R.drawable.ic3d_overtime
    }
}
