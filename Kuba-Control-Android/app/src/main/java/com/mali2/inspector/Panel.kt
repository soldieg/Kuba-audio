package com.mali2.inspector

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.util.SizeF
import android.view.View
import android.widget.RemoteViews

/** The same controls for the home screen widget and for the notification. */
internal object Panel {
    enum class Size { LINE, MEDIUM, FULL }

    private val modeButtons = intArrayOf(R.id.mode_a, R.id.mode_b, R.id.mode_c)
    private val roomButtons = intArrayOf(R.id.room_a, R.id.room_b, R.id.room_c, R.id.room_d)

    private fun action(context: Context, name: String, value: Int): PendingIntent {
        val intent = Intent(context, ProfileService::class.java).setAction(name)
            .putExtra(ProfileService.EXTRA_VALUE, value)
        return PendingIntent.getForegroundService(
            context, value + 1, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
    }

    private fun RemoteViews.show(id: Int, visible: Boolean) =
        setViewVisibility(id, if (visible) View.VISIBLE else View.GONE)

    private fun RemoteViews.button(context: Context, id: Int, label: String, on: Boolean, click: PendingIntent) {
        show(id, true)
        setTextViewText(id, label)
        setTextColor(id, context.getColor(if (on) R.color.kuba_dark else R.color.kuba_ink))
        setInt(id, "setBackgroundResource", if (on) R.drawable.panel_button_on else R.drawable.panel_button)
        setOnClickPendingIntent(id, click)
    }

    fun views(context: Context, size: Size): RemoteViews {
        val views = RemoteViews(context.packageName, R.layout.panel)
        val connected = DeviceLink.connected(context)
        val battery = DeviceLink.device(context)?.let(DeviceLink::battery)?.let { "$it%" }
        val open = PendingIntent.getActivity(
            context, 0, Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE
        )
        val status = context.getString(if (connected) R.string.panel_connected else R.string.tile_offline)
        views.setOnClickPendingIntent(R.id.panel_header, open)
        views.setOnClickPendingIntent(R.id.panel_short, open)
        views.setTextViewText(R.id.panel_status, status)
        views.setTextViewText(R.id.panel_battery, battery.orEmpty())
        views.setTextViewText(R.id.panel_short, battery ?: "K")
        views.show(R.id.panel_header, size != Size.LINE)
        views.show(R.id.panel_short, size == Size.LINE)
        views.show(R.id.panel_link, !connected)
        // Recent Android versions refuse a connection asked from the background, so the screen does it.
        views.setOnClickPendingIntent(R.id.panel_link, PendingIntent.getActivity(
            context, 0, Intent(context, MainActivity::class.java).setAction(MainActivity.ACTION_LINK)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE
        ))

        val cycle = SavedProfiles.cycle(context)
        modeButtons.forEachIndexed { index, id ->
            val mode = cycle.getOrNull(index).takeIf { connected }
            if (mode == null) views.show(id, false)
            else views.button(
                context, id, context.getString(shortName(mode)), DeviceLink.lastMode == mode,
                action(context, ProfileService.ACTION_MODE, mode.ordinal)
            )
        }
        val eq = SavedProfiles.curve(context) != null
        val canEqualize = Build.VERSION.SDK_INT >= 28
        views.show(R.id.panel_eq, canEqualize)
        if (canEqualize) {
            views.button(
                context, R.id.panel_eq, context.getString(if (eq) R.string.panel_eq_on else R.string.panel_eq_off), eq,
                action(context, ProfileService.ACTION_EQ, 0)
            )
        }
        val names = context.resources.getStringArray(R.array.room_names)
        val rooms = names.indices.filter { SavedProfiles.room(context, it) != null }
        views.show(R.id.panel_rooms, size == Size.FULL && connected)
        views.show(R.id.panel_hint, rooms.isEmpty())
        views.setOnClickPendingIntent(R.id.panel_hint, open)
        roomButtons.forEachIndexed { index, id ->
            if (index in rooms) {
                views.button(context, id, names[index], false, action(context, ProfileService.ACTION_ROOM, index))
            } else views.show(id, false)
        }
        return views
    }

    private fun shortName(mode: AncIdentity.Mode) = when (mode) {
        AncIdentity.Mode.NORMAL -> R.string.panel_normal
        AncIdentity.Mode.ANC -> R.string.panel_anc
        AncIdentity.Mode.TRANSPARENCIA -> R.string.panel_trans
    }
}

/** Resizable home screen widget. */
class PanelWidget : AppWidgetProvider() {
    companion object {
        private fun component(context: Context) = ComponentName(context, PanelWidget::class.java)

        fun installed(context: Context) =
            AppWidgetManager.getInstance(context)?.getAppWidgetIds(component(context))?.isNotEmpty() == true

        fun update(context: Context) {
            val manager = AppWidgetManager.getInstance(context) ?: return
            for (id in manager.getAppWidgetIds(component(context))) draw(context, manager, id)
        }

        /** Opens the launcher's own dialog. Returns false when the launcher has none. */
        fun offer(context: Context): Boolean {
            val manager = AppWidgetManager.getInstance(context) ?: return false
            return manager.isRequestPinAppWidgetSupported &&
                manager.requestPinAppWidget(component(context), null, null)
        }

        private fun draw(context: Context, manager: AppWidgetManager, id: Int) {
            val views = if (Build.VERSION.SDK_INT >= 31) RemoteViews(mapOf(
                SizeF(110f, 40f) to Panel.views(context, Panel.Size.LINE),
                SizeF(110f, 100f) to Panel.views(context, Panel.Size.MEDIUM),
                SizeF(180f, 150f) to Panel.views(context, Panel.Size.FULL)
            )) else {
                val height = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT)
                Panel.views(context, when {
                    height >= 150 -> Panel.Size.FULL
                    height >= 100 -> Panel.Size.MEDIUM
                    else -> Panel.Size.LINE
                })
            }
            manager.updateAppWidget(id, views)
        }
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) =
        ids.forEach { draw(context, manager, it) }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
        draw(context, manager, id)
}
