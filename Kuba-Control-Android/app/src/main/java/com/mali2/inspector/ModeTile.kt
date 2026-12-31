package com.mali2.inspector

import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/** Quick Settings button that moves to the next mode of the user's cycle. */
class ModeTile : TileService() {
    override fun onStartListening() = show()

    private fun show(busy: Boolean = false, failed: Boolean = false) {
        val tile = qsTile ?: return
        val connected = DeviceLink.connected(this)
        val mode = DeviceLink.lastMode.takeIf { connected }
        tile.state = when {
            busy || !connected -> Tile.STATE_UNAVAILABLE
            mode == null || mode == AncIdentity.Mode.NORMAL -> Tile.STATE_INACTIVE
            else -> Tile.STATE_ACTIVE
        }
        val status = getString(when {
            busy -> R.string.tile_busy
            !connected -> R.string.tile_offline
            failed -> R.string.tile_failed
            mode == AncIdentity.Mode.NORMAL -> R.string.mode_normal
            mode == AncIdentity.Mode.ANC -> R.string.mode_anc
            mode == AncIdentity.Mode.TRANSPARENCIA -> R.string.mode_trans
            else -> R.string.tile_switch
        })
        if (Build.VERSION.SDK_INT >= 29) {
            tile.label = getString(R.string.tile_name)
            tile.subtitle = status
        } else tile.label = status
        tile.updateTile()
    }

    override fun onClick() {
        val device = DeviceLink.device(this) ?: return show()
        show(busy = true)
        val next = AutoProfile.next(SavedProfiles.cycle(this), DeviceLink.lastMode)
        DeviceLink.setMode(applicationContext, device, next) { ok -> show(failed = !ok) }
    }
}
